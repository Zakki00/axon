// Menampilkan struktur UI sebuah jendela. Isi chat dan nama kontak disamarkan.
use std::collections::HashSet;
use std::{process::Command, thread, time::Duration};
use uiautomation::types::ControlType;
use uiautomation::{Result, UIAutomation, UIElement, UITreeWalker};

// Hanya label umum ini yang ditampilkan apa adanya.
const AMAN: [&str; 19] = [
    "search",
    "cari",
    "send",
    "kirim",
    "attach",
    "lampirkan",
    "message",
    "pesan",
    "copy",
    "salin",
    "download",
    "unduh",
    "photo",
    "foto",
    "chat",
    "ask",
    "remove",
    "file",
    "image",
];

fn samarkan(jenis: ControlType, nama: &str) -> String {
    let kecil = nama.to_lowercase();
    let tombol = matches!(
        jenis,
        ControlType::Button | ControlType::Edit | ControlType::MenuItem | ControlType::Image
    );
    // Label pendek tanpa angka yang mengandung kata umum.
    if tombol
        && nama.chars().count() <= 30
        && !nama.chars().any(|c| c.is_ascii_digit())
        && AMAN.iter().any(|k| kecil.contains(k))
    {
        format!("\"{nama}\"")
    } else if nama.is_empty() {
        "\"\"".to_string()
    } else {
        format!("({} karakter)", nama.chars().count())
    }
}

fn cetak(
    walker: &UITreeWalker,
    el: &UIElement,
    level: usize,
    sisa: &mut usize,
    dilihat: &mut HashSet<Vec<i32>>,
) -> Result<()> {
    // Berhenti kalau sudah terlalu dalam atau elemennya pernah dilewati.
    if *sisa == 0 || level > 40 || !dilihat.insert(el.get_runtime_id()?) {
        return Ok(());
    }
    let jenis = el.get_control_type()?;
    // Wadah kosong dilewati supaya keluarannya pendek.
    if !matches!(jenis, ControlType::Pane | ControlType::Group) {
        *sisa -= 1;
        println!("{level:>2} {jenis:?} {}", samarkan(jenis, &el.get_name()?));
    }
    // Daftar chat dan panel samping tidak perlu dirinci.
    if matches!(jenis, ControlType::DataGrid | ControlType::List) {
        return Ok(());
    }
    let mut anak = walker.get_first_child(el);
    while let Ok(a) = anak {
        cetak(walker, &a, level + 1, sisa, dilihat)?;
        anak = walker.get_next_sibling(&a);
    }
    Ok(())
}

// Mencari jendela yang judulnya memuat kata tertentu.
fn cari(
    automation: &UIAutomation,
    walker: &UITreeWalker,
    dicari: &str,
) -> Result<Option<UIElement>> {
    let mut jendela = walker.get_first_child(&automation.get_root_element()?);
    while let Ok(j) = jendela {
        if j.get_name()?.to_lowercase().contains(dicari) {
            return Ok(Some(j));
        }
        jendela = walker.get_next_sibling(&j);
    }
    Ok(None)
}

// Membuka aplikasi terpasang lewat daftar menu Start.
fn buka(dicari: &str) -> bool {
    let Ok(daftar) = Command::new("powershell")
        .args([
            "-NoProfile",
            "-Command",
            "Get-StartApps | ForEach-Object { $_.Name + '|' + $_.AppID }",
        ])
        .output()
    else {
        return false;
    };
    let daftar = String::from_utf8_lossy(&daftar.stdout);
    let aplikasi: Vec<(&str, &str)> = daftar
        .lines()
        .filter_map(|b| b.trim().split_once('|'))
        .collect();

    // Nama yang sama persis didahulukan, baru yang memuat kata itu.
    let pilihan = aplikasi
        .iter()
        .find(|(nama, _)| nama.to_lowercase() == dicari)
        .or_else(|| {
            aplikasi
                .iter()
                .find(|(nama, _)| nama.to_lowercase().contains(dicari))
        });
    let Some((nama, id)) = pilihan else {
        return false;
    };
    println!("Membuka {nama}...");
    Command::new("explorer.exe")
        .arg(format!(r"shell:AppsFolder\{id}"))
        .spawn()
        .is_ok()
}

fn main() -> Result<()> {
    let dicari = std::env::args()
        .nth(1)
        .unwrap_or("WhatsApp".into())
        .to_lowercase();
    let automation = UIAutomation::new()?;
    let walker = automation.get_control_view_walker()?;

    // 1. Cek kondisi. 2. Buka kalau belum ada. 3. Tunggu sampai muncul.
    let mut jendela = cari(&automation, &walker, &dicari)?;
    if jendela.is_none() {
        if !buka(&dicari) {
            println!(
                "'{dicari}' tidak ada di daftar aplikasi. Kalau versi web, buka dulu di browser."
            );
            return Ok(());
        }
        for _ in 0..30 {
            thread::sleep(Duration::from_millis(500));
            jendela = cari(&automation, &walker, &dicari)?;
            if jendela.is_some() {
                thread::sleep(Duration::from_secs(3)); // beri waktu isinya dimuat
                break;
            }
        }
    }

    match jendela {
        Some(j) => {
            // Aplikasi berbasis web baru menampilkan isinya setelah diperiksa.
            let _ = walker.get_first_child(&j);
            for percobaan in 1..=3 {
                thread::sleep(Duration::from_secs(5));
                println!("--- Pemeriksaan {percobaan} ---");
                let mut sisa = 400;
                cetak(&walker, &j, 0, &mut sisa, &mut HashSet::new())?;
                if 400 - sisa > 15 {
                    break;
                }
            }
            Ok(())
        }
        None => {
            println!("Aplikasi dibuka, tapi jendelanya tidak ditemukan.");
            Ok(())
        }
    }
}
