//! Skill global: membaca elemen layar dan menekan tombol di aplikasi apa pun.

use crate::{jendela::*, mata::*, sistem::*, Hasil};
use std::fs;
use std::sync::atomic::{AtomicBool, Ordering};
use uiautomation::inputs::Keyboard;
use uiautomation::patterns::{
    UISelectionItemPattern, UITextPattern, UITogglePattern, UIValuePattern,
};
use uiautomation::types::ControlType;
use uiautomation::{UIElement, UITreeWalker};

// Jendela yang judulnya memuat kata ini tidak dibaca dan tidak diketiki.
// Tambahan sendiri bisa ditulis di kecuali.txt, satu nama per baris.
const DIKECUALIKAN: [&str; 21] = [
    "whatsapp",
    "bitwarden",
    "keepass",
    "keepassxc",
    "1password",
    "lastpass",
    "password",
    "bank",
    "bca",
    "brimo",
    "livin",
    "dana",
    "chrome",
    "edge",
    "firefox",
    "brave",
    "opera",
    "terminal",
    "powershell",
    "command prompt",
    "registry editor",
];
// Halaman layanan AI boleh dibaca walaupun dibuka di browser.
// Tambahan sendiri bisa ditulis di izinkan.txt, satu nama per baris.
// Menyebut WA di perintah berarti mengizinkan WhatsApp dibaca untuk tugas itu.
static WA_DIMINTA: AtomicBool = AtomicBool::new(false);

pub(crate) fn izinkan_dari_tugas(tugas: &str) {
    let diminta = tugas
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .any(|k| k == "wa" || k == "whatsapp");
    WA_DIMINTA.store(diminta, Ordering::Relaxed);
}

const LAYANAN_AI: [&str; 7] = [
    "claude",
    "chatgpt",
    "gemini",
    "stitch",
    "perplexity",
    "copilot",
    "deepseek",
];
const BROWSER: [&str; 5] = ["chrome", "edge", "firefox", "brave", "opera"];
const MAKS_ELEMEN: usize = 150;
// Halaman web bersarang jauh lebih dalam daripada aplikasi biasa.
const MAKS_DALAM: usize = 60;

pub(crate) fn boleh_dibaca(jendela: &UIElement, terminal: &UIElement) -> bool {
    // Jendela tempat mengetik perintah tidak pernah dibaca.
    if let (Ok(a), Ok(b)) = (
        jendela.get_native_window_handle(),
        terminal.get_native_window_handle(),
    ) {
        let (a, b): (isize, isize) = (a.into(), b.into());
        if a == b {
            return false;
        }
    }
    if mode_penuh() {
        return true;
    }
    // Judul yang gagal dibaca dianggap tidak boleh.
    let Ok(judul) = jendela.get_name() else {
        return false;
    };
    let judul = kata(&judul);
    let tambahan = fs::read_to_string("kecuali.txt").unwrap_or_default();
    let izin = fs::read_to_string("izinkan.txt").unwrap_or_default();
    let halaman_ai = LAYANAN_AI
        .iter()
        .copied()
        .chain(izin.lines().map(str::trim).filter(|b| !b.is_empty()))
        .any(|nama| judul.contains(&kata(nama)));
    !DIKECUALIKAN
        .iter()
        .copied()
        // Untuk halaman AI, hanya larangan browsernya yang dilewati.
        .filter(|nama| !(halaman_ai && BROWSER.contains(nama)))
        // WhatsApp hanya dibaca kalau pengguna menyebutnya di perintah atau di izinkan.txt.
        .filter(|nama| {
            let diizinkan =
                WA_DIMINTA.load(Ordering::Relaxed) || izin.to_lowercase().contains("whatsapp");
            !(*nama == "whatsapp" && diizinkan)
        })
        .chain(tambahan.lines().map(str::trim).filter(|b| !b.is_empty()))
        .any(|nama| judul.contains(&kata(nama)))
}

// Kumpulkan elemen yang berguna. Kolom kata sandi dan isi dokumen tidak dikirim.
pub(crate) fn kumpulkan(
    walker: &UITreeWalker,
    jendela: &UIElement,
    hasil: &mut Vec<(UIElement, String)>,
) {
    // Tab Notepad memuat nama file lain; untuk itu sudah ada "pindah_tab".
    let notepad = jendela.get_name().is_ok_and(|n| n.contains("Notepad"));
    telusuri(walker, jendela, notepad, 0, hasil);
}

