# Rangkuman Axon: Fitur Suara (1 Januari 2027)

Repo: https://github.com/Zakki00/axon

## Status
Suara menjadi perintah **sudah berjalan**. Axon belum bisa menjawab dengan suara.

## Yang sudah dibuat
- Klik mikrofon sekali, mikrofon tetap aktif sampai diklik lagi.
- Setelah diam 1,2 detik, ucapan diubah jadi teks lalu langsung dijalankan.
- Selagi Axon bekerja, suara diabaikan. Pertanyaan konfirmasi tetap bisa dijawab dengan suara.
- "Ya, tutup" dan "Oh ya, silakan tutup" dihitung setuju.
- Riwayat menampilkan lama transkripsi.
- Batas satu ucapan 60 detik.

Berkas: `src/suara.rs` (baru), `src/bin/axon-panel.rs`, `Cargo.toml` (`cpal`, `multipart`).

## Model
| Tugas | Variabel | Nilai |
|---|---|---|
| Suara ke teks | `AXON_STT_MODEL` | `groq/whisper-large-v3-turbo` |
| Memilih aksi | `AXON_MODEL` | bawaan kode `cx/gpt-6-luna` |
| Lama jeda diam (opsional) | `AXON_JEDA_MS` | bawaan `1200` |

- Groq harus dipasang di penyedia **bawaan** 9Router (`/dashboard/providers/groq`), bukan "OpenAI Compatible" (`gq/`).
- Waktu transkripsi di uji: Groq 0,7–0,9 detik; Gemini (`gemini/gemini-3.5-flash-lite`) 1,5–6,7 detik.

## Menjalankan
```powershell
Stop-Process -Name axon-panel, axon -Force -ErrorAction SilentlyContinue
cargo install --path .
axon
```

## Keputusan
- Pakai headset agar suara laptop (misalnya Spotify) tidak ikut terbaca.
- Axon harus serba bisa, tanpa kode khusus per aplikasi untuk hal kecil.

## Belum dikerjakan
- Axon menjawab dengan suara, dan bisa disela.
- Ucapan "matikan mic".
- Interupsi: `Esc` masih mematikan proses dan konteks hilang; perintah koreksi belum bisa masuk saat bekerja.
- Panggilan "Axon" untuk membuka aplikasi (masih ide).
- Kemampuan umum: klik dan ketik di browser atau aplikasi apa pun tanpa pembatasan.

## Temuan saat uji
- `Tombol tidak dikenal: esc`.
- Axon menjawab tidak bisa menjalankan perintah di terminal.
- Nama tab Notepad tidak terbaca, sehingga "tutup tab nomor 2 sampai 4" gagal.
- Mengatur tiap bab Word mulai di halaman baru belum berhasil.

## Langkah berikutnya
1. Pastikan perubahan suara sudah di-push ke GitHub.
2. Lanjut ke jawaban suara (TTS), lalu perbaiki interupsi.
