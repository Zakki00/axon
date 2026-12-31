//! Menutup semua jendela dan menangani dialog simpan.

use crate::{jendela::*, model::*, sistem::*, Hasil};
use serde_json::Value;
use std::{process::Command, thread, time::Duration};
use uiautomation::patterns::{UIInvokePattern, UIWindowPattern};
use uiautomation::types::ControlType;
use uiautomation::{UIAutomation, UIElement};

// Nama program (.exe) pemilik sebuah jendela.
pub(crate) fn nama_exe(jendela: &UIElement) -> String {
    let Ok(pid) = jendela.get_process_id() else {
        return "tidak diketahui".into();
    };
    Command::new("powershell")
        .args([
            "-NoProfile",
            "-Command",
            &format!("(Get-Process -Id {pid}).ProcessName"),
        ])
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .filter(|nama| !nama.is_empty())
        .map(|nama| format!("{nama}.exe"))
        .unwrap_or_else(|| "tidak diketahui".into())
}

pub(crate) const PETUNJUK_SIMPAN: &str = r#"Ubah jawaban pengguna soal menyimpan file menjadi JSON saja:
{"khusus":{"nama aplikasi":"s|t|b"},"lainnya":"s|t|b|tanya"}
s = simpan, t = tutup tanpa menyimpan, b = batal menutup. "tanya" kalau aplikasi lain tidak disinggung."#;

pub(crate) fn arti(kode: &str) -> &str {
    match kode {
        "s" => "simpan",
        "t" => "tutup TANPA menyimpan",
        "b" => "biarkan terbuka",
        _ => "tanya dulu",
    }
}

// Pilihan dari aturan yang sudah disetujui untuk jendela ini, kalau ada.
pub(crate) fn dari_aturan(aturan: &Value, judul: &str) -> Option<String> {
    let nama = kata(judul);
    let khusus = aturan["khusus"].as_object().and_then(|m| {
        m.iter()
            .find(|(app, _)| nama.contains(&kata(app)))
            .and_then(|(_, v)| v.as_str())
    });
    khusus
        .or_else(|| aturan["lainnya"].as_str())
        .filter(|k| matches!(*k, "s" | "t" | "b"))
        .map(String::from)
}

pub(crate) fn masih_ada(auto: &UIAutomation, hwnd: isize) -> Hasil<bool> {
    let walker = auto.get_control_view_walker()?;
    let mut jendela = walker.get_first_child(&auto.get_root_element()?);
    while let Ok(j) = jendela {
        let h: isize = j.get_native_window_handle()?.into();
        if h == hwnd {
            return Ok(true);
        }
        jendela = walker.get_next_sibling(&j);
    }
    Ok(false)
}

// Dipanggil setelah jendela diminta tutup. Mengembalikan true hanya kalau benar-benar tertutup.
pub(crate) fn tangani_simpan(
    auto: &UIAutomation,
    terminal: &UIElement,
    jendela: &UIElement,
    judul: &str,
    aturan: &mut Value,
) -> Hasil<bool> {
    let hwnd: isize = jendela.get_native_window_handle()?.into();

    // Tunggu sampai jendelanya hilang atau dialog simpannya muncul (paling lama sekitar 5 detik).
    let mut tombol = Vec::new();
    for _ in 0..10 {
        thread::sleep(Duration::from_millis(500));
        if !masih_ada(auto, hwnd)? {
            return Ok(true);
        }
        tombol = auto
            .create_matcher()
            .from(jendela.clone())
            .control_type(ControlType::Button)
            .depth(20)
            .timeout(200)
            .find_all()
            .unwrap_or_default();
        if tombol.iter().any(|t| label(t) == "don't save") {
            break;
        }
    }
    let cari_tombol = |nama: &str| tombol.iter().find(|t| label(t) == nama);
    if cari_tombol("don't save").is_none() {
        println!("'{judul}' masih terbuka dan dialognya tidak kukenali.");
        return Ok(false);
    }

    let pilihan = match dari_aturan(aturan, judul) {
        Some(kode) => kode,
        None => {
            // Pertanyaan di dialog biasanya memuat nama filenya.
            let pertanyaan = auto
                .create_matcher()
                .from(jendela.clone())
                .control_type(ControlType::Text)
                .depth(20)
                .timeout(500)
                .find_all()
                .unwrap_or_default()
                .iter()
                .filter_map(|t| t.get_name().ok())
                .find(|teks| teks.to_lowercase().contains("save"))
                .unwrap_or_else(|| "(nama file tidak terbaca)".into());

            let _ = terminal.set_focus();
            println!("\n>>> Ada file yang belum disimpan <<<");
            println!("Aplikasi : {} ({judul})", nama_exe(jendela));
            println!("Dialog   : {pertanyaan}");
            println!("  s = simpan, b = biarkan terbuka, t = tutup tanpa menyimpan");
            println!("  atau jelaskan dengan kalimat, misalnya: simpan word saja, lainnya jangan");
            print!("Jawabanmu: ");
            let jawab = baca_baris()?.to_lowercase();

            if matches!(jawab.as_str(), "s" | "t" | "b" | "") {
                jawab
            } else {
                // Kalimat bebas diterjemahkan model, lalu harus kamu setujui.
                let usul = tanya_model(PETUNJUK_SIMPAN, &jawab, None)?;
                println!("Maksudmu:");
                if let Some(m) = usul["khusus"].as_object() {
                    for (app, kode) in m {
                        println!("  {app}: {}", arti(kode.as_str().unwrap_or("")));
                    }
                }
                println!(
                    "  lainnya: {}",
                    arti(usul["lainnya"].as_str().unwrap_or(""))
                );
                print!("Benar? (y/n) ");
                if baca_baris()?.eq_ignore_ascii_case("y") {
                    *aturan = usul;
                }
                dari_aturan(aturan, judul).unwrap_or_default()
            }
        }
    };

    let nama_tombol = match pilihan.as_str() {
        "s" => "save",
        "t" => "don't save",
        _ => "cancel",
    };
    println!(
        "{judul}: {}",
        arti(if pilihan.is_empty() { "b" } else { &pilihan })
    );
    jendela.set_focus()?;
    let pola: UIInvokePattern = cari_tombol(nama_tombol)
        .ok_or("Tombol dialog tidak ditemukan.")?
        .get_pattern()?;
    pola.invoke()?;

    // Menyimpan bisa lama (misalnya ke OneDrive): tunggu sampai 10 detik, lanjut begitu tertutup.
    let mut tertutup = false;
    for _ in 0..20 {
        thread::sleep(Duration::from_millis(500));
        tertutup = !masih_ada(auto, hwnd)?;
        if tertutup || nama_tombol == "cancel" {
            break;
        }
    }
    if !tertutup && nama_tombol == "save" {
        let _ = terminal.set_focus();
        println!("Kalau muncul Save As, isi nama filenya, lalu tekan Enter di sini.");
        baca_baris()?;
        return Ok(!masih_ada(auto, hwnd)?);
    }
    Ok(tertutup)
}

