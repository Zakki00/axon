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

    let Some(mut tombol) = tunggu_dialog(auto, jendela, hwnd)? else {
        return Ok(true);
    };
    // Dialog lain (misalnya Page Setup) bisa menghalangi. Kalau pengguna sudah bilang tanpa
    // menyimpan, batalkan dialog itu lalu tutup sekali lagi.
    if !ada_dont_save(&tombol) && aturan["lainnya"] == "t" {
        if let Some(batal) = tombol.iter().find(|t| label(t) == "cancel") {
            batal.get_pattern::<UIInvokePattern>()?.invoke()?;
            thread::sleep(Duration::from_millis(500));
            bawa_ke_depan(jendela);
            jendela.get_pattern::<UIWindowPattern>()?.close()?;
            let Some(baru) = tunggu_dialog(auto, jendela, hwnd)? else {
                return Ok(true);
            };
            tombol = baru;
        }
    }
    // Ada popup simpan: aturan global berlaku. Selama popup terbuka, jendela tidak bisa
    // ditata, jadi batalkan popup, sandingkan aplikasi dan terminal, lalu minta tutup lagi.
    if ada_dont_save(&tombol) {
        if let Some(batal) = tombol.iter().find(|t| label(t) == "cancel") {
            batal.get_pattern::<UIInvokePattern>()?.invoke()?;
            thread::sleep(Duration::from_millis(500));
            sandingkan(terminal, jendela);
            bawa_ke_depan(jendela);
            jendela.get_pattern::<UIWindowPattern>()?.close()?;
            let Some(baru) = tunggu_dialog(auto, jendela, hwnd)? else {
                return Ok(true);
            };
            tombol = baru;
        }
    }
    let cari_tombol = |nama: &str| tombol.iter().find(|t| label(t) == nama);
    if cari_tombol("don't save").is_none() {
        let terlihat: Vec<String> = tombol.iter().map(label).take(40).collect();
        catat(&format!(
            "DIALOG tidak dikenali, tombol terlihat: {terlihat:?}"
        ));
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
    // Menekan tombol lewat Invoke tidak butuh fokus, jadi gagal fokus diabaikan.
    let _ = jendela.set_focus();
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

fn ada_dont_save(tombol: &[UIElement]) -> bool {
    tombol.iter().any(|t| label(t) == "don't save")
}

// Tunggu sampai jendelanya hilang (None) atau dialog simpannya muncul, paling lama sekitar 5 detik.
fn tunggu_dialog(
    auto: &UIAutomation,
    jendela: &UIElement,
    hwnd: isize,
) -> Hasil<Option<Vec<UIElement>>> {
    let mut tombol = Vec::new();
    for _ in 0..10 {
        thread::sleep(Duration::from_millis(500));
        if !masih_ada(auto, hwnd)? {
            return Ok(None);
        }
        tombol = tombol_dialog(auto, jendela);
        if ada_dont_save(&tombol) {
            break;
        }
    }
    Ok(Some(tombol))
}

fn tombol_di(auto: &UIAutomation, induk: &UIElement) -> Vec<UIElement> {
    auto.create_matcher()
        .from(induk.clone())
        .control_type(ControlType::Button)
        .depth(20)
        .timeout(200)
        .find_all()
        .unwrap_or_default()
}

// Popup simpan bisa berupa jendela tersendiri, bukan bagian dari jendela aplikasinya.
// Karena itu jendela lain milik program yang sama ikut diperiksa. Hanya tombol yang letaknya
// di atas jendela ini yang dipakai, supaya popup dokumen lain tidak ikut ditekan.
fn tombol_dialog(auto: &UIAutomation, jendela: &UIElement) -> Vec<UIElement> {
    let mut tombol = tombol_di(auto, jendela);
    if ada_dont_save(&tombol) {
        return tombol;
    }
    let (Ok(pid), Ok(kotak), Ok(walker), Ok(akar)) = (
        jendela.get_process_id(),
        jendela.get_bounding_rectangle(),
        auto.get_control_view_walker(),
        auto.get_root_element(),
    ) else {
        return tombol;
    };
    let di_atas_jendela = |t: &UIElement| {
        t.get_bounding_rectangle().is_ok_and(|k| {
            let x = (k.get_left() + k.get_right()) / 2;
            let y = (k.get_top() + k.get_bottom()) / 2;
            x > kotak.get_left()
                && x < kotak.get_right()
                && y > kotak.get_top()
                && y < kotak.get_bottom()
        })
    };
    let mut lain = walker.get_first_child(&akar);
    while let Ok(j) = lain {
        if j.get_process_id().is_ok_and(|p| p == pid) {
            tombol.extend(tombol_di(auto, &j).into_iter().filter(&di_atas_jendela));
        }
        lain = walker.get_next_sibling(&j);
    }
    tombol
}

// Aturan global (Snap Layout nomor 5): aplikasi di kiri (besar), terminal di kanan (kecil).
fn sandingkan(terminal: &UIElement, jendela: &UIElement) {
    if mode_panel() {
        bawa_ke_depan(jendela);
        return;
    }
    let hasil = tata_letak("2kiri_lebar").and_then(|(nomor, _)| {
        snap(jendela, nomor, 1)?;
        snap(terminal, nomor, 2)
    });
    if let Err(e) = hasil {
        println!("Layar tidak diatur: {e}");
    }
}

pub(crate) fn label(tombol: &UIElement) -> String {
    tombol
        .get_name()
        .unwrap_or_default()
        .to_lowercase()
        .replace('\u{2019}', "'")
}

// Kalau pengguna sejak awal bilang "tanpa menyimpan" atau "jangan di save", dialog simpan
// dijawab tanpa bertanya lagi. Aplikasi yang dikecualikan tidak ditutup, jadi "kecuali" tidak
// berpengaruh di sini. Ditentukan dari ketikan pengguna, bukan model.
pub(crate) fn aturan_dari_tugas(tugas: &str) -> Value {
    let kecil = tugas.to_lowercase();
    let kata: Vec<&str> = kecil
        .split(|c: char| !c.is_alphanumeric())
        .filter(|k| !k.is_empty())
        .collect();
    let simpan = |k: &str| {
        let dasar = k.strip_suffix("nya").unwrap_or(k);
        matches!(
            dasar,
            "simpan" | "menyimpan" | "disimpan" | "nyimpan" | "save" | "disave"
        )
    };
    let sangkal = |k: &str| {
        matches!(
            k,
            "tanpa" | "jangan" | "jgn" | "jagna" | "gak" | "ga" | "nggak" | "enggak" | "tidak"
        )
    };
    let buang = (0..kata.len()).any(|i| {
        sangkal(kata[i])
            && kata[i + 1..]
                .iter()
                .find(|k| !matches!(**k, "usah" | "perlu" | "di"))
                .is_some_and(|k| simpan(k))
    });
    // Ada syarat lain: "tapi ...", "simpan word", atau "jangan tutup".
    let bersyarat = kata.iter().any(|k| matches!(*k, "tapi" | "tetapi"))
        || kata.windows(2).any(|k| {
            (simpan(k[0]) && matches!(k[1], "word" | "excel" | "paint" | "notepad"))
                || (sangkal(k[0]) && matches!(k[1], "tutup" | "ditutup" | "menutup"))
        });
    if buang && !bersyarat {
        serde_json::json!({ "lainnya": "t" })
    } else {
        Value::Null
    }
}

// Apakah jendela ini milik aplikasi yang disebut: dari nama program atau ujung judulnya.
fn milik_aplikasi(jendela: &UIElement, judul: &str, app: &str) -> bool {
    let app = app.to_lowercase();
    let exe = match app.as_str() {
        "word" => "winword",
        "powerpoint" => "powerpnt",
        "kalkulator" => "calculatorapp",
        lain => lain,
    };
    let ujung = judul.rsplit(" - ").next().unwrap_or(judul);
    kata(ujung).contains(&kata(&app)) || nama_exe(jendela).to_lowercase() == format!("{exe}.exe")
}

// Menutup semua jendela sekaligus, kecuali yang disebut dan terminal ini.
// Judul jendela hanya tampil di terminal, tidak dikirim ke model.
pub(crate) fn tutup_semua(
    auto: &UIAutomation,
    terminal: &UIElement,
    kecuali: &[String],
    hanya: &[String], // kosong berarti semua aplikasi
    mut aturan: Value,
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
            let di_luar = !hanya.is_empty() && !hanya.iter().any(|a| milik_aplikasi(&j, &judul, a));
            if di_luar || hwnd == milik_terminal || kecuali.iter().any(|k| nama.contains(k)) {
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
    // Jawaban bebas berlaku untuk jendela berikutnya.
    let mut tersisa = Vec::new();
    for (judul, j) in target {
        // Popup simpan Word baru terbaca kalau jendelanya di depan.
        bawa_ke_depan(&j);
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
