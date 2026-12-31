//! Tab Notepad.

use crate::{agen::*, jendela::*, Hasil};
use std::{io, io::Write, thread, time::Duration};
use uiautomation::patterns::{UIInvokePattern, UISelectionItemPattern, UIWindowPattern};
use uiautomation::types::{ControlType, WindowVisualState};
use uiautomation::{UIAutomation, UIElement};

pub(crate) fn pindah_tab(auto: &UIAutomation, nama: &str) -> Hasil<()> {
    let dicari = nama.trim().to_lowercase();
    if dicari.is_empty() {
        return Err("Nama tab kosong.".into());
    }
    let notepad = temukan(auto, "notepad")?;
    let jendela: UIWindowPattern = notepad.get_pattern()?;
    jendela.set_window_visual_state(WindowVisualState::Normal)?;
    notepad.set_focus()?;

    let tab = auto
        .create_matcher()
        .from(notepad)
        .control_type(ControlType::TabItem)
        .timeout(3000)
        .find_all()?;
    for t in tab {
        if t.get_name()?.to_lowercase().contains(&dicari) {
            let pilih: UISelectionItemPattern = t.get_pattern()?;
            pilih.select()?;
            tunjuk(&t);
            return Ok(());
        }
    }
    Err(format!("Tidak ada tab bernama '{nama}'.").into())
}

pub(crate) fn daftar_tab(auto: &UIAutomation, notepad: &UIElement) -> Hasil<Vec<UIElement>> {
    Ok(auto
        .create_matcher()
        .from(notepad.clone())
        .control_type(ControlType::TabItem)
        .timeout(3000)
        .find_all()?)
}

// Nama tab tanpa keterangan statusnya.
pub(crate) fn rapikan(nama: &str) -> &str {
    nama.trim_end_matches(" Unmodified.").trim_end_matches('.')
}

// Menutup banyak tab. Hanya tab yang sudah tersimpan, supaya tidak ada tulisan yang hilang.
// Daftar tab ditampilkan di terminal saja, tidak dikirim ke model.
pub(crate) fn tutup_banyak(auto: &UIAutomation, setelah: &str) -> Hasil<()> {
    let notepad = temukan(auto, "notepad")?;
    let jendela: UIWindowPattern = notepad.get_pattern()?;
    jendela.set_window_visual_state(WindowVisualState::Normal)?;

    let mut nama = Vec::new();
    for tab in daftar_tab(auto, &notepad)? {
        nama.push(tab.get_name()?);
    }
    let dicari = setelah.trim().to_lowercase();
    let mulai = if dicari.is_empty() {
        0
    } else {
        nama.iter()
            .position(|n| n.to_lowercase().contains(&dicari))
            .ok_or_else(|| format!("Tidak ada tab bernama '{setelah}'."))?
            + 1
    };
    let (target, dilewati): (Vec<&String>, Vec<&String>) = nama[mulai..]
        .iter()
        .partition(|n| n.ends_with(" Unmodified."));

    if !dilewati.is_empty() {
        println!("{} tab belum disimpan, dibiarkan terbuka.", dilewati.len());
    }
    if target.is_empty() {
        println!("Tidak ada tab tersimpan yang bisa ditutup.");
        return Ok(());
    }
    for n in &target {
        println!("- {}", rapikan(n));
    }
    print!("Tutup {} tab di atas? (y/n) ", target.len());
    io::stdout().flush()?;
    let mut jawab = String::new();
    io::stdin().read_line(&mut jawab)?;
    if !jawab.trim().eq_ignore_ascii_case("y") {
        println!("Dibatalkan.");
        return Ok(());
    }

    let mut ditutup = 0;
    for n in target {
        // Cari ulang setiap kali, karena daftar tab berubah setelah ada yang ditutup.
        let tab = daftar_tab(auto, &notepad)?;
        let Some(t) = tab.iter().find(|t| t.get_name().is_ok_and(|x| &x == n)) else {
            continue;
        };
        let pilih: UISelectionItemPattern = t.get_pattern()?;
        pilih.select()?;
        notepad.set_focus()?;
        thread::sleep(Duration::from_millis(200));
        if !pilih.is_selected()? {
            return Err("Tab tidak bisa dipilih, berhenti.".into());
        }
        notepad.send_keys("{ctrl}w", 20)?;
        thread::sleep(Duration::from_millis(300));

        // Kalau Notepad bertanya soal menyimpan, pilih Cancel supaya tidak ada yang hilang.
        let dialog = auto
            .create_matcher()
            .from(notepad.clone())
            .control_type(ControlType::Button)
            .name("Cancel")
            .depth(20)
            .timeout(300)
            .find_first();
        if let Ok(batal) = dialog {
            let pola: UIInvokePattern = batal.get_pattern()?;
            pola.invoke()?;
            thread::sleep(Duration::from_millis(300));
            println!("Dibiarkan terbuka (minta disimpan): {}", rapikan(n));
            continue;
        }
        ditutup += 1;
    }
    println!("{ditutup} tab ditutup.");
    Ok(())
}
