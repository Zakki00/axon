//! Riwayat, tombol Esc, konfirmasi, dan fungsi Windows.

use crate::Hasil;
use std::{io, io::Write, process, thread, time::Duration};

pub(crate) const KATA_BERISIKO: [&str; 29] = [
    "send",
    "kirim",
    "delete",
    "hapus",
    "pay",
    "bayar",
    "install",
    "pasang",
    "save",
    "close",
    "exit",
    "print",
    "submit",
    "post",
    "remove",
    "buy",
    "beli",
    "transfer",
    "checkout",
    ".exe",
    ".msi",
    ".bat",
    ".cmd",
    ".ps1",
    "kumpulkan",
    "serahkan",
    "unggah",
    "upload",
    "turn in",
];

#[repr(C)]
#[derive(Default)]
pub(crate) struct Waktu {
    tahun: u16,
    bulan: u16,
    hari_minggu: u16,
    tanggal: u16,
    jam: u16,
    menit: u16,
    detik: u16,
    milidetik: u16,
}

#[link(name = "kernel32")]
unsafe extern "system" {
    pub(crate) fn GetLocalTime(waktu: *mut Waktu);
}

// Menambah satu baris ke logs/riwayat.log. API key tidak pernah dicatat.
pub(crate) fn catat(pesan: &str) {
    let mut w = Waktu::default();
    unsafe { GetLocalTime(&mut w) };
    let baris = format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02} {}",
        w.tahun,
        w.bulan,
        w.tanggal,
        w.jam,
        w.menit,
        w.detik,
        pesan.replace('\n', " ")
    );
    let hasil = std::fs::create_dir_all("logs").and_then(|_| {
        let mut file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open("logs/riwayat.log")?;
        writeln!(file, "{baris}")
    });
    if let Err(e) = hasil {
        println!("Riwayat tidak tersimpan: {e}");
    }
}

#[link(name = "user32")]
unsafe extern "system" {
    pub(crate) fn GetAsyncKeyState(tombol: i32) -> i16;
    pub(crate) fn GetForegroundWindow() -> isize;
    pub(crate) fn GetSystemMetrics(indeks: i32) -> i32;
    pub(crate) fn SetProcessDPIAware() -> i32;
    pub(crate) fn mouse_event(flags: u32, dx: u32, dy: u32, data: u32, extra: usize);
}

// Esc ditekan di mana saja: program langsung berhenti.
// true kalau Axon dijalankan oleh bilah (panel), bukan dari terminal.
pub(crate) fn mode_panel() -> bool {
    std::env::var_os("AXON_PANEL").is_some()
}

pub(crate) fn pantau_esc() {
    thread::spawn(|| {
        // Esc yang masih tertekan dari tugas sebelumnya tidak dihitung, supaya Axon yang baru
        // dinyalakan ulang tidak langsung mati lagi.
        while unsafe { GetAsyncKeyState(0x1B) } < 0 {
            thread::sleep(Duration::from_millis(30));
        }
        loop {
            if unsafe { GetAsyncKeyState(0x1B) } < 0 {
                println!("\nDihentikan dengan Esc.");
                process::exit(0);
            }
            thread::sleep(Duration::from_millis(30));
        }
    });
}

pub(crate) fn baca_baris() -> Hasil<String> {
    io::stdout().flush()?;
    let mut jawab = String::new();
    io::stdin().read_line(&mut jawab)?;
    Ok(jawab.trim().to_string())
}

// AXON_MODE=penuh: semua jendela boleh dibaca, dan konfirmasi hanya untuk hapus atau bayar.
pub(crate) fn mode_penuh() -> bool {
    std::env::var("AXON_MODE").is_ok_and(|m| m.eq_ignore_ascii_case("penuh"))
}

// Dicocokkan per kata, jadi "format-table" atau "model" tidak ikut terjaring.
pub(crate) fn hapus_atau_bayar(teks: &str) -> bool {
    const KATA: [&str; 19] = [
        "remove-item",
        "rm",
        "ri",
        "del",
        "erase",
        "rmdir",
        "rd",
        "clear-recyclebin",
        "format-volume",
        "delete",
        "hapus",
        "pay",
        "bayar",
        "buy",
        "beli",
        "checkout",
        "transfer",
        "purchase",
        "clean",
    ];
    teks.to_lowercase()
        .split(|c: char| !(c.is_alphanumeric() || c == '-'))
        .any(|kata| KATA.contains(&kata))
}

pub(crate) fn setuju(label: &str) -> Hasil<bool> {
    if mode_penuh() && !hapus_atau_bayar(label) {
        return Ok(true);
    }
    let kecil = label.to_lowercase();
    if !KATA_BERISIKO.iter().any(|kata| kecil.contains(kata)) {
        return Ok(true);
    }
    print!("Aksi berisiko: {label}. Lanjut? (y/n) ");
    io::stdout().flush()?;
    let mut jawab = String::new();
    io::stdin().read_line(&mut jawab)?;
    Ok(jawab.trim().eq_ignore_ascii_case("y"))
}
