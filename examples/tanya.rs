use serde_json::{json, Value};
use std::{env, error::Error, io};

fn main() -> Result<(), Box<dyn Error>> {
    let key = env::var("AXON_API_KEY")?;
    let alamat = env::var("AXON_BASE_URL").unwrap_or("http://localhost:20128/v1".into());
    let model = env::var("AXON_MODEL").unwrap_or("kgw/openai/gpt-6-luna".into());

    println!("Mau minta apa?");
    let mut perintah = String::new();
    io::stdin().read_line(&mut perintah)?;

    let respons = reqwest::blocking::Client::new()
        .post(format!("{alamat}/chat/completions"))
        .bearer_auth(key)
        .json(&json!({
            "model": model,
            "stream": false,
            "messages": [{ "role": "user", "content": perintah.trim() }]
        }))
        .send()?;

    let status = respons.status();
    let isi = respons.text()?;
    if !status.is_success() {
        println!("Gagal ({status}): {isi}");
        return Ok(());
    }

    let data: Value = serde_json::from_str(&isi)?;
    match data["choices"][0]["message"]["content"].as_str() {
        Some(jawaban) => println!("{jawaban}"),
        None => println!("Jawaban tidak terbaca: {isi}"),
    }
    Ok(())
}
