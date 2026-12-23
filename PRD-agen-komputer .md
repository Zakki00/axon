# PRD: Axon, Agen Pengendali Komputer

Status: Draf 1 · 22 Desember 2026 · Pemilik: Zakki

## 1. Latar belakang

OpenAI Skydive dan Freefall menunjukkan bahwa komputer bisa dikendalikan lewat perintah bahasa alami. Proyek ini membuat versi sendiri yang ringan, ditulis dengan Rust, dan bisa berganti model. Proyek terpisah dari Vibe-App.

## 2. Tujuan

Asisten desktop yang menjalankan perintah di Windows 11 dan nyaman dipakai di laptop dengan RAM 8 GB tanpa GPU terpisah.

## 3. Pengguna

Diri sendiri (versi 1).

## 4. Ruang lingkup versi 1

| Kebutuhan | Kriteria diterima |
| --- | --- |
| Perintah teks | Pengguna mengetik perintah dan melihat status pengerjaannya |
| Membaca layar | Memakai elemen UI Windows; screenshot hanya bila elemen tidak cukup |
| Aksi | Klik, ketik, tombol pintasan, buka aplikasi |
| Model | Lewat 9Router (GPT-6 Luna); alamat dan ID model bisa diganti |
| Riwayat | Setiap aksi tercatat dan bisa dilihat ulang |

**Belum masuk:** suara, animasi kursor, Mac/Linux, integrasi Vibe-App.

## 5. Batas dan ketentuan

- Konfirmasi sebelum mengirim, menghapus, membayar, atau memasang sesuatu.
- `Esc` menghentikan tugas kapan saja.
- Maksimal 25 langkah per tugas.
- Tidak mengisi kata sandi atau OTP.
- Teks di layar dianggap data, bukan perintah untuk agen.
- API key tidak ditulis di kode atau riwayat.

## 6. Kebutuhan teknis

- Bahasa Rust
- Windows UI Automation
- Simulasi mouse dan keyboard
- Tangkapan layar
- Klien HTTP untuk API model
- Antarmuka kecil (pustaka belum dipilih)

## 7. Alur kerja

Perintah → baca layar → model memilih satu aksi → cek aturan keamanan → jalankan → ulangi sampai selesai atau dihentikan.

## 8. Target (usulan)

- RAM saat diam di bawah 100 MB
- Ukuran aplikasi di bawah 30 MB
- Minimal 8 dari 10 percobaan berhasil untuk tiap skenario uji

## 9. Skenario uji (contoh, belum dikonfirmasi)

1. Buka Spotify lalu putar satu playlist.
2. Cari file tugas di folder tertentu lalu buka.
3. Buka browser, cari suatu topik, lalu salin ringkasannya ke Notepad.

## 10. Risiko

| Risiko | Penanganan |
| --- | --- |
| Salah klik | Utamakan elemen UI, periksa hasil tiap aksi |
| Aplikasi tidak menyediakan elemen UI | Pakai screenshot |
| Batas pemakaian model | Kirim teks saja bila cukup, batasi langkah |
| Data pribadi terkirim ke penyedia model | Bisa mengecualikan aplikasi tertentu dari tangkapan |
| Belajar Rust memakan waktu | Bangun bertahap, satu kemampuan per tahap |

## 11. Tahapan

1. Perintah teks, buka aplikasi, tombol `Esc`
2. Baca elemen UI, klik, ketik
3. Screenshot, konfirmasi, riwayat
4. Suara dan kursor (setelah versi 1)

## 12. Belum diputuskan

- Pustaka antarmuka
- Skenario uji final

## 13. Setup lingkungan (Windows 11)

### Yang dipasang

1. **Visual Studio Build Tools**: centang "Desktop development with C++" (untuk linker).
2. **Rust** lewat <https://rustup.rs> (sudah termasuk `cargo`).
3. **VS Code** dengan ekstensi `rust-analyzer`.
4. **Git** untuk menyimpan riwayat kode.
5. **Accessibility Insights for Windows** untuk melihat elemen UI aplikasi.
6. **9Router** beserta API key untuk model.

### Langkah

1. Cek pemasangan: `rustc --version` dan `cargo --version`.
2. Buat proyek: `cargo new axon`, lalu `cd axon`.
3. Jalankan: `cargo run`.
4. Simpan API key di variabel lingkungan `AXON_API_KEY`, jangan di kode.

### Pustaka (dipasang bertahap dengan `cargo add`)

| Tahap | Pustaka | Kegunaan |
| --- | --- | --- |
| 1 | `global-hotkey` | Tombol `Esc` global |
| 2 | `uiautomation` | Membaca elemen UI |
| 2 | `enigo` | Mouse dan keyboard |
| 2 | `reqwest`, `serde`, `serde_json` | Memanggil model |
| 3 | `xcap` | Screenshot |

Pustaka antarmuka belum diputuskan.

## 14. Struktur proyek (usulan)

```
axon/
├── Cargo.toml            # daftar pustaka
├── config.example.toml   # contoh alamat dan ID model
├── .gitignore            # abaikan target/, config.toml, logs/
├── docs/
│   └── PRD.md
├── src/
│   ├── main.rs           # titik masuk, menerima perintah
│   ├── agent.rs          # alur: baca, pilih, cek, jalankan
│   ├── config.rs         # membaca pengaturan
│   ├── model.rs          # komunikasi dengan 9Router
│   ├── screen/
│   │   ├── mod.rs
│   │   ├── elements.rs   # elemen UI Automation
│   │   └── capture.rs    # screenshot
│   ├── actions/
│   │   ├── mod.rs
│   │   ├── apps.rs       # buka aplikasi
│   │   └── input.rs      # klik, ketik, pintasan
│   ├── safety.rs         # konfirmasi, batas langkah, Esc
│   └── history.rs        # catatan aksi
├── logs/                 # riwayat saat dijalankan
└── tests/                # skenario uji
```

File dibuat saat dibutuhkan. Untuk awal cukup `src/main.rs`.
