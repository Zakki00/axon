//! Mode tujuan: model menyusun rencana, lalu dikerjakan satu tahap demi satu tahap.

use crate::{agen::*, model::*, sistem::*, Hasil};
use serde_json::{json, Value};
use std::fs;

const BERKAS_RENCANA: &str = "rencana.json";

const PETUNJUK_RENCANA: &str = r#"Kamu menyusun rencana untuk Axon, asisten di Windows yang bisa membuka aplikasi, membaca layar, klik, ketik, mengurus file, dan bertanya ke AI lain lewat aplikasi atau halamannya.
Balas HANYA JSON: {"langkah":["...","..."]}
Tiap langkah kecil, jelas, bisa diperiksa hasilnya, dan ditulis dalam bahasa Indonesia. Paling banyak 12 langkah.
Sebutkan di langkah itu informasi apa yang harus dicatat untuk langkah berikutnya, misalnya alamat link atau nama file.
Sebelum langkah yang mengirim atau mengumpulkan sesuatu, pasti ada langkah memeriksa hasilnya.
Axon tidak mengisi kata sandi atau OTP.
Kalau tujuannya kurang jelas (dari mana, dikerjakan pakai apa, selesainya di mana), balas {"tanya":"satu pertanyaan"}."#;

pub(crate) fn mulai(tujuan: &str, sesi: &mut Sesi) -> Hasil<()> {
    let mut tujuan = tujuan.to_string();
    // Paling banyak tiga kali bertanya balik.
    for _ in 0..4 {
        println!("Menyusun rencana...");
        let jawab = tanya_model(PETUNJUK_RENCANA, &tujuan, None)?;
        let langkah: Vec<String> = jawab["langkah"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|x| x.as_str().map(String::from))
                    .take(12)
                    .collect()
            })
            .unwrap_or_default();
        if langkah.is_empty() {
            let tanya = jawab["tanya"]
                .as_str()
                .or_else(|| jawab["teks"].as_str())
                .ok_or("Model tidak memberi rencana.")?;
            print!("{tanya}\n(jawab, atau kosongkan untuk batal) ");
            let balasan = baca_baris()?;
            if balasan.is_empty() {
                return Ok(());
            }
            tujuan.push_str(&format!("\nPertanyaan: {tanya}\nJawaban: {balasan}"));
            continue;
        }
        println!("\nRencana:");
        for (i, l) in langkah.iter().enumerate() {
            println!("{}. {l}", i + 1);
        }
        let rencana = json!({ "tujuan": tujuan, "langkah": langkah, "posisi": 0, "hasil": [] });
        fs::write(BERKAS_RENCANA, rencana.to_string())?;
        return jalankan(rencana, sesi);
    }
    Err("Tujuannya masih belum jelas.".into())
}

pub(crate) fn lanjutkan(sesi: &mut Sesi) -> Hasil<()> {
    let isi =
        fs::read_to_string(BERKAS_RENCANA).map_err(|_| "Tidak ada rencana yang belum selesai.")?;
    jalankan(serde_json::from_str(&isi)?, sesi)
}

fn jalankan(mut rencana: Value, sesi: &mut Sesi) -> Hasil<()> {
    let tujuan = rencana["tujuan"].as_str().unwrap_or("").to_string();
    let langkah: Vec<String> = serde_json::from_value(rencana["langkah"].clone())?;
    let mut posisi = rencana["posisi"].as_u64().unwrap_or(0) as usize;
    // Laporan tahap sebelumnya, misalnya alamat link atau nama file.
    let mut hasil: Vec<String> =
        serde_json::from_value(rencana["hasil"].clone()).unwrap_or_default();
    let mut gagal = String::new();
    let mut percobaan = 0;

    while posisi < langkah.len() {
        let tahap = &langkah[posisi];
        println!("\n=== Tahap {}/{}: {tahap}", posisi + 1, langkah.len());
        catat(&format!("TAHAP {}: {tahap}", posisi + 1));
        let tugas = format!(
            "Langkah rencana. Tujuan besar: {tujuan}\nKerjakan HANYA langkah ini: {tahap}\nHasil tahap sebelumnya:\n{}\nPercobaan sebelumnya gagal: {gagal}\nMulai dengan \"lihat\" atau \"buka\". Di \"selesai\", laporkan hasilnya dan informasi untuk langkah berikutnya. Kalau tidak berhasil, awali laporan dengan \"GAGAL:\" dan sebutkan sebabnya.",
            hasil.join("\n")
        );
        if let Err(e) = kerjakan(&tugas, sesi) {
            println!("Gagal: {e}");
            sesi.laporan = format!("GAGAL: {e}");
        }
        // Laporan kosong berarti dibatalkan, mentok, atau kehabisan langkah.
        if !sesi.laporan.is_empty() && !sesi.laporan.contains("GAGAL") {
            hasil.push(format!("{}. {}", posisi + 1, sesi.laporan));
            posisi += 1;
            percobaan = 0;
            gagal.clear();
            rencana["posisi"] = json!(posisi);
            rencana["hasil"] = json!(hasil);
            fs::write(BERKAS_RENCANA, rencana.to_string())?;
            continue;
        }
        percobaan += 1;
        gagal = sesi.laporan.clone();
        if percobaan >= 2 {
            println!(
                "\nTahap {} gagal dua kali, saya berhenti. Ketik \"lanjutkan\" untuk mencoba lagi.",
                posisi + 1
            );
            return Ok(());
        }
        println!("Mencoba sekali lagi...");
    }
    let _ = fs::remove_file(BERKAS_RENCANA);
    println!("Semua tahap selesai.");
    Ok(())
}
