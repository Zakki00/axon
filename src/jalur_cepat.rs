//! Perintah yang dikenali kode tanpa bertanya ke model.

use serde_json::{json, Value};

// Perintah sederhana dikenali langsung oleh kode, tanpa bertanya ke model.
// Kalau ragu sedikit saja, kembalikan None supaya model yang memahaminya.
pub(crate) fn jalur_cepat(tugas: &str) -> Option<Value> {
    let kecil = tugas.to_lowercase();
    let mut kata: Vec<&str> = kecil.split_whitespace().collect();
    while matches!(
        kata.first(),
        Some(&("oke" | "ok" | "tolong" | "coba" | "coab" | "cob" | "cba" | "axon" | "kamu"))
    ) {
        kata.remove(0);
    }
    while matches!(kata.last(), Some(&("dong" | "ya" | "deh"))) {
        kata.pop();
    }
    let kalimat = kata.join(" ");

    // "buka kalkulator buka notepad, word dan excel": beberapa aplikasi sekaligus.
    if let Some(app) = daftar_buka(&kalimat) {
        return Some(json!({ "aksi": "buka_banyak", "app": app }));
    }

    // "buka [project|folder] X di vscode"
    if let Some(sisa) = kalimat
        .strip_prefix("buka ")
        .or_else(|| kalimat.strip_prefix("buak "))
    {
        for akhir in [" di vscode", " di vs code", " di visual studio code"] {
            if let Some(mut nama) = sisa.strip_suffix(akhir) {
                for awal in ["project ", "projek ", "folder "] {
                    nama = nama.strip_prefix(awal).unwrap_or(nama);
                }
                if nama.split_whitespace().any(|k| matches!(k, "itu" | "ini")) {
                    return None;
                }
                return Some(json!({ "aksi": "berkas", "op": "buka_vscode", "nama": nama }));
            }
        }
    }
    // "buka folder X" atau "cari folder X [dan buka foldernya]"
    if let Some(sisa) = ["buka folder ", "buak folder ", "cari folder "]
        .iter()
        .find_map(|awal| kalimat.strip_prefix(awal))
    {
        // "terus ke folder" sama artinya dengan ">".
        let sisa = sisa
            .replace(" terus ke folder ", " > ")
            .replace(" lalu ke folder ", " > ");
        let mut nama = sisa.split(" dan buka").next().unwrap_or(&sisa).trim();
        // Sebutan drive dibuang; semua drive memang dicari. Kalimat bersyarat ke model.
        if !nama.contains("kalau") {
            nama = nama.split(" di drive ").next().unwrap_or(nama);
            nama = nama.split(" di dive ").next().unwrap_or(nama).trim();
        }
        if (nama.contains('>') || nama.split_whitespace().count() <= 4) && !nama.contains(" di ") {
            return Some(json!({ "aksi": "berkas", "op": "buka_folder", "nama": nama }));
        }
    }
    // "buat folder [bernama] X di [drive|direktori|local disk] Y"
    if let Some(sisa) = kalimat.strip_prefix("buat folder ") {
        let sisa = sisa.strip_prefix("bernama ").unwrap_or(sisa);
        let (nama, lokasi) = sisa.rsplit_once(" di ")?;
        let mut lokasi = lokasi;
        for awalan in ["dalam ", "drive ", "direktori ", "local disk ", "folder "] {
            lokasi = lokasi.strip_prefix(awalan).unwrap_or(lokasi);
        }
        return Some(
            json!({ "aksi": "berkas", "op": "buat_folder", "nama": nama.trim(), "folder": lokasi.trim() }),
        );
    }
    // "split [screen] A dan B"
    if let Some(mut sisa) = kalimat.strip_prefix("split ") {
        // Buang kata "screen" dan salah ketiknya: scren, scnre, scrn.
        if let Some((pertama, lanjut)) = sisa.split_once(' ') {
            if pertama.len() <= 7 && pertama.starts_with("sc") {
                sisa = lanjut;
            }
        }
        let sisa = sisa.replace(" dengan ", " dan ");
        let (kiri, kanan) = sisa.split_once(" dan ")?;
        let nama = |n: &str| {
            let n = n.trim().trim_end_matches(" ini");
            // "termial", "terminl", dan sejenisnya.
            if n.starts_with("term") && n.len() <= 10 {
                "terminal".to_string()
            } else {
                n.to_string()
            }
        };
        let (kiri, kanan) = (nama(kiri), nama(kanan));
        if [&kiri, &kanan]
            .iter()
            .any(|n| n.split_whitespace().count() > 3 || n.contains([',', ':']))
        {
            return None;
        }
        return Some(json!({ "aksi": "split", "kiri": kiri, "kanan": kanan }));
    }
    if let Some(app) = kalimat.strip_prefix("full screen ") {
        return Some(json!({ "aksi": "jendela", "app": app, "perintah": "maximize" }));
    }
    // "tanya [ke|pada] claude|chatgpt|gemini|google <pertanyaan>"
    for awal in [
        "tanyakan pada ",
        "tanyakan ke ",
        "tanya pada ",
        "tanya ke ",
        "tanyakan ",
        "tanya ",
    ] {
        let Some(sisa) = kalimat.strip_prefix(awal) else {
            continue;
        };
        for (sebutan, layanan) in [
            ("claude ", "claude"),
            ("chat gpt ", "chatgpt"),
            ("chatgpt ", "chatgpt"),
            ("gemini ", "gemini"),
            ("google ", "google"),
        ] {
            if let Some(teks) = sisa.strip_prefix(sebutan) {
                return Some(json!({ "aksi": "tanya", "layanan": layanan, "teks": teks }));
            }
        }
    }
    // "tutup semua [aplikasi] [kecuali a, b dan c]"
    if let Some(sisa) = kalimat.strip_prefix("tutup semua") {
        let sisa = sisa.trim();
        let sisa = sisa.strip_prefix("aplikasi").unwrap_or(sisa).trim();
        if sisa.is_empty() {
            return Some(json!({ "aksi": "tutup_semua", "kecuali": [] }));
        }
        let daftar = sisa.strip_prefix("kecuali ")?.replace(" dan ", ",");
        let kecuali: Vec<&str> = daftar
            .split(',')
            .map(str::trim)
            .filter(|n| !n.is_empty() && !matches!(*n, "terminal" | "terminal ini"))
            .collect();
        // Nama yang panjang berarti kalimatnya rumit, serahkan ke model.
        if kecuali.iter().any(|n| n.split_whitespace().count() > 3) {
            return None;
        }
        return Some(json!({ "aksi": "tutup_semua", "kecuali": kecuali }));
    }

    // "buka X", "tutup X", "minimize X", "maximize X" dengan satu nama aplikasi.
    let (perintah, app) = kalimat.split_once(' ')?;
    let rumit = [
        "tab", "semua", "dan", "lalu", "di", "yang", "chrome", "file", "menu", "itu", "ini",
    ];
    if app.split_whitespace().count() > 2
        || app.contains(',')
        || app.split_whitespace().any(|k| rumit.contains(&k))
    {
        return None;
    }
    match perintah {
        "buka" => Some(json!({ "aksi": "buka", "app": app })),
        "tutup" | "minimize" | "maximize" => {
            Some(json!({ "aksi": "jendela", "app": app, "perintah": perintah }))
        }
        _ => None,
    }
}

