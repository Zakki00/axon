# Axon: rangkuman serah-terima (1 Januari 2027)

## Identitas proyek

- Axon adalah agen desktop eksperimental berbahasa alami untuk Windows 11, ditulis dengan Rust.
- Repository: <https://github.com/Zakki00/axon> (public).
- Commit yang menjadi acuan saat catatan ini diperbarui: `c494334` — `Polish Axon panel layout and interactions`.
- Model bawaan: `cx/gpt-6-luna` melalui API chat-completions kompatibel OpenAI, biasanya 9Router lokal.
- Endpoint bawaan: `http://localhost:20128/v1`.
- Variabel konfigurasi: `AXON_API_KEY`, `AXON_BASE_URL`, dan `AXON_MODEL`.

## Cara menjalankan

- `cargo build` membangun binary utama dan `axon-panel.exe`.
- `cargo run` memulai launcher. Launcher memeriksa port 20128, mencoba menyalakan 9Router melalui Node.js bila belum aktif, lalu membuka panel.
- `cargo run -- terminal` menjalankan mode terminal interaktif.
- `cargo run --bin axon-panel` menjalankan panel langsung; binary utama harus tersedia untuk proses Axon yang dijalankan panel.

## Struktur saat ini

`src/main.rs` adalah entry point dan mengarahkan perintah ke mode tujuan atau modul agen. `src/bin/axon-panel.rs` berisi panel eframe/egui. Modul-modul utama lainnya:

| File | Tanggung jawab |
|---|---|
| `src/luncur.rs` | Memeriksa/menyalakan 9Router dan meluncurkan panel. |
| `src/agen.rs` | Loop agen, konteks layar, aksi, batas 25 langkah, verifikasi, dan state sesi. |
| `src/petunjuk.rs` | Instruksi aksi yang dikirim ke model. |
| `src/model.rs` | Klien API model dengan konfigurasi environment variable. |
| `src/layar.rs`, `src/mata.rs` | UI Automation, pembacaan elemen, screenshot, input mouse/keyboard. |
| `src/kursor.rs` | Overlay kursor beranimasi untuk aksi Axon. |
| `src/rencana.rs` | Rencana tujuan bertahap; progres tersimpan sementara di `rencana.json`. |
| `src/berkas.rs` | Pencarian, informasi, pembukaan, pembuatan, penghapusan, pengubahan nama, dan pemindahan berkas/folder. |
| `src/jendela.rs`, `src/jalur_cepat.rs` | Penemuan/pengaturan jendela dan beberapa perintah cepat tanpa model. |
| `src/word.rs`, `src/notepad.rs` | Otomasi Word dan tab Notepad. |
| `src/layanan.rs`, `src/soal.rs` | Interaksi layanan AI dan alur gambar soal WhatsApp. |
| `src/tutup.rs` | Penutupan jendela dan penanganan dialog simpan. |
| `src/sistem.rs` | Log, persetujuan aksi berisiko, hotkey Esc, dan fungsi Windows. |

Dependency langsung di `Cargo.toml`: `eframe` 0.31.1, `reqwest` 0.12, `serde_json` 1, dan `uiautomation` 0.25.1. Contoh di `examples/` berjumlah 10: `agens`, `jawab_soal`, `ketik`, `kirim_jawaban`, `lihat_ui`, `loop_agen`, `periksa`, `salin_gambar`, `tanya`, `tanya_gambar`.

## Perilaku dan pengaman

- Perintah `tujuan <...>` meminta model menyusun sampai 12 tahap, lalu mengeksekusi tahap demi tahap. Tahap yang gagal dicoba ulang satu kali. `lanjutkan` membaca progres dari `rencana.json`.
- Agen biasa dibatasi maksimal 25 langkah per tugas. `Esc` menghentikan proses Axon.
- Aksi berisiko seperti kirim, hapus, bayar, pasang, unggah, dan beberapa aksi lain memunculkan persetujuan berdasarkan kata kunci.
- Axon tidak mengisi kata sandi atau OTP. Elemen password tidak dikirim sebagai isi UI. Jendela tertentu dikecualikan; WhatsApp perlu disebut dalam perintah atau ada di `izinkan.txt`. `kecuali.txt` dapat menambah pengecualian, `izinkan.txt` dapat mengizinkan nama halaman tambahan.
- Pengecualian memeriksa judul jendela dan tidak menjamin semua data sensitif terlindungi. Isi layar dan tugas yang diizinkan dibaca dapat dikirim ke penyedia model.
- `rencana.json`, `logs/`, API key, dan data pengguna tidak boleh dimasukkan ke commit publik.

## Hasil uji yang tercatat sebelumnya

Catatan berikut berasal dari pengujian laptop yang ditulis pada serah-terima sebelumnya; bukan pengujian ulang pada tanggal dokumen ini:

| Skenario | Catatan terdahulu |
|---|---|
| Screenshot Paint dan pembacaan Vibe-App | Dilaporkan berhasil. |
| Menggambar garis di Paint menggunakan seret | Dilaporkan berhasil. |
| Gulir di Vibe-App | Dilaporkan berhasil setelah perbaikan. |
| Mengisi tabel Excel | Hasil sebelumnya berantakan; perbaikan berikutnya belum dikonfirmasi lewat uji langsung. |
| `tujuan buka notepad lalu tulis halo` | Dilaporkan berhasil. |
| Membaca grup WhatsApp “Uji Axon” | Percobaan terdahulu gagal karena jendela dianggap dikecualikan. Kode terminal-handle kemudian diperbaiki, tetapi keberhasilan alur WhatsApp belum dikonfirmasi ulang. |
| Panel GUI | Kode panel dan launcher tersedia; uji alur panel secara menyeluruh belum dicatat. |

`cargo check --all-targets` dan `cargo test --all-targets` pernah dijalankan dan berhasil, tetapi target test melaporkan 0 test. Itu bukan pengganti uji end-to-end UI.

## Pekerjaan berikutnya

1. Uji launcher dan panel pada Windows, termasuk status, riwayat, interaksi, dan keluar.
2. Ulangi uji mode tujuan dan verifikasi hasil di aplikasi sebenarnya.
3. Ulangi uji pembacaan grup WhatsApp; pastikan nama jendela dan aksesibilitas UI sesuai.
4. Uji penanganan tabel Excel, dialog simpan, serta alur Word/Notepad.
5. Pertimbangkan test otomatis unit untuk parser/perintah dan kasus pengaman sebelum menambah aksi otonom.
