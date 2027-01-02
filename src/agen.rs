//! Loop agen: petunjuk untuk model, sesi, dan pelaksanaan tiap aksi.

use crate::{berkas, kursor};
use crate::{
    jalur_cepat::*, jendela::*, layanan::*, layar::*, mata::*, model::*, notepad::*, office::*,
    petunjuk::*, sistem::*, terminal::*, tutup::*, word::*, Hasil,
};
use serde_json::{json, Value};
use std::{
    io,
    io::Write,
    thread,
    time::{Duration, Instant},
};
use uiautomation::patterns::{
    UIExpandCollapsePattern, UIInvokePattern, UISelectionItemPattern, UITogglePattern,
    UIWindowPattern,
};
use uiautomation::types::{Handle, WindowVisualState};
use uiautomation::{UIAutomation, UIElement};

pub(crate) const MAKS_LANGKAH: usize = 25;

// Yang diingat selama program berjalan.
#[derive(Default)]
pub(crate) struct Sesi {
    pub(crate) terminal: isize, // jendela tempat perintah diketik
    pub(crate) obrolan: Vec<String>,
    pub(crate) sasaran: Option<String>, // judul jendela yang harus ditaruh di kiri
    pub(crate) susunan: Option<(String, Vec<String>)>, // split terakhir: bentuk dan jendelanya
    pub(crate) membuka: bool,           // ada aplikasi atau folder yang baru dibuka
    pub(crate) atur_sendiri: bool,      // pengguna sedang mengatur jendela sendiri
    pub(crate) profil: Option<String>,  // folder profil Chrome yang terakhir dipilih
    pub(crate) laporan: String,         // laporan "selesai" terakhir
}

// Kursor ungu meluncur ke tengah elemen sebelum aksi dijalankan.
pub(crate) fn tunjuk(elemen: &UIElement) {
    if let Ok(k) = elemen.get_bounding_rectangle() {
        kursor::gerak(
            (k.get_left() + k.get_right()) / 2,
            (k.get_top() + k.get_bottom()) / 2,
        );
        kursor::klik();
    }
}

