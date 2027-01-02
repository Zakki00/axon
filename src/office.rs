//! Microsoft Office lewat COM. Skripnya ditulis model; panduan tiap aplikasi ada di panduan/office.

use crate::{layar::tanya_ya, sistem::*, terminal::powershell, Hasil};

// Nama aplikasi, ProgID COM (kosong berarti tanpa COM), dan panduannya.
const APLIKASI: [(&str, &str, &str); 8] = [
    (
        "word",
        "Word.Application",
        include_str!("../panduan/office/word.md"),
    ),
    (
        "excel",
        "Excel.Application",
        include_str!("../panduan/office/excel.md"),
    ),
    (
        "powerpoint",
        "PowerPoint.Application",
        include_str!("../panduan/office/powerpoint.md"),
    ),
    (
        "outlook",
        "Outlook.Application",
        include_str!("../panduan/office/outlook.md"),
    ),
    (
        "access",
        "Access.Application",
        include_str!("../panduan/office/access.md"),
    ),
    (
        "visio",
        "Visio.Application",
        include_str!("../panduan/office/visio.md"),
    ),
    (
        "project",
        "MSProject.Application",
        include_str!("../panduan/office/project.md"),
    ),
    ("lainnya", "", include_str!("../panduan/office/lainnya.md")),
];

fn cari(app: &str) -> Hasil<(&'static str, &'static str)> {
    APLIKASI
        .iter()
        .find(|(nama, _, _)| nama.eq_ignore_ascii_case(app.trim()))
        .map(|(_, progid, panduan)| (*progid, *panduan))
        .ok_or_else(|| format!("Aplikasi Office tidak dikenal: {app}. Pakai \"lainnya\".").into())
}

pub(crate) fn panduan(app: &str) -> Hasil<String> {
    Ok(cari(app)?.1.to_string())
}

// Memakai aplikasi yang sudah terbuka; kalau belum ada, membukanya.
fn pembuka(progid: &str) -> String {
    format!(
        "$ErrorActionPreference = 'Stop'\n\
         try {{ $app = [Runtime.InteropServices.Marshal]::GetActiveObject('{progid}') }}\n\
         catch {{ $app = New-Object -ComObject '{progid}' }}\n\
         try {{ $app.Visible = $true }} catch {{ }}\n"
    )
}

// Mengirim juga dikonfirmasi, karena tidak bisa ditarik kembali.
fn berisiko(skrip: &str) -> bool {
    let kecil = skrip.to_lowercase();
    hapus_atau_bayar(&kecil) || kecil.contains(".send(") || kecil.contains("send-mailmessage")
}

// None berarti pengguna menolak.
pub(crate) fn jalankan_office(app: &str, skrip: &str) -> Hasil<Option<String>> {
    let (progid, _) = cari(app)?;
    if progid.is_empty() {
        return Err(
            "Aplikasi ini tidak punya COM; pakai lihat, klik, ketik, atau terminal.".into(),
        );
    }
    if skrip.trim().is_empty() {
        return Err("Skrip Office kosong.".into());
    }
    if berisiko(skrip) || !mode_penuh() {
        println!("Skrip {app}:\n{skrip}");
        // tanya_ya melewati teks tanpa kata hapus/bayar di mode penuh, jadi diberi penanda.
        let label = if berisiko(skrip) {
            "hapus/kirim/bayar"
        } else {
            "skrip"
        };
        if !tanya_ya(&format!("jalankan {label} di {app}"))? {
            return Ok(None);
        }
    }
    powershell(&format!("{}{skrip}", pembuka(progid)), "").map(Some)
}

#[cfg(test)]
mod tes {
    use super::*;

    #[test]
    fn kirim_dan_hapus_dikonfirmasi() {
        assert!(berisiko("$m.Send()"));
        assert!(berisiko("$s.Rows.Item(1).Delete()"));
        assert!(!berisiko("$m.Display()"));
        assert!(!berisiko("$d | Format-Table"));
    }

    #[test]
    fn semua_aplikasi_punya_panduan() {
        for (nama, _, _) in APLIKASI {
            assert!(!panduan(nama).unwrap().is_empty());
        }
        assert!(panduan("paint").is_err());
    }
}
