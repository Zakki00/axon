# PRD: Axon, Agen Pengendali Komputer

Status: dokumen hidup — diperbarui 1 Januari 2027

Pemilik: Zakki

Repository: <https://github.com/Zakki00/axon>

Dokumen ini mempertahankan arah produk awal dan mencatat implementasi yang ada di source saat ini. **“Ada di kode” tidak berarti sudah lolos uji end-to-end.** Status pengujian runtime ditulis terpisah agar kemampuan yang baru dikompilasi tidak dianggap tervalidasi.

## 1. Latar belakang

Axon adalah asisten desktop Windows yang menerima perintah bahasa alami dan menjalankan aksi melalui UI Automation, mouse, dan keyboard. Proyek ini ditulis dengan Rust dan memakai model melalui endpoint API yang kompatibel dengan OpenAI, biasanya 9Router lokal. Axon dikembangkan terpisah dari Vibe-App.

## 2. Tujuan produk

Menyediakan asisten desktop yang dapat membantu pengguna mengoperasikan aplikasi Windows dari perintah teks, menampilkan status dan riwayat, serta meminta persetujuan untuk aksi yang berisiko.

Target awalnya adalah penggunaan pribadi pada Windows 11, termasuk laptop tanpa GPU khusus. Target performa dan keberhasilan yang pernah diajukan masih merupakan sasaran, bukan hasil pengukuran yang sudah dibuktikan.

## 3. Pengguna dan prinsip

- Pengguna versi awal: pemilik proyek.
- Axon berperan sebagai **asisten**, bukan pekerja yang melakukan aksi eksternal tanpa kontrol pengguna.
- Aksi harus dapat dihentikan; pengguna dapat menghentikan proses dengan `Esc`.
- Model dapat keliru membaca UI atau melaporkan hasil. Hasil tindakan penting harus diperiksa pengguna.

## 4. Ruang lingkup dan status implementasi

| Kebutuhan | Implementasi saat ini | Status |
|---|---|---|
| Memasukkan perintah teks dan melihat status | Mode terminal serta panel eframe/egui | Ada di kode; uji runtime panel menyeluruh masih diperlukan |
| Membaca UI aplikasi Windows | Windows UI Automation, daftar elemen dan perubahan layar | Ada di kode; cakupan bergantung pada dukungan aksesibilitas aplikasi |
| Screenshot dan aksi visual | Pengambilan screenshot serta input mouse/keyboard di modul `mata` | Ada di kode; bukan jaminan setiap aplikasi dapat dikendalikan |
| Meminta bantuan model | API chat-completions via `reqwest`, dengan key, endpoint, dan model dari environment | Ada di kode; perlu konfigurasi layanan aktif |
| Riwayat | Log lokal dan kartu riwayat panel | Ada di kode |
| Aksi umum | Buka aplikasi, klik, klik berurutan/kanan, ketik, tombol, gulir, seret, foto, pengaturan jendela | Ada di kode; hasil perlu diverifikasi per aplikasi |
| Pengelolaan jendela | Split, susun beberapa jendela, Snap Layout, minimalkan/maksimalkan/tutup | Ada di kode; bergantung pada Windows dan aplikasi |
| Operasi berkas | Daftar, cari, info, buka, buat folder, hapus, ubah nama, pindah, dan dialog tertentu | Ada di kode; operasi destruktif memerlukan persetujuan sesuai aturan |
| Otomasi Word dan Notepad | Menulis/memformat/menyimpan Word, gambar Word, operasi tab Notepad | Ada di kode; pengujian langsung tetap diperlukan |
| Tujuan multi-langkah | `tujuan ...` menyusun rencana; `lanjutkan` meneruskan progres dari `rencana.json` | Ada di kode; keberhasilan setiap alur belum dijamin |
| Alur soal WhatsApp | Mengambil gambar dari chat, meminta AI, kemudian menyimpan atau menempel/mengirim setelah konfirmasi | Ada di kode; belum tervalidasi end-to-end untuk semua versi WhatsApp/AI |
| Input/output suara | Belum tersedia pada implementasi saat ini | Belum |
| Dukungan macOS/Linux | Implementasi bergantung pada API Windows | Di luar cakupan saat ini |

## 5. Perintah pengguna

- `tujuan <tujuan>` — minta model menyusun hingga 12 langkah lalu jalankan langkah demi langkah. Progres yang belum selesai disimpan pada `rencana.json` di direktori kerja.
- `lanjutkan` — membaca dan melanjutkan `rencana.json` yang tersedia.
- `jawab soal <nama chat> [pakai <ai>] [simpan <folder>]` — menjalankan alur soal berbasis gambar WhatsApp. Tanpa opsi simpan, Axon meminta persetujuan sebelum mengirim; dengan opsi simpan, Axon meminta persetujuan sebelum menulis jawaban ke folder.
- Perintah bahasa alami lainnya — diteruskan ke jalur cepat atau loop agen.
- `keluar` — menutup sesi interaktif.
- `Esc` — menghentikan proses Axon.

