//! Tangan dan mata umum: screenshot, mouse, dan mengetik di posisi kursor.

use crate::{layar::*, sistem::*, Hasil};
use serde_json::Value;
use std::{process::Command, thread, time::Duration};
use uiautomation::inputs::{Keyboard, Mouse, MouseButton};
use uiautomation::types::Point;
use uiautomation::{UIAutomation, UIElement};

const LEBAR_GAMBAR: f64 = 1280.0;

// Screenshot satu jendela, beserta cara mengubah titik di gambar ke titik di layar.
pub(crate) struct Foto {
    pub(crate) data: String, // data URL JPEG
    kiri: i32,
    atas: i32,
    lebar: i32,
    tinggi: i32,
    skala: f64,
}

pub(crate) fn pastikan_depan(jendela: &UIElement) -> Hasil<()> {
    jendela.set_focus()?;
    thread::sleep(Duration::from_millis(300));
    let hwnd: isize = jendela.get_native_window_handle()?.into();
    if unsafe { GetForegroundWindow() } != hwnd {
        return Err("Jendela tidak mau maju ke depan, aksi dibatalkan.".into());
    }
    Ok(())
}

pub(crate) fn foto(jendela: &UIElement) -> Hasil<Foto> {
    pastikan_depan(jendela)?;
    let k = jendela.get_bounding_rectangle()?;
    let (kiri, atas) = (k.get_left(), k.get_top());
    let (lebar, tinggi) = (k.get_right() - kiri, k.get_bottom() - atas);
    if lebar <= 0 || tinggi <= 0 {
        return Err("Ukuran jendela tidak terbaca.".into());
    }
    let skala = (LEBAR_GAMBAR / lebar as f64).min(1.0);
    let (w, h) = (
        (lebar as f64 * skala) as i32,
        (tinggi as f64 * skala) as i32,
    );
    // Hasilnya dicetak sebagai base64, jadi tidak ada file gambar yang tersimpan.
    let skrip = format!(
        "Add-Type -AssemblyName System.Drawing
Add-Type -Name U -Namespace W -MemberDefinition '[DllImport(\"user32.dll\")] public static extern bool SetProcessDPIAware();'
[W.U]::SetProcessDPIAware() | Out-Null
$b = New-Object Drawing.Bitmap {lebar},{tinggi}
[Drawing.Graphics]::FromImage($b).CopyFromScreen({kiri},{atas},0,0,$b.Size)
$k = New-Object Drawing.Bitmap $b,{w},{h}
$m = New-Object IO.MemoryStream
$k.Save($m,[Drawing.Imaging.ImageFormat]::Jpeg)
[Convert]::ToBase64String($m.ToArray())"
    );
    let keluaran = Command::new("powershell")
        .args(["-NoProfile", "-Command", &skrip])
        .output()?;
    let base64 = String::from_utf8_lossy(&keluaran.stdout).trim().to_string();
    if base64.is_empty() {
        return Err("Screenshot gagal.".into());
    }
    Ok(Foto {
        data: format!("data:image/jpeg;base64,{base64}"),
        kiri,
        atas,
        lebar,
        tinggi,
        skala,
    })
}

fn tengah(elemen: &UIElement) -> Hasil<Point> {
    let k = elemen.get_bounding_rectangle()?;
    Ok(Point::new(
        (k.get_left() + k.get_right()) / 2,
        (k.get_top() + k.get_bottom()) / 2,
    ))
}

// Titik dari nomor elemen, atau dari koordinat pada screenshot terakhir.
fn titik(
    aksi: &Value,
    nomor: &str,
    x: &str,
    y: &str,
    elemen: &[(UIElement, String)],
    foto: Option<&Foto>,
) -> Hasil<Point> {
    if let Some(n) = aksi[nomor].as_u64().filter(|n| *n > 0) {
        let (e, _) = elemen
            .get(n as usize - 1)
            .ok_or("Nomor elemen tidak ada.")?;
        return tengah(e);
    }
    let foto = foto.ok_or("Koordinat hanya bisa dipakai tepat setelah \"foto\".")?;
    let (Some(x), Some(y)) = (aksi[x].as_f64(), aksi[y].as_f64()) else {
        return Err("Koordinat tidak lengkap.".into());
    };
    let (x, y) = ((x / foto.skala) as i32, (y / foto.skala) as i32);
    if !(0..foto.lebar).contains(&x) || !(0..foto.tinggi).contains(&y) {
        return Err("Koordinat di luar jendela.".into());
    }
    Ok(Point::new(foto.kiri + x, foto.atas + y))
}

