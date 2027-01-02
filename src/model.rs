//! Permintaan ke API model.

use crate::Hasil;
use reqwest::blocking::Client;
use serde_json::{json, Value};
use std::{env, sync::OnceLock, thread, time::Duration};

// Satu klien untuk seluruh program, supaya koneksi ke 9Router dipakai ulang.
fn klien() -> Hasil<&'static Client> {
    static KLIEN: OnceLock<Client> = OnceLock::new();
    if let Some(klien) = KLIEN.get() {
        return Ok(klien);
    }
    let baru = Client::builder()
        .timeout(Duration::from_secs(120))
        .build()?;
    Ok(KLIEN.get_or_init(|| baru))
}

pub(crate) fn tanya_model(petunjuk: &str, isi_pesan: &str, gambar: Option<&str>) -> Hasil<Value> {
    tanya_model_riwayat(petunjuk, &[], isi_pesan, gambar)
}

// Sama, ditambah giliran sebelumnya (pasangan pesan pengguna dan jawaban model).
pub(crate) fn tanya_model_riwayat(
    petunjuk: &str,
    lalu: &[Value],
    isi_pesan: &str,
    gambar: Option<&str>,
) -> Hasil<Value> {
    // Tanpa gambar, pesan tetap teks biasa supaya model teks masih bisa dipakai.
    let isi_pengguna = match gambar {
        Some(url) => json!([
            { "type": "text", "text": isi_pesan },
            { "type": "image_url", "image_url": { "url": url } }
        ]),
        None => json!(isi_pesan),
    };
    let key = env::var("AXON_API_KEY")?;
    let alamat = env::var("AXON_BASE_URL").unwrap_or("http://localhost:20128/v1".into());
    let model = env::var("AXON_MODEL").unwrap_or("cx/gpt-6-luna".into());

    let mut pesan = vec![json!({ "role": "system", "content": petunjuk })];
    pesan.extend_from_slice(lalu);
    pesan.push(json!({ "role": "user", "content": isi_pengguna }));

    let mut percobaan = 0;
    let isi = loop {
        percobaan += 1;
        let balasan = klien()?
            .post(format!("{alamat}/chat/completions"))
            .bearer_auth(&key)
            .json(&json!({
                "model": model,
                "stream": false,
                "messages": pesan
            }))
            .send()?
            .text()?;
        if percobaan < 4 && balasan.contains("rate_limit") {
            println!("Kena batas model, menunggu 10 detik...");
            thread::sleep(Duration::from_secs(10));
            continue;
        }
        break balasan;
    };

    // Baca objek JSON pertama; 9Router bisa menambahkan teks sesudahnya.
    let data: Value = serde_json::Deserializer::from_str(&isi)
        .into_iter::<Value>()
        .next()
        .and_then(|hasil| hasil.ok())
        .ok_or_else(|| format!("Balasan 9Router tidak terbaca: {isi}"))?;
    let teks = data["choices"][0]["message"]["content"]
        .as_str()
        .ok_or_else(|| format!("Model gagal menjawab: {isi}"))?;
    // Ambil objek JSON pertama saja. Model kadang mengirim dua aksi sekaligus.
    // Jawaban berupa teks biasa dianggap sebagai jawaban akhir.
    let Some(awal) = teks
        .trim_start()
        .starts_with(['{', '`'])
        .then(|| teks.find('{'))
        .flatten()
    else {
        if teks.trim().is_empty() {
            return Err("Model mengirim jawaban kosong.".into());
        }
        return Ok(json!({ "aksi": "selesai", "teks": teks }));
    };
    match serde_json::Deserializer::from_str(&teks[awal..])
        .into_iter::<Value>()
        .next()
    {
        Some(Ok(aksi)) if aksi["aksi"] == "selesai" && aksi["teks"].as_str() == Some("") => {
            Err("Model mengirim jawaban kosong.".into())
        }
        Some(Ok(aksi)) => Ok(aksi),
        _ => Err(format!("Jawaban bukan JSON: {teks}").into()),
    }
}