fn telusuri(
    walker: &UITreeWalker,
    elemen: &UIElement,
    notepad: bool,
    dalam: usize,
    hasil: &mut Vec<(UIElement, String)>,
) {
    if hasil.len() >= MAKS_ELEMEN * 2 || dalam > MAKS_DALAM || elemen.is_password().unwrap_or(true)
    {
        return;
    }
    let Ok(jenis) = elemen.get_control_type() else {
        return;
    };
    if jenis == ControlType::TitleBar || (notepad && jenis == ControlType::TabItem) {
        return;
    }
    let nama: String = elemen
        .get_name()
        .unwrap_or_default()
        .chars()
        .take(80)
        .collect();
    let bisa_diisi = matches!(
        jenis,
        ControlType::Edit | ControlType::Document | ControlType::ComboBox
    );
    let berguna = bisa_diisi
        || (!nama.is_empty()
            && matches!(
                jenis,
                ControlType::Button
                    | ControlType::SplitButton
                    | ControlType::CheckBox
                    | ControlType::RadioButton
                    | ControlType::MenuItem
                    | ControlType::ListItem
                    | ControlType::TreeItem
                    | ControlType::TabItem
                    | ControlType::Hyperlink
                    | ControlType::DataItem
                    | ControlType::Text
            ));
    let muat = hasil.len() < MAKS_ELEMEN || bisa_diisi;
    if berguna && muat && !elemen.is_offscreen().unwrap_or(false) {
        let keadaan = keadaan(elemen, jenis);
        hasil.push((elemen.clone(), format!("{jenis:?} \"{nama}\"{keadaan}")));
    }

    let mut anak = walker.get_first_child(elemen);
    while let Ok(a) = anak {
        telusuri(walker, &a, notepad, dalam + 1, hasil);
        anak = walker.get_next_sibling(&a);
    }
}

// Isi dan status elemen, supaya model tahu apa yang sedang tampil.
fn keadaan(elemen: &UIElement, jenis: ControlType) -> String {
    let mut hasil = String::new();
    let isi = elemen
        .get_pattern::<UIValuePattern>()
        .and_then(|p| p.get_value())
        .or_else(|e| match jenis {
            ControlType::Document | ControlType::Edit => elemen
                .get_pattern::<UITextPattern>()
                .and_then(|p| p.get_document_range())
                .and_then(|r| r.get_text(200)),
            _ => Err(e),
        })
        .unwrap_or_default();
    if !isi.is_empty() {
        let isi: String = isi.chars().take(200).collect();
        hasil.push_str(&format!(" isi={isi:?}"));
    }
    if let Ok(status) = elemen
        .get_pattern::<UITogglePattern>()
        .and_then(|p| p.get_toggle_state())
    {
        hasil.push_str(&format!(" centang={status:?}"));
    }
    if elemen
        .get_pattern::<UISelectionItemPattern>()
        .and_then(|p| p.is_selected())
        .unwrap_or(false)
    {
        hasil.push_str(" terpilih");
    }
    if !elemen.is_enabled().unwrap_or(true) {
        hasil.push_str(" nonaktif");
    }
    hasil
}

// Ringkasan perubahan layar, supaya model bisa memeriksa hasil aksinya.
pub(crate) fn perubahan(lama: &[String], baru: &[String]) -> String {
    let beda = |a: &[String], b: &[String]| {
        a.iter()
            .filter(|x| !b.contains(x))
            .take(15)
            .cloned()
            .collect::<Vec<_>>()
            .join("; ")
    };
    let (muncul, hilang) = (beda(baru, lama), beda(lama, baru));
    if muncul.is_empty() && hilang.is_empty() {
        return "tidak ada yang terlihat berubah".into();
    }
    format!("muncul: {muncul}\nhilang: {hilang}")
}

pub(crate) fn tanya_ya(apa: &str) -> Hasil<bool> {
    if mode_penuh() && !hapus_atau_bayar(apa) {
        return Ok(true);
    }
    print!("Aksi berisiko: {apa}. Lanjut? (y/n) ");
    Ok(baca_baris()?.eq_ignore_ascii_case("y"))
}

// "ctrl+shift+t" menjadi "{ctrl}{shift}t". Tombol Windows dan Esc sengaja tidak ada:
// Windows bisa membuka Run, dan Esc menghentikan Axon.
fn urai(tombol: &str) -> Option<String> {
    let mut hasil = String::new();
    for bagian in tombol.to_lowercase().split('+').map(str::trim) {
        let fungsi = bagian
            .strip_prefix('f')
            .and_then(|n| n.parse::<u8>().ok())
            .is_some_and(|n| (1..=12).contains(&n));
        let bernama = matches!(
            bagian,
            "ctrl"
                | "shift"
                | "alt"
                | "enter"
                | "tab"
                | "delete"
                | "back"
                | "space"
                | "home"
                | "end"
                | "up"
                | "down"
                | "left"
                | "right"
                | "pageup"
                | "pagedown"
        );
        if bernama || fungsi {
            hasil.push_str(&format!("{{{bagian}}}"));
        } else if bagian.len() == 1 && bagian.chars().all(|c| c.is_ascii_alphanumeric()) {
            hasil.push_str(bagian);
        } else {
            return None;
        }
    }
    Some(hasil)
}

// false berarti pengguna menolak.
pub(crate) fn tekan(jendela: &UIElement, tombol: &str) -> Hasil<bool> {
    let kirim = urai(tombol).ok_or_else(|| format!("Tombol tidak dikenal: {tombol}"))?;
    let berisiko = (kirim.contains("{enter}") && !aman_enter(jendela))
        || kirim.contains("{delete}")
        || ["{ctrl}s", "{ctrl}p", "{ctrl}w", "{ctrl}d", "{alt}{f4}"]
            .iter()
            .any(|t| kirim.ends_with(t));
    if berisiko && !tanya_ya(&format!("tekan {tombol}"))? {
        return Ok(false);
    }
    pastikan_depan(jendela)?;
    Keyboard::new().send_keys(&kirim)?;
    Ok(true)
}
