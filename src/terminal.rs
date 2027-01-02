//! Menjalankan perintah PowerShell untuk agen, selalu dengan persetujuan pengguna.

use crate::{layar::tanya_ya, Hasil};
use std::{
    process::{Command, Stdio},
    sync::mpsc,
    thread,
    time::Duration,
};

const BATAS_WAKTU: Duration = Duration::from_secs(120);
const BATAS_KELUARAN: usize = 6000;

// None berarti pengguna menolak. Perintah yang gagal dikembalikan sebagai Err beserta pesannya.
pub(crate) fn jalankan_terminal(perintah: &str, folder: &str) -> Hasil<Option<String>> {
    if perintah.trim().is_empty() {
        return Err("Perintah terminal kosong.".into());
    }
    let folder = folder.trim();
    // Baris baru ditampilkan sebagai penanda, supaya seluruh perintah terbaca saat konfirmasi.
    let tampil = perintah.replace('\r', "").replace('\n', " ⏎ ");
    let tempat = if folder.is_empty() {
        "folder Axon"
    } else {
        folder
    };
    if !tanya_ya(&format!("jalankan di {tempat}: {tampil}"))? {
        return Ok(None);
    }

    powershell(perintah, folder).map(Some)
}

// Menjalankan skrip tanpa bertanya; pemanggil yang mengurus persetujuan.
pub(crate) fn powershell(skrip: &str, folder: &str) -> Hasil<String> {
    let mut proses = Command::new("powershell");
    proses
        .args(["-NoProfile", "-NonInteractive", "-Command"])
        // Skrip dikirim lewat variabel lingkungan supaya tanda kutipnya tidak rusak.
        .arg("[Console]::OutputEncoding=[Text.Encoding]::UTF8; & ([ScriptBlock]::Create($env:AXON_SKRIP))")
        .env("AXON_SKRIP", skrip)
        // Git tidak boleh diam menunggu kata sandi.
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_PAGER", "cat")
        // Kunci API tidak diwariskan ke perintah, supaya tidak ikut terbaca model.
        .env_remove("AXON_API_KEY")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if !folder.is_empty() {
        proses.current_dir(folder);
    }
    let anak = proses.spawn()?;
    let id = anak.id().to_string();
    let (kirim, terima) = mpsc::channel();
    thread::spawn(move || kirim.send(anak.wait_with_output()));
    let Ok(hasil) = terima.recv_timeout(BATAS_WAKTU) else {
        Command::new("taskkill")
            .args(["/T", "/F", "/PID", &id])
            .output()?;
        return Err("Perintah melebihi 120 detik, dihentikan.".into());
    };
    let hasil = hasil?;
    let teks = format!(
        "{}{}",
        String::from_utf8_lossy(&hasil.stdout),
        String::from_utf8_lossy(&hasil.stderr)
    );
    let teks = potong(teks.trim());
    if hasil.status.success() {
        Ok(if teks.is_empty() {
            "(selesai tanpa keluaran)".into()
        } else {
            teks
        })
    } else {
        Err(format!("Perintah gagal ({}): {teks}", hasil.status).into())
    }
}

// Keluaran panjang dipotong di tengah: awal dan akhirnya biasanya paling penting.
fn potong(teks: &str) -> String {
    let huruf: Vec<char> = teks.chars().collect();
    if huruf.len() <= BATAS_KELUARAN {
        return teks.to_string();
    }
    let separuh = BATAS_KELUARAN / 2;
    let awal: String = huruf[..separuh].iter().collect();
    let akhir: String = huruf[huruf.len() - separuh..].iter().collect();
    format!("{awal}\n... (dipotong) ...\n{akhir}")
}
