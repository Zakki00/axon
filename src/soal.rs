// Alur: gambar soal dari WhatsApp -> AI pilihan -> jawaban ke WhatsApp atau disimpan ke folder.
use std::sync::atomic::{AtomicIsize, Ordering::SeqCst};
use std::{error::Error, io, io::Write, thread, time::Duration};
use uiautomation::patterns::UIInvokePattern;
use uiautomation::types::{ControlType, Handle};
use uiautomation::{UIAutomation, UIElement};

use crate::kursor;

type Hasil<T> = Result<T, Box<dyn Error>>;

#[link(name = "user32")]
unsafe extern "system" {
    fn GetCursorPos(titik: *mut [i32; 2]) -> i32;
    fn SetCursorPos(x: i32, y: i32) -> i32;
    fn OpenClipboard(jendela: isize) -> i32;
    fn EmptyClipboard() -> i32;
    fn CloseClipboard() -> i32;
    fn GetClipboardData(format: u32) -> isize;
    fn GetForegroundWindow() -> isize;
    fn IsClipboardFormatAvailable(format: u32) -> i32;
    fn SetForegroundWindow(jendela: isize) -> i32;
    fn FlashWindow(jendela: isize, balik: i32) -> i32;
    fn MessageBeep(jenis: u32) -> i32;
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
        label == format!("type a message to {nama}")
    })
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GlobalLock(memori: isize) -> *const u16;
    fn GlobalUnlock(memori: isize) -> i32;
}

fn kosongkan_clipboard() {
    unsafe {
        if OpenClipboard(0) != 0 {
            EmptyClipboard();
            CloseClipboard();
        }
    }
}

// Membaca teks di clipboard (13 = CF_UNICODETEXT).
fn teks_clipboard() -> Option<String> {
    unsafe {
        if OpenClipboard(0) == 0 {
            return None;
        }
        let mut hasil = None;
        let memori = GetClipboardData(13);
        if memori != 0 {
            let awal = GlobalLock(memori);
            if !awal.is_null() {
                let mut panjang = 0;
                while *awal.add(panjang) != 0 {
                    panjang += 1;
                }
                let isi = std::slice::from_raw_parts(awal, panjang);
                hasil = Some(String::from_utf16_lossy(isi));
                GlobalUnlock(memori);
            }
        }
        CloseClipboard();
        hasil
    }
}

fn jendela(auto: &UIAutomation, judul: &str) -> Hasil<UIElement> {
    auto.create_matcher()
        .contains_name(judul)
        .depth(2)
        .timeout(3000)
        .find_first()
        .map_err(|_| format!("{judul} belum terbuka.").into())
}

// Apakah jendela terdepan memang aplikasi tujuan? Dicek dari judulnya,
// karena handle jendela aplikasi Store bisa berbeda dari yang ditemukan UIA.
fn di_depan(auto: &UIAutomation, judul: &str) -> bool {
    let hwnd = unsafe { GetForegroundWindow() };
    auto.element_from_handle(Handle::from(hwnd))
        .and_then(|j| j.get_name())
        .map(|nama| nama.to_lowercase().contains(&judul.to_lowercase()))
        .unwrap_or(false)
}

// Pengaman fokus: tombol keyboard hanya dikirim kalau jendela tujuan ada di depan.
fn ketik_aman(auto: &UIAutomation, judul: &str, kolom: &UIElement, tombol: &str) -> Hasil<()> {
    for percobaan in 0..30 {
        let _ = kolom.set_focus();
        jeda(200);
        if di_depan(auto, judul) {
            kolom.send_keys(tombol, 20)?;
            return Ok(());
        }
        if percobaan == 0 {
            // Klik kolomnya sekali supaya jendelanya maju ke depan.
            tekan(kolom, false)?;
            jeda(300);
        } else {
            println!("Klik jendela {judul} supaya Axon bisa lanjut...");
            jeda(1000);
        }
    }
    Err("Jendela tujuan tidak aktif. Tidak ada yang diketik.".into())
}

// Menunggu tombol salin jawaban, yang baru muncul setelah ChatGPT selesai menulis.
fn tombol_salin(auto: &UIAutomation, gpt: &UIElement) -> Hasil<UIElement> {
    for _ in 0..30 {
        let tombol = cari(auto, gpt, ControlType::Button);
        if let Some(t) = tombol.iter().rev().find(|e| {
            matches!(
                e.get_name().unwrap_or_default().as_str(),
                "Copy" | "Copy response"
            )
        }) {
            return Ok(t.clone());
        }
        jeda(3000);
    }
    println!("Tombol salin jawaban tidak ditemukan. Tombol salin yang ada:");
    for t in cari(auto, gpt, ControlType::Button) {
        let nama = t.get_name().unwrap_or_default();
        if nama.starts_with("Copy") {
            println!("- {nama}");
        }
    }
    Err("Jawaban tidak bisa disalin.".into())
}

