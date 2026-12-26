// Tahap 3: tempel gambar dari clipboard ke chat baru ChatGPT, lalu kirim setelah disetujui.
use std::{error::Error, io, io::Write, thread, time::Duration};
use uiautomation::patterns::UIInvokePattern;
use uiautomation::types::ControlType;
use uiautomation::{UIAutomation, UIElement};

#[path = "../src/kursor.rs"]
mod kursor;

type Hasil<T> = Result<T, Box<dyn Error>>;

#[link(name = "user32")]
unsafe extern "system" {
    fn GetCursorPos(titik: *mut [i32; 2]) -> i32;
    fn SetCursorPos(x: i32, y: i32) -> i32;
    fn SetProcessDPIAware() -> i32;
    fn IsClipboardFormatAvailable(format: u32) -> i32;
}

fn jeda(milidetik: u64) {
    thread::sleep(Duration::from_millis(milidetik));
}

// Kursor ungu meluncur ke elemen. Mouse asli dipakai hanya kalau terpaksa,
// lalu dikembalikan ke posisi semula.
fn tekan(elemen: &UIElement) -> Hasil<()> {
    if let Ok(pola) = elemen.get_pattern::<UIInvokePattern>() {
        let k = elemen.get_bounding_rectangle()?;
        kursor::gerak(
            (k.get_left() + k.get_right()) / 2,
            (k.get_top() + k.get_bottom()) / 2,
        );
        kursor::klik();
        pola.invoke()?;
        return Ok(());
    }
    let mut asal = [0i32; 2];
    unsafe { GetCursorPos(&mut asal) };
    let hasil = elemen.click();
    jeda(40);
    unsafe { SetCursorPos(asal[0], asal[1]) };
    Ok(hasil?)
}

fn cari(auto: &UIAutomation, induk: &UIElement, jenis: ControlType) -> Vec<UIElement> {
    auto.create_matcher()
        .from(induk.clone())
        .control_type(jenis)
        .depth(40) // elemen WhatsApp letaknya dalam
        .timeout(3000)
        .find_all()
        .unwrap_or_default()
}

fn kolom_tanya(auto: &UIAutomation, gpt: &UIElement) -> Hasil<UIElement> {
    cari(auto, gpt, ControlType::Edit)
        .into_iter()
        .find(|e| e.get_name().unwrap_or_default() == "Ask ChatGPT")
        .ok_or_else(|| "Kolom 'Ask ChatGPT' tidak ditemukan.".into())
}

fn main() -> Hasil<()> {
    // 8 = CF_DIB, format gambar di clipboard.
    if unsafe { IsClipboardFormatAvailable(8) } == 0 {
        return Err("Clipboard tidak berisi gambar. Jalankan salin_gambar dulu.".into());
    }
    let auto = UIAutomation::new()?;
    let gpt = auto
        .create_matcher()
        .contains_name("ChatGPT")
        .depth(2)
        .timeout(3000)
        .find_first()
        .map_err(|_| "ChatGPT belum terbuka.")?;
    unsafe { SetProcessDPIAware() };
    kursor::mulai();
    jeda(50);
    kursor::pikir();
    gpt.set_focus()?;
    jeda(300);

    // Selalu pakai chat baru supaya obrolan lama tidak tercampur.
    let baru = cari(&auto, &gpt, ControlType::Button)
        .into_iter()
        .find(|e| e.get_name().unwrap_or_default() == "New chat")
        .ok_or("Tombol 'New chat' tidak ditemukan.")?;
    tekan(&baru)?;
    jeda(1000);

    println!("1. Menempel gambar...");
    let kolom = kolom_tanya(&auto, &gpt)?;
    kolom.set_focus()?;
    kolom.send_keys("{ctrl}v", 20)?;
    jeda(3000); // tunggu gambar terunggah

    // ChatGPT menggambar ulang kolomnya setelah gambar masuk, jadi cari lagi.
    println!("2. Mengetik perintah...");
    let kolom = kolom_tanya(&auto, &gpt)?;
    kolom.set_focus()?;
    kolom.send_text("Jawab soal di gambar ini dengan singkat dan jelas.", 10)?;

    kursor::sembunyikan();
    print!("Cek ChatGPT: gambar dan teksnya sudah benar? Kirim? (y/n) ");
    io::stdout().flush()?;
    let mut jawab = String::new();
    io::stdin().read_line(&mut jawab)?;
    if !jawab.trim().eq_ignore_ascii_case("y") {
        println!("Tidak dikirim.");
        return Ok(());
    }

    // Terminal sempat mengambil fokus, jadi kembalikan ke kolom ChatGPT.
    println!("3. Mengirim...");
    gpt.set_focus()?;
    let kolom = kolom_tanya(&auto, &gpt)?;
    kolom.set_focus()?;
    kolom.send_keys("{enter}", 20)?;
    println!("Terkirim.");
    Ok(())
}
