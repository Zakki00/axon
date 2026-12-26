// Tahap 1-2: buka chat WhatsApp, lalu salin gambar terakhir. Tidak mengirim apa pun.
use std::{env, error::Error, thread, time::Duration};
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
    fn OpenClipboard(jendela: isize) -> i32;
    fn EmptyClipboard() -> i32;
    fn CloseClipboard() -> i32;
    fn IsClipboardFormatAvailable(format: u32) -> i32;
}

fn jeda(milidetik: u64) {
    thread::sleep(Duration::from_millis(milidetik));
}

// Kursor ungu meluncur ke elemen. Mouse asli dipakai hanya kalau terpaksa,
// lalu dikembalikan ke posisi semula.
fn tekan(elemen: &UIElement, klik_kanan: bool) -> Hasil<()> {
    if !klik_kanan {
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
    }
    let mut asal = [0i32; 2];
    unsafe { GetCursorPos(&mut asal) };
    let hasil = if klik_kanan {
        elemen.right_click()
    } else {
        elemen.click()
    };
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

// Kolom pesan bernama "Type a message to <nama>", jadi bisa dipakai mengecek penerima.
fn kolom_pesan(auto: &UIAutomation, wa: &UIElement, nama: &str) -> bool {
    cari(auto, wa, ControlType::Edit).iter().any(|e| {
        let label = e.get_name().unwrap_or_default().to_lowercase();
        label.starts_with("type a message to") && label.contains(nama)
    })
}

fn main() -> Hasil<()> {
    let nama = env::args()
        .nth(1)
        .ok_or("Sebutkan nama chat. Contoh: -- ANDA")?
        .to_lowercase();
    let auto = UIAutomation::new()?;
    let wa = auto
        .create_matcher()
        .name("WhatsApp")
        .depth(2)
        .timeout(3000)
        .find_first()
        .map_err(|_| "WhatsApp belum terbuka.")?;
    unsafe { SetProcessDPIAware() };
    kursor::mulai();
    jeda(50);
    kursor::pikir();
    wa.set_focus()?;
    jeda(300);

    // 1. Buka chat hanya kalau belum terbuka.
    if !kolom_pesan(&auto, &wa, &nama) {
        let kolom_cari = cari(&auto, &wa, ControlType::Edit)
            .into_iter()
            .find(|e| e.get_name().unwrap_or_default().starts_with("Search"))
            .ok_or("Kolom cari tidak ditemukan.")?;
        tekan(&kolom_cari, false)?;
        kolom_cari.set_focus()?;
        kolom_cari.send_keys("{ctrl}a", 20)?;
        kolom_cari.send_text(&nama, 20)?;
        jeda(1000);
        let chat = cari(&auto, &wa, ControlType::DataItem)
            .into_iter()
            .find(|e| {
                e.get_name()
                    .unwrap_or_default()
                    .to_lowercase()
                    .contains(&nama)
            })
            .ok_or("Chat tidak ditemukan.")?;
        tekan(&chat, false)?;
        jeda(600);
        if !kolom_pesan(&auto, &wa, &nama) {
            return Err("Chat yang terbuka tidak cocok dengan nama itu. Berhenti.".into());
        }
    }
    println!("Chat '{nama}' terbuka.");

    // 2. Klik kanan gambar terakhir, lalu pilih Copy.
    let gambar = cari(&auto, &wa, ControlType::Button)
        .into_iter()
        .filter(|e| e.get_name().unwrap_or_default() == "Open picture")
        .last()
        .ok_or("Tidak ada gambar yang dikenali di chat ini.")?;

    unsafe {
        if OpenClipboard(0) != 0 {
            EmptyClipboard();
            CloseClipboard();
        }
    }
    tekan(&gambar, true)?;
    jeda(600);

    let menu = cari(&auto, &wa, ControlType::MenuItem);
    let Some(salin) = menu
        .iter()
        .find(|e| e.get_name().unwrap_or_default().starts_with("Copy"))
    else {
        println!("Menu Copy tidak ditemukan. Menu yang ada:");
        for item in &menu {
            println!("- {}", item.get_name()?);
        }
        return Ok(());
    };
    tekan(salin, false)?;
    jeda(600);

    // 8 = CF_DIB, format gambar di clipboard.
    if unsafe { IsClipboardFormatAvailable(8) } != 0 {
        println!("Berhasil: gambar ada di clipboard.");
    } else {
        println!("Gambar belum masuk clipboard.");
    }
    Ok(())
}
