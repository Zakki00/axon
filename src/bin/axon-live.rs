//! Percobaan Gemini Live: ngobrol suara langsung. Belum menjalankan tugas di komputer.
use std::{
    env,
    io::ErrorKind,
    net::TcpStream,
    sync::mpsc::{channel, Receiver, Sender},
    thread,
    time::Duration,
};

use base64::{engine::general_purpose::STANDARD, Engine};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use serde_json::{json, Value};
use tungstenite::{stream::MaybeTlsStream, Message, WebSocket};

type Galat = Box<dyn std::error::Error>;
type Soket = WebSocket<MaybeTlsStream<TcpStream>>;

const ALAMAT: &str = "wss://generativelanguage.googleapis.com/ws/google.ai.generativelanguage.v1beta.GenerativeService.BidiGenerateContent";

#[derive(Debug, PartialEq)]
enum Kejadian {
    Siap,
    Audio(Vec<i16>),
    Anda(String),
    Axon(String),
    Disela,
    Selesai,
}

fn pesan_awal(model: &str, suara: &str) -> Value {
    json!({ "setup": {
        "model": format!("models/{model}"),
        "generationConfig": {
            "responseModalities": ["AUDIO"],
            "speechConfig": { "voiceConfig": { "prebuiltVoiceConfig": { "voiceName": suara } } }
        },
        "systemInstruction": { "parts": [{ "text":
            "Kamu Axon, asisten desktop. Jawab dalam bahasa Indonesia yang sopan dan singkat. \
             Ini mode percobaan: kamu belum bisa menjalankan apa pun di komputer, jadi katakan terus terang bila diminta." }] },
        "inputAudioTranscription": {},
        "outputAudioTranscription": {}
    }})
}