Loop agen membatasi satu tugas hingga 25 langkah. Rencana tujuan membatasi rencana sampai 12 langkah; tahap gagal dicoba ulang satu kali sebelum menunggu `lanjutkan`.

## 6. Arsitektur dan alur kerja

Alur umum: launcher → panel/terminal → baca UI → pilih satu aksi melalui jalur cepat atau model → periksa aturan pengaman → jalankan aksi → periksa perubahan UI → lanjut atau laporkan hasil.

Mode panel menjalankan binary utama sebagai proses anak. Panel mengirim perintah/jawaban melalui stdin, membaca keluaran proses, dan menampilkan status serta riwayat.

| Komponen | Tanggung jawab |
|---|---|
| `src/main.rs` | Entry point, pemilihan launcher/mode terminal, routing `tujuan`, `lanjutkan`, dan `jawab soal`. |
| `src/bin/axon-panel.rs` | Panel eframe/egui, proses Axon anak, status, riwayat, pertanyaan, animasi dan interaksi panel. |
| `src/luncur.rs` | Memeriksa 9Router lokal dan menjalankannya bila tersedia, lalu meluncurkan panel. |
| `src/agen.rs`, `src/petunjuk.rs` | Konteks dan siklus agen, instruksi model, eksekusi aksi, verifikasi dan batas langkah. |
| `src/model.rs` | Klien blocking untuk endpoint chat-completions, JSON, retry terbatas pada rate limit. |
| `src/layar.rs`, `src/mata.rs`, `src/kursor.rs` | Baca UI, screenshot/input visual, pengecualian, dan overlay kursor. |
| `src/rencana.rs` | Perencanaan bertahap dan penyimpanan progres. |
| `src/jalur_cepat.rs` | Pengenalan kode untuk beberapa perintah umum tanpa permintaan model. |
| `src/jendela.rs`, `src/tutup.rs` | Pencarian/tata jendela, penutupan, dan dialog simpan. |
| `src/berkas.rs` | Operasi berkas/folder. |
| `src/word.rs`, `src/notepad.rs` | Integrasi Microsoft Word dan tab Notepad. |
| `src/layanan.rs`, `src/soal.rs` | Layanan AI berbasis aplikasi/halaman dan alur soal WhatsApp. |
| `src/sistem.rs` | Logging lokal, persetujuan berbasis kata berisiko, hotkey `Esc`, dan FFI Windows. |

## 7. Pengaman dan privasi

- Axon tidak mengisi kata sandi atau OTP.
- `Esc` memantau keyboard dan menghentikan proses Axon.
- Persetujuan tindakan dipicu antara lain oleh kata kunci kirim, hapus, bayar, pasang, simpan, unggah/serahkan dan nama tipe file executable tertentu. Pengaman berbasis kata kunci bukan pengganti penilaian pengguna.
- Aplikasi/jendela tertentu dikecualikan dari pembacaan; pengecualian tambahan dapat disimpan di `kecuali.txt`. Layanan AI atau nama tambahan dapat diizinkan melalui `izinkan.txt`. WhatsApp hanya dibaca bila diminta dalam perintah atau diizinkan.
- Isian bertipe password tidak dimasukkan ke daftar isi UI yang dikirim. Screenshot dan elemen lain yang diizinkan tetap dapat memuat data pribadi.
- Judul jendela dipakai untuk sebagian pemeriksaan privasi, sehingga salah klasifikasi tetap mungkin. Jangan gunakan pada informasi sensitif tanpa peninjauan.
- API key hanya dibaca dari `AXON_API_KEY`; key tidak boleh ditulis di source, dokumentasi, file patch, commit, atau log.
- `rencana.json` dan `logs/riwayat.log` dapat memuat tujuan atau keluaran pengguna. Jangan commit data runtime/pribadi ke repository publik.
- Aksi pada aplikasi eksternal atau transaksi harus ditinjau pengguna, termasuk penerima dan konten, sebelum menyetujui.

## 8. Kebutuhan teknis

Implementasi saat ini Windows-only. Dependency langsung di `Cargo.toml`:

