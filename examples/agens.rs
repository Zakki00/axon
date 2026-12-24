use serde_json::{json, Value};
use std::{env, error::Error, io, io::Write, process::Command, thread, time::Duration};
use uiautomation::patterns::UIInvokePattern;
use uiautomation::types::ControlType;
use uiautomation::{UIAutomation, UIElement};

type Hasil<T> = Result<T, Box<dyn Error>>;

const PETUNJUK: &str = r#"Kamu Axon, agen di Windows. Balas HANYA satu objek JSON, pilih salah satu:
{"aksi":"buka","app":"notepad|word|kalkulator|explorer"}
{"aksi":"tulis","teks":"isi yang diketik di tab baru Notepad, tanpa markdown"}
{"aksi":"jawab","teks":"jawaban singkat, atau alasan tidak bisa"}
"tulis" sudah otomatis membuka Notepad."#;

fn tanya_model(perintah: &str) -> Hasil<Value> {
    let key = env::var("AXON_API_KEY")?;
    let alamat = env::var("AXON_BASE_URL").unwrap_or("http://localhost:20128/v1".into());
    let model = env::var("AXON_MODEL").unwrap_or("gq/openai/gpt-oss-120b".into());

    let isi = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(120))
        .build()?
        .post(format!("{alamat}/chat/completions"))
        .bearer_auth(key)
        .json(&json!({
            "model": model,
            "stream": false,
            "messages": [
                { "role": "system", "content": PETUNJUK },
                { "role": "user", "content": perintah }
            ]
        }))
        .send()?
        .text()?;

    let data: Value = serde_json::from_str(&isi)?;
    let teks = data["choices"][0]["message"]["content"]
        .as_str()
        .ok_or_else(|| format!("Model gagal menjawab: {isi}"))?;

    // Ambil bagian JSON saja, kalau model menambahkan kata lain.
    match (teks.find('{'), teks.rfind('}')) {
        (Some(awal), Some(akhir)) if awal < akhir => Ok(serde_json::from_str(&teks[awal..=akhir])?),
        _ => Err(format!("Jawaban bukan JSON: {teks}").into()),
    }
}

fn buka(app: &str) -> Hasil<()> {
    // Hanya aplikasi di daftar ini yang boleh dibuka.
    let program = match app {
        "notepad" => "notepad.exe",
        "word" => "winword.exe",
        "kalkulator" => "calc.exe",
        "explorer" => "explorer.exe",
        _ => return Err(format!("Aplikasi tidak diizinkan: {app}").into()),
    };
    Command::new("cmd")
        .args(["/C", "start", "", program])
        .status()?;
    Ok(())
}

fn jumlah_tab(automation: &UIAutomation, notepad: &UIElement) -> Hasil<usize> {
    let tab = automation
        .create_matcher()
        .from(notepad.clone())
        .control_type(ControlType::TabItem)
        .timeout(3000)
        .find_all()?;
    Ok(tab.len())
}

fn tulis(teks: &str) -> Hasil<()> {
    buka("notepad")?;
    thread::sleep(Duration::from_secs(2));

    let automation = UIAutomation::new()?;
    let notepad = automation
        .create_matcher()
        .classname("Notepad")
        .timeout(5000)
        .find_first()?;

    let sebelum = jumlah_tab(&automation, &notepad)?;
    let tombol = automation
        .create_matcher()
        .from(notepad.clone())
        .name("Add New Tab")
        .timeout(3000)
        .find_first()?;
    let pola: UIInvokePattern = tombol.get_pattern()?;
    pola.invoke()?;
    thread::sleep(Duration::from_secs(1));

    // Jangan mengetik kalau tab baru tidak terbuka.
    if jumlah_tab(&automation, &notepad)? <= sebelum {
        return Err("Tab baru tidak terbuka, tidak ada yang diketik.".into());
    }

    let editor = automation
        .create_matcher()
        .from(notepad.clone())
        .control_type(ControlType::Document)
        .timeout(3000)
        .find_first()?;

    for (nomor, baris) in teks.lines().enumerate() {
        if nomor > 0 {
            editor.send_keys("{enter}", 10)?;
        }
        editor.send_text(baris, 5)?;
    }
    Ok(())
}

fn jalankan(perintah: &str) -> Hasil<()> {
    let aksi = tanya_model(perintah)?;
    let teks = aksi["teks"].as_str().unwrap_or("");

    match aksi["aksi"].as_str() {
        Some("buka") => buka(aksi["app"].as_str().unwrap_or(""))?,
        Some("tulis") => tulis(teks)?,
        Some("jawab") => println!("{teks}"),
        _ => println!("Aksi tidak dikenal: {aksi}"),
    }
    Ok(())
}

fn main() -> Hasil<()> {
    println!("Axon siap. Ketik 'keluar' untuk berhenti.");
    loop {
        print!("> ");
        io::stdout().flush()?;

        let mut input = String::new();
        if io::stdin().read_line(&mut input)? == 0 {
            break;
        }
        match input.trim() {
            "keluar" => break,
            "" => continue,
            perintah => {
                if let Err(e) = jalankan(perintah) {
                    println!("Gagal: {e}");
                }
            }
        }
    }
    Ok(())
}
