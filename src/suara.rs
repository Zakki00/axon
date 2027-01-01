//! Mikrofon: dengarkan, potong saat pengguna diam, lalu ubah jadi teks lewat 9Router.
use std::{
    collections::VecDeque,
    env,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{channel, Receiver, RecvTimeoutError, Sender},
        Arc,
    },
    thread,
    time::{Duration, Instant},
};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use reqwest::blocking::{multipart, Client};

use crate::bicara::Pembicara;

type Galat = Box<dyn std::error::Error>;

// Lama diam yang dianggap akhir kalimat.
// Bisa diubah tanpa build ulang lewat AXON_JEDA_MS.
const DIAM_MS: u32 = 1200;
const POTONG_MS: u32 = 30;
// Volume minimal yang dianggap suara. Naikkan kalau ruangannya bising.
const AMBANG_MIN: f32 = 0.012;
// Kata yang sering salah dengar. Tambahkan nama aplikasi atau orang di sini.
const KOSAKATA: &str = "Axon, Notepad, Kalkulator, Explorer, Word, Excel, Chrome, \
    WhatsApp, VS Code, ChatGPT, Claude, Gemini, Google Drive, split screen";

pub enum Kabar {
    Memproses,
    // Hasil transkripsi dan lama menunggunya.
    Teks(String, Duration),
    Gagal(String),
    // Mikrofon tidak bisa dipakai; pendengar berhenti.
    Mati(String),
}

pub struct Pendengar {
    pub kabar: Receiver<Kabar>,
    jeda: Arc<AtomicBool>,
    henti: Arc<AtomicBool>,
}

impl Pendengar {
    // `bangunkan` dipanggil setiap ada kabar, supaya bilah digambar ulang.
    pub fn mulai(pembicara: Pembicara, bangunkan: impl Fn() + Send + 'static) -> Self {
        let (kirim, kabar) = channel();
        let jeda = Arc::new(AtomicBool::new(false));
        let henti = Arc::new(AtomicBool::new(false));
        let (j, h) = (jeda.clone(), henti.clone());
        thread::spawn(move || {
            if let Err(e) = dengarkan(&kirim, &j, &h, &pembicara, &bangunkan) {
                let _ = kirim.send(Kabar::Mati(e.to_string()));
                bangunkan();
            }
        });
        Self { kabar, jeda, henti }
    }

    // Selagi dijeda, suara dibuang (misalnya saat Axon sedang bekerja).
    pub fn jeda(&self, ya: bool) {
        self.jeda.store(ya, Ordering::Relaxed);
    }
}

impl Drop for Pendengar {
    fn drop(&mut self) {
        self.henti.store(true, Ordering::Relaxed);
    }
}

