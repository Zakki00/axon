//! Microsoft Word.

use crate::berkas;
use crate::{agen::*, jendela::*, sistem::*, Hasil};
use serde_json::{json, Value};
use std::{env, process::Command, thread, time::Duration};
use uiautomation::patterns::{
    UIExpandCollapsePattern, UIInvokePattern, UISelectionItemPattern, UITogglePattern,
};
use uiautomation::types::ControlType;
use uiautomation::{UIAutomation, UIElement};

pub(crate) const PETUNJUK_DOKUMEN: &str = r###"Tulis isi dokumen Word sesuai permintaan, dalam bahasa yang dipakai pengguna.
Balas teks dokumennya saja, tanpa pembuka. Awali judul dan judul bab dengan "# ", subjudul dengan "## ".
Jangan pakai markdown lain, tabel, atau tanda bintang. Jangan mengarang daftar pustaka atau angka statistik."###;

// Menekan tombol Word berdasarkan namanya; kalau tidak ada, cari di tab ribbon lain.
pub(crate) fn tombol_word(auto: &UIAutomation, nama: &str) -> Hasil<()> {
    if nama.trim().is_empty() {
        return Err("Nama tombol kosong.".into());
    }
    let word = auto
        .create_matcher()
        .classname("OpusApp")
        .depth(2)
        .timeout(2000)
        .find_first()
        .map_err(|_| "Word belum terbuka.")?;
    word.set_focus()?;

    let cari = |label: &str| {
        auto.create_matcher()
            .from(word.clone())
            .name(label)
            .depth(20)
            .timeout(500)
            .find_first()
    };
    let mut hasil = cari(nama);
    for tab in [
        "Home",
        "Insert",
        "Design",
        "Layout",
        "References",
        "Review",
        "View",
    ] {
        if hasil.is_ok() {
            break;
        }
        if let Ok(t) = cari(tab) {
            if let Ok(pilih) = t.get_pattern::<UISelectionItemPattern>() {
                pilih.select()?;
                thread::sleep(Duration::from_millis(400));
                hasil = cari(nama);
            }
        }
    }
    let target = hasil.map_err(|_| format!("Tombol '{nama}' tidak ditemukan di Word."))?;
    if !setuju(nama)? {
        println!("Dibatalkan.");
        return Ok(());
    }
    tunjuk(&target);
    if let Ok(p) = target.get_pattern::<UIInvokePattern>() {
        p.invoke()?;
    } else if let Ok(p) = target.get_pattern::<UITogglePattern>() {
        p.toggle()?;
    } else if let Ok(p) = target.get_pattern::<UIExpandCollapsePattern>() {
        p.expand()?;
    } else if let Ok(p) = target.get_pattern::<UISelectionItemPattern>() {
        p.select()?;
    } else {
        target.click()?;
    }
    Ok(())
}

// Skripnya tetap; data dari model hanya dikirim lewat variabel lingkungan,
// jadi tidak pernah dijalankan sebagai perintah.
pub(crate) const SKRIP_ATUR: &str = r#"
$ErrorActionPreference = 'Stop'
$d = $env:AXON_DATA | ConvertFrom-Json
$word = [Runtime.InteropServices.Marshal]::GetActiveObject('Word.Application')
$doc = $word.ActiveDocument
$cm = 28.3465
$p = $doc.PageSetup
if ($d.kertas -eq 'A4') { $p.PageWidth = 21 * $cm; $p.PageHeight = 29.7 * $cm }
if ($d.orientasi -eq 'potret') { $p.Orientation = 0 }
if ($d.orientasi -eq 'lanskap') { $p.Orientation = 1 }
$m = $d.margin_cm
if ($m.kiri) { $p.LeftMargin = $m.kiri * $cm }
if ($m.atas) { $p.TopMargin = $m.atas * $cm }
if ($m.kanan) { $p.RightMargin = $m.kanan * $cm }
if ($m.bawah) { $p.BottomMargin = $m.bawah * $cm }
if ($d.font) { $doc.Content.Font.Name = [string]$d.font }
if ($d.ukuran) { $doc.Content.Font.Size = [single]$d.ukuran }
if ($d.spasi) {
    $doc.Content.ParagraphFormat.LineSpacingRule = 5
    $doc.Content.ParagraphFormat.LineSpacing = 12 * [single]$d.spasi
}
$rata = @{ kiri = 0; tengah = 1; kanan = 2; rata = 3 }
if ($d.perataan) { $doc.Content.ParagraphFormat.Alignment = $rata[[string]$d.perataan] }
if ($d.nomor_halaman) { $doc.Sections.Item(1).Footers.Item(1).PageNumbers.Add(1) | Out-Null }
"#;

pub(crate) const SKRIP_GAMBAR: &str = r#"
$ErrorActionPreference = 'Stop'
$d = $env:AXON_DATA | ConvertFrom-Json
$word = [Runtime.InteropServices.Marshal]::GetActiveObject('Word.Application')
$g = $word.Selection.InlineShapes.AddPicture([string]$d.jalur, $false, $true)
$g.LockAspectRatio = -1
if ($d.lebar_cm) { $g.Width = [single]$d.lebar_cm * 28.3465 }
$g.Range.ParagraphFormat.Alignment = 1
if ($d.keterangan) {
    $r = $g.Range
    $r.Collapse(0)
    $r.InsertAfter([char]13 + [string]$d.keterangan)
    $r.ParagraphFormat.Alignment = 1
}
"#;

