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
fn akar(folder: &str) -> Hasil<Vec<PathBuf>> {
    let rumah = PathBuf::from(env::var("USERPROFILE")?);
    let pilih: Vec<&str> = FOLDER
        .into_iter()
        .filter(|f| folder.is_empty() || f.eq_ignore_ascii_case(folder))
        .collect();
    if pilih.is_empty() {
        return Err(format!("Folder '{folder}' tidak diizinkan.").into());
    }
    Ok(pilih
        .iter()
        .flat_map(|f| [rumah.join(f), rumah.join("OneDrive").join(f)])
        .filter(|p| p.is_dir())
        .collect())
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

fn cari(nama: &str, folder: &str) -> Hasil<Vec<PathBuf>> {
    let mut semua = Vec::new();
    for a in akar(folder)? {
        telusuri(&a, 0, &mut semua);
    }
    let dicari = nama.to_lowercase();
    semua.retain(|p| {
        p.file_name()
            .is_some_and(|n| n.to_string_lossy().to_lowercase().contains(&dicari))
    });
    // Yang terbaru di atas.
    semua.sort_by_key(|p| std::cmp::Reverse(p.metadata().and_then(|m| m.modified()).ok()));
    Ok(semua)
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
fn satu(nama: &str, folder: &str) -> Hasil<PathBuf> {
    if nama.trim().is_empty() {
        return Err("Sebutkan nama filenya.".into());
    }
    let mut daftar = cari(nama, folder)?;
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

pub fn jalankan(aksi: &Value) -> Hasil<()> {
    let ambil = |k: &str| aksi[k].as_str().unwrap_or("").trim().to_string();
    let (nama, folder) = (ambil("nama"), ambil("folder"));

    match ambil("op").as_str() {
        "daftar" | "cari" => {
            let daftar = cari(&nama, &folder)?;
            println!("{} file ditemukan.", daftar.len());
            tampilkan(&daftar);
        }
        "info" => {
            let daftar = cari(&nama, &folder)?;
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
        "buka" => {
            let p = satu(&nama, &folder)?;
            Command::new("explorer.exe").arg(&p).spawn()?;
        }
        "isi_dialog" => isi_dialog(&satu(&nama, &folder)?)?,
        "hapus" => {
            let p = satu(&nama, &folder)?;
            if setuju(&format!("Pindahkan {} ke Recycle Bin?", p.display()))? {
                ke_recycle_bin(&p)?;
                println!("Sudah di Recycle Bin.");
            }
        }
        op @ ("ubah_nama" | "pindah") => {
            let asal = satu(&nama, &folder)?;
            let tujuan = if op == "pindah" {
                let t = ambil("tujuan");
                if t.is_empty() {
                    return Err("Sebutkan folder tujuannya.".into());
                }
                let induk = akar(&t)?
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
                println!("Selesai.");
            }
        }
        lain => return Err(format!("Operasi file tidak dikenal: {lain}").into()),
    }
    Ok(())
}