fn buka<T>(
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
            // Semua kanal dirata-rata menjadi mono.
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

fn dengarkan(
    kirim: &Sender<Kabar>,
    jeda: &AtomicBool,
    henti: &AtomicBool,
    pembicara: &Pembicara,
    bangunkan: &impl Fn(),
) -> Result<(), Galat> {
    let alat = cpal::default_host()
        .default_input_device()
        .ok_or("Mikrofon tidak ditemukan.")?;
    let bawaan = alat.default_input_config()?;
    let laju = bawaan.sample_rate().0;
    let atur = bawaan.config();
    let (masuk, terima) = channel();
    let aliran = match bawaan.sample_format() {
        cpal::SampleFormat::F32 => buka::<f32>(&alat, &atur, masuk)?,
        cpal::SampleFormat::I16 => buka::<i16>(&alat, &atur, masuk)?,
        cpal::SampleFormat::U16 => buka::<u16>(&alat, &atur, masuk)?,
        lain => return Err(format!("Format mikrofon belum didukung: {lain}").into()),
    };
    aliran.play()?;
    let klien = Client::builder().timeout(Duration::from_secs(60)).build()?;

    let panjang = (laju * POTONG_MS / 1000) as usize;
    let jeda_diam = env::var("AXON_JEDA_MS")
        .ok()
        .and_then(|j| j.parse().ok())
        .unwrap_or(DIAM_MS);
    // AXON_TANPA_SELA=1 untuk pemakai speaker: suara Axon tidak ikut dianggap ucapan.
    let tanpa_sela = env::var("AXON_TANPA_SELA").is_ok_and(|v| v == "1");
    let mut sisa: Vec<f32> = Vec::new();
    // Sedikit suara sebelum bicara terdeteksi, supaya suku kata pertama tidak terpotong.
    let mut awalan: VecDeque<Vec<f32>> = VecDeque::new();
    let mut ucapan: Vec<f32> = Vec::new();
    let mut bising = 0.004_f32;
    let (mut keras, mut bersuara, mut diam) = (0u32, 0u32, 0u32);

    while !henti.load(Ordering::Relaxed) {
        match terima.recv_timeout(Duration::from_millis(100)) {
            Ok(data) => sisa.extend(data),
            Err(RecvTimeoutError::Timeout) => continue,
            Err(RecvTimeoutError::Disconnected) => return Err("Mikrofon terputus.".into()),
        }
        if jeda.load(Ordering::Relaxed) || (tanpa_sela && pembicara.sedang()) {
            sisa.clear();
            awalan.clear();
            ucapan.clear();
            (keras, bersuara, diam) = (0, 0, 0);
            continue;
        }
        while sisa.len() >= panjang {
            let potong: Vec<f32> = sisa.drain(..panjang).collect();
            let volume = (potong.iter().map(|s| s * s).sum::<f32>() / panjang as f32).sqrt();
            let bunyi = volume > (bising * 3.0).max(AMBANG_MIN);

            if ucapan.is_empty() {
                keras = if bunyi { keras + 1 } else { 0 };
                if !bunyi {
                    bising = bising * 0.95 + volume * 0.05;
                }
                awalan.push_back(potong);
                if awalan.len() > 10 {
                    awalan.pop_front();
                }
                // Selagi Axon bicara, butuh bunyi lebih lama supaya ketukan tidak menyela.
                let sela = pembicara.sedang();
                if keras >= if sela { 8 } else { 3 } {
                    if sela {
                        pembicara.henti();
                    }
                    ucapan = awalan.drain(..).flatten().collect();
                    (bersuara, diam) = (keras, 0);
                }
                continue;
            }

            ucapan.extend(&potong);
            if bunyi {
                bersuara += 1;
                diam = 0;
            } else {
                diam += 1;
            }
            let selesai = diam * POTONG_MS >= jeda_diam;
            // Dibatasi 60 detik agar suara latar tidak merekam terus.
            if !selesai && ucapan.len() < laju as usize * 60 {
                continue;
            }
            // Bunyi yang terlalu singkat (klik, ketukan) diabaikan.
            if bersuara * POTONG_MS >= 300 {
                // Hening di ujung tidak ikut dikirim (sisakan sekitar 0,2 detik).
                let buang = diam.saturating_sub(200 / POTONG_MS) as usize * panjang;
                ucapan.truncate(ucapan.len().saturating_sub(buang));
                let _ = kirim.send(Kabar::Memproses);
                bangunkan();
                let mulai = Instant::now();
                let hasil = ke_teks(&klien, &wav(&ucapan, laju));
                // Kalau mikrofon sudah dimatikan selagi menunggu, hasilnya dibuang.
                if henti.load(Ordering::Relaxed) {
                    return Ok(());
                }
                let _ = kirim.send(match hasil {
                    Ok(teks) => Kabar::Teks(teks, mulai.elapsed()),
                    Err(e) => Kabar::Gagal(e.to_string()),
                });
                bangunkan();
                // Suara yang masuk selagi menunggu dibuang.
                while terima.try_recv().is_ok() {}
                sisa.clear();
            }
            ucapan.clear();
            (keras, bersuara, diam) = (0, 0, 0);
        }
    }
    Ok(())
}

// WAV mono 16-bit, diturunkan ke sekitar 16 kHz supaya kirimannya kecil.
fn wav(suara: &[f32], laju: u32) -> Vec<u8> {
    let lompat = (laju / 16_000).max(1) as usize;
    let laju = laju / lompat as u32;
    let data: Vec<u8> = suara
        .chunks(lompat)
        .flat_map(|c| {
            let rata = c.iter().sum::<f32>() / c.len() as f32;
            ((rata.clamp(-1.0, 1.0) * i16::MAX as f32) as i16).to_le_bytes()
        })
        .collect();
    let n = data.len() as u32;
    let mut f = Vec::with_capacity(44 + data.len());
    f.extend(b"RIFF");
    f.extend((36 + n).to_le_bytes());
    f.extend(b"WAVEfmt ");
    f.extend(16u32.to_le_bytes());
    f.extend(1u16.to_le_bytes()); // PCM
    f.extend(1u16.to_le_bytes()); // mono
    f.extend(laju.to_le_bytes());
    f.extend((laju * 2).to_le_bytes());
    f.extend(2u16.to_le_bytes());
    f.extend(16u16.to_le_bytes());
    f.extend(b"data");
    f.extend(n.to_le_bytes());
    f.extend(data);
    f
}

fn ke_teks(klien: &Client, wav: &[u8]) -> Result<String, Galat> {
    let key = env::var("AXON_API_KEY").map_err(|_| "AXON_API_KEY belum diatur.")?;
    let alamat = env::var("AXON_BASE_URL").unwrap_or("http://localhost:20128/v1".into());
    let model = env::var("AXON_STT_MODEL").unwrap_or("gemini/gemini-3.5-flash-lite".into());
    // Untuk Gemini, prompt menggantikan instruksi bawaan 9Router, jadi harus lengkap.
    // Untuk Whisper, prompt hanya petunjuk ejaan.
    let petunjuk = if model.starts_with("gemini/") {
        format!(
            "Tulis ulang ucapan berbahasa Indonesia di rekaman ini apa adanya. Balas hanya \
             teksnya. Kalau tidak ada ucapan yang jelas, balas kosong. Ejaan yang mungkin \
             muncul: {KOSAKATA}."
        )
    } else {
        KOSAKATA.to_string()
    };
    let berkas = multipart::Part::bytes(wav.to_vec())
        .file_name("ucapan.wav")
        .mime_str("audio/wav")?;
    let isian = multipart::Form::new()
        .text("model", model)
        .text("language", "id")
        .text("prompt", petunjuk)
        .part("file", berkas);
    let balasan = klien
        .post(format!("{alamat}/audio/transcriptions"))
        .bearer_auth(key)
        .multipart(isian)
        .send()?;
    let status = balasan.status();
    let isi = balasan.text()?;
    let data: Option<serde_json::Value> = serde_json::from_str(&isi).ok();
    match data.as_ref().and_then(|d| d["text"].as_str()) {
        Some(teks) if status.is_success() => Ok(teks.trim().to_string()),
        _ => Err(format!("Transkripsi gagal ({status}): {isi}").into()),
    }
}