pub(crate) fn kerjakan(tugas: &str, sesi: &mut Sesi) -> Hasil<()> {
    izinkan_dari_tugas(tugas);
    sesi.laporan.clear();
    let auto = UIAutomation::new()?;
    let walker = auto.get_control_view_walker()?;
    // Dicatat saat perintah diketik. Di tengah rencana, yang terdepan sudah aplikasi lain.
    let terminal = auto.element_from_handle(Handle::from(sesi.terminal))?;
    let mut jendela: Option<UIElement> = None;
    let mut sudah_dibuka: Vec<String> = Vec::new();
    let mut riwayat: Vec<String> = Vec::new();
    // Percakapan dengan model selama tugas ini, dan hasil aksi yang belum dikirim.
    let mut giliran: Vec<Value> = Vec::new();
    let mut hasil_lalu = format!("Tugas: {tugas}");

    let mut gagal = 0;
    let mut sebelumnya: Vec<String> = Vec::new();
    let mut jepretan: Option<Foto> = None;
    let mut diperiksa = false;
    let mut ditolak = false;

    for langkah in 1..=MAKS_LANGKAH {
        let mut elemen = Vec::new();
        if let Some(j) = &jendela {
            if boleh_dibaca(j, &terminal) {
                kumpulkan(&walker, j, &mut elemen);
            }
        }
        let daftar: Vec<String> = elemen
            .iter()
            .enumerate()
            .map(|(i, (_, label))| format!("[{}] {label}", i + 1))
            .collect();
        let sekarang: Vec<String> = elemen.iter().map(|(_, label)| label.clone()).collect();
        let beda = if riwayat.is_empty() || sebelumnya.is_empty() {
            "-".to_string()
        } else {
            perubahan(&sebelumnya, &sekarang)
        };
        sebelumnya = sekarang;
        // Gambar hanya berlaku untuk satu giliran.
        let gambar = jepretan.take();
        let pesan = format!(
            "Obrolan sebelumnya:\n{}\nKondisi: {}\nTugas: {tugas}\nSudah dilakukan:\n{}\nPerubahan layar:\n{beda}\nElemen:\n{}",
            sesi.obrolan.join("\n"),
            kondisi(&auto),
            riwayat.join("\n"),
            daftar.join("\n")
        );

        // Langkah pertama boleh lewat jalur cepat; sisanya ditentukan model.
        let cepat = if langkah == 1 {
            jalur_susunan(tugas, &sesi.susunan).or_else(|| jalur_cepat(tugas))
        } else {
            None
        };
        let lewat_kode = cepat.is_some();
        let mulai_model = Instant::now();
        let mut aksi = match cepat {
            Some(aksi) => aksi,
            None => {
                kursor::pikir();
                // Model kadang salah menulis JSON; minta sekali lagi sebelum menyerah.
                let data = gambar.as_ref().map(|f| f.data.as_str());
                match tanya_model_riwayat(PETUNJUK, &giliran, &pesan, data) {
                    Ok(aksi) => aksi,
                    Err(e) => {
                        println!("Jawaban model rusak, mencoba lagi... ({e})");
                        tanya_model_riwayat(PETUNJUK, &giliran, &pesan, data)?
                    }
                }
            }
        };
        let lama_model = mulai_model.elapsed().as_millis();
        // Disimpan ringkas (tanpa daftar elemen) supaya token tidak membengkak.
        giliran.push(json!({ "role": "user", "content": hasil_lalu.clone() }));
        giliran.push(json!({ "role": "assistant", "content": aksi.to_string() }));
        if giliran.len() > 24 {
            giliran.drain(..2);
        }
        let mut keluaran = String::from("berhasil dijalankan");
        // Klik berdasarkan nama diterjemahkan ke nomor pada daftar saat ini.
        if matches!(aksi["aksi"].as_str(), Some("klik" | "klik_urut")) {
            let cari = |n: &Value| json!(nomor_dari_nama(&sebelumnya, n.as_str().unwrap_or("")));
            let nomor = match &aksi["nama"] {
                Value::Array(a) => Some(Value::Array(a.iter().map(cari).collect())),
                n @ Value::String(_) => Some(cari(n)),
                _ => None,
            };
            if let Some(nomor) = nomor {
                aksi["nomor"] = nomor;
            }
        }
        // Nomor elemen bisa bergeser, jadi nama elemennya ikut dicatat.
        let nama_elemen = |n: &Value| {
            let i = (n.as_u64()? as usize).checked_sub(1)?;
            elemen.get(i).map(|(_, label)| label.clone())
        };
        let target = match &aksi["nomor"] {
            Value::Array(a) => Some(json!(a.iter().filter_map(nama_elemen).collect::<Vec<_>>())),
            n => nama_elemen(n).map(Value::String),
        };
        if let Some(target) = target {
            aksi["target"] = target;
        }
        println!("Langkah {langkah}: {aksi}");
        catat(&format!("LANGKAH {langkah}: {aksi}"));
        let pilih = || {
            let nomor = aksi["nomor"].as_u64().unwrap_or(0) as usize;
            nomor.checked_sub(1).and_then(|i| elemen.get(i))
        };

        let teks_aksi = aksi.to_string();
        if matches!(aksi["aksi"].as_str(), Some("klik" | "klik_urut"))
            && riwayat
                .iter()
                .rev()
                .take(2)
                .filter(|r| **r == teks_aksi)
                .count()
                == 2
        {
            return Err("Klik yang sama berulang tiga kali, berhenti.".into());
        }

        // true berarti tugas selesai atau dibatalkan.
        let mulai_aksi = Instant::now();
        let hasil: Hasil<bool> = (|| {
            // Aksi yang sama persis tidak dijalankan dua kali; model diberi tahu.
            if matches!(
                aksi["aksi"].as_str(),
                Some(
                    "cari"
                        | "split"
                        | "susun"
                        | "berkas"
                        | "tanya"
                        | "tulis_word"
                        | "simpan_word"
                        | "gambar_word"
                        | "buka_banyak"
                        | "tutup_semua"
                        | "tutup_banyak"
                )
            ) && riwayat.contains(&aksi.to_string())
            {
                return Err("Aksi itu sudah berhasil dijalankan. Lanjutkan ke langkah berikutnya atau \"selesai\".".into());
            }
            sesi.membuka |= matches!(
                aksi["aksi"].as_str(),
                Some("buka" | "cari" | "berkas" | "tulis_word" | "tanya")
            );
            sesi.atur_sendiri |= matches!(
                aksi["perintah"].as_str(),
                Some("kiri" | "kanan" | "maximize" | "minimize" | "normal")
            );
            sesi.atur_sendiri |= matches!(
                aksi["aksi"].as_str(),
                Some("split" | "susun" | "tutup_semua" | "tutup_banyak" | "buka_banyak")
            );
            match aksi["aksi"].as_str() {
                Some("buka_banyak") => {
                    // Semua dibuka dulu, layar ditata sekali di akhir.
                    let mut terakhir = None;
                    let mut gagal_buka = Vec::new();
                    for app in aksi["app"].as_array().into_iter().flatten() {
                        let app = app.as_str().unwrap_or("");
                        println!("Membuka {app}...");
                        let dibuka =
                            if matches!(app, "notepad" | "kalkulator" | "explorer" | "chrome") {
                                buka(&auto, app)
                            } else {
                                buka_terpasang(&auto, app)
                            };
                        match dibuka {
                            Ok(j) => terakhir = Some(j),
                            Err(e) => gagal_buka.push(format!("{app}: {e}")),
                        }
                    }
                    if let Some(j) = terakhir {
                        bawa_ke_depan(&j);
                        atur_dulu(&terminal, None);
                    }
                    if !gagal_buka.is_empty() {
                        println!("Gagal dibuka: {}", gagal_buka.join("; "));
                        catat(&format!("GAGAL: {}", gagal_buka.join("; ")));
                        keluaran = format!("sebagian gagal dibuka: {}", gagal_buka.join("; "));
                    }
                    sesi.obrolan
                        .push(format!("Pengguna: {tugas}\nAxon: {aksi}"));
                }
                Some("buka") => {
                    let app = aksi["app"].as_str().unwrap_or("");
                    if sudah_dibuka.iter().any(|a| a == app) {
                        return Err(format!(
                            "{app} sudah dibuka, lanjut ke \"ketik\", \"klik\", atau \"selesai\"."
                        )
                        .into());
                    }
                    if !matches!(app, "notepad" | "kalkulator" | "explorer" | "chrome") {
                        let dibuka = buka_terpasang(&auto, app)?;
                        atur_dulu(&terminal, None);
                        dibuka.set_focus()?;
                        sudah_dibuka.push(app.to_string());
                        jendela = Some(dibuka);
                        return Ok(false);
                    }
                    let dibuka = buka(&auto, app)?;
                    dibuka.set_focus()?;
                    atur_dulu(&terminal, None);
                    dibuka.set_focus()?;
                    sudah_dibuka.push(app.to_string());
                    jendela = Some(dibuka);
                }
                Some("cari") => {
                    cari_di_chrome(
                        aksi["kata"].as_str().unwrap_or(""),
                        aksi["akun"].as_str().unwrap_or(""),
                        &mut sesi.profil,
                    )?;
                    atur_dulu(&terminal, None);
                    jendela = None;
                }
                Some("split") => {
                    let kiri = aksi["kiri"].as_str().unwrap_or("");
                    let kanan = aksi["kanan"].as_str().unwrap_or("");
                    if kiri.eq_ignore_ascii_case(kanan) {
                        return Err("Split butuh dua jendela yang berbeda.".into());
                    }
                    let jendela_kiri = jendela_untuk(&auto, &terminal, kiri)?;
                    let jendela_kanan = jendela_untuk(&auto, &terminal, kanan)?;
                    posisikan(&jendela_kiri, "kiri")?;
                    posisikan(&jendela_kanan, "kanan")?;
                    sesi.susunan = Some(("2sama".into(), vec![kiri.into(), kanan.into()]));
                    sesi.obrolan
                        .push(format!("Pengguna: {tugas}\nAxon: split {kiri} dan {kanan}"));
                }
                Some("lihat") => {
                    let app = aksi["app"].as_str().unwrap_or("").to_lowercase();
                    let target = if matches!(app.as_str(), "notepad" | "kalkulator") {
                        temukan(&auto, &app)?
                    } else {
                        cari_judul(&auto, &app)?
                    };
                    if !boleh_dibaca(&target, &terminal) {
                        return Err("Isi jendela itu dikecualikan, tidak dibaca.".into());
                    }
                    if let Ok(pola) = target.get_pattern::<UIWindowPattern>() {
                        if matches!(
                            pola.get_window_visual_state(),
                            Ok(WindowVisualState::Minimized)
                        ) {
                            pola.set_window_visual_state(WindowVisualState::Normal)?;
                        }
                    }
                    target.set_focus()?;
                    jendela = Some(target);
                }
                Some("tutup_semua") => {
                    let daftar = |kunci: &str| -> Vec<String> {
                        aksi[kunci]
                            .as_array()
                            .map(|a| {
                                a.iter()
                                    .filter_map(|x| x.as_str().map(String::from))
                                    .collect()
                            })
                            .unwrap_or_default()
                    };
                    let (kecuali, mut hanya) = (daftar("kecuali"), daftar("hanya"));
                    // Pengaman: "tutup semua word" tidak boleh menutup aplikasi lain.
                    if hanya.is_empty() && kecuali.is_empty() {
                        hanya = aplikasi_disebut(tugas);
                    }
                    let aturan = aturan_dari_tugas(tugas);
                    tutup_semua(&auto, &terminal, &kecuali, &hanya, aturan)?;
                }
                Some("berkas") => {
                    let diminta = ["buat", "bikin", "baut"]
                        .iter()
                        .any(|k| tugas.to_lowercase().contains(k));
                    // Tidak diminta? Minta izin dulu, bukan langsung ditolak.
                    if aksi["op"] == "buat_folder" && !diminta {
                        print!(
                            "Buat folder '{}'? (y/n) ",
                            aksi["nama"].as_str().unwrap_or("")
                        );
                        io::stdout().flush()?;
                        let mut jawab = String::new();
                        io::stdin().read_line(&mut jawab)?;
                        if !jawab.trim().eq_ignore_ascii_case("y") {
                            println!("Dibatalkan.");
                            sesi.laporan = "GAGAL: dibatalkan pengguna".into();
                            return Ok(true);
                        }
                    }
                    let hasil = berkas::jalankan(&aksi)?;
                    riwayat.push(format!("Hasil: {hasil}"));
                    keluaran = hasil.to_string();
                    if aksi["op"] == "buka_vscode" {
                        sesi.sasaran = hasil.rsplit('\\').next().map(String::from);
                    }
                    if matches!(
                        aksi["op"].as_str(),
                        Some("buka" | "buka_folder" | "buka_vscode")
                    ) {
                        atur_dulu(&terminal, sesi.sasaran.as_deref());
                    }
                    let catatan =
                        format!("Pengguna: {tugas}\nAxon menjalankan: {aksi}\nHasil: {hasil}");
                    sesi.obrolan.push(catatan);
                    if sesi.obrolan.len() > 6 {
                        sesi.obrolan.remove(0);
                    }
                }
                Some("tanya") => {
                    let teks = aksi["teks"].as_str().unwrap_or("");
                    tanya_layanan(aksi["layanan"].as_str().unwrap_or(""), teks)?;
                }
                Some(
                    "tombol_word" | "simpan_word" | "atur_word" | "gambar_word" | "tulis_word",
                ) => {
                    aksi_word(&auto, &terminal, &aksi, tugas, sesi)?;
                    // Gagal menyimpan: berhenti, jangan dicoba manual.
                    if sesi.laporan.starts_with("GAGAL") {
                        return Ok(true);
                    }
                }
                Some("tutup_banyak") => {
                    tutup_banyak(&auto, aksi["setelah"].as_str().unwrap_or(""))?;
                }
                Some("pindah_tab") => {
                    pindah_tab(&auto, aksi["nama"].as_str().unwrap_or(""))?;
                    jendela = None;
                }
                Some("susun") => {
                    let (tata_letak, jumlah) = tata_letak(aksi["jenis"].as_str().unwrap_or(""))?;
                    let nama: Vec<&str> = aksi["jendela"]
                        .as_array()
                        .map(|a| a.iter().filter_map(|x| x.as_str()).collect())
                        .unwrap_or_default();
                    if nama.len() != jumlah {
                        return Err(format!("Susunan ini butuh {jumlah} jendela.").into());
                    }
                    // Buka semuanya dulu, baru disusun.
                    let mut semua = Vec::new();
                    for n in nama {
                        semua.push(jendela_untuk(&auto, &terminal, n)?);
                    }
                    for (i, j) in semua.iter().enumerate() {
                        snap(j, tata_letak, i + 1)?;
                    }
                    let jenis = aksi["jenis"].as_str().unwrap_or("").to_string();
                    let nama: Vec<String> = aksi["jendela"]
                        .as_array()
                        .map(|a| {
                            a.iter()
                                .filter_map(|x| x.as_str().map(String::from))
                                .collect()
                        })
                        .unwrap_or_default();
                    sesi.obrolan.push(format!(
                        "Pengguna: {tugas}\nAxon: susun {jenis}: {}",
                        nama.join(", ")
                    ));
                    sesi.susunan = Some((jenis, nama));
                }
                Some("terminal") => {
                    let Some(teks) = jalankan_terminal(
                        aksi["perintah"].as_str().unwrap_or(""),
                        aksi["folder"].as_str().unwrap_or(""),
                    )?
                    else {
                        println!("Dibatalkan.");
                        sesi.laporan = "GAGAL: dibatalkan pengguna".into();
                        return Ok(true);
                    };
                    println!("{teks}");
                    keluaran = teks;
                }
                Some("panduan") => {
                    keluaran = panduan(aksi["app"].as_str().unwrap_or(""))?;
                }
                Some("office") => {
                    let Some(teks) = jalankan_office(
                        aksi["app"].as_str().unwrap_or(""),
                        aksi["skrip"].as_str().unwrap_or(""),
                    )?
                    else {
                        println!("Dibatalkan.");
                        sesi.laporan = "GAGAL: dibatalkan pengguna".into();
                        return Ok(true);
                    };
                    println!("{teks}");
                    keluaran = teks;
                }
                Some("jendela") => {
                    let app = aksi["app"].as_str().unwrap_or("");
                    atur_jendela(
                        &auto,
                        &terminal,
                        app,
                        aksi["perintah"].as_str().unwrap_or(""),
                        aturan_dari_tugas(tugas),
                    )?;
                }
                Some("klik" | "klik_urut") => {
                    let semua = match &aksi["nomor"] {
                        Value::Array(a) => a.clone(),
                        n => vec![n.clone()],
                    };
                    // Semua nomor diperiksa dulu, supaya tidak berhenti di tengah urutan.
                    let mut urutan = Vec::new();
                    for n in &semua {
                        let i = (n.as_u64().unwrap_or(0) as usize).checked_sub(1);
                        urutan.push(
                            i.and_then(|i| elemen.get(i))
                                .ok_or(
                                    "Elemen tidak ada, atau namanya dipakai lebih dari satu. Pakai \"nomor\".",
                                )?,
                        );
                    }
                    if urutan.is_empty() {
                        return Err("Nomor elemen tidak ada.".into());
                    }
                    for (target, label) in urutan {
                        if !klik_elemen(jendela.as_ref(), target, label)? {
                            println!("Dibatalkan.");
                            sesi.laporan = "GAGAL: dibatalkan pengguna".into();
                            return Ok(true);
                        }
                        thread::sleep(Duration::from_millis(100));
                    }
                }
                Some("foto") => {
                    let j = jendela.as_ref().ok_or("Belum ada jendela yang dilihat.")?;
                    if !boleh_dibaca(j, &terminal) {
                        return Err("Jendela itu dikecualikan.".into());
                    }
                    jepretan = Some(foto(j)?);
                }
                Some("klik_titik" | "klik_kanan" | "seret" | "gulir") => {
                    let j = jendela.as_ref().ok_or("Belum ada jendela yang dilihat.")?;
                    if !boleh_dibaca(j, &terminal) {
                        return Err("Jendela itu dikecualikan.".into());
                    }
                    if !mouse(j, &aksi, &elemen, gambar.as_ref())? {
                        println!("Dibatalkan.");
                        sesi.laporan = "GAGAL: dibatalkan pengguna".into();
                        return Ok(true);
                    }
                    if gambar.is_some() {
                        thread::sleep(Duration::from_millis(500));
                        jepretan = Some(foto(j)?);
                    }
                }
                Some("ketik") => {
                    let teks = aksi["teks"].as_str().unwrap_or("");
                    // Di banyak aplikasi, Enter berarti mengirim.
                    let catatan_biasa = jendela
                        .as_ref()
                        .and_then(|j| j.get_name().ok())
                        .is_some_and(|n| n.contains("Notepad"));
                    let bertabel = !catatan_biasa && teks.contains(['\t', '\n']);
                    if let Some((target, _)) = pilih().filter(|_| !bertabel) {
                        tunjuk(target);
                        for (i, baris) in teks.lines().enumerate() {
                            if i > 0 {
                                target.send_keys(
                                    jendela.as_ref().map_or("{shift}{enter}", baris_baru),
                                    10,
                                )?;
                            }
                            target.send_text(baris, 5)?;
                        }
                    } else {
                        let j = jendela.as_ref().ok_or("Belum ada jendela yang dilihat.")?;
                        if !boleh_dibaca(j, &terminal) {
                            return Err("Jendela itu dikecualikan.".into());
                        }
                        if let Some((target, _)) = pilih() {
                            tunjuk(target);
                            target.click()?;
                        }
                        ketik_di_kursor(j, teks)?;
                    }
                }
                Some("tombol") => {
                    let j = jendela.as_ref().ok_or("Belum ada jendela yang dilihat.")?;
                    if !boleh_dibaca(j, &terminal) {
                        return Err("Jendela itu dikecualikan.".into());
                    }
                    if !tekan(j, aksi["tombol"].as_str().unwrap_or(""))? {
                        println!("Dibatalkan.");
                        sesi.laporan = "GAGAL: dibatalkan pengguna".into();
                        return Ok(true);
                    }
                }
                Some("selesai") => {
                    // Perintah yang meminta aksi tidak boleh selesai tanpa aksi. Ditolak sekali.
                    let belum_beraksi = riwayat.iter().all(|r| r.contains("-> GAGAL"));
                    if belum_beraksi && !ditolak && minta_aksi(tugas) {
                        ditolak = true;
                        return Err("Belum ada aksi yang dijalankan. Jalankan dulu aksinya, jangan langsung \"selesai\".".into());
                    }
                    // Sebelum percaya "selesai", suruh model memeriksa gambar hasilnya sekali.
                    let mengubah = riwayat.iter().any(|r| {
                        ["klik", "ketik", "seret", "tombol"]
                            .iter()
                            .any(|a| r.contains(&format!("\"aksi\":\"{a}")))
                    });
                    if mengubah && !diperiksa {
                        diperiksa = true;
                        if let Some(j) = jendela.as_ref().filter(|j| boleh_dibaca(j, &terminal)) {
                            jepretan = Some(foto(j)?);
                            riwayat.push(
                                "PERIKSA: cocokkan gambar ini dengan tugas. Kalau belum beres, lanjutkan aksinya. Kalau sudah, baru \"selesai\"."
                                    .into(),
                            );
                            return Ok(false);
                        }
                    }
                    sesi.laporan = aksi["teks"].as_str().unwrap_or("").to_string();
                    // Penanda dari kode, supaya klaim model tidak disangka kenyataan.
                    if belum_beraksi {
                        println!("(tidak ada aksi yang dijalankan)");
                    }
                    let laporan = aksi["teks"].as_str().unwrap_or("Selesai.");
                    println!("{laporan}");
                    // Baris khusus untuk panel: jawaban utuh dalam satu baris, untuk disuarakan.
                    if std::env::var_os("AXON_PANEL").is_some() {
                        println!("UCAP {}", laporan.replace(['\r', '\n'], " "));
                    }
                    sesi.obrolan
                        .push(format!("Pengguna: {tugas}\nAxon: {laporan}"));
                    if sesi.obrolan.len() > 6 {
                        sesi.obrolan.remove(0);
                    }
                    return Ok(true);
                }
                _ => return Err("Aksi tidak dikenal.".into()),
            }
            Ok(false)
        })();
        catat(&format!(
            "WAKTU {langkah}: model {lama_model} ms, aksi {} ms",
            mulai_aksi.elapsed().as_millis()
        ));
        match hasil {
            Ok(true) => {
                // Aksi yang langsung mengakhiri tugas (menulis Word, menutup, menata) juga
                // harus melapor. Tanpa laporan, mode "tujuan" menganggapnya gagal lalu mengulang.
                if sesi.laporan.is_empty() {
                    sesi.laporan = format!("selesai: {}", aksi["aksi"].as_str().unwrap_or(""));
                }
                return Ok(());
            }
            // Perintah cepat yang berhasil langsung selesai, tanpa memanggil model.
            Ok(false) if lewat_kode => {
                println!("Selesai.");
                sesi.obrolan
                    .push(format!("Pengguna: {tugas}\nAxon: selesai"));
                sesi.laporan = "selesai".into();
                return Ok(());
            }
            Ok(false) => {
                gagal = 0;
                riwayat.push(aksi.to_string());
                hasil_lalu = format!("Hasil aksi: {keluaran}");
            }
            Err(e) => {
                gagal += 1;
                println!("Gagal: {e}");
                // Pencarian folder sudah mencakup salah ketik; model hanya akan menebak.
                if lewat_kode && aksi["op"] == "buka_folder" {
                    catat(&format!("GAGAL: {e}"));
                    return Ok(());
                }
                catat(&format!("GAGAL: {e}"));
                if gagal >= 3 {
                    return Err("Tiga kali gagal berturut-turut, berhenti.".into());
                }
                riwayat.push(format!("{aksi} -> GAGAL: {e}"));
                hasil_lalu = format!("Hasil aksi: GAGAL: {e}");
            }
        }
        thread::sleep(Duration::from_millis(500));
    }
    println!("Berhenti: sudah {MAKS_LANGKAH} langkah.");
    Ok(())
}