pub(crate) fn label(tombol: &UIElement) -> String {
    tombol
        .get_name()
        .unwrap_or_default()
        .to_lowercase()
        .replace('\u{2019}', "'")
}

// Menutup semua jendela sekaligus, kecuali yang disebut dan terminal ini.
// Judul jendela hanya tampil di terminal, tidak dikirim ke model.
pub(crate) fn tutup_semua(
    auto: &UIAutomation,
    terminal: &UIElement,
    kecuali: &[String],
) -> Hasil<()> {
    let kecuali: Vec<String> = kecuali
        .iter()
        .map(|k| match k.to_lowercase().replace(' ', "").as_str() {
            "vscode" => kata("visual studio code"),
            _ => kata(k),
        })
        .collect();
    let milik_terminal: isize = terminal.get_native_window_handle()?.into();
    let walker = auto.get_control_view_walker()?;

    let mut target = Vec::new();
    let mut dibiarkan = Vec::new();
    let mut jendela = walker.get_first_child(&auto.get_root_element()?);
    while let Ok(j) = jendela {
        let judul = j.get_name()?;
        let hwnd: isize = j.get_native_window_handle()?.into();
        // Taskbar dan desktop bukan jendela yang bisa ditutup.
        if !judul.is_empty()
            && judul != "Program Manager"
            && j.get_pattern::<UIWindowPattern>().is_ok()
        {
            let nama = kata(&judul);
            if hwnd == milik_terminal || kecuali.iter().any(|k| nama.contains(k)) {
                dibiarkan.push(judul);
            } else {
                target.push((judul, j.clone()));
            }
        }
        jendela = walker.get_next_sibling(&j);
    }

    println!("Tetap terbuka:");
    for judul in &dibiarkan {
        println!("  {judul}");
    }
    if target.is_empty() {
        println!("Tidak ada jendela lain yang perlu ditutup.");
        return Ok(());
    }
    println!("Akan ditutup:");
    for (judul, _) in &target {
        println!("- {judul}");
    }
    let mut aturan = Value::Null; // jawaban bebas berlaku untuk jendela berikutnya
    let mut tersisa = Vec::new();
    for (judul, j) in target {
        match j.get_pattern::<UIWindowPattern>().and_then(|p| p.close()) {
            Ok(()) => {
                if !tangani_simpan(auto, terminal, &j, &judul, &mut aturan)? {
                    tersisa.push(judul);
                }
            }
            Err(e) => println!("Gagal menutup {judul}: {e}"),
        }
    }
    if tersisa.is_empty() {
        println!("Semua sudah tertutup.");
    } else {
        println!("Masih terbuka: {}", tersisa.join(", "));
    }
    Ok(())
}
