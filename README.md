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

## Konfigurasi

`config.example.toml` adalah contoh konfigurasi lokal, bukan kredensial yang
siap digunakan. Jangan commit `config.toml`, `.env`, API key, atau data pribadi.
Tahap integrasi model 9Router belum diterapkan; alamat endpoint dan ID model
perlu ditetapkan sebelum membuat permintaan API.