// Jendela terminal, dicatat saat program dimulai.
static TERMINAL: AtomicIsize = AtomicIsize::new(0);

// Bawa terminal ke depan supaya jelas bahwa Axon sedang menunggu jawaban.
fn panggil_pengguna() {
    let hwnd = TERMINAL.load(SeqCst);
    if let Ok(terminal) =
        UIAutomation::new().and_then(|a| a.element_from_handle(Handle::from(hwnd)))
    {
        let _ = terminal.set_focus();
    }
    unsafe {
        SetForegroundWindow(hwnd);
        FlashWindow(hwnd, 1);
        MessageBeep(0x20);
    }
}

fn setuju(pertanyaan: &str) -> Hasil<bool> {
    kursor::sembunyikan();
    panggil_pengguna();
    println!("\n>>> AXON MENUNGGU JAWABANMU <<<");
    print!("{pertanyaan} (y/n) ");
    io::stdout().flush()?;
    let mut jawab = String::new();
    io::stdin().read_line(&mut jawab)?;
    Ok(jawab.trim().eq_ignore_ascii_case("y"))
}

fn kolom(auto: &UIAutomation, induk: &UIElement, awalan: &str) -> Hasil<UIElement> {
    cari(auto, induk, ControlType::Edit)
        .into_iter()
        .find(|e| e.get_name().unwrap_or_default().starts_with(awalan))
        .ok_or_else(|| format!("Kolom '{awalan}' tidak ditemukan.").into())
}

// Nama kolom pesan tiap layanan berbeda, jadi dipilih kolom isian yang paling bawah.
// Bilah alamat browser ada di atas, sehingga tidak terpilih.
fn kolom_ai(auto: &UIAutomation, ai: &UIElement) -> Hasil<UIElement> {
    cari(auto, ai, ControlType::Edit)
        .into_iter()
        .filter(|e| !e.is_offscreen().unwrap_or(true) && !e.is_password().unwrap_or(true))
        .max_by_key(|e| {
            e.get_bounding_rectangle()
                .map(|k| k.get_bottom())
                .unwrap_or(0)
        })
        .ok_or_else(|| "Kolom pesan AI tidak ditemukan.".into())
}

// Tahap 1-2: buka chat, lalu salin gambar terakhir.
fn salin_gambar(auto: &UIAutomation, wa: &UIElement, nama: &str) -> Hasil<()> {
    wa.set_focus()?;
    jeda(300);
    if !kolom_pesan(auto, wa, nama) {
        let cari_chat = kolom(auto, wa, "Search")?;
        tekan(&cari_chat, false)?;
        ketik_aman(auto, "WhatsApp", &cari_chat, "{ctrl}a")?;
        cari_chat.send_text(nama, 20)?;
        jeda(1500);
        let chat = cari(auto, wa, ControlType::DataItem)
            .into_iter()
            .find(|e| {
                e.get_name()
                    .unwrap_or_default()
                    .to_lowercase()
                    .contains(nama)
            })
            .ok_or("Chat tidak ditemukan.")?;
        tekan(&chat, false)?;
        jeda(1000);
        if !kolom_pesan(auto, wa, nama) {
            return Err("Chat yang terbuka tidak cocok dengan nama itu.".into());
        }
    }

    let gambar = cari(auto, wa, ControlType::Button)
        .into_iter()
        .filter(|e| e.get_name().unwrap_or_default() == "Open picture")
        .last()
        .ok_or("Tidak ada gambar di chat ini.")?;
    kosongkan_clipboard();
    tekan(&gambar, true)?;
    jeda(600);
    let salin = cari(auto, wa, ControlType::MenuItem)
        .into_iter()
        .find(|e| e.get_name().unwrap_or_default().starts_with("Copy"))
        .ok_or("Menu Copy tidak ditemukan.")?;
    tekan(&salin, false)?;
    jeda(600);
    // 8 = CF_DIB, format gambar di clipboard.
    if unsafe { IsClipboardFormatAvailable(8) } == 0 {
        return Err("Gambar tidak masuk clipboard.".into());
    }
    Ok(())
}

// Jumlah tombol dan gambar; bertambah kalau lampiran sudah menempel.
fn jumlah_elemen(auto: &UIAutomation, gpt: &UIElement) -> usize {
    cari(auto, gpt, ControlType::Button).len() + cari(auto, gpt, ControlType::Image).len()
}

