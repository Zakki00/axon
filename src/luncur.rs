//! Perintah `axon`: nyalakan 9Router kalau belum aktif, lalu buka bilah.
use std::{
    env,
    net::{SocketAddr, TcpStream},
    os::windows::process::CommandExt,
    path::PathBuf,
    process::{Command, Stdio},
    thread,
    time::Duration,
};

use crate::Hasil;

const TANPA_KONSOL: u32 = 0x0800_0000;
const GRUP_BARU: u32 = 0x0000_0200;
const LEPAS: u32 = 0x0000_0008;

#[link(name = "user32")]
unsafe extern "system" {
    fn FindWindowW(kelas: *const u16, judul: *const u16) -> isize;
}

fn router_aktif() -> bool {
    let alamat = SocketAddr::from(([127, 0, 0, 1], 20128));
    TcpStream::connect_timeout(&alamat, Duration::from_millis(500)).is_ok()
}

// Entry point Node dijalankan langsung: perintah `9router` biasa membuka menu di terminal.
fn cli_router() -> Hasil<PathBuf> {
    let hasil = Command::new("where.exe").arg("9router.cmd").output()?;
    let teks = String::from_utf8_lossy(&hasil.stdout);
    let cmd = teks
        .lines()
        .find(|b| !b.trim().is_empty())
        .ok_or("9router.cmd tidak ditemukan di PATH.")?;
    let cli = PathBuf::from(cmd.trim()).with_file_name("node_modules/9router/cli.js");
    if !cli.exists() {
        return Err(format!("Entry point 9Router tidak ditemukan: {}", cli.display()).into());
    }
    Ok(cli)
}

fn nyalakan_router() -> Hasil<()> {
    if router_aktif() {
        println!("9Router sudah menyala.");
        return Ok(());
    }
    println!("Menyalakan 9Router...");
    Command::new("node")
        .arg(cli_router()?)
        .args(["--tray", "--no-browser", "--skip-update"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(TANPA_KONSOL | GRUP_BARU)
        .spawn()?;
    for _ in 0..60 {
        thread::sleep(Duration::from_millis(500));
        if router_aktif() {
            println!("9Router siap.");
            return Ok(());
        }
    }
    Err("9Router tidak merespons. Coba nyalakan manual dengan perintah: 9router".into())
}

pub(crate) fn jalankan() -> Hasil<()> {
    let judul: Vec<u16> = "Axon Panel".encode_utf16().chain([0]).collect();
    if unsafe { FindWindowW(std::ptr::null(), judul.as_ptr()) } != 0 {
        println!("Axon sudah berjalan.");
        return Ok(());
    }
    if env::var_os("AXON_API_KEY").is_none() {
        println!("Peringatan: AXON_API_KEY belum diatur, perintah ke model akan gagal.");
    }
    nyalakan_router()?;
    let bilah = env::current_exe()?.with_file_name("axon-panel.exe");
    if !bilah.exists() {
        return Err("axon-panel.exe belum ada. Jalankan: cargo build".into());
    }
    Command::new(bilah)
        // Log dan berkas pengaturan tetap di folder proyek, dari mana pun `axon` diketik.
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(LEPAS | GRUP_BARU)
        .spawn()?;
    println!("Axon terbuka di bawah layar.");
    Ok(())
}
