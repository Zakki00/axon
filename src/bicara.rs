//! Suara Axon: teks diubah jadi audio oleh layanan TTS (lewat 9Router), lalu diputar.
use std::{
    env,
    io::Cursor,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc::{channel, Sender},
        Arc,
    },
    thread,
    time::Duration,
};

use reqwest::blocking::Client;

type Galat = Box<dyn std::error::Error>;

#[derive(Default)]
struct Keadaan {
    // Naik setiap kali disela; ucapan dengan nomor lama dibuang.
    giliran: AtomicU64,
    sedang: AtomicBool,
}

#[derive(Clone)]
pub struct Pembicara {
    antre: Sender<(u64, String)>,
    keadaan: Arc<Keadaan>,
}

impl Pembicara {
    pub fn mulai() -> Self {
        let (antre, terima) = channel::<(u64, String)>();
        let keadaan = Arc::new(Keadaan::default());
        let k = keadaan.clone();
        thread::spawn(move || {
            let klien = Client::builder()
                .timeout(Duration::from_secs(30))
                .build()
                .unwrap_or_default();
            for (giliran, teks) in terima {
                let berlaku = || k.giliran.load(Ordering::SeqCst) == giliran;
                if !berlaku() {
                    continue;
                }
                if let Err(e) = putar(&klien, &teks, &berlaku, &k.sedang) {
                    eprintln!("Suara: {e}");
                }
                k.sedang.store(false, Ordering::SeqCst);
            }
        });
        Self { antre, keadaan }
    }

    pub fn ucapkan(&self, teks: &str) {
        let giliran = self.keadaan.giliran.load(Ordering::SeqCst);
        let _ = self.antre.send((giliran, teks.to_string()));
    }

    // Menghentikan ucapan yang sedang diputar dan yang masih antre.
    pub fn henti(&self) {
        self.keadaan.giliran.fetch_add(1, Ordering::SeqCst);
    }

    // Benar selama audio terdengar.
    pub fn sedang(&self) -> bool {
        self.keadaan.sedang.load(Ordering::SeqCst)
    }
}

fn putar(
    klien: &Client,
    teks: &str,
    berlaku: &impl Fn() -> bool,
    sedang: &AtomicBool,
) -> Result<(), Galat> {
    let key = env::var("AXON_API_KEY").map_err(|_| "AXON_API_KEY belum diatur.")?;
    let alamat = env::var("AXON_BASE_URL").unwrap_or("http://localhost:20128/v1".into());
    let model = env::var("AXON_TTS_MODEL").unwrap_or("edge-tts/id-ID-GadisNeural".into());
    let mp3 = minta_suara(klien, &alamat, &key, &model, teks)?;
    if !berlaku() {
        return Ok(());
    }
    let (_aliran, keluaran) = rodio::OutputStream::try_default()?;
    let pemutar = rodio::Sink::try_new(&keluaran)?;
    pemutar.append(rodio::Decoder::new(Cursor::new(mp3))?);
    sedang.store(true, Ordering::SeqCst);
    while !pemutar.empty() && berlaku() {
        thread::sleep(Duration::from_millis(20));
    }
    pemutar.stop();
    Ok(())
}

fn minta_suara(
    klien: &Client,
    alamat: &str,
    key: &str,
    model: &str,
    teks: &str,
) -> Result<Vec<u8>, Galat> {
    let balasan = klien
        .post(format!("{alamat}/audio/speech"))
        .bearer_auth(key)
        .json(&serde_json::json!({ "model": model, "input": teks }))
        .send()?;
    let status = balasan.status();
    if !status.is_success() {
        return Err(format!("Gagal membuat suara ({status}): {}", balasan.text()?).into());
    }
    Ok(balasan.bytes()?.to_vec())
}

#[cfg(test)]
mod uji {
    use super::*;
    use std::{
        io::{Read, Write},
        net::TcpListener,
    };

    fn server_palsu(balasan: &'static str) -> (String, thread::JoinHandle<String>) {
        let pendengar = TcpListener::bind("127.0.0.1:0").unwrap();
        let alamat = format!("http://{}/v1", pendengar.local_addr().unwrap());
        let tugas = thread::spawn(move || {
            let (mut s, _) = pendengar.accept().unwrap();
            let mut minta = String::new();
            let mut penampung = [0u8; 4096];
            while !minta.ends_with('}') {
                let n = s.read(&mut penampung).unwrap();
                if n == 0 {
                    break;
                }
                minta.push_str(&String::from_utf8_lossy(&penampung[..n]));
            }
            s.write_all(balasan.as_bytes()).unwrap();
            minta
        });
        (alamat, tugas)
    }

    #[test]
    fn meminta_audio_ke_endpoint_speech() {
        let (alamat, tugas) =
            server_palsu("HTTP/1.1 200 OK\r\nContent-Length: 3\r\nConnection: close\r\n\r\nabc");
        let hasil = minta_suara(&Client::new(), &alamat, "k", "edge-tts/x", "Halo").unwrap();
        assert_eq!(hasil, b"abc");
        let minta = tugas.join().unwrap();
        assert!(minta.starts_with("POST /v1/audio/speech "));
        assert!(minta.contains(r#""input":"Halo""#));
        assert!(minta.contains(r#""model":"edge-tts/x""#));
    }

    #[test]
    fn status_gagal_menjadi_galat() {
        let (alamat, tugas) = server_palsu(
            "HTTP/1.1 401 Unauthorized\r\nContent-Length: 5\r\nConnection: close\r\n\r\ntolak",
        );
        let galat = minta_suara(&Client::new(), &alamat, "k", "m", "Halo").unwrap_err();
        assert!(galat.to_string().contains("401"));
        tugas.join().unwrap();
    }
}

#[cfg(test)]
mod uji_format {
    // Gemini mengirim WAV (PCM 24 kHz mono), berbeda dengan Edge TTS yang mengirim MP3.
    #[test]
    fn wav_bisa_diputar() {
        let mut wav = Vec::new();
        wav.extend(b"RIFF");
        wav.extend(40u32.to_le_bytes());
        wav.extend(b"WAVEfmt ");
        wav.extend(16u32.to_le_bytes());
        wav.extend(1u16.to_le_bytes());
        wav.extend(1u16.to_le_bytes());
        wav.extend(24_000u32.to_le_bytes());
        wav.extend(48_000u32.to_le_bytes());
        wav.extend(2u16.to_le_bytes());
        wav.extend(16u16.to_le_bytes());
        wav.extend(b"data");
        wav.extend(4u32.to_le_bytes());
        wav.extend([0u8; 4]);
        let suara = rodio::Decoder::new(std::io::Cursor::new(wav)).unwrap();
        assert_eq!(suara.count(), 2);
    }
}
