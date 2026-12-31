//! File manager Axon. Nama file hanya tampil di terminal, tidak dikirim ke model.
use serde_json::Value;
use std::{env, fs, io, io::Write, path::Path, path::PathBuf, process::Command};
use uiautomation::patterns::UIValuePattern;
use uiautomation::types::ControlType;
use uiautomation::UIAutomation;

type Hasil<T> = Result<T, Box<dyn std::error::Error>>;
const FOLDER: [&str; 6] = [
    "Downloads",
    "Desktop",
    "Documents",
    "Pictures",
    "Videos",
    "Music",
];

// Hanya folder pribadi; folder sistem tidak pernah disentuh.
// "folderkuliah", "Folder Kuliah", dan "kuliah" dianggap sama.
fn baku(nama: &str) -> String {
    // Spasi dan tanda hubung diabaikan; huruf yang diulang tiga kali atau lebih dianggap satu.
    let huruf: Vec<char> = nama
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect();
    let mut n = String::new();
    for kelompok in huruf.chunk_by(|x, y| x == y) {
        let ambil = if kelompok.len() >= 3 {
            1
        } else {
            kelompok.len()
        };
        n.extend(kelompok.iter().take(ambil));
    }
    match n.strip_prefix("folder") {
        Some(sisa) if !sisa.is_empty() => sisa.to_string(),
        _ => n,
    }
}

// Salah ketik kecil: satu huruf beda, kurang, lebih, atau dua huruf tertukar.
fn mirip(a: &str, b: &str) -> bool {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    if a == b {
        return true;
    }
    if a.len().min(b.len()) < 4 || a.len().abs_diff(b.len()) > 1 {
        return false;
    }
    let awal = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let (x, y) = (&a[awal..], &b[awal..]);
    if x.len() != y.len() {
        let (pendek, panjang) = if x.len() < y.len() { (x, y) } else { (y, x) };
        return *pendek == panjang[1..];
    }
    x[1..] == y[1..] || (x.len() > 1 && x[0] == y[1] && x[1] == y[0] && x[2..] == y[2..])
}

// Jumlah huruf yang harus diubah supaya dua nama menjadi sama.
fn jarak(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut baris: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.chars().enumerate() {
        let mut diagonal = baris[0];
        baris[0] = i + 1;
        for (j, y) in b.iter().enumerate() {
            let ganti = diagonal + usize::from(x != *y);
            diagonal = baris[j + 1];
            baris[j + 1] = ganti.min(baris[j] + 1).min(diagonal + 1);
        }
    }
    baris[b.len()]
}

