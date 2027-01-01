//! Mencari, membuka, dan menata jendela.

use crate::{sistem::*, tutup::*, Hasil};
use serde_json::Value;
use std::{process::Command, thread, time::Duration};
use uiautomation::inputs::Keyboard;
use uiautomation::patterns::{UITextPattern, UIWindowPattern};
use uiautomation::types::{ControlType, Handle, WindowVisualState};
use uiautomation::{UIAutomation, UIElement};

// Membuka aplikasi terpasang lewat daftar menu Start, lalu menunggu jendelanya.
pub(crate) fn buka_terpasang(auto: &UIAutomation, app: &str) -> Hasil<UIElement> {
    let mut dicari = app.trim().to_lowercase();
    if matches!(dicari.replace(' ', "").as_str(), "vscode" | "vsc" | "code") {
        dicari = "visual studio code".into();
    }
    // Kalau sudah terbuka, pakai yang itu.
    if let Ok(jendela) = cari_judul(auto, &dicari) {
        jendela.set_focus()?;
        return Ok(jendela);
    }
    // Alat yang bisa menjalankan perintah atau mengubah sistem tidak diizinkan.
    let terlarang = [
        "cmd",
        "command prompt",
        "powershell",
        "terminal",
        "registry",
        "regedit",
    ];
    if dicari.len() < 3 || terlarang.iter().any(|t| dicari.contains(t)) {
        return Err(format!("Aplikasi tidak diizinkan: {app}").into());
    }

    let daftar = Command::new("powershell")
        .args([
            "-NoProfile",
            "-Command",
            "Get-StartApps | ForEach-Object { $_.Name + '|' + $_.AppID }",
        ])
        .output()?;
    let daftar = String::from_utf8_lossy(&daftar.stdout);
    let aplikasi: Vec<(&str, &str)> = daftar
        .lines()
        .filter_map(|b| b.trim().split_once('|'))
        .collect();
    let (nama, id) = aplikasi
        .iter()
        .find(|(n, _)| n.to_lowercase() == dicari)
        .or_else(|| {
            aplikasi
                .iter()
                .find(|(n, _)| n.to_lowercase().contains(&dicari))
        })
        .ok_or_else(|| format!("'{app}' tidak ada di daftar aplikasi."))?;
    let kecil = nama.to_lowercase();
    if terlarang.iter().any(|t| kecil.contains(t)) {
        return Err(format!("Aplikasi tidak diizinkan: {nama}").into());
    }

    println!("Membuka {nama}...");
    Command::new("explorer.exe")
        .arg(format!(r"shell:AppsFolder\{id}"))
        .spawn()?;
    for _ in 0..30 {
        thread::sleep(Duration::from_millis(500));
        if let Ok(jendela) = cari_judul(auto, &dicari) {
            return Ok(jendela);
        }
    }
    Err(format!("{nama} sudah dijalankan, tapi jendelanya belum ditemukan.").into())
}

// Huruf kecil dan dipisah per kata, diapit spasi.
pub(crate) fn kata(teks: &str) -> String {
    let bersih: String = teks
        .to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect();
    format!(
        " {} ",
        bersih.split_whitespace().collect::<Vec<_>>().join(" ")
    )
}

// Cari jendela yang sedang terbuka berdasarkan potongan judulnya.
pub(crate) fn cari_judul(auto: &UIAutomation, judul: &str) -> Hasil<UIElement> {
    let mut dicari = judul.trim().to_lowercase();
    for awalan in ["aplikasi ", "aplkasi ", "apliaksi ", "app ", "microsoft "] {
        if let Some(sisa) = dicari.strip_prefix(awalan) {
            dicari = sisa.to_string();
        }
    }
    if matches!(dicari.replace(' ', "").as_str(), "vscode" | "vsc") {
        dicari = "visual studio code".into();
    }
    if dicari.is_empty() {
        return Err("Judul jendela kosong.".into());
    }
    let walker = auto.get_control_view_walker()?;
    let mut jendela = walker.get_first_child(&auto.get_root_element()?);
    // Kalau beberapa cocok: hindari terminal yang dipisah, lalu pilih yang paling besar.
    let mut terbaik: Option<((bool, i64), UIElement)> = None;
    while let Ok(j) = jendela {
        let nama = j.get_name()?;
        if kata(&nama).contains(&kata(&dicari)) {
            let kecil = nama.to_lowercase();
            let terminal = ["powershell", "cmd", "bash", "rustup", "node", "python"]
                .iter()
                .any(|a| kecil.starts_with(&format!("{a} - ")));
            let luas = j
                .get_bounding_rectangle()
                .map(|k| {
                    (k.get_right() - k.get_left()) as i64 * (k.get_bottom() - k.get_top()) as i64
                })
                .unwrap_or(0);
            let nilai = (!terminal, luas);
            if terbaik.as_ref().is_none_or(|(lama, _)| nilai > *lama) {
                terbaik = Some((nilai, j.clone()));
            }
        }
        jendela = walker.get_next_sibling(&j);
    }
    terbaik
        .map(|(_, j)| j)
        .ok_or_else(|| format!("Tidak ada jendela berjudul '{judul}'.").into())
}