// Hanya kalau SEMUA sebutan dikenali dan jumlahnya minimal dua. Selain itu serahkan ke model.
fn daftar_buka(kalimat: &str) -> Option<Vec<&'static str>> {
    let rapi = kalimat.replace(',', " dan ");
    let mut kata = rapi.split_whitespace();
    if !matches!(kata.next(), Some("buka" | "buak" | "bua")) {
        return None;
    }
    let mut hasil: Vec<&'static str> = Vec::new();
    let mut sebutan: Vec<&str> = Vec::new();
    // Kata kosong di ujung menutup sebutan terakhir.
    for k in kata.chain(["dan"]) {
        if !matches!(
            k,
            "buka" | "buak" | "bua" | "dan" | "lalu" | "terus" | "juga"
        ) {
            sebutan.push(k);
            continue;
        }
        if sebutan.is_empty() {
            continue;
        }
        let app = kenali_aplikasi(&sebutan.join(" "))?;
        if !hasil.contains(&app) {
            hasil.push(app);
        }
        sebutan.clear();
    }
    (hasil.len() >= 2).then_some(hasil)
}

fn kenali_aplikasi(sebutan: &str) -> Option<&'static str> {
    let mut nama = sebutan;
    for akhir in [" desktop", " dekstop", " dekstup"] {
        nama = nama.strip_suffix(akhir).unwrap_or(nama);
    }
    let nama = nama.replace(' ', "");
    const DAFTAR: [&str; 8] = [
        "kalkulator",
        "notepad",
        "word",
        "excel",
        "paint",
        "powerpoint",
        "explorer",
        "chrome",
    ];
    if matches!(nama.as_str(), "chatgpt" | "chatgtp") {
        return Some("ChatGPT");
    }
    // Salah ketik hanya dimaklumi pada nama yang panjang, supaya tidak salah tebak.
    DAFTAR.into_iter().find(|app| {
        let batas = match app.len() {
            0..=6 => 0,
            7 => 1,
            _ => 2,
        };
        jarak(&nama, app) <= batas
    })
}

