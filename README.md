# Axon

Agen komputer desktop untuk Windows 11, ditulis dengan Rust. Proyek ini masih
berkembang bertahap.

## Persyaratan

- Windows 11
- Rust toolchain melalui [rustup](https://rustup.rs)
- Microsoft Visual Studio Build Tools dengan workload **Desktop development
  with C++** (MSVC dan Windows SDK)

## Menjalankan Axon

Dari folder proyek:

```powershell
cargo run
```

Latihan pertama menerima perintah sederhana untuk membuka aplikasi dalam daftar
izin: `notepad`, `word`, `kalkulator`, dan `explorer`. Contoh: `buka notepad`.
Ketik `keluar` untuk menutup program.

## Contoh UI Automation Notepad

Contoh terpisah berada di `examples/`. Kode contoh mencari jendela Notepad dan
mencetak elemen UI Automation yang tersedia:

```powershell
cargo run --example lihat_ui
```

Contoh latihan mengetik akan menjalankan Notepad, mencoba membuka tab baru, lalu
mengetik kalimat uji. Gunakan hanya pada Notepad dengan dokumen kosong:

```powershell
cargo run --example ketik
```

Nama elemen UI seperti tombol tab baru dapat bergantung pada bahasa dan versi
Windows/Notepad. Contoh itu adalah latihan, bukan fitur yang dijamin berfungsi
di semua konfigurasi.

## Contoh permintaan model lewat 9Router

Contoh ini membaca satu perintah dari terminal dan mengirimkannya ke API
chat-completions yang kompatibel dengan OpenAI. Pastikan 9Router berjalan di
komputer sebelum memakainya:

```powershell
$env:AXON_API_KEY = "<API key 9Router>"
cargo run --example tanya
```

Ganti nilai placeholder dengan API key di terminal lokal; jangan commit atau
mengirimkan key melalui chat. Secara default, contoh memakai
`http://localhost:20128/v1` dan model `kgw/openai/gpt-6-luna`. Jika perlu
mengganti endpoint atau model untuk terminal yang aktif:

```powershell
$env:AXON_BASE_URL = "http://localhost:20128/v1"
$env:AXON_MODEL = "kc/openai/gpt-6-luna"
cargo run --example tanya
```

Sambungan langsung ke 9Router belum teruji; pastikan URL, port, model, dan
kredensial sesuai konfigurasi 9Router-mu. Jangan commit `config.toml`, `.env`,
API key, atau data pribadi.