// Mencari jendela aplikasi yang sudah terbuka, tanpa membukanya.
pub(crate) fn cari_aplikasi(auto: &UIAutomation, app: &str, tunggu: u64) -> Hasil<UIElement> {
    let pencari = auto.create_matcher().timeout(tunggu);
    Ok(match app {
        "notepad" => pencari.classname("Notepad").find_first()?,
        "kalkulator" => pencari.name("Calculator").find_first()?,
        "chrome" => pencari.contains_name("Google Chrome").find_first()?,
        _ => pencari.classname("CabinetWClass").find_first()?,
    })
}

// Hanya status buka/tutup yang dikirim ke model, bukan judul jendela.
pub(crate) fn kondisi(auto: &UIAutomation) -> String {
    ["notepad", "kalkulator", "chrome", "explorer"]
        .map(|app| {
            let status = match cari_aplikasi(auto, app, 0) {
                Ok(_) => "terbuka",
                Err(_) => "tertutup",
            };
            format!("{app}: {status}")
        })
        .join(", ")
}

// Cari jendela aplikasi; kalau belum ada, buka dulu.
pub(crate) fn temukan(auto: &UIAutomation, app: &str) -> Hasil<UIElement> {
    let program = match app {
        "notepad" => "notepad.exe",
        "kalkulator" => "calc.exe",
        "chrome" => "chrome.exe",
        "explorer" => "explorer.exe",
        _ => return Err(format!("Aplikasi tidak diizinkan: {app}").into()),
    };
    if let Ok(jendela) = cari_aplikasi(auto, app, 500) {
        return Ok(jendela);
    }
    Command::new("cmd")
        .args(["/C", "start", "", program])
        .status()?;
    thread::sleep(Duration::from_secs(2));
    cari_aplikasi(auto, app, 5000)
}

pub(crate) fn jendela_untuk(
    auto: &UIAutomation,
    terminal: &UIElement,
    app: &str,
) -> Hasil<UIElement> {
    let kecil = app.to_lowercase();
    // Nama panggilan yang tidak sama dengan judul jendelanya.
    if matches!(kecil.replace(' ', "").as_str(), "vscode" | "vsc") {
        return buka_terpasang(auto, "Visual Studio Code");
    }
    match kecil.as_str() {
        "terminal" => Ok(terminal.clone()),
        "notepad" | "kalkulator" | "chrome" | "explorer" => temukan(auto, &kecil),
        _ => buka_terpasang(auto, app),
    }
}

// Menaruh jendela memakai Snap Layouts bawaan Windows: Win+Z, nomor tata letak, nomor kotak.
pub(crate) fn snap(jendela: &UIElement, tata_letak: u8, kotak: usize) -> Hasil<()> {
    let pola: UIWindowPattern = jendela.get_pattern()?;
    pola.set_window_visual_state(WindowVisualState::Normal)?;
    bawa_ke_depan(jendela);
    thread::sleep(Duration::from_millis(500));

    // Tombol hanya dikirim kalau jendela yang dimaksud memang di depan.
    let hwnd: isize = jendela.get_native_window_handle()?.into();
    if unsafe { GetForegroundWindow() } != hwnd {
        return Err("Jendela tidak mau maju ke depan, tidak diatur.".into());
    }
    // Keyboard dipakai langsung, supaya menu Snap tidak tertutup karena pindah fokus.
    let papan = Keyboard::default();
    papan.send_keys("{win}z")?;
    thread::sleep(Duration::from_millis(900));
    papan.send_keys(&tata_letak.to_string())?;
    thread::sleep(Duration::from_millis(400));
    papan.send_keys(&kotak.to_string())?;
    thread::sleep(Duration::from_millis(900));
    Ok(())
}