// Satu klik, dengan konfirmasi kalau berisiko. false berarti pengguna menolak.
fn klik_elemen(jendela: Option<&UIElement>, target: &UIElement, label: &str) -> Hasil<bool> {
    // Membuka item di Explorer bisa menjalankan program, walau ekstensinya tersembunyi.
    let di_explorer = jendela
        .and_then(|j| j.get_classname().ok())
        .is_some_and(|c| c == "CabinetWClass");
    let boleh = if di_explorer && label.starts_with("ListItem") {
        tanya_ya(&format!("buka {label}"))?
    } else {
        setuju(label)?
    };
    if !boleh {
        return Ok(false);
    }
    tunjuk(target);
    if let Ok(p) = target.get_pattern::<UIInvokePattern>() {
        p.invoke()?;
    } else if let Ok(p) = target.get_pattern::<UISelectionItemPattern>() {
        p.select()?;
    } else if let Ok(p) = target.get_pattern::<UITogglePattern>() {
        p.toggle()?;
    } else if let Ok(p) = target.get_pattern::<UIExpandCollapsePattern>() {
        p.expand()?;
    } else {
        target.click()?; // jalan terakhir: memakai mouse asli
    }
    Ok(true)
}

// Semua aksi Word.
fn aksi_word(
    auto: &UIAutomation,
    terminal: &UIElement,
    aksi: &Value,
    tugas: &str,
    sesi: &mut Sesi,
) -> Hasil<()> {
    match aksi["aksi"].as_str() {
        Some("tombol_word") => tombol_word(auto, aksi["nama"].as_str().unwrap_or(""))?,
        Some("simpan_word") => {
            let semua = aksi["semua"].as_bool().unwrap_or(false) || minta_semua(tugas);
            // Kalau gagal, berhenti di sini. Menyimpan manual lewat klik mudah menghasilkan
            // file ganda atau folder yang salah.
            let pesan = match simpan_word(
                aksi["folder"].as_str().unwrap_or(""),
                aksi["nama"].as_str().unwrap_or(""),
                semua,
            ) {
                Ok(jalur) => format!("Disimpan:\n{jalur}"),
                Err(e) => {
                    catat(&format!("GAGAL: {e}"));
                    format!("Gagal menyimpan: {e}")
                }
            };
            println!("{pesan}");
            sesi.laporan = if pesan.starts_with("Gagal") {
                format!("GAGAL: {pesan}")
            } else {
                pesan.clone()
            };
            sesi.obrolan
                .push(format!("Pengguna: {tugas}\nAxon: {pesan}"));
        }
        Some("atur_word") => {
            jalankan_word(SKRIP_ATUR, aksi)?;
            println!("Pengaturan dokumen diterapkan (Ctrl+Z di Word untuk membatalkan).");
        }
        Some("gambar_word") => {
            let mut data = aksi.clone();
            data["jalur"] = json!(cari_gambar(aksi["file"].as_str().unwrap_or(""))?);
            jalankan_word(SKRIP_GAMBAR, &data)?;
            println!("Gambar dimasukkan.");
        }
        Some("tulis_word") => {
            // Isi panjang diminta terpisah sebagai teks biasa, bukan JSON.
            println!("Menyusun isi dokumen...");
            kursor::pikir();
            let topik = aksi["topik"].as_str().unwrap_or(tugas);
            let isi = tanya_model(PETUNJUK_DOKUMEN, topik, None)?;
            tulis_word(auto, terminal, isi["teks"].as_str().unwrap_or(""))?;
            println!("Sudah ditulis di dokumen Word baru.");
            sesi.obrolan
                .push(format!("Pengguna: {tugas}\nAxon: sudah ditulis di Word"));
        }
        _ => return Err("Aksi Word tidak dikenal.".into()),
    }
    Ok(())
}