// Subfolder yang paling cocok dengan nama yang disebut.
fn anak(induk: &Path, nama: &str) -> Hasil<PathBuf> {
    let dicari = baku(nama);
    let semua = subfolder(induk);
    let nilai = |p: &PathBuf| {
        let n = baku(&p.file_name().unwrap_or_default().to_string_lossy());
        if n == dicari {
            0
        } else if n.contains(&dicari) {
            1
        } else {
            1 + jarak(&n, &dicari)
        }
    };
    // Makin panjang namanya, makin banyak salah ketik yang dimaklumi.
    let batas = 1 + (dicari.chars().count() / 6).max(1);
    semua
        .iter()
        .min_by_key(|p| nilai(p))
        .filter(|p| nilai(p) <= batas)
        .cloned()
        .ok_or_else(|| {
            let ada: Vec<String> = semua
                .iter()
                .filter_map(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
                .collect();
            format!(
                "Di {} tidak ada folder '{nama}'. Yang ada: {}",
                induk.display(),
                ada.join(", ")
            )
            .into()
        })
}

// Memecah "a > b\\c/d" menjadi ["a", "b", "c", "d"].
fn pecah(jalur: &str) -> Vec<&str> {
    jalur
        .split(['>', '\\', '/'])
        .map(str::trim)
        .filter(|b| !b.is_empty())
        .collect()
}

// `baca` = hanya melihat, jadi drive D: juga boleh. Mengubah file tetap di folder pribadi.
fn akar(folder: &str, baca: bool) -> Hasil<Vec<PathBuf>> {
    let rumah = PathBuf::from(env::var("USERPROFILE")?);
    let utama: Vec<PathBuf> = FOLDER
        .into_iter()
        .flat_map(|f| [rumah.join(f), rumah.join("OneDrive").join(f)])
        .filter(|p| p.is_dir())
        .collect();
    if folder.is_empty() {
        return Ok(utama);
    }
    // Alamat lengkap di drive D: boleh untuk melihat.
    let penuh = Path::new(folder);
    if baca && folder.to_lowercase().starts_with("d:\\") && penuh.is_dir() && !folder.contains("..")
    {
        return Ok(vec![penuh.to_path_buf()]);
    }
    // "Kuliah > Agama": cari bagian pertama, lalu turun satu per satu (hanya untuk melihat).
    let bagian = pecah(folder);
    if baca && bagian.len() > 1 {
        let mut hasil = Vec::new();
        let mut gagal = None;
        for awal in akar(bagian[0], true)? {
            match bagian[1..].iter().try_fold(awal, |p, b| anak(&p, b)) {
                Ok(p) => hasil.push(p),
                Err(e) => gagal = Some(e),
            }
        }
        return match gagal {
            Some(e) if hasil.is_empty() => Err(e),
            _ => Ok(hasil),
        };
    }
    let dicari = baku(folder);
    // Drive D: hanya untuk melihat dan membuat folder baru, bukan menghapus atau memindahkan.
    if baca
        && matches!(
            dicari.as_str(),
            "d" | "d:" | "drived" | "drived:" | "diskd" | "localdiskd" | "direktorid"
        )
    {
        return Ok(vec![PathBuf::from(r"D:\")]);
    }
    if baca
        && matches!(
            dicari.as_str(),
            "c" | "c:" | "drivec" | "drivec:" | "diskc" | "localdiskc"
        )
    {
        return Ok(vec![PathBuf::from(r"C:\")]);
    }
    let nama_folder = |p: &Path| {
        p.file_name()
            .map(|n| baku(&n.to_string_lossy()))
            .unwrap_or_default()
    };
    // Cukup sebut namanya: folder utama dulu, lalu subfolder sampai dua tingkat.
    let mut lapis = utama;
    if baca {
        lapis.extend(subfolder(Path::new(r"D:\")));
    }
    let tersedia: Vec<String> = lapis
        .iter()
        .filter_map(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
        .take(40)
        .collect();
    for _ in 0..3 {
        let cocok: Vec<PathBuf> = lapis
            .iter()
            .filter(|p| nama_folder(p) == dicari)
            .cloned()
            .collect();
        if !cocok.is_empty() {
            return Ok(cocok);
        }
        // Untuk melihat saja, nama yang salah ketik sedikit masih diterima.
        if baca {
            let dekat: Vec<PathBuf> = lapis
                .iter()
                .filter(|p| mirip(&nama_folder(p), &dicari))
                .cloned()
                .collect();
            if !dekat.is_empty() {
                return Ok(dekat);
            }
        }
        lapis = lapis.iter().flat_map(|p| subfolder(p)).collect();
    }
    Err(format!(
        "Folder '{folder}' tidak ditemukan. Yang tersedia: {}",
        tersedia.join(", ")
    )
    .into())
}

// "video", "gambar", dan sejenisnya berarti jenis file, bukan bagian nama.
fn ekstensi(jenis: &str) -> &'static [&'static str] {
    match jenis {
        "video" => &["mp4", "mkv", "mov", "avi", "webm"],
        "gambar" | "foto" => &["png", "jpg", "jpeg", "gif", "bmp", "webp"],
        "musik" | "audio" => &["mp3", "wav", "flac", "m4a"],
        "dokumen" => &["doc", "docx", "pdf", "txt", "xls", "xlsx", "ppt", "pptx"],
        _ => &[],
    }
}

// Subfolder biasa (tanpa folder tersembunyi atau milik sistem).
fn subfolder(induk: &Path) -> Vec<PathBuf> {
    fs::read_dir(induk)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|i| i.file_type().is_ok_and(|t| t.is_dir()))
        .filter(|i| !i.file_name().to_string_lossy().starts_with(['.', '$']))
        .map(|i| i.path())
        .collect()
}

// Total ukuran dan jumlah file, sampai folder terdalam.
fn ukuran(folder: &Path) -> (u64, u64) {
    let mut total = (0, 0);
    for isi in fs::read_dir(folder).into_iter().flatten().flatten() {
        let Ok(jenis) = isi.file_type() else { continue };
        if jenis.is_dir() {
            let (b, n) = ukuran(&isi.path());
            total = (total.0 + b, total.1 + n);
        } else if jenis.is_file() {
            total = (
                total.0 + isi.metadata().map(|m| m.len()).unwrap_or(0),
                total.1 + 1,
            );
        }
    }
    total
}

fn info_folder(nama: &str) -> Hasil<String> {
    let induk = akar(nama, true)?
        .into_iter()
        .next()
        .ok_or("Folder tidak ditemukan.")?;
    println!("Menghitung {}...", induk.display());
    let mb = |b: u64| b as f64 / 1_048_576.0;
    let (total, jumlah) = ukuran(&induk);
    println!("Total {:.1} MB, {jumlah} file.", mb(total));

    // Rincian per subfolder, yang terbesar di atas.
    let mut rinci: Vec<(u64, String)> = fs::read_dir(&induk)?
        .flatten()
        .filter(|i| i.file_type().is_ok_and(|t| t.is_dir()))
        .map(|i| {
            (
                ukuran(&i.path()).0,
                i.file_name().to_string_lossy().into_owned(),
            )
        })
        .collect();
    rinci.sort_by_key(|r| std::cmp::Reverse(r.0));
    let baris: Vec<String> = rinci
        .iter()
        .take(5)
        .map(|(b, n)| format!("{n}: {:.1} MB", mb(*b)))
        .collect();
    for b in &baris {
        println!("  {b}");
    }
    Ok(format!(
        "Ukuran {}: {:.1} MB, {jumlah} file. Terbesar: {}",
        induk.display(),
        mb(total),
        baris.join(", ")
    ))
}

// Menelusuri isi folder sampai tiga tingkat.
fn telusuri(folder: &Path, tingkat: u8, hasil: &mut Vec<PathBuf>) {
    for isi in fs::read_dir(folder).into_iter().flatten().flatten() {
        let Ok(jenis) = isi.file_type() else { continue };
        if jenis.is_file() {
            hasil.push(isi.path());
        } else if jenis.is_dir()
            && tingkat < 2
            && !isi.file_name().to_string_lossy().starts_with('.')
        {
            telusuri(&isi.path(), tingkat + 1, hasil);
        }
    }
}

fn cari(nama: &str, folder: &str, baca: bool) -> Hasil<Vec<PathBuf>> {
    let mut semua = Vec::new();
    for a in akar(folder, baca)? {
        telusuri(&a, 0, &mut semua);
    }
    let dicari = nama.to_lowercase();
    let jenis = ekstensi(&dicari);
    semua.retain(|p| {
        if jenis.is_empty() {
            p.file_name()
                .is_some_and(|n| n.to_string_lossy().to_lowercase().contains(&dicari))
        } else {
            p.extension()
                .is_some_and(|e| jenis.contains(&e.to_string_lossy().to_lowercase().as_str()))
        }
    });
    // Yang terbaru di atas.
    semua.sort_by_key(|p| std::cmp::Reverse(p.metadata().and_then(|m| m.modified()).ok()));
    Ok(semua)
}

// Membuka folder saja (tanpa mengubah apa pun), jadi drive D: juga boleh dicari.
// Lokasi Code.exe; dipanggil langsung, tidak lewat cmd.
fn vscode() -> Hasil<PathBuf> {
    ["LOCALAPPDATA", "ProgramFiles"]
        .iter()
        .filter_map(|v| env::var(v).ok())
        .flat_map(|d| {
            [
                PathBuf::from(&d).join(r"Programs\Microsoft VS Code\Code.exe"),
                PathBuf::from(&d).join(r"Microsoft VS Code\Code.exe"),
            ]
        })
        .find(|p| p.exists())
        .ok_or_else(|| "Code.exe (VS Code) tidak ditemukan.".into())
}

fn buka_folder(nama: &str, dengan: &str) -> Hasil<String> {
    // "a > b > c": cari a dulu, lalu turun satu per satu.
    let mut bagian = nama
        .split(['>', '\\', '/'])
        .map(str::trim)
        .filter(|b| !b.is_empty());
    let dicari = bagian.next().unwrap_or("").to_lowercase();
    if dicari.is_empty() {
        return Err("Sebutkan nama foldernya.".into());
    }
    let mut antre: Vec<(PathBuf, u8)> = akar("", true)?.into_iter().map(|p| (p, 0)).collect();
    antre.push((PathBuf::from(r"D:\"), 0));
    antre.push((PathBuf::from(r"C:\"), 0));
    let mut cocok = Vec::new();
    while let Some((induk, tingkat)) = antre.pop() {
        for isi in fs::read_dir(induk).into_iter().flatten().flatten() {
            let n = isi.file_name().to_string_lossy().to_lowercase();
            if !isi.file_type().is_ok_and(|t| t.is_dir()) || n.starts_with(['.', '$']) {
                continue;
            }
            if baku(&n).contains(&baku(&dicari)) || mirip(&baku(&n), &baku(&dicari)) {
                cocok.push(isi.path());
            }
            if tingkat < 2 && !matches!(n.as_str(), "node_modules" | "target" | "windows") {
                antre.push((isi.path(), tingkat + 1));
            }
        }
    }
    // Nama yang sama (atau salah ketik kecil) didahulukan.
    let persis: Vec<PathBuf> = cocok
        .iter()
        .filter(|p| {
            mirip(
                &baku(&p.file_name().unwrap_or_default().to_string_lossy()),
                &baku(&dicari),
            )
        })
        .cloned()
        .collect();
    let ada_persis = !persis.is_empty();
    if ada_persis {
        cocok = persis;
    }
    if cocok.is_empty() {
        return Err(format!("Folder '{nama}' tidak ditemukan.").into());
    }
    let pilihan = if ada_persis && cocok.len() == 1 {
        0
    } else {
        if !ada_persis {
            println!("Tidak ada folder bernama persis '{dicari}'. Yang mengandung nama itu:");
        }
        for (i, p) in cocok.iter().take(20).enumerate() {
            println!("{:>2}. {}", i + 1, p.display());
        }
        let jawab = tanya("Buka nomor berapa? (0 = bukan itu)")?.to_lowercase();
        // "iya" berarti yang pertama; jawaban lain yang bukan angka berarti bukan.
        let nomor: usize = match jawab.split_whitespace().next() {
            Some("iya" | "ya" | "y") => 1,
            Some(angka) => angka.parse().unwrap_or(0),
            None => 0,
        };
        if nomor == 0 {
            return Err(format!("Folder bernama persis '{dicari}' tidak ada.").into());
        }
        nomor - 1
    };
    let mut p = cocok.get(pilihan).ok_or("Nomor tidak ada.")?.clone();
    for lanjut in bagian {
        p = anak(&p, lanjut)?;
    }
    if dengan.is_empty() {
        di_explorer(&p)?;
    } else {
        let program =
            aplikasi(dengan)?.ok_or_else(|| format!("Aplikasi '{dengan}' tidak ditemukan."))?;
        Command::new(program)
            .args((baku(dengan) == "vscode").then_some("-n"))
            .arg(&p)
            .env_remove("AXON_API_KEY")
            .spawn()?;
    }
    println!("Membuka {}", p.display());
    Ok(format!("folder dibuka: {}", p.display()))
}

// Semua pintasan (.lnk) di Start Menu, yaitu daftar aplikasi yang terpasang.
fn pintasan(folder: &Path, hasil: &mut Vec<PathBuf>) {
    for isi in fs::read_dir(folder).into_iter().flatten().flatten() {
        let p = isi.path();
        if p.is_dir() {
            pintasan(&p, hasil);
        } else if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk")) {
            hasil.push(p);
        }
    }
}

// Mencari program dari nama yang disebut pengguna. Terminal dan penjalan skrip ditolak.
fn aplikasi(nama: &str) -> Hasil<Option<PathBuf>> {
    let dicari = match baku(nama).as_str() {
        "vscode" => return Ok(Some(vscode()?)),
        "paint" => return Ok(Some("mspaint.exe".into())),
        "notepad" => return Ok(Some("notepad.exe".into())),
        n => n.to_string(),
    };
    let mut semua = Vec::new();
    for v in ["ProgramData", "APPDATA"] {
        if let Ok(d) = env::var(v) {
            pintasan(
                &PathBuf::from(d).join(r"Microsoft\Windows\Start Menu\Programs"),
                &mut semua,
            );
        }
    }
    let judul = |p: &PathBuf| baku(&p.file_stem().unwrap_or_default().to_string_lossy());
    // Nama persis didahulukan; kalau tidak ada, nama terpendek yang mengandungnya.
    let Some(lnk) = semua
        .iter()
        .filter(|p| judul(p).contains(&dicari) && !judul(p).contains("uninstall"))
        .min_by_key(|p| (judul(p) != dicari, judul(p).len()))
    else {
        return Ok(None);
    };
    let hasil = Command::new("powershell")
        .args([
            "-NoProfile",
            "-Command",
            "(New-Object -ComObject WScript.Shell).CreateShortcut($env:AXON_JALUR).TargetPath",
        ])
        .env("AXON_JALUR", lnk)
        .env_remove("AXON_API_KEY")
        .output()?;
    let target = PathBuf::from(String::from_utf8_lossy(&hasil.stdout).trim());
    if !target
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("exe"))
    {
        return Ok(None);
    }
    let program = target
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase();
    const DILARANG: [&str; 12] = [
        "cmd",
        "powershell",
        "pwsh",
        "wscript",
        "cscript",
        "mshta",
        "regedit",
        "rundll32",
        "wsl",
        "bash",
        "python",
        "msiexec",
    ];
    if DILARANG.contains(&program.as_str()) {
        return Err(format!("Membuka file dengan '{nama}' tidak diizinkan.").into());
    }
    Ok(Some(target))
}

// File yang kalau dibuka akan menjalankan program, skrip, atau pemasang.
fn bisa_jalan(p: &Path) -> bool {
    const JALAN: [&str; 19] = [
        "exe", "msi", "msix", "appx", "bat", "cmd", "com", "scr", "ps1", "vbs", "vbe", "js", "jse",
        "wsf", "hta", "reg", "jar", "py", "lnk",
    ];
    p.extension()
        .is_some_and(|e| JALAN.contains(&e.to_string_lossy().to_lowercase().as_str()))
}

// `dengan` kosong = aplikasi bawaan Windows; selain itu aplikasi yang disebut pengguna.
fn buka_dengan(daftar: &[PathBuf], dengan: &str) -> Hasil<String> {
    let pertama = daftar.first().ok_or("File tidak ditemukan.")?;
    let nama = pertama.file_name().unwrap_or_default().to_string_lossy();
    if dengan.is_empty() {
        if bisa_jalan(pertama)
            && !setuju(&format!(
                "{} bisa menjalankan program atau memasang sesuatu. Lanjut?",
                pertama.display()
            ))?
        {
            return Ok("dibatalkan pengguna".into());
        }
        Command::new("explorer.exe").arg(pertama).spawn()?;
        println!("Membuka {nama}");
        return Ok(format!("dibuka dengan aplikasi bawaan: {nama}"));
    }
    match aplikasi(dengan)? {
        Some(program) => {
            Command::new(program)
                .args(daftar.iter().take(30))
                .env_remove("AXON_API_KEY")
                .spawn()?;
            println!("Membuka {nama} dengan {dengan}");
            Ok(format!("{nama} dibuka dengan {dengan}"))
        }
        // Aplikasi dari Microsoft Store tidak punya .exe di Start Menu: pengguna memilih sendiri.
        None => {
            Command::new("rundll32.exe")
                .arg("shell32.dll,OpenAs_RunDLL")
                .arg(pertama)
                .spawn()?;
            println!("'{dengan}' tidak ketemu. Pilih aplikasinya di jendela Open With.");
            Ok(format!(
                "'{dengan}' tidak ditemukan; jendela Open With ditampilkan agar pengguna memilih sendiri. File belum tentu terbuka."
            ))
        }
    }
}

#[link(name = "user32")]
unsafe extern "system" {
    fn SetForegroundWindow(jendela: isize) -> i32;
}

// Memakai jendela File Explorer yang sudah ada; baru membuat jendela kalau belum ada.
fn di_explorer(folder: &Path) -> Hasil<()> {
    let skrip = "$w = @((New-Object -ComObject Shell.Application).Windows() | \
        Where-Object { $_.FullName -like '*explorer.exe' }); \
        if ($w.Count) { $w[0].Navigate2($env:AXON_JALUR); $w[0].HWND } \
        else { Start-Process explorer.exe ('\"' + $env:AXON_JALUR + '\"') }";
    let hasil = Command::new("powershell")
        .args(["-NoProfile", "-Command", skrip])
        .env("AXON_JALUR", folder)
        .env_remove("AXON_API_KEY")
        .output()?;
    if let Ok(hwnd) = String::from_utf8_lossy(&hasil.stdout)
        .trim()
        .parse::<isize>()
    {
        unsafe { SetForegroundWindow(hwnd) };
    }
    Ok(())
}

fn tunjukkan(folder: Option<&Path>) -> Hasil<()> {
    if let Some(p) = folder {
        di_explorer(p)?;
    }
    Ok(())
}

fn tampilkan(daftar: &[PathBuf]) {
    for (i, p) in daftar.iter().take(30).enumerate() {
        let kb = p.metadata().map(|m| m.len().div_ceil(1024)).unwrap_or(0);
        println!("{:>2}. {}  ({kb} KB)", i + 1, p.display());
    }
    if daftar.len() > 30 {
        println!("... dan {} file lain.", daftar.len() - 30);
    }
}

fn tanya(pertanyaan: &str) -> Hasil<String> {
    print!("{pertanyaan} ");
    io::stdout().flush()?;
    let mut jawab = String::new();
    io::stdin().read_line(&mut jawab)?;
    Ok(jawab.trim().to_string())
}

// Satu file saja; kalau ada beberapa yang cocok, pengguna memilih.
fn satu(nama: &str, folder: &str, baca: bool) -> Hasil<PathBuf> {
    if nama.trim().is_empty() {
        return Err("Sebutkan nama filenya.".into());
    }
    let mut daftar = cari(nama, folder, baca)?;
    match daftar.len() {
        0 => Err(format!("File '{nama}' tidak ditemukan.").into()),
        1 => Ok(daftar.remove(0)),
        _ => {
            tampilkan(&daftar);
            let nomor: usize = tanya("File nomor berapa?")?.parse()?;
            nomor
                .checked_sub(1)
                .and_then(|i| daftar.get(i).cloned())
                .ok_or_else(|| "Nomor tidak ada.".into())
        }
    }
}

fn setuju(pertanyaan: &str) -> Hasil<bool> {
    Ok(tanya(&format!("{pertanyaan} (y/n)"))?.eq_ignore_ascii_case("y"))
}

// Hapus selalu ke Recycle Bin, jadi masih bisa dikembalikan.
fn ke_recycle_bin(jalur: &Path) -> Hasil<()> {
    let skrip = "$ErrorActionPreference='Stop'; Add-Type -AssemblyName Microsoft.VisualBasic; \
        [Microsoft.VisualBasic.FileIO.FileSystem]::DeleteFile($env:AXON_JALUR,'OnlyErrorDialogs','SendToRecycleBin')";
    let status = Command::new("powershell")
        .args(["-NoProfile", "-Command", skrip])
        .env("AXON_JALUR", jalur)
        .env_remove("AXON_API_KEY")
        .status()?;
    if !status.success() {
        return Err("Gagal memindahkan ke Recycle Bin.".into());
    }
    Ok(())
}

// Mengisi jendela Open / Insert milik Windows yang sedang terbuka.
fn isi_dialog(jalur: &Path) -> Hasil<()> {
    let auto = UIAutomation::new()?;
    let dialog = auto
        .create_matcher()
        .classname("#32770")
        .depth(5)
        .timeout(3000)
        .find_first()
        .map_err(|_| "Jendela pilih file belum terbuka.")?;
    let kolom = auto
        .create_matcher()
        .from(dialog)
        .control_type(ControlType::Edit)
        .contains_name("File name")
        .depth(10)
        .timeout(3000)
        .find_first()?;
    let isian: UIValuePattern = kolom.get_pattern()?;
    isian.set_value(&jalur.to_string_lossy())?;
    kolom.set_focus()?;
    kolom.send_keys("{enter}", 20)?;
    Ok(())
}

/// Alamat folder dari nama yang disebut pengguna, misalnya "testing" atau "kuliah > agama".
pub fn folder_tujuan(nama: &str) -> Hasil<PathBuf> {
    if nama.trim().is_empty() {
        return Err("Sebutkan folder tujuannya.".into());
    }
    akar(nama.trim(), true)?
        .into_iter()
        .next()
        .ok_or_else(|| "Folder tujuan tidak ada.".into())
}

/// Menampilkan folder di File Explorer.
pub fn tampilkan_folder(folder: &Path) -> Hasil<()> {
    di_explorer(folder)
}

/// Mengembalikan ringkasan hasil supaya model tahu apa yang terjadi.
pub fn jalankan(aksi: &Value) -> Hasil<String> {
    let ambil = |k: &str| aksi[k].as_str().unwrap_or("").trim().to_string();
    let (mut nama, mut folder) = (ambil("nama"), ambil("folder"));
    let op = ambil("op");

    // Model kadang menaruh jalur di "nama" ("Agama\\video.mp4"): pindahkan induknya ke "folder".
    if matches!(op.as_str(), "daftar" | "cari" | "buka") && !Path::new(&nama).is_absolute() {
        let mut bagian = pecah(&nama);
        if bagian.len() > 1 {
            let akhir = bagian.pop().unwrap_or_default().to_string();
            if !folder.is_empty() {
                bagian.insert(0, &folder);
            }
            folder = bagian.join(" > ");
            nama = akhir;
        }
    }
    // folder "Kuliah" + nama "Agama" pada "daftar" berarti isi folder Kuliah > Agama.
    if op == "daftar"
        && !nama.is_empty()
        && ekstensi(&nama.to_lowercase()).is_empty()
        && cari(&nama, &folder, true)?.is_empty()
    {
        let gabung = if folder.is_empty() {
            nama.clone()
        } else {
            format!("{folder} > {nama}")
        };
        if akar(&gabung, true).is_ok() {
            folder = gabung;
            nama.clear();
        }
    }

    // Kalau menanyakan isi sebuah folder, foldernya juga ditampilkan di Explorer.
    if !folder.is_empty() && matches!(ambil("op").as_str(), "daftar" | "cari" | "info") {
        if let Some(p) = akar(&folder, true)?.first() {
            di_explorer(p)?;
        }
    }

    match ambil("op").as_str() {
        "buat_folder" => {
            let nama = if nama.is_empty() {
                ambil("baru")
            } else {
                nama.clone()
            };
            if nama.is_empty() || nama.contains(['\\', '/', ':', '.']) {
                return Err("Nama folder tidak valid.".into());
            }
            let induk = if folder.is_empty() {
                "Downloads"
            } else {
                &folder
            };
            let p = akar(induk, true)?
                .into_iter()
                .next()
                .ok_or("Folder induk tidak ada.")?
                .join(&nama);
            fs::create_dir(&p)?;
            println!("Folder dibuat: {}", p.display());
            tunjukkan(p.parent())?;
        }
        "daftar" | "cari" => {
            let daftar = cari(&nama, &folder, true)?;
            let dalam: Vec<String> = match akar(&folder, true)?.first() {
                Some(induk) if !folder.is_empty() && nama.is_empty() => subfolder(induk)
                    .iter()
                    .filter_map(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
                    .collect(),
                _ => Vec::new(),
            };
            if !dalam.is_empty() {
                println!("{} folder: {}", dalam.len(), dalam.join(", "));
            }
            // Tidak ada file yang cocok: mungkin yang dimaksud folder.
            if daftar.is_empty() && !nama.is_empty() {
                return buka_folder(&nama, "");
            }
            println!("{} file ditemukan.", daftar.len());
            tampilkan(&daftar);
            // Hanya nama file (bukan isi atau alamat lengkap) yang diteruskan ke model.
            let nama: Vec<String> = daftar
                .iter()
                .take(30)
                .filter_map(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
                .collect();
            return Ok(format!(
                "{} folder: {}. {} file (termasuk di subfolder): {}",
                dalam.len(),
                dalam.join(" ; "),
                daftar.len(),
                nama.join(" ; ")
            ));
        }
        // Ukuran sebuah folder: nama folder bisa datang di "nama" atau "folder".
        "info"
            if ekstensi(&nama.to_lowercase()).is_empty()
                && !(nama.is_empty() && folder.is_empty()) =>
        {
            let target = if folder.is_empty() { &nama } else { &folder };
            return info_folder(target);
        }
        "info" => {
            let daftar = cari(&nama, &folder, true)?;
            let mut jenis = std::collections::BTreeMap::new();
            let mut total = 0;
            for p in &daftar {
                let e = p.extension().map(|e| e.to_string_lossy().to_lowercase());
                *jenis
                    .entry(e.unwrap_or("tanpa ekstensi".into()))
                    .or_insert(0) += 1;
                total += p.metadata().map(|m| m.len()).unwrap_or(0);
            }
            println!("{} file, total {} MB.", daftar.len(), total / 1_048_576);
            for (e, n) in jenis {
                println!("  {e}: {n}");
            }
            let mut besar = daftar.clone();
            besar.sort_by_key(|p| std::cmp::Reverse(p.metadata().map(|m| m.len()).unwrap_or(0)));
            besar.truncate(5);
            println!("Lima terbesar:");
            tampilkan(&besar);
        }
        "buka_folder" => return buka_folder(&nama, &ambil("dengan")),
        "buka_vscode" => return buka_folder(&nama, "vscode"),
        "buka" => {
            let dengan = ambil("dengan");
            let jenis = nama.to_lowercase();
            // "video", "musik", "foto": ambil langsung, yang terbaru dulu.
            if matches!(
                jenis.as_str(),
                "video" | "musik" | "audio" | "gambar" | "foto"
            ) {
                return buka_dengan(&cari(&jenis, &folder, true)?, &dengan);
            }
            return buka_dengan(&[satu(&nama, &folder, true)?], &dengan);
        }
        // Di halaman web, memilih file bisa langsung mengunggahnya, jadi tanya dulu.
        "isi_dialog" => {
            let p = satu(&nama, &folder, false)?;
            if !setuju(&format!("Kirim {} ke jendela pilih file?", p.display()))? {
                return Ok("dibatalkan pengguna".into());
            }
            isi_dialog(&p)?;
        }
        "hapus" => {
            let p = satu(&nama, &folder, false)?;
            if setuju(&format!("Pindahkan {} ke Recycle Bin?", p.display()))? {
                ke_recycle_bin(&p)?;
                tunjukkan(p.parent())?;
                println!("Sudah di Recycle Bin.");
            } else {
                return Ok("dibatalkan pengguna".into());
            }
        }
        op @ ("ubah_nama" | "pindah") => {
            let asal = satu(&nama, &folder, false)?;
            let tujuan = if op == "pindah" {
                let t = ambil("tujuan");
                if t.is_empty() {
                    return Err("Sebutkan folder tujuannya.".into());
                }
                let induk = akar(&t, false)?
                    .into_iter()
                    .next()
                    .ok_or("Folder tujuan tidak ada.")?;
                induk.join(asal.file_name().ok_or("Nama file tidak valid.")?)
            } else {
                let mut baru = ambil("baru");
                if baru.is_empty() || baru.contains(['\\', '/', ':']) {
                    return Err("Nama baru tidak valid.".into());
                }
                // Ekstensi lama dipertahankan kalau tidak disebut.
                if let (None, Some(e)) = (Path::new(&baru).extension(), asal.extension()) {
                    baru = format!("{baru}.{}", e.to_string_lossy());
                }
                asal.with_file_name(baru)
            };
            if tujuan.exists() {
                return Err("Sudah ada file dengan nama itu di tujuan; tidak ditimpa.".into());
            }
            if setuju(&format!("{} -> {} ?", asal.display(), tujuan.display()))? {
                // Beda drive tidak bisa di-rename, jadi disalin lalu dihapus.
                if fs::rename(&asal, &tujuan).is_err() {
                    fs::copy(&asal, &tujuan)?;
                    fs::remove_file(&asal)?;
                }
                tunjukkan(tujuan.parent())?;
                println!("Selesai.");
            } else {
                return Ok("dibatalkan pengguna".into());
            }
        }
        lain => return Err(format!("Operasi file tidak dikenal: {lain}").into()),
    }
    Ok("berhasil".into())
}