// Windows sering menolak permintaan fokus biasa. Kalau ditolak, jendela diperkecil lalu
// dipulihkan, sehingga naik ke depan. Gagal tidak membatalkan tugas.
pub(crate) fn bawa_ke_depan(jendela: &UIElement) {
    let Ok(hwnd) = jendela.get_native_window_handle() else {
        return;
    };
    let hwnd: isize = hwnd.into();
    let di_depan = || unsafe { GetForegroundWindow() } == hwnd;
    if di_depan() {
        return;
    }
    let _ = jendela.set_focus();
    thread::sleep(Duration::from_millis(200));
    if di_depan() {
        return;
    }
    if let Ok(pola) = jendela.get_pattern::<UIWindowPattern>() {
        let asal = pola.get_window_visual_state();
        let _ = pola.set_window_visual_state(WindowVisualState::Minimized);
        thread::sleep(Duration::from_millis(300));
        let _ = pola.set_window_visual_state(asal.unwrap_or(WindowVisualState::Normal));
        thread::sleep(Duration::from_millis(300));
        let _ = jendela.set_focus();
    }
}

// Nomor Snap Layout dan jumlah jendela tiap bentuk. Nomornya bisa berbeda di tiap layar,
// jadi bisa ditimpa lewat file layout.txt berisi baris seperti: 3kolom=3
pub(crate) fn tata_letak(jenis: &str) -> Hasil<(u8, usize)> {
    let (bawaan, jumlah) = match jenis {
        "2sama" => (4, 2),
        "2kiri_lebar" => (5, 2),
        "3kolom" => (6, 3),
        "3kiri_tinggi" => (7, 3),
        "4kotak" => (8, 4),
        "3tengah_lebar" => (9, 3),
        _ => return Err("Jenis susunan tidak dikenal.".into()),
    };
    let nomor = std::fs::read_to_string("layout.txt")
        .unwrap_or_default()
        .lines()
        .filter_map(|baris| baris.split_once('='))
        .find(|(nama, _)| nama.trim() == jenis)
        .and_then(|(_, angka)| angka.trim().parse().ok())
        .unwrap_or(bawaan);
    Ok((nomor, jumlah))
}

pub(crate) fn posisikan(jendela: &UIElement, sisi: &str) -> Hasil<()> {
    snap(
        jendela,
        tata_letak("2sama")?.0,
        if sisi == "kiri" { 1 } else { 2 },
    )
}

pub(crate) fn atur_jendela(
    auto: &UIAutomation,
    terminal: &UIElement,
    app: &str,
    perintah: &str,
    mut aturan: Value,
) -> Hasil<()> {
    // Menutup terminal akan ikut mematikan Axon.
    if app.eq_ignore_ascii_case("terminal")
        && matches!(perintah, "tutup" | "tutup_tab" | "tab_baru")
    {
        return Err("Perintah itu tidak diizinkan untuk terminal.".into());
    }
    let kecil = app.to_lowercase();
    let jendela = if kecil != "terminal" && matches!(perintah, "tutup" | "tutup_tab" | "minimize") {
        // Hanya yang sudah terbuka. Menutup tidak boleh membuka aplikasi baru.
        if matches!(
            kecil.as_str(),
            "notepad" | "kalkulator" | "chrome" | "explorer"
        ) {
            cari_aplikasi(auto, &kecil, 500).map_err(|_| format!("{app} tidak sedang terbuka."))?
        } else {
            cari_judul(auto, app)?
        }
    } else {
        jendela_untuk(auto, terminal, app)?
    };
    // Jendela tempat Axon berjalan tidak boleh ditutup, apa pun sebutannya.
    if matches!(perintah, "tutup" | "tutup_tab") {
        let ini: isize = jendela.get_native_window_handle()?.into();
        let milik: isize = terminal.get_native_window_handle()?.into();
        if ini == milik {
            return Err(
                "Itu jendela tempat Axon berjalan, tidak ditutup. Tutup sendiri kalau memang mau."
                    .into(),
            );
        }
    }
    if matches!(perintah, "kiri" | "kanan") {
        return posisikan(&jendela, perintah);
    }
    if perintah == "tutup_tab" && !setuju(&format!("close: {perintah} {app}"))? {
        println!("Dibatalkan.");
        return Ok(());
    }
    let pola: UIWindowPattern = jendela.get_pattern()?;
    match perintah {
        "minimize" => pola.set_window_visual_state(WindowVisualState::Minimized)?,
        "maximize" => pola.set_window_visual_state(WindowVisualState::Maximized)?,
        "normal" => pola.set_window_visual_state(WindowVisualState::Normal)?,
        "tutup" => {
            // Popup simpan Word baru terbaca kalau jendelanya di depan.
            bawa_ke_depan(&jendela);
            pola.close()?;
            if !tangani_simpan(auto, terminal, &jendela, app, &mut aturan)? {
                return Err(format!("{app} masih terbuka, belum tertutup.").into());
            }
        }
        _ => {
            let tombol = match perintah {
                "tab_baru" if app == "notepad" => "{ctrl}n",
                "tab_baru" => "{ctrl}t",
                "tutup_tab" => "{ctrl}w",
                _ => return Err(format!("Perintah jendela tidak dikenal: {perintah}").into()),
            };
            pola.set_window_visual_state(WindowVisualState::Normal)?;
            jendela.send_keys(tombol, 50)?;
        }
    }
    Ok(())
}