// Jarak Levenshtein: banyaknya huruf yang harus diubah, ditambah, atau dibuang.
fn jarak(a: &str, b: &str) -> usize {
    let mut baris: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.bytes().enumerate() {
        let mut serong = baris[0];
        baris[0] = i + 1;
        for (j, y) in b.bytes().enumerate() {
            let baru = (serong + usize::from(x != y))
                .min(baris[j] + 1)
                .min(baris[j + 1] + 1);
            serong = baris[j + 1];
            baris[j + 1] = baru;
        }
    }
    baris[b.len()]
}

// Split dengan nomor, atau membalik susunan terakhir, tanpa model.
pub(crate) fn jalur_susunan(
    tugas: &str,
    terakhir: &Option<(String, Vec<String>)>,
) -> Option<Value> {
    let kalimat = tugas
        .to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let kata: Vec<&str> = kalimat.split(' ').collect();

    // "balik", "coba balik", "tukar posisinya"
    if kata.len() <= 4
        && kata
            .iter()
            .any(|k| matches!(*k, "balik" | "dibalik" | "tukar"))
    {
        let (jenis, jendela) = terakhir.as_ref()?;
        let mut jendela = jendela.clone();
        jendela.reverse();
        return Some(json!({ "aksi": "susun", "jenis": jenis, "jendela": jendela }));
    }
    if !kata
        .iter()
        .any(|k| matches!(*k, "split" | "spliit" | "splt"))
    {
        return None;
    }
    let angka = |k: &str| match k {
        "1" | "pertama" => Some(1),
        "2" | "kedua" => Some(2),
        "3" | "ketiga" => Some(3),
        "4" | "keempat" => Some(4),
        "5" | "kelima" | "lima" => Some(5),
        "6" | "keenam" => Some(6),
        "7" | "ketujuh" => Some(7),
        "8" | "kedelapan" => Some(8),
        "9" | "kesembilan" => Some(9),
        _ => None,
    };
    // Angka harus didahului "no", "nomor", atau "ke".
    let nomor = kata
        .windows(2)
        .find_map(|w| {
            matches!(w[0], "no" | "nomor" | "ke" | "yangke")
                .then(|| angka(w[1]))
                .flatten()
        })
        .or_else(|| {
            kata.iter()
                .find(|k| k.starts_with("ke"))
                .and_then(|k| angka(k))
        })?;
    let (jenis, jumlah) = match nomor {
        1 | 4 => ("2sama", 2),
        2 | 7 => ("3kiri_tinggi", 3),
        3 | 8 => ("4kotak", 4),
        5 => ("2kiri_lebar", 2),
        6 => ("3kolom", 3),
        _ => ("3tengah_lebar", 3),
    };
    let disebut = kalimat
        .split_once(" antara ")
        .or_else(|| kalimat.split_once(": "))
        .map(|(_, daftar)| {
            daftar
                .replace(" dengan ", ",")
                .replace(" dan ", ",")
                .split(',')
                .map(|n| n.trim().trim_end_matches(" ini").to_string())
                .filter(|n| !n.is_empty())
                .collect::<Vec<_>>()
        });
    // Tanpa nama aplikasi: pakai jendela dari susunan terakhir.
    let jendela = disebut.or_else(|| terakhir.as_ref().map(|(_, j)| j.clone()))?;
    (jendela.len() == jumlah)
        .then(|| json!({ "aksi": "susun", "jenis": jenis, "jendela": jendela }))
}
