//! Memahami jawaban bebas atas pertanyaan "pakai nomor berapa?".

use crate::{model::tanya_model, sistem::baca_baris, Hasil};

const PETUNJUK_PILIH: &str = r#"Pengguna diminta memilih satu butir dari daftar bernomor. Jawabannya berupa ucapan bebas yang bisa salah dengar.
Balas hanya JSON {"aksi":"pilih","nomor":N}. N adalah nomor butir yang dimaksud. Isi 0 kalau maksudnya tidak jelas, dan -1 kalau pengguna membatalkan. Jangan menebak."#;

// Bertanya sampai tiga kali. Hasilnya indeks mulai dari 0.
pub(crate) fn tanya_pilihan(tanya: &str, daftar: &[String]) -> Hasil<usize> {
    for _ in 0..3 {
        print!("{tanya} ");
        let jawab = baca_baris()?;
        let nomor = match nomor_langsung(&jawab) {
            Some(n) => n as i64,
            None if jawab.is_empty() => 0,
            None => tanya_ke_model(&jawab, daftar)?,
        };
        if nomor < 0 {
            return Err("Pemilihan dibatalkan.".into());
        }
        if (1..=daftar.len() as i64).contains(&nomor) {
            return Ok(nomor as usize - 1);
        }
        println!("Belum jelas pilihan yang mana.");
    }
    Err("Pilihan tidak dipahami setelah tiga kali.".into())
}

// Bagian depan alamat email tidak dikirim ke model.
fn samarkan(label: &str) -> String {
    label
        .split(' ')
        .map(|k| k.find('@').map_or(k, |i| &k[i..]))
        .collect::<Vec<_>>()
        .join(" ")
}

fn tanya_ke_model(jawab: &str, daftar: &[String]) -> Hasil<i64> {
    let isi: Vec<String> = daftar
        .iter()
        .enumerate()
        .map(|(i, label)| format!("{}. {}", i + 1, samarkan(label)))
        .collect();
    let pesan = format!("Daftar:\n{}\nJawaban pengguna: {jawab}", isi.join("\n"));
    Ok(tanya_model(PETUNJUK_PILIH, &pesan, None)?["nomor"]
        .as_i64()
        .unwrap_or(0))
}

// Jalan cepat untuk jawaban yang jelas memuat tepat satu nomor. Selain itu diserahkan ke model.
fn nomor_langsung(jawab: &str) -> Option<usize> {
    const KATA: [&str; 10] = [
        "satu", "dua", "tiga", "empat", "lima", "enam", "tujuh", "delapan", "sembilan", "sepuluh",
    ];
    let kecil = jawab.to_lowercase();
    let mut nomor = Vec::new();
    for kata in kecil.split(|c: char| !c.is_alphanumeric()) {
        if matches!(
            kata,
            "bukan" | "jangan" | "selain" | "belas" | "puluh" | "batal"
        ) {
            return None;
        }
        if let Ok(n) = kata.parse() {
            nomor.push(n);
        } else if let Some(i) = KATA.iter().position(|k| *k == kata) {
            nomor.push(i + 1);
        }
    }
    match nomor[..] {
        [n] => Some(n),
        _ => None,
    }
}

#[cfg(test)]
mod tes {
    use super::*;

    #[test]
    fn memahami_kalimat_biasa() {
        assert_eq!(nomor_langsung("pakai aku nomor dua"), Some(2));
        assert_eq!(nomor_langsung("kayak aku nomor satu"), Some(1));
        assert_eq!(nomor_langsung("3."), Some(3));
        assert_eq!(nomor_langsung("jangan nomor satu"), None);
        assert_eq!(nomor_langsung("yang sekolah"), None);
    }

    #[test]
    fn email_disamarkan() {
        assert_eq!(samarkan("zakki | a@gmail.com"), "zakki | @gmail.com");
    }
}