// Menyimpan dokumen aktif lewat Word sendiri, tanpa dialog. File lama tidak pernah ditimpa.
pub(crate) const SKRIP_SIMPAN: &str = r#"
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.Encoding]::UTF8
$d = $env:AXON_DATA | ConvertFrom-Json
# Periksa setiap jendela Word (termasuk Word yang berjalan terpisah), dari yang paling depan.
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class JendelaWord {
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    public static extern IntPtr FindWindowEx(IntPtr induk, IntPtr setelah, string kelas, string judul);
    [DllImport("oleacc.dll")]
    static extern int AccessibleObjectFromWindow(IntPtr h, uint id, ref Guid iid,
        [MarshalAs(UnmanagedType.IDispatch)] out object hasil);
    public static object Ambil(IntPtr h) {
        Guid iid = new Guid("00020400-0000-0000-C000-000000000046");
        object o;
        return AccessibleObjectFromWindow(h, 0xFFFFFFF0, ref iid, out o) == 0 ? o : null;
    }
}
'@
$isi = @()
$atas = [IntPtr]::Zero
while (($atas = [JendelaWord]::FindWindowEx([IntPtr]::Zero, $atas, 'OpusApp', [NullString]::Value)) -ne [IntPtr]::Zero) {
    $h = $atas
    foreach ($kelas in '_WwF', '_WwB', '_WwG') { $h = [JendelaWord]::FindWindowEx($h, [IntPtr]::Zero, $kelas, [NullString]::Value) }
    if ($h -eq [IntPtr]::Zero) { continue }
    $w = [JendelaWord]::Ambil($h)
    if ($w -and $w.Document.Content.Text.Trim().Length -gt 0) { $isi += $w.Document }
}
# Dokumen kosong tidak pernah disimpan; yang belum pernah disimpan didahulukan.
$urut = @($isi | Where-Object { -not $_.Path }) + @($isi | Where-Object { $_.Path })
if (-not $urut.Count) { throw 'Tidak ada dokumen Word yang berisi teks.' }
if (-not $d.semua) { $urut = @($urut[0]) }
foreach ($doc in $urut) {
    $nama = ''
    if (-not $d.semua) { $nama = [string]$d.nama -replace '\.docx$', '' }
    if (-not $nama) { $nama = $doc.Paragraphs.Item(1).Range.Text }
    $nama = ($nama -replace '[\\/:*?"<>|\x00-\x1f]', ' ').Trim().TrimEnd('.')
    if ($nama.Length -gt 60) { $nama = $nama.Substring(0, 60).Trim() }
    if (-not $nama) { $nama = 'Dokumen Axon' }
    $jalur = Join-Path $d.folder "$nama.docx"
    $i = 2
    while (Test-Path -LiteralPath $jalur) { $jalur = Join-Path $d.folder "$nama ($i).docx"; $i++ }
    # Word lewat COM meminta argumen SaveAs2 dikirim sebagai referensi.
    $tujuan = [string]$jalur
    $format = 16
    $doc.SaveAs2([ref]$tujuan, [ref]$format)
    Write-Output $jalur
}
"#;

pub(crate) fn simpan_word(folder: &str, nama: &str, semua: bool) -> Hasil<String> {
    let tujuan = berkas::folder_tujuan(folder)?;
    let data = json!({ "folder": tujuan.to_string_lossy(), "nama": nama, "semua": semua });
    let hasil = Command::new("powershell")
        .args(["-NoProfile", "-Command", SKRIP_SIMPAN])
        .env("AXON_DATA", data.to_string())
        .env_remove("AXON_API_KEY")
        .output()?;
    let jalur = String::from_utf8_lossy(&hasil.stdout).trim().to_string();
    if !hasil.status.success() || jalur.is_empty() {
        let pesan = String::from_utf8_lossy(&hasil.stderr);
        let ringkas = pesan.lines().next().unwrap_or("kesalahan tidak diketahui");
        return Err(format!(
            "Word gagal menyimpan (tutup dulu dialog yang terbuka di Word): {ringkas}"
        )
        .into());
    }
    berkas::tampilkan_folder(&tujuan)?;
    Ok(jalur)
}

pub(crate) fn jalankan_word(skrip: &str, data: &Value) -> Hasil<()> {
    let hasil = Command::new("powershell")
        .args(["-NoProfile", "-Command", skrip])
        .env("AXON_DATA", data.to_string())
        .env_remove("AXON_API_KEY")
        .output()?;
    if !hasil.status.success() {
        let pesan = String::from_utf8_lossy(&hasil.stderr);
        let ringkas = pesan.lines().next().unwrap_or("kesalahan tidak diketahui");
        return Err(format!("Word menolak (pastikan dokumen terbuka): {ringkas}").into());
    }
    Ok(())
}