| Crate | Versi deklarasi | Kegunaan |
|---|---|---|
| `eframe` | `=0.31.1` | Panel GUI berbasis egui (fitur `glow`, `default_fonts`). |
| `reqwest` | `0.12` | HTTP blocking dan JSON untuk API model. |
| `serde_json` | `1` | Baca/tulis payload dan aksi JSON. |
| `uiautomation` | `=0.25.1` | Windows UI Automation. |

Kode juga menggunakan API Windows melalui FFI dan PowerShell/COM untuk sebagian otomasi Word. `global-hotkey`, `enigo`, dan `xcap` bukan dependency langsung saat ini. `Cargo.lock` mengunci dependency transitif.

## 9. Setup dan penggunaan

### Persyaratan

1. Windows 11.
2. Rust stable melalui rustup.
3. Microsoft Visual Studio Build Tools dengan workload **Desktop development with C++**, MSVC, dan Windows SDK.
4. 9Router/Node.js jika memakai launcher untuk menjalankan 9Router secara otomatis; atau endpoint model kompatibel OpenAI yang tersedia.
5. API key yang sah untuk penyedia model.

### Build dan jalankan

```powershell
cargo build
$env:AXON_API_KEY = "<API key>"
cargo run
```

`cargo run` menjalankan launcher sesuai `default-run = "axon"`. Untuk terminal langsung:

```powershell
cargo run -- terminal
```

Panel langsung:

```powershell
cargo run --bin axon-panel
```

Panel langsung memerlukan `axon.exe` yang telah dibangun di lokasi binary yang sama; launcher `cargo run` biasanya memeriksa/menyalakan layanan pada `127.0.0.1:20128` lalu meluncurkan panel.

### Konfigurasi model

| Variabel | Default | Catatan |
|---|---|---|
| `AXON_API_KEY` | tidak ada | Diperlukan saat memanggil model. |
| `AXON_BASE_URL` | `http://localhost:20128/v1` | URL dasar; kode menambahkan `/chat/completions`. |
| `AXON_MODEL` | `cx/gpt-6-luna` | ID model yang harus dikenal penyedia. |

Kode saat ini membaca environment variable; file `.env` atau `config.toml` tidak dimuat otomatis.

## 10. Kriteria dan pengujian

Perintah pemeriksaan lokal:

```powershell
cargo fmt --check
cargo check --all-targets
cargo test --all-targets
```

Target pengujian end-to-end yang perlu divalidasi pada Windows mencakup launcher/panel, pembatalan dengan `Esc`, tindakan berisiko, pengelolaan jendela, file, Word/Notepad, mode tujuan, serta koneksi dan alur WhatsApp/AI. `cargo check` membuktikan target dapat dibangun, bukan perilaku runtime. Per `1 Januari 2027`, test harness melaporkan 0 test; skenario performa dan target keberhasilan juga belum diukur secara sistematis.

Sasaran awal yang masih perlu diputuskan/diukur: RAM idle <100 MB, ukuran aplikasi <30 MB, serta tingkat keberhasilan minimal 8 dari 10 percobaan per skenario.

## 11. Risiko

| Risiko | Mitigasi saat ini / tindak lanjut |
|---|---|
| Salah klik atau aksi salah | Utamakan elemen UI, catat perubahan layar, dan minta pengguna memeriksa hasil; perlu pengujian per aplikasi. |
| Aplikasi tidak mengekspos UI Automation | Screenshot dan input visual tersedia sebagai jalur tambahan, tetapi tidak universal. |
| Model gagal, lambat, atau kena rate limit | Konfigurasi model/endpoint; retry terbatas untuk balasan rate limit; tetap perlu observabilitas dan uji gangguan. |
| Data pribadi terkirim ke penyedia model | Pengecualian/allow list dan tidak membaca kolom password; pemeriksaan judul tidak sempurna. |
| Aksi merusak data atau mengirim ke pihak lain | Persetujuan berbasis aturan dan konfirmasi alur khusus; pengguna wajib memeriksa target/konten. |
| UI berubah antarversi/bahasa | Selector UIA bisa tidak cocok; perlu pengujian ulang setelah pembaruan aplikasi. |
| Rencana atau log berisi data pengguna | Simpan lokal, jangan masukkan file runtime ke repo publik. |

## 12. Tahapan lanjutan

1. Uji launcher dan panel secara langsung pada beberapa konfigurasi DPI/monitor.
2. Bangun test unit untuk parsing aksi, jalur cepat, aturan persetujuan, dan pencocokan jendela.
3. Validasi alur tujuan multi-langkah dan pemulihan setelah gagal.
4. Ulangi pengujian Word, Excel, Notepad, WhatsApp, dan halaman AI dengan data dummy.
5. Pertimbangkan input/output suara sebagai fitur masa depan setelah pengaman dan uji dasar stabil.
