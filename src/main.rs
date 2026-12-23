use std::io::{self, Write};
use std::process::Command;

// Hanya aplikasi di daftar ini yang boleh dibuka.
fn cari_aplikasi(nama: &str) -> Option<&'static str> {
    match nama {
        "notepad" => Some("notepad.exe"),
        "word" => Some("winword.exe"),
        "kalkulator" => Some("calc.exe"),
        "explorer" => Some("explorer.exe"),
        _ => None,
    }
}

fn main() {
    println!("Axon siap. Contoh: buka notepad. Ketik 'keluar' untuk berhenti.");

    loop {
        print!("> ");
        io::stdout().flush().expect("gagal menampilkan teks");

        let mut input = String::new();
        if io::stdin()
            .read_line(&mut input)
            .expect("gagal membaca input")
            == 0
        {
            break;
        }
        let perintah = input.trim().to_lowercase();

        if perintah == "keluar" {
            break;
        }

        match perintah.strip_prefix("buka ").and_then(cari_aplikasi) {
            // "start" bisa menemukan aplikasi seperti Word yang tidak ada di PATH.
            Some(program) => match Command::new("cmd")
                .args(["/C", "start", "", program])
                .status()
            {
                Ok(status) if status.success() => println!("Perintah buka {program} dikirim."),
                _ => println!("Gagal membuka {program}."),
            },
            None => println!("Perintah belum dikenali."),
        }
    }
}
