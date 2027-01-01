# Axon

Axon adalah agen desktop eksperimental untuk Windows 11, ditulis dengan Rust. Aplikasi memiliki launcher, panel GUI kecil, dan mode terminal. Axon memakai Windows UI Automation serta model melalui API yang kompatibel dengan OpenAI, biasanya 9Router lokal.

> Otomasi aplikasi dapat salah memilih elemen atau melaporkan hasil yang keliru. Periksa hasil tindakan penting sendiri. Jangan gunakan pada data sensitif tanpa memahami bahwa konteks layar yang diizinkan dapat dikirim ke penyedia model.

## Persyaratan

- Windows 11.
- Rust stable melalui [rustup](https://rustup.rs).
- Visual Studio Build Tools dengan workload **Desktop development with C++** (MSVC dan Windows SDK).
- 9Router dan Node.js bila launcher diminta menyalakan 9Router sendiri. Alternatifnya, jalankan server API yang kompatibel dan atur endpoint lewat `AXON_BASE_URL`.
- API key untuk model melalui `AXON_API_KEY`.

## Build dan jalankan

Dari folder proyek, build semua binary terlebih dahulu. Launcher membuka panel sebagai proses terpisah dan memerlukan `axon-panel.exe` di samping `axon.exe`:

```powershell
cargo build
$env:AXON_API_KEY = "<API key 9Router>"
cargo run
```

`cargo run` menjalankan launcher Axon. Launcher memeriksa layanan lokal di port `20128`, mencoba menyalakan 9Router bila belum aktif, lalu membuka panel. Untuk memakai terminal interaktif tanpa panel:

```powershell
cargo run -- terminal
```

Untuk menjalankan panel secara langsung (setelah binary utama tersedia):

```powershell
cargo run --bin axon-panel
```

Pengaturan model dibaca dari environment variable:

| Variabel | Kegunaan | Default |
|---|---|---|
| `AXON_API_KEY` | API key bearer untuk permintaan model; wajib saat memakai model | Tidak ada |
| `AXON_BASE_URL` | URL dasar API chat-completions | `http://localhost:20128/v1` |
| `AXON_MODEL` | ID model di penyedia yang dipakai | `cx/gpt-6-luna` |

Contoh mengganti endpoint atau model hanya untuk sesi PowerShell saat ini:

```powershell
$env:AXON_BASE_URL = "http://localhost:20128/v1"
$env:AXON_MODEL = "<ID model di 9Router>"
```

Jangan menaruh API key di source, README, log, patch, atau commit. `.env` dan `config.toml` tidak dibaca otomatis oleh kode saat ini.

## Perintah

Di panel atau terminal, masukkan perintah bahasa alami. Perintah khusus:

- `tujuan <tujuan>` — model menyusun rencana bertahap dan Axon menjalankan tiap tahap. Kemajuan sementara disimpan di `rencana.json`.
- `lanjutkan` — mencoba melanjutkan rencana tersimpan.
- `jawab soal <nama chat> [pakai <ai>] [simpan <folder>]` — alur soal berbasis gambar di WhatsApp. Jika tidak memakai `simpan`, Axon meminta persetujuan sebelum mengirim jawaban; jika memakai `simpan`, Axon meminta persetujuan sebelum menulis jawaban ke folder.
- `keluar` — keluar dari sesi terminal/panel.
- `Esc` — menghentikan proses Axon yang sedang berjalan.

Agen juga memiliki aksi untuk membuka/mengatur jendela, membaca elemen UI, klik dan ketik, mengambil screenshot, mencari atau mengelola berkas, memakai Word/Notepad, dan membuka layanan AI melalui aplikasi/halaman yang didukung. Siklus agen dibatasi hingga 25 langkah per tugas. Beberapa tindakan berisiko meminta persetujuan.

## Privasi dan batasan

- Axon tidak mengisi kata sandi atau OTP.
- Daftar aplikasi/jendela yang dikecualikan, dan izin tambahan, dikelola melalui `kecuali.txt` dan `izinkan.txt`; WhatsApp hanya diizinkan untuk dibaca jika diminta secara eksplisit atau tercantum di izin.
- Isi layar yang dibaca dan konteks tugas dapat dikirim ke model. Pengecualian berbasis judul jendela bukan jaminan keamanan menyeluruh.
- Periksa hasil akhir sebelum mengandalkan tindakan agent, khususnya pada alur multi-tahap dan aplikasi pihak ketiga.

## Contoh

Contoh mandiri ada di `examples/`:

- `lihat_ui` dan `periksa` — inspeksi elemen UI.
- `ketik` — latihan mengetik di Notepad.
- `tanya` dan `tanya_gambar` — permintaan model teks/gambar lewat API.
- `agens` dan `loop_agen` — latihan loop agen.
- `jawab_soal`, `salin_gambar`, dan `kirim_jawaban` — bagian dari alur soal/gambar.

Contoh API teks:

```powershell
$env:AXON_API_KEY = "<API key 9Router>"
cargo run --example tanya
```

Pastikan URL, model, dan key cocok dengan konfigurasi server API yang aktif.

## Pemeriksaan

```powershell
cargo fmt --check
cargo check --all-targets
cargo test --all-targets
```

Saat ini perintah test dapat selesai dengan `0 tests`; itu hanya memastikan target dapat dibangun, bukan bukti bahwa alur UI sudah teruji end-to-end.
