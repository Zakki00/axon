//! Chrome dan layanan di browser.

use crate::Hasil;
use serde_json::Value;
use std::{env, io, io::Write, process::Command, thread, time::Duration};

// Membuka Chrome di profil yang dipilih. Daftar akun tidak dikirim ke model.
pub(crate) fn cari_di_chrome(kata: &str, akun: &str, diingat: &mut Option<String>) -> Hasil<()> {
    let lokal = env::var("LOCALAPPDATA")?;
    let isi = std::fs::read_to_string(format!(r"{lokal}\Google\Chrome\User Data\Local State"))?;
    let data: Value = serde_json::from_str(&isi)?;
    let profil: Vec<(&String, String)> = data["profile"]["info_cache"]
        .as_object()
        .ok_or("Profil Chrome tidak ditemukan.")?
        .iter()
        .map(|(folder, p)| {
            let label = ["name", "gaia_name", "user_name"]
                .map(|k| p[k].as_str().unwrap_or(""))
                .join(" | ");
            (folder, label)
        })
        .collect();

    let akun = akun.trim().to_lowercase();
    let cocok: Vec<usize> = (0..profil.len())
        .filter(|&i| !akun.is_empty() && profil[i].1.to_lowercase().contains(&akun))
        .collect();
    let lama = profil
        .iter()
        .position(|(folder, _)| Some(*folder) == diingat.as_ref());
    let pilihan = if cocok.len() == 1 {
        cocok[0]
    } else if let Some(i) = lama.filter(|i| cocok.is_empty() || cocok.contains(i)) {
        i
    } else if profil.len() == 1 {
        0
    } else {
        for (i, (_, label)) in profil.iter().enumerate() {
            println!("{}. {label}", i + 1);
        }
        print!("Pakai akun nomor berapa? ");
        io::stdout().flush()?;
        let mut jawab = String::new();
        io::stdin().read_line(&mut jawab)?;
        let nomor: usize = jawab.trim().parse()?;
        nomor
            .checked_sub(1)
            .filter(|&i| i < profil.len())
            .ok_or("Nomor akun tidak ada.")?
    };

    *diingat = Some(profil[pilihan].0.clone());

    let alamat = if kata.trim().is_empty() {
        "https://www.google.com".to_string()
    } else {
        let aman: String = kata.bytes().map(|b| format!("%{b:02X}")).collect();
        format!("https://www.google.com/search?q={aman}")
    };
    let chrome = ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"]
        .iter()
        .filter_map(|v| env::var(v).ok())
        .map(|dasar| format!(r"{dasar}\Google\Chrome\Application\chrome.exe"))
        .find(|jalur| std::path::Path::new(jalur).exists())
        .ok_or("chrome.exe tidak ditemukan.")?;
    Command::new(chrome)
        .arg(format!("--profile-directory={}", profil[pilihan].0))
        .arg(alamat)
        .spawn()?;
    thread::sleep(Duration::from_secs(2));
    Ok(())
}

// Membuka layanan di browser bawaan dengan pertanyaan sudah terisi.
pub(crate) fn tanya_layanan(layanan: &str, teks: &str) -> Hasil<()> {
    let aman: String = teks.bytes().map(|b| format!("%{b:02X}")).collect();
    let alamat = match layanan {
        "chatgpt" => format!("https://chatgpt.com/?q={aman}"),
        "claude" => format!("https://claude.ai/new?q={aman}"),
        "google" => format!("https://www.google.com/search?q={aman}"),
        "gemini" => "https://gemini.google.com/app".to_string(),
        _ => return Err("Layanan tidak dikenal.".into()),
    };
    Command::new("rundll32")
        .args(["url.dll,FileProtocolHandler", &alamat])
        .spawn()?;
    if layanan == "gemini" {
        println!("Gemini belum bisa diisi otomatis, ketik pertanyaannya di sana.");
    }
    thread::sleep(Duration::from_secs(2));
    Ok(())
}