pub(crate) fn buka(auto: &UIAutomation, app: &str) -> Hasil<UIElement> {
    let jendela = temukan(auto, app)?;
    let pola: UIWindowPattern = jendela.get_pattern()?;
    pola.set_window_visual_state(WindowVisualState::Normal)?;
    jendela.set_focus()?;

    // Notepad: pindah ke tab baru, dan pastikan kosong sebelum dipakai.
    if app == "notepad" {
        jendela.send_keys("{ctrl}n", 50)?;
        thread::sleep(Duration::from_secs(1));
        let dokumen = auto
            .create_matcher()
            .from(jendela.clone())
            .control_type(ControlType::Document)
            .timeout(3000)
            .find_first()?;
        let teks: UITextPattern = dokumen.get_pattern()?;
        if !teks.get_document_range()?.get_text(-1)?.trim().is_empty() {
            return Err("Tab baru tidak terbuka, tidak ada yang diubah.".into());
        }
    }
    Ok(jendela)
}

// Urutan global: buka aplikasi, atur layar, baru kerjakan. Gagal mengatur tidak membatalkan tugas.
pub(crate) fn atur_dulu(terminal: &UIElement, sasaran: Option<&str>) {
    let hasil = terminal
        .get_native_window_handle()
        .map_err(Into::into)
        .and_then(|h| rapikan_layar(h.into(), true, sasaran, true));
    if let Err(e) = hasil {
        println!("Layar tidak diatur: {e}");
    }
}

// Aturan global: aplikasi yang dikerjakan di kiri (besar), terminal di kanan (kecil).
// `paksa` = tetap pilih lewat menu Snap (animasinya terlihat) walaupun sudah di posisinya.
pub(crate) fn rapikan_layar(
    hwnd_terminal: isize,
    membuka: bool,
    sasaran: Option<&str>,
    paksa: bool,
) -> Hasil<()> {
    thread::sleep(Duration::from_millis(600));
    let mut hwnd_app = unsafe { GetForegroundWindow() };
    // Kalau ada yang dibuka, tunggu sampai jendelanya benar-benar muncul.
    for _ in 0..15 {
        if !membuka || (hwnd_app != hwnd_terminal && hwnd_app != 0) {
            break;
        }
        thread::sleep(Duration::from_millis(400));
        hwnd_app = unsafe { GetForegroundWindow() };
    }
    thread::sleep(Duration::from_millis(600));
    let auto = UIAutomation::new()?;
    // Project VS Code: cari jendela editornya, jangan hanya yang paling depan.
    if let Some(judul) = sasaran {
        let judul = format!("{judul} visual studio code");
        for _ in 0..25 {
            if let Ok(j) = cari_judul(&auto, &judul) {
                hwnd_app = j.get_native_window_handle()?.into();
                break;
            }
            thread::sleep(Duration::from_millis(400));
        }
    }
    if hwnd_app == hwnd_terminal || hwnd_app == 0 {
        return Ok(());
    }
    let terminal = auto.element_from_handle(Handle::from(hwnd_terminal))?;
    let app = auto.element_from_handle(Handle::from(hwnd_app))?;
    // Bilah sudah memesan ruangnya sendiri, jadi aplikasi cukup dibesarkan.
    if mode_panel() {
        if let Ok(pola) = app.get_pattern::<UIWindowPattern>() {
            let _ = pola.set_window_visual_state(WindowVisualState::Maximized);
        }
        return Ok(());
    }
    let layar = unsafe { GetSystemMetrics(0) };
    let nomor = tata_letak("2kiri_lebar")?.0;
    for (jendela, kotak) in [(&app, 1), (&terminal, 2)] {
        let k = jendela.get_bounding_rectangle()?;
        let lebar = k.get_right() - k.get_left();
        // Kiri sekitar 2/3 layar dan menempel di kiri; kanan sekitar 1/3.
        let pas = if kotak == 1 {
            k.get_left().abs() < 40 && lebar > layar * 3 / 5 && lebar < layar * 3 / 4
        } else {
            k.get_left() > layar * 3 / 5 && lebar < layar * 2 / 5
        };
        // Di akhir tugas, yang sudah di tempatnya tidak diatur ulang.
        if paksa || !pas {
            snap(jendela, nomor, kotak)?;
        }
    }
    terminal.set_focus()?;
    Ok(())
}
