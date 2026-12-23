use std::{thread, time::Duration};
use uiautomation::patterns::UIInvokePattern;
use uiautomation::types::ControlType;
use uiautomation::{Result, UIAutomation, UIElement};

// Menghitung jumlah tab yang terbuka di Notepad.
fn jumlah_tab(automation: &UIAutomation, notepad: &UIElement) -> Result<usize> {
    let tab = automation
        .create_matcher()
        .from(notepad.clone())
        .control_type(ControlType::TabItem)
        .timeout(3000)
        .find_all()?;
    Ok(tab.len())
}

fn main() -> Result<()> {
    let automation = UIAutomation::new()?;
    // Buka Notepad dulu; pencarian di bawah menunggu jendelanya muncul.
    std::process::Command::new("notepad.exe")
        .spawn()
        .expect("gagal membuka Notepad");
    thread::sleep(Duration::from_secs(2));

    println!("1. Mencari jendela Notepad...");
    let notepad = automation
        .create_matcher()
        .classname("Notepad")
        .timeout(5000)
        .find_first()?;

    println!("2. Menghitung tab...");
    let sebelum = jumlah_tab(&automation, &notepad)?;

    println!("3. Menekan Add New Tab...");
    // Tekan tombol "Add New Tab" tanpa menggerakkan kursor.
    let tombol = automation
        .create_matcher()
        .from(notepad.clone())
        .name("Add New Tab")
        .timeout(3000)
        .find_first()?;
    let pola: UIInvokePattern = tombol.get_pattern()?;
    pola.invoke()?;
    thread::sleep(Duration::from_secs(1));

    println!("4. Memeriksa tab baru...");
    // Kalau tab tidak bertambah, berhenti supaya file lama tidak tertimpa.
    if jumlah_tab(&automation, &notepad)? <= sebelum {
        println!("Tab baru tidak terbuka. Tidak ada yang diketik.");
        return Ok(());
    }

    println!("5. Mencari area teks...");
    let editor = automation
        .create_matcher()
        .from(notepad.clone())
        .control_type(ControlType::Document)
        .timeout(3000)
        .find_first()?;
    editor.set_focus()?;
    editor.send_text("Halo, ini diketik oleh Axon.", 10)?;

    println!("Selesai.");
    Ok(())
}