// Apakah perintah pengguna meminta sesuatu dikerjakan, bukan sekadar bertanya.
fn minta_aksi(tugas: &str) -> bool {
    const KATA_KERJA: [&str; 12] = [
        "buka", "tulis", "ketik", "buat", "buatkan", "bikin", "simpan", "tutup", "hapus", "pindah",
        "klik", "cari",
    ];
    tugas
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .any(|kata| KATA_KERJA.contains(&kata))
}

// Label berbentuk `Button "Nama" ...`. Hasilnya 0 kalau tidak ada atau lebih dari satu.
fn nomor_dari_nama(label: &[String], nama: &str) -> usize {
    let dicari = format!("\"{}\"", nama.to_lowercase());
    let mut cocok = label.iter().enumerate().filter(|(_, l)| {
        l.split_once(' ').is_some_and(|(jenis, sisa)| {
            jenis != "Text" && sisa.to_lowercase().starts_with(&dicari)
        })
    });
    match (cocok.next(), cocok.next()) {
        (Some((i, _)), None) => i + 1,
        _ => 0,
    }
}

// Nama aplikasi yang disebut di perintah.
fn aplikasi_disebut(tugas: &str) -> Vec<String> {
    let kecil = tugas.to_lowercase();
    let kata: Vec<&str> = kecil.split(|c: char| !c.is_alphanumeric()).collect();
    [
        "word",
        "excel",
        "powerpoint",
        "notepad",
        "chrome",
        "explorer",
        "kalkulator",
    ]
    .into_iter()
    .filter(|a| kata.contains(a))
    .map(String::from)
    .collect()
}

// "simpan kedua file itu" atau "simpan semuanya". "file yang kedua" berarti satu saja.
fn minta_semua(tugas: &str) -> bool {
    let kecil = tugas.to_lowercase();
    let kata: Vec<&str> = kecil.split(|c: char| !c.is_alphanumeric()).collect();
    kata.iter().enumerate().any(|(i, k)| {
        k.starts_with("semua")
            || k.starts_with("kedua")
                && !matches!(
                    i.checked_sub(1).map(|j| kata[j]),
                    Some("yang" | "file" | "dokumen" | "word")
                )
    })
}