// Mencari gambar di folder pribadi yang umum. Daftarnya tidak dikirim ke model.
pub(crate) fn cari_gambar(nama: &str) -> Hasil<String> {
    let dicari = nama.trim().to_lowercase();
    if dicari.is_empty() {
        return Err("Nama gambar kosong.".into());
    }
    let rumah = env::var("USERPROFILE")?;
    let mut cocok = Vec::new();
    for induk in [rumah.clone(), format!(r"{rumah}\OneDrive")] {
        for folder in [
            "Downloads",
            "Pictures",
            "Pictures\\Screenshots",
            "Desktop",
            "Documents",
        ] {
            let Ok(isi) = std::fs::read_dir(format!(r"{induk}\{folder}")) else {
                continue;
            };
            for berkas in isi.flatten() {
                let kecil = berkas.file_name().to_string_lossy().to_lowercase();
                let gambar = [".png", ".jpg", ".jpeg", ".gif", ".bmp"]
                    .iter()
                    .any(|a| kecil.ends_with(a));
                if gambar && kecil.contains(&dicari) {
                    cocok.push(berkas.path().to_string_lossy().into_owned());
                }
            }
        }
    }
    match cocok.len() {
        0 => Err(format!("Gambar '{nama}' tidak ditemukan.").into()),
        1 => Ok(cocok.remove(0)),
        _ => {
            for (i, jalur) in cocok.iter().take(15).enumerate() {
                println!("{}. {jalur}", i + 1);
            }
            // Hanya nama berkas yang diberikan ke pemahaman pilihan, bukan jalur lengkap.
            let label: Vec<String> = cocok
                .iter()
                .take(15)
                .map(|j| j.rsplit('\\').next().unwrap_or(j).to_string())
                .collect();
            let i = crate::pilihan::tanya_pilihan("Pakai gambar nomor berapa?", &label)?;
            Ok(cocok.swap_remove(i))
        }
    }
}

// Selalu membuka dokumen baru, supaya file lama tidak pernah tertimpa.
pub(crate) fn tulis_word(auto: &UIAutomation, terminal: &UIElement, teks: &str) -> Hasil<()> {
    if teks.trim().is_empty() {
        return Err("Tidak ada teks untuk ditulis.".into());
    }
    // Catat jendela Word yang sudah terbuka, supaya dokumen lama tidak ikut diketik.
    let jendela_word = || {
        auto.create_matcher()
            .classname("OpusApp")
            .depth(2)
            .timeout(0)
            .find_all()
            .unwrap_or_default()
    };
    let nomor = |j: &uiautomation::UIElement| -> Option<isize> {
        j.get_native_window_handle().ok().map(Into::into)
    };
    let lama: Vec<isize> = jendela_word().iter().filter_map(&nomor).collect();

    // /w = buka Word dengan dokumen kosong baru.
    Command::new("cmd")
        .args(["/C", "start", "", "winword.exe", "/w"])
        .status()?;

    // Tunggu jendela dokumen BARU (paling lama 45 detik), lalu bawa ke depan.
    let mut baru = None;
    for _ in 0..90 {
        thread::sleep(Duration::from_millis(500));
        baru = jendela_word().into_iter().find(|j| {
            let judul = j.get_name().unwrap_or_default();
            nomor(j).is_some_and(|n| !lama.contains(&n))
                && (judul.starts_with("Document") || judul.starts_with("Dokumen"))
        });
        if baru.is_some() {
            break;
        }
    }
    let Some(word) = baru else {
        let judul: Vec<String> = jendela_word()
            .iter()
            .filter_map(|j| j.get_name().ok())
            .collect();
        return Err(format!(
            "Dokumen baru Word tidak muncul, tidak ada yang diketik. Jendela Word yang terlihat: {judul:?}"
        )
        .into());
    };
    let _ = word.set_focus();
    thread::sleep(Duration::from_secs(1));
    // Atur layar dulu, lalu kembali ke Word sebelum mengetik.
    atur_dulu(terminal, None);
    word.set_focus()?;
    thread::sleep(Duration::from_millis(500));

    let dokumen = auto
        .create_matcher()
        .from(word.clone())
        .control_type(ControlType::Document)
        .depth(20)
        .timeout(5000)
        .find_first()?;
    let hwnd: isize = word.get_native_window_handle()?.into();
    dokumen.set_focus()?;
    for (i, baris) in teks.lines().enumerate() {
        // Berhenti kalau pengguna pindah ke jendela lain.
        if unsafe { GetForegroundWindow() } != hwnd {
            return Err("Fokus pindah dari Word, berhenti mengetik.".into());
        }
        if i > 0 {
            dokumen.send_keys("{enter}", 10)?;
        }
        // "# " dan "## " menjadi gaya Heading 1 dan Heading 2 milik Word.
        let isi = if let Some(judul) = baris.strip_prefix("## ") {
            dokumen.send_keys("{ctrl}{alt}2", 10)?;
            judul
        } else if let Some(judul) = baris.strip_prefix("# ") {
            dokumen.send_keys("{ctrl}{alt}1", 10)?;
            judul
        } else {
            baris
        };
        dokumen.send_text(isi, 1)?;
    }
    Ok(())
}