fn pesan_audio(sampel: &[f32], laju: u32) -> Value {
    let byte: Vec<u8> = sampel
        .iter()
        .flat_map(|s| ((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes())
        .collect();
    json!({ "realtimeInput": { "audio": {
        "data": STANDARD.encode(byte),
        "mimeType": format!("audio/pcm;rate={laju}")
    }}})
}

fn baca(teks: &str) -> Vec<Kejadian> {
    let Ok(v) = serde_json::from_str::<Value>(teks) else {
        return Vec::new();
    };
    let mut hasil = Vec::new();
    if v.get("setupComplete").is_some() {
        hasil.push(Kejadian::Siap);
    }
    let isi = &v["serverContent"];
    if isi["interrupted"] == true {
        hasil.push(Kejadian::Disela);
    }
    if let Some(t) = isi["inputTranscription"]["text"].as_str() {
        hasil.push(Kejadian::Anda(t.into()));
    }
    for bagian in isi["modelTurn"]["parts"].as_array().into_iter().flatten() {
        let Some(data) = bagian["inlineData"]["data"].as_str() else {
            continue;
        };
        if let Ok(byte) = STANDARD.decode(data) {
            let pcm = byte
                .chunks_exact(2)
                .map(|b| i16::from_le_bytes([b[0], b[1]]))
                .collect();
            hasil.push(Kejadian::Audio(pcm));
        }
    }
    if let Some(t) = isi["outputTranscription"]["text"].as_str() {
        hasil.push(Kejadian::Axon(t.into()));
    }
    if isi["turnComplete"] == true {
        hasil.push(Kejadian::Selesai);
    }
    hasil
}

fn rekam<T>(
    alat: &cpal::Device,
    atur: &cpal::StreamConfig,
    kirim: Sender<Vec<f32>>,
) -> Result<cpal::Stream, cpal::BuildStreamError>
where
    T: cpal::SizedSample,
    f32: cpal::FromSample<T>,
{
    let kanal = atur.channels as usize;
    alat.build_input_stream(
        atur,
        move |data: &[T], _: &cpal::InputCallbackInfo| {
            let mono = data
                .chunks(kanal)
                .map(|c| {
                    c.iter()
                        .map(|&s| <f32 as cpal::FromSample<T>>::from_sample_(s))
                        .sum::<f32>()
                        / kanal as f32
                })
                .collect();
            let _ = kirim.send(mono);
        },
        |e| eprintln!("Mikrofon: {e}"),
        None,
    )
}

// Membaca dari server tidak boleh menahan pengiriman suara, jadi diberi batas waktu pendek.
fn sambung(alamat: &str) -> Result<Soket, Galat> {
    let (soket, _) = tungstenite::connect(alamat)?;
    let batas = Some(Duration::from_millis(10));
    match soket.get_ref() {
        MaybeTlsStream::Plain(s) => s.set_read_timeout(batas)?,
        MaybeTlsStream::NativeTls(s) => s.get_ref().set_read_timeout(batas)?,
        _ => {}
    }
    Ok(soket)
}

fn terima(soket: &mut Soket) -> Result<Vec<Kejadian>, Galat> {
    match soket.read() {
        Ok(Message::Text(t)) => Ok(baca(&t)),
        Ok(Message::Binary(b)) => Ok(baca(&String::from_utf8_lossy(&b))),
        Ok(Message::Close(c)) => {
            let sebab = c.map_or("tanpa alasan".into(), |c| {
                format!("{} {}", c.code, c.reason)
            });
            Err(format!("Server menutup sambungan: {sebab}").into())
        }
        Ok(_) => Ok(Vec::new()),
        Err(tungstenite::Error::Io(e))
            if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) =>
        {
            Ok(Vec::new())
        }
        Err(e) => Err(e.into()),
    }
}

fn kirim(soket: &mut Soket, pesan: Value) -> Result<(), Galat> {
    match soket.send(Message::Text(pesan.to_string())) {
        // Sisa data dikirim pada pengiriman berikutnya.
        Err(tungstenite::Error::Io(e)) if e.kind() == ErrorKind::WouldBlock => Ok(()),
        hasil => Ok(hasil?),
    }
}

fn ngobrol(soket: &mut Soket, mikrofon: &Receiver<Vec<f32>>, laju: u32) -> Result<(), Galat> {
    let (_aliran, keluaran) = rodio::OutputStream::try_default()?;
    let mut pemutar = rodio::Sink::try_new(&keluaran)?;
    // AXON_TANPA_SELA=1 untuk speaker: mikrofon diabaikan selama Axon terdengar.
    let tanpa_sela = env::var("AXON_TANPA_SELA").is_ok_and(|v| v == "1");
    let mut siap = false;
    let mut penutur = "";
    loop {
        for kejadian in terima(soket)? {
            match kejadian {
                Kejadian::Siap => {
                    siap = true;
                    println!("Tersambung. Silakan bicara (Ctrl+C untuk keluar).");
                }
                Kejadian::Audio(pcm) => {
                    pemutar.append(rodio::buffer::SamplesBuffer::new(1, 24_000, pcm));
                }
                Kejadian::Disela => {
                    pemutar.stop();
                    pemutar = rodio::Sink::try_new(&keluaran)?;
                }
                Kejadian::Anda(t) => tulis(&mut penutur, "Anda", &t),
                Kejadian::Axon(t) => tulis(&mut penutur, "Axon", &t),
                Kejadian::Selesai => penutur = "",
            }
        }
        while let Ok(sampel) = mikrofon.try_recv() {
            if siap && !(tanpa_sela && !pemutar.empty()) {
                kirim(soket, pesan_audio(&sampel, laju))?;
            }
        }
        thread::sleep(Duration::from_millis(5));
    }
}

// Transkripsi datang sepotong-sepotong, jadi nama penutur hanya ditulis sekali.
fn tulis(penutur: &mut &'static str, nama: &'static str, teks: &str) {
    use std::io::Write;
    if *penutur != nama {
        print!("\n{nama}: ");
        *penutur = nama;
    }
    print!("{teks}");
    let _ = std::io::stdout().flush();
}

fn main() -> Result<(), Galat> {
    let key = env::var("GEMINI_API_KEY").map_err(|_| "GEMINI_API_KEY belum diatur.")?;
    let model = env::var("AXON_LIVE_MODEL").unwrap_or("gemini-4-live".into());
    let suara = env::var("AXON_LIVE_SUARA").unwrap_or("Zephyr".into());

    let alat = cpal::default_host()
        .default_input_device()
        .ok_or("Mikrofon tidak ditemukan.")?;
    let bawaan = alat.default_input_config()?;
    let atur: cpal::StreamConfig = bawaan.clone().into();
    let (kirim_suara, mikrofon) = channel();
    let aliran = match bawaan.sample_format() {
        cpal::SampleFormat::F32 => rekam::<f32>(&alat, &atur, kirim_suara)?,
        cpal::SampleFormat::I16 => rekam::<i16>(&alat, &atur, kirim_suara)?,
        cpal::SampleFormat::U16 => rekam::<u16>(&alat, &atur, kirim_suara)?,
        f => return Err(format!("Format mikrofon {f} belum didukung.").into()),
    };
    aliran.play()?;

    println!("Menyambung ke {model}...");
    let mut soket = sambung(&format!("{ALAMAT}?key={key}"))?;
    kirim(&mut soket, pesan_awal(&model, &suara))?;
    ngobrol(&mut soket, &mikrofon, atur.sample_rate.0)
}

#[cfg(test)]
mod uji {
    use super::*;

    #[test]
    fn membaca_pesan_server() {
        assert_eq!(baca(r#"{"setupComplete":{}}"#), [Kejadian::Siap]);
        assert_eq!(
            baca(
                r#"{"serverContent":{"modelTurn":{"parts":[{"inlineData":{"data":"AQD//w=="}}]},"turnComplete":true}}"#
            ),
            [Kejadian::Audio(vec![1, -1]), Kejadian::Selesai]
        );
        assert_eq!(
            baca(r#"{"serverContent":{"interrupted":true}}"#),
            [Kejadian::Disela]
        );
    }

    #[test]
    fn alur_websocket_dengan_server_tiruan() {
        let pendengar = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let alamat = format!("ws://{}", pendengar.local_addr().unwrap());
        let server = thread::spawn(move || {
            let mut s = tungstenite::accept(pendengar.accept().unwrap().0).unwrap();
            let awal = s.read().unwrap().to_string();
            s.send(Message::Binary(br#"{"setupComplete":{}}"#.to_vec()))
                .unwrap();
            let audio = s.read().unwrap().to_string();
            (awal, audio)
        });
        let mut soket = sambung(&alamat).unwrap();
        kirim(&mut soket, pesan_awal("m", "Zephyr")).unwrap();
        let mut kejadian = Vec::new();
        for _ in 0..200 {
            kejadian.extend(terima(&mut soket).unwrap());
            if !kejadian.is_empty() {
                break;
            }
        }
        assert_eq!(kejadian, [Kejadian::Siap]);
        kirim(&mut soket, pesan_audio(&[0.0, 1.0], 48_000)).unwrap();
        let (awal, audio) = server.join().unwrap();
        assert!(awal.contains(r#""voiceName":"Zephyr""#));
        assert!(audio.contains("audio/pcm;rate=48000"));
    }
}