// Di aplikasi penulis, Enter hanya pindah baris, bukan mengirim.
pub(crate) fn aman_enter(jendela: &UIElement) -> bool {
    jendela
        .get_classname()
        .is_ok_and(|c| matches!(c.as_str(), "Notepad" | "XLMAIN" | "OpusApp"))
}

// Di luar aplikasi penulis, Enter bisa mengirim pesan.
pub(crate) fn baris_baru(jendela: &UIElement) -> &'static str {
    if aman_enter(jendela) {
        "{enter}"
    } else {
        "{shift}{enter}"
    }
}

// klik_titik, klik_kanan, seret, dan gulir. false berarti pengguna menolak.
pub(crate) fn mouse(
    jendela: &UIElement,
    aksi: &Value,
    elemen: &[(UIElement, String)],
    foto: Option<&Foto>,
) -> Hasil<bool> {
    let tetikus = Mouse::new();
    match aksi["aksi"].as_str().unwrap_or("") {
        // Di gambar tidak ada nama tombol yang bisa diperiksa kode, jadi selalu tanya.
        "klik_titik" => {
            let p = titik(aksi, "nomor", "x", "y", elemen, foto)?;
            let maksud = aksi["maksud"].as_str().unwrap_or("?");
            if !tanya_ya(&format!("klik di layar ({maksud})"))? {
                return Ok(false);
            }
            pastikan_depan(jendela)?;
            tetikus.click(&p)?;
        }
        "klik_kanan" => {
            let p = titik(aksi, "nomor", "x", "y", elemen, foto)?;
            pastikan_depan(jendela)?;
            tetikus.right_click(&p)?;
        }
        "seret" => {
            let dari = titik(aksi, "nomor", "x", "y", elemen, foto)?;
            let ke = titik(aksi, "ke", "x2", "y2", elemen, foto)?;
            if !tanya_ya("seret (bisa memindahkan sesuatu)")? {
                return Ok(false);
            }
            pastikan_depan(jendela)?;
            Mouse::set_cursor_pos(&dari)?;
            tetikus.drag_to(MouseButton::LEFT, &ke)?;
        }
        _ => {
            let p = if aksi["nomor"].as_u64().is_some_and(|n| n > 0) {
                titik(aksi, "nomor", "x", "y", elemen, foto)?
            } else {
                tengah(jendela)?
            };
            let arah = aksi["arah"].as_str().unwrap_or("");
            // 120 = satu gigi roda. "mentok" menggulir sejauh mungkin sekaligus.
            let jauh = if arah.starts_with("mentok") {
                120 * 200
            } else {
                360
            };
            let delta: i32 = if arah.ends_with("atas") { jauh } else { -jauh };
            pastikan_depan(jendela)?;
            Mouse::set_cursor_pos(&p)?;
            // 0x0800 = roda mouse.
            unsafe { mouse_event(0x0800, 0, 0, delta as u32, 0) };
        }
    }
    Ok(true)
}

// Ketik di posisi kursor. Teks berisi Tab (tabel) ditempel sekaligus.
pub(crate) fn ketik_di_kursor(jendela: &UIElement, teks: &str) -> Hasil<()> {
    pastikan_depan(jendela)?;
    let fokus = UIAutomation::new()?.get_focused_element()?;
    if fokus.is_password().unwrap_or(true) {
        return Err("Kursor ada di kolom kata sandi, tidak diketik.".into());
    }
    let papan = Keyboard::new().interval(5);
    if teks.contains('\t') {
        // Teks dikirim lewat variabel lingkungan supaya tanda kutipnya tidak rusak.
        let status = Command::new("powershell")
            .args([
                "-NoProfile",
                "-Command",
                "Set-Clipboard -Value $env:AXON_TEMPEL",
            ])
            .env("AXON_TEMPEL", teks.replace('\n', "\r\n"))
            .status()?;
        if !status.success() {
            return Err("Gagal menyalin teks ke clipboard.".into());
        }
        pastikan_depan(jendela)?;
        papan.send_keys("{ctrl}v")?;
    } else {
        for (i, baris) in teks.lines().enumerate() {
            if i > 0 {
                papan.send_keys(baris_baru(jendela))?;
            }
            papan.send_text(baris)?;
        }
    }
    Ok(())
}