// Tahap 3: chat baru, tempel gambar, pastikan menempel, kirim setelah disetujui.
fn tanya_ai(auto: &UIAutomation, gpt: &UIElement, ai: &str) -> Hasil<bool> {
    gpt.set_focus()?;
    jeda(300);
    // Tidak semua layanan punya tombol ini; kalau tidak ada, pakai obrolan yang terbuka.
    if let Some(baru) = cari(auto, gpt, ControlType::Button)
        .into_iter()
        .chain(cari(auto, gpt, ControlType::Hyperlink))
        .find(|e| e.get_name().unwrap_or_default().starts_with("New chat"))
    {
        tekan(&baru, false)?;
        jeda(1500);
    }

    let tanya = kolom_ai(auto, gpt)?;
    let sebelum = jumlah_elemen(auto, gpt);
    ketik_aman(auto, ai, &tanya, "{ctrl}v")?;
    let mut menempel = false;
    for _ in 0..10 {
        jeda(1000);
        if jumlah_elemen(auto, gpt) > sebelum {
            menempel = true;
            break;
        }
    }
    if !menempel {
        return Err("Gambar tidak menempel di AI itu. Tidak ada yang dikirim.".into());
    }
    jeda(2000); // beri waktu unggahan selesai

    let tanya = kolom_ai(auto, gpt)?;
    tanya.set_focus()?;
    if !di_depan(auto, ai) {
        return Err("Jendela AI tidak di depan. Tidak ada yang dikirim.".into());
    }
    tanya.send_text("Jawab soal di gambar ini dengan singkat dan jelas.", 10)?;

    if !setuju(&format!("Cek {ai}: gambarnya ada? Kirim?"))? {
        return Ok(false);
    }
    gpt.set_focus()?;
    let tanya = kolom_ai(auto, gpt)?;
    ketik_aman(auto, ai, &tanya, "{enter}")?;
    Ok(true)
}

// "<nama chat> [pakai <ai>] [simpan <folder>]"
pub fn jalankan(perintah: &str) -> Hasil<()> {
    let (perintah, folder) = match perintah.split_once(" simpan ") {
        Some((p, f)) => (p, Some(f.trim().trim_matches('"'))),
        None => (perintah, None),
    };
    let (nama, ai) = perintah
        .split_once(" pakai ")
        .unwrap_or((perintah, "chatgpt"));
    let nama = nama.trim().to_lowercase();
    let ai = ai.trim();
    // Diperiksa di awal, supaya tidak gagal setelah jawabannya jadi.
    if let Some(f) = folder {
        if !std::path::Path::new(f).is_dir() {
            return Err(format!("Folder tidak ditemukan: {f}").into());
        }
    }
    // Saat Enter baru ditekan, jendela terdepan adalah terminal ini.
    TERMINAL.store(unsafe { GetForegroundWindow() }, SeqCst);
    let auto = UIAutomation::new()?;
    kursor::pikir();
    let wa = jendela(&auto, "WhatsApp")?;
    let gpt = jendela(&auto, ai)?;

    println!("1. Mengambil gambar dari chat '{nama}'...");
    kursor::pikir();
    salin_gambar(&auto, &wa, &nama)?;

    println!("2. Menempel ke {ai}...");
    kursor::pikir();
    if !tanya_ai(&auto, &gpt, ai)? {
        println!("Dibatalkan.");
        return Ok(());
    }

    println!("3. Menunggu jawaban...");
    kursor::pikir();
    jeda(3000);
    let salin = tombol_salin(&auto, &gpt)?;
    kosongkan_clipboard();
    tekan(&salin, false)?;
    jeda(500);
    let jawaban = teks_clipboard().ok_or("Jawaban tidak masuk clipboard.")?;

    if let Some(f) = folder {
        println!("\n--- Jawaban ---\n{jawaban}\n---------------");
        if !setuju(&format!("Simpan ke '{f}'?"))? {
            println!("Tidak disimpan.");
            return Ok(());
        }
        let detik = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_secs();
        // Nama berbeda tiap kali, jadi file lama tidak tertimpa.
        let jalur = std::path::Path::new(f).join(format!("jawaban-{detik}.txt"));
        std::fs::write(&jalur, &jawaban)?;
        println!("Disimpan: {}", jalur.display());
        return Ok(());
    }

    println!("4. Menempel ke WhatsApp...");
    wa.set_focus()?;
    jeda(300);
    if !kolom_pesan(&auto, &wa, &nama) {
        return Err("Chat yang terbuka bukan tujuan.".into());
    }
    let pesan = kolom(&auto, &wa, "Type a message to")?;
    ketik_aman(&auto, "WhatsApp", &pesan, "{ctrl}v")?;

    println!("\n--- Jawaban ---\n{jawaban}\n---------------");
    if !setuju(&format!("Kirim ke '{nama}'?"))? {
        println!("Tidak dikirim. Teksnya masih di kolom pesan.");
        return Ok(());
    }
    // Cek penerima sekali lagi tepat sebelum mengirim.
    if pesan.get_name()?.to_lowercase() != format!("type a message to {nama}") {
        return Err("Chat sudah berganti. Tidak dikirim.".into());
    }
    wa.set_focus()?;
    ketik_aman(&auto, "WhatsApp", &pesan, "{enter}")?;
    println!("Terkirim.");
    Ok(())
}
