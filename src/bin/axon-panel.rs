//! Bilah ringkas Axon di tengah atas layar. Axon biasa dijalankan sebagai proses anak; bilah ini hanya
//! mengirim ketikan ke sana dan menampilkan keluarannya.
use std::{
    io::{Read, Write},
    os::windows::process::CommandExt,
    process::{Child, ChildStdin, Command, Stdio},
    sync::mpsc::{channel, Receiver, Sender},
    thread,
};

use eframe::egui::{self, Color32, RichText};

#[path = "../bicara.rs"]
mod bicara;
#[path = "../suara.rs"]
mod suara;
use bicara::Pembicara;
use suara::{Kabar, Pendengar};

const JUDUL: &str = "Axon Panel";
const LEBAR: f32 = 740.0;
// Teks status yang lebih panjang dari ini dibaca di kartu riwayat.
const MUAT: usize = 34;
const TINGGI: f32 = 64.0;
// Ruang di sekeliling kapsul untuk pendar garis tepinya.
const TEPI: f32 = 6.0;
const LATAR: Color32 = Color32::from_rgb(28, 28, 32);
const KARTU: [f32; 2] = [LEBAR - 2.0 * TEPI, 250.0];
const UNGU: Color32 = Color32::from_rgb(139, 92, 246);
const TANPA_KONSOL: u32 = 0x0800_0000;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Kotak {
    kiri: i32,
    atas: i32,
    kanan: i32,
    bawah: i32,
}

#[repr(C)]
#[derive(Default)]
struct Titik {
    x: i32,
    y: i32,
}

#[link(name = "user32")]
unsafe extern "system" {
    fn FindWindowW(kelas: *const u16, judul: *const u16) -> isize;
    fn GetSystemMetrics(nomor: i32) -> i32;
    fn SetWindowPos(h: isize, di_atas: isize, x: i32, y: i32, w: i32, t: i32, f: u32) -> i32;
    fn AllowSetForegroundWindow(pid: u32) -> i32;
    fn GetAsyncKeyState(tombol: i32) -> i16;
    fn GetCursorPos(titik: *mut Titik) -> i32;
}

// Posisi bilah dalam piksel layar: tengah atas.
fn letak(skala: f32) -> Kotak {
    let lebar = (LEBAR * skala) as i32;
    let kiri = (unsafe { GetSystemMetrics(0) } - lebar) / 2;
    let atas = (2.0 * skala) as i32;
    Kotak {
        kiri,
        atas,
        kanan: kiri + lebar,
        bawah: atas + (TINGGI * skala) as i32,
    }
}

struct Anak {
    proses: Child,
    masuk: ChildStdin,
    keluar: Receiver<Vec<u8>>,
}

fn alirkan(mut sumber: impl Read + Send + 'static, kirim: Sender<Vec<u8>>, ctx: egui::Context) {
    thread::spawn(move || {
        let mut penampung = [0u8; 4096];
        while let Ok(n) = sumber.read(&mut penampung) {
            if n == 0 || kirim.send(penampung[..n].to_vec()).is_err() {
                break;
            }
            ctx.request_repaint();
        }
        ctx.request_repaint();
    });
}

fn jalankan_axon(hwnd: isize, rumah: (i32, i32), ctx: &egui::Context) -> std::io::Result<Anak> {
    let program = std::env::current_exe()?.with_file_name("axon.exe");
    let mut proses = Command::new(program)
        .env("AXON_PANEL", hwnd.to_string())
        .env("AXON_RUMAH", format!("{},{}", rumah.0, rumah.1))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(TANPA_KONSOL)
        .spawn()?;
    let (kirim, keluar) = channel();
    let ada = || std::io::Error::other("pipa tidak tersedia");
    alirkan(
        proses.stdout.take().ok_or_else(ada)?,
        kirim.clone(),
        ctx.clone(),
    );
    alirkan(proses.stderr.take().ok_or_else(ada)?, kirim, ctx.clone());
    let masuk = proses.stdin.take().ok_or_else(ada)?;
    Ok(Anak {
        proses,
        masuk,
        keluar,
    })
}

// Baris keluaran Axon menjadi kalimat pendek. JSON langkah tidak ditampilkan mentah.
fn ringkas(baris: &str) -> String {
    let Some((_, json)) = baris
        .strip_prefix("Langkah ")
        .and_then(|b| b.split_once(": "))
    else {
        return baris.to_string();
    };
    let Ok(aksi) = serde_json::from_str::<serde_json::Value>(json) else {
        return baris.to_string();
    };
    let app = aksi["app"].as_str().unwrap_or("aplikasi");
    match aksi["aksi"].as_str().unwrap_or("") {
        "buka" => format!("Membuka {app}..."),
        "buka_banyak" => "Membuka beberapa aplikasi...".into(),
        "klik" | "klik_urut" | "klik_kanan" => "Mengklik...".into(),
        "ketik" => "Mengetik...".into(),
        "tulis_word" => "Menulis dokumen...".into(),
        "simpan_word" => "Menyimpan dokumen...".into(),
        "tutup_semua" | "tutup_banyak" => "Menutup aplikasi...".into(),
        "susun" | "split" => "Menata layar...".into(),
        "lihat" | "foto" => "Melihat layar...".into(),
        "selesai" => "Memeriksa hasil...".into(),
        _ => "Bekerja...".into(),
    }
}

// Akhiran pertanyaan yang ditunggu jawabannya (dicetak tanpa baris baru).
fn pertanyaan(sisa: &str) -> bool {
    ["(y/n) ", "Jawabanmu: ", "berapa? ", "batal) ", "? "]
        .iter()
        .any(|akhir| sisa.ends_with(akhir))
}

// "Ya, tutup" atau "oh ya, silakan" dihitung setuju. Kalimat yang memuat kata lain
// (misalnya "ya, tapi jangan") tidak dianggap jawaban.
fn ya_tidak(ucapan: &str) -> Option<&'static str> {
    let kata: Vec<&str> = ucapan
        .split(|c: char| !c.is_alphanumeric())
        .filter(|k| !k.is_empty())
        .collect();
    const PELENGKAP: [&str; 8] = [
        "oh",
        "oke",
        "silakan",
        "silahkan",
        "tutup",
        "lanjut",
        "lanjutkan",
        "boleh",
    ];
    let setuju = |k: &&str| *k == "ya" || *k == "iya";
    if kata.iter().any(setuju) && kata.iter().all(|k| setuju(k) || PELENGKAP.contains(k)) {
        Some("y")
    } else if matches!(kata.first(), Some(&("tidak" | "jangan" | "batal"))) {
        Some("n")
    } else {
        None
    }
}

// Ucapan yang isinya hanya permintaan berhenti, boleh dengan kata pelengkap. Kalimat perintah
// yang kebetulan memuat "berhenti" tidak dihitung.
fn minta_berhenti(ucapan: &str) -> bool {
    const BERHENTI: [&str; 7] = [
        "berhenti", "stop", "setop", "batal", "batalkan", "hentikan", "cukup",
    ];
    const PELENGKAP: [&str; 20] = [
        "axon", "tolong", "dulu", "dong", "ya", "deh", "aja", "saja", "sudah", "udah", "oke", "ok",
        "hei", "eh", "itu", "nya", "kerja", "bekerja", "bicara", "sekarang",
    ];
    let teks = ucapan.to_lowercase();
    let kata: Vec<&str> = teks
        .split(|c: char| !c.is_alphanumeric())
        .filter(|k| !k.is_empty() && !PELENGKAP.contains(k))
        .collect();
    !kata.is_empty() && kata.iter().all(|k| BERHENTI.contains(k))
}

// Selagi bekerja, "bukan, buka Word" atau "Axon, buka Word" mengganti tugas yang berjalan.
fn perintah_pengganti(ucapan: &str) -> Option<&str> {
    let (awal, sisa) = ucapan.trim().split_once([' ', ','])?;
    let awal = awal.trim_end_matches([',', '.', '!']).to_lowercase();
    let sisa = sisa.trim_start_matches([' ', ',']).trim();
    (matches!(awal.as_str(), "bukan" | "ganti" | "axon") && !sisa.is_empty()).then_some(sisa)
}

#[derive(Default)]
struct Panel {
    ctx: egui::Context,
    anak: Option<Anak>,
    hwnd: isize,
    kotak: Kotak,
    sisa: Vec<u8>,
    riwayat: Vec<String>,
    ketikan: String,
    status: String,
    tanya: Option<String>,
    // Perintah pengganti, dikirim begitu Axon siap lagi.
    menunggu: Option<String>,
    bekerja: bool,
    // Sudah pernah sampai ke "> ". Kalau belum, Axon tidak dinyalakan ulang terus-menerus.
    siap: bool,
    buka_riwayat: bool,
    tutup: bool,
    mouse_ditekan: bool,
    // Waktu mulai animasi pembuka; None kalau sudah selesai.
    pembuka: Option<f64>,
    // Ada selama mikrofon aktif.
    pendengar: Option<Pendengar>,
    pembicara: Option<Pembicara>,
}

impl Panel {
    fn catat(&mut self, baris: String) {
        self.status = baris.clone();
        self.riwayat.push(baris);
        if self.riwayat.len() > 200 {
            self.riwayat.remove(0);
        }
    }

    fn mulai(&mut self, ctx: &egui::Context) {
        self.ctx = ctx.clone();
        let skala = ctx.pixels_per_point();
        // Titik ujung kursor di dalam lingkaran rumahnya.
        let rumah = (
            self.kotak.kiri + ((TEPI + 690.0) * skala) as i32,
            self.kotak.atas + (24.0 * skala) as i32,
        );
        self.sisa.clear();
        self.tanya = None;
        self.bekerja = false;
        self.siap = false;
        match jalankan_axon(self.hwnd, rumah, ctx) {
            Ok(anak) => self.anak = Some(anak),
            Err(e) => self.catat(format!(
                "Axon tidak bisa dijalankan: {e}. Jalankan cargo build."
            )),
        }
    }

    fn baca(&mut self, ctx: &egui::Context) {
        let Some(anak) = self.anak.as_mut() else {
            return;
        };
        let masuk: Vec<Vec<u8>> = anak.keluar.try_iter().collect();
        let mati = anak.proses.try_wait().ok().flatten().is_some();
        for potong in masuk {
            self.sisa.extend(potong);
        }
        while let Some(i) = self.sisa.iter().position(|b| *b == b'\n') {
            let baris: Vec<u8> = self.sisa.drain(..=i).collect();
            let baris = String::from_utf8_lossy(&baris).trim_end().to_string();
            // Sapaan dan pesan Esc dari Axon tidak perlu memenuhi riwayat.
            if let Some(teks) = baris.strip_prefix("UCAP ") {
                self.bicara(teks);
            } else if baris.starts_with("Axon siap") {
                self.status = "Siap".into();
            } else if !baris.trim().is_empty() && !baris.starts_with("Dihentikan dengan Esc") {
                if baris == "Selesai." {
                    self.bicara(&baris);
                }
                let baris = ringkas(&baris);
                self.catat(baris);
            }
        }
        let sisa = String::from_utf8_lossy(&self.sisa).into_owned();
        if sisa == "> " {
            self.sisa.clear();
            if self.bekerja && self.status.chars().count() > MUAT {
                self.buka_riwayat = true;
                self.status = "Jawaban ada di riwayat".into();
            }
            self.siap = true;
            self.bekerja = false;
            self.tanya = None;
            if let Some(teks) = self.menunggu.take() {
                self.kirim(&teks);
            }
        } else if pertanyaan(&sisa) {
            self.sisa.clear();
            self.catat(sisa.trim().to_string());
            self.bicara(sisa.trim().trim_end_matches("(y/n)").trim());
            self.tanya = Some(sisa);
        }
        if mati {
            // Esc di aplikasi mana pun menghentikan tugas; Axon dinyalakan lagi.
            self.anak = None;
            self.bekerja = false;
            if self.siap {
                self.catat("Dihentikan.".into());
                self.mulai(ctx);
            }
        }
    }

    fn kirim(&mut self, teks: &str) {
        if teks == "keluar" {
            self.tutup = true;
            return;
        }
        self.diam();
        let Some(anak) = self.anak.as_mut() else {
            return;
        };
        // Izinkan Axon membawa aplikasi lain ke depan selagi bilah ini yang aktif.
        unsafe { AllowSetForegroundWindow(anak.proses.id()) };
        if writeln!(anak.masuk, "{teks}").is_ok() && anak.masuk.flush().is_ok() {
            self.riwayat.push(format!("> {teks}"));
            self.status = "Bekerja...".into();
            self.bekerja = true;
            self.tanya = None;
        }
    }

    fn tombol_mikrofon(&mut self, ctx: &egui::Context) {
        if self.pendengar.take().is_some() {
            self.diam();
            self.status = "Mikrofon mati".into();
        } else {
            let ctx = ctx.clone();
            let pembicara = self.pembicara.get_or_insert_with(Pembicara::mulai).clone();
            self.pendengar = Some(Pendengar::mulai(pembicara, move || ctx.request_repaint()));
            self.status = "Mendengarkan...".into();
        }
    }

    // Axon hanya bersuara selama mikrofon aktif.
    fn bicara(&self, teks: &str) {
        // AXON_BISU=1: Axon tidak bersuara, mikrofon tetap dipakai.
        if std::env::var("AXON_BISU").is_ok_and(|v| v == "1") {
            return;
        }
        if let (Some(_), Some(p)) = (&self.pendengar, &self.pembicara) {
            p.ucapkan(teks);
        }
    }

    fn diam(&self) {
        if let Some(p) = &self.pembicara {
            p.henti();
        }
    }

    fn dengar(&mut self) {
        let Some(pendengar) = &self.pendengar else {
            return;
        };
        // Selagi bekerja, mikrofon tetap mendengar supaya "berhenti" bisa ditangkap.
        pendengar.jeda(!self.siap);
        let masuk: Vec<Kabar> = pendengar.kabar.try_iter().collect();
        for kabar in masuk {
            match kabar {
                Kabar::Memproses => self.status = "Memproses suara...".into(),
                Kabar::Teks(teks, lama) => {
                    // Hanya ke riwayat, supaya status tidak tertimpa.
                    self.riwayat
                        .push(format!("Transkripsi {:.1} dtk", lama.as_secs_f32()));
                    let ctx = self.ctx.clone();
                    if minta_berhenti(&teks) {
                        self.menunggu = None;
                        // Saat menganggur, cukup diam; jangan dikirim sebagai perintah.
                        if self.bekerja {
                            self.berhenti(&ctx);
                        } else {
                            self.diam();
                        }
                    } else if let Some(baru) =
                        perintah_pengganti(&teks).filter(|_| self.bekerja && self.tanya.is_none())
                    {
                        let baru = baru.to_string();
                        self.berhenti(&ctx);
                        self.menunggu = Some(baru);
                    } else {
                        self.ucapan(&teks);
                    }
                }
                Kabar::Gagal(e) => self.catat(e),
                Kabar::Mati(e) => {
                    self.catat(e);
                    self.pendengar = None;
                }
            }
        }
    }

    // Ucapan diperlakukan seperti ketikan yang langsung di-Enter.
    fn ucapan(&mut self, teks: &str) {
        let teks = teks.replace(['\r', '\n'], " ");
        let teks = teks.trim().trim_end_matches(['.', '!', '?', ',']);
        if !self.siap || (self.bekerja && self.tanya.is_none()) {
            return;
        }
        if teks.is_empty() {
            self.status = "Mendengarkan...".into();
            return;
        }
        let kecil = teks.to_lowercase();
        let jawaban = match self.tanya.as_deref() {
            // Konfirmasi hanya menerima kata yang persis, supaya tidak salah setuju.
            Some(t) if t.ends_with("(y/n) ") => ya_tidak(&kecil),
            Some(t) if t.ends_with("Jawabanmu: ") => match kecil.as_str() {
                "simpan" => Some("s"),
                "jangan simpan" => Some("t"),
                "biarkan" => Some("b"),
                _ => None,
            },
            _ => Some(teks),
        };
        match jawaban {
            Some(jawaban) => self.kirim(jawaban),
            None => self.catat(format!(
                "Terdengar \"{teks}\", ucapkan pilihan yang ditanyakan."
            )),
        }
    }

    fn berhenti(&mut self, ctx: &egui::Context) {
        self.diam();
        if let Some(mut anak) = self.anak.take() {
            let _ = anak.proses.kill();
            let _ = anak.proses.wait();
        }
        self.catat("Dihentikan.".into());
        self.mulai(ctx);
    }

    // Susunan mengikuti sketsa: tiga tombol melengkung di kiri, kotak ketik berbentuk kapsul di
    // tengah, lalu bagian status dan rumah kursor di kanan. Semuanya terpisah oleh celah.
    fn isi_bilah(&mut self, ui: &mut egui::Ui) {
        let luar = ui.ctx().screen_rect().shrink(TEPI);
        let (x0, y) = (luar.left(), luar.center().y);
        let petak = |kiri: f32, kanan: f32| {
            egui::Rect::from_min_max(
                egui::pos2(x0 + kiri, y - 20.0),
                egui::pos2(x0 + kanan, y + 20.0),
            )
        };
        let tutup = petak(10.0, 58.0);
        let henti = petak(57.0, 105.0);
        let suara = petak(104.0, 152.0);
        let ketik = petak(155.0, 408.0);
        let status = petak(421.0, 720.0);
        let rumah = egui::pos2(x0 + 696.0, y);

        let klik = |ui: &mut egui::Ui, nama: &str, petak: egui::Rect| {
            ui.interact(petak, egui::Id::new(nama), egui::Sense::click())
        };
        let klik_tutup = klik(ui, "tutup", tutup);
        let klik_henti = klik(ui, "henti", henti);
        let klik_suara = klik(ui, "suara", suara);
        let klik_status = klik(ui, "status", status);

        let pelukis = ui.painter().clone();
        let garis = egui::Stroke::new(1.0_f32, Color32::from_rgb(104, 88, 164));
        // Gradasi atas ke bawah; yang disorot menjadi ungu terang.
        let warna = |disorot: bool| {
            if disorot {
                (
                    Color32::from_rgb(112, 82, 196),
                    Color32::from_rgb(62, 42, 122),
                )
            } else {
                (Color32::from_rgb(54, 50, 76), Color32::from_rgb(30, 28, 44))
            }
        };
        // Tiga tombol kiri: sisi kiri cembung setengah lingkaran, sisi kanan cekung memeluk
        // lingkaran bagian berikutnya. Angka pertama adalah pusat lingkaran sisi kiri.
        for (pusat, disorot) in [
            (28.0, klik_tutup.hovered()),
            (75.0, klik_henti.hovered() && self.bekerja),
            (122.0, klik_suara.hovered()),
        ] {
            bentuk(
                &pelukis,
                Sisi(x0 + pusat, -JARI),
                Sisi(x0 + pusat + LANGKAH, -(JARI + CELAH)),
                y,
                warna(disorot),
                garis,
            );
        }
        // Kotak ketik melengkung ke luar di kedua sisi, pas mengisi tetangganya.
        let id = egui::Id::new("perintah");
        let tepi = if ui.memory(|m| m.has_focus(id)) {
            egui::Stroke::new(1.6_f32, Color32::from_rgb(178, 142, 255))
        } else {
            garis
        };
        let gelap = (Color32::from_rgb(34, 32, 48), Color32::from_rgb(22, 21, 32));
        bentuk(
            &pelukis,
            Sisi(x0 + 169.0, -JARI),
            Sisi(x0 + 394.0, JARI),
            y,
            gelap,
            tepi,
        );
        bentuk(
            &pelukis,
            Sisi(x0 + 394.0, JARI + CELAH),
            Sisi(x0 + 700.0, JARI),
            y,
            warna(klik_status.hovered()),
            garis,
        );
        let kotak = ui.put(
            ketik.shrink2(egui::vec2(14.0, 10.0)),
            egui::TextEdit::singleline(&mut self.ketikan)
                .id(id)
                .frame(false)
                .vertical_align(egui::Align::Center)
                .hint_text("Ketik perintah..."),
        );

        let terang = Color32::from_rgb(226, 218, 255);
        let pena = egui::Stroke::new(1.8_f32, terang);
        let pendar = |pusat: egui::Pos2, disorot: bool| {
            if disorot {
                let cahaya = Color32::from_rgba_unmultiplied(196, 170, 255, 40);
                pelukis.circle_filled(pusat, 16.0, cahaya);
            }
        };

        // Logo Axon (juga tombol tutup): huruf A dari garis dengan titik-titik saraf.
        let l = egui::pos2(x0 + 34.0, y);
        pendar(l, klik_tutup.hovered());
        logo(&pelukis, l, 1.0, 1.0);

        // Berhenti: kotak di dalam cincin; menyala jingga hanya saat ada tugas.
        let h = egui::pos2(x0 + 81.0, y);
        pendar(h, klik_henti.hovered() && self.bekerja);
        let jingga = if self.bekerja {
            Color32::from_rgb(255, 138, 52)
        } else {
            Color32::from_gray(112)
        };
        pelukis.circle_stroke(h, 10.5, egui::Stroke::new(1.5_f32, jingga));
        pelukis.rect_filled(
            egui::Rect::from_center_size(h, egui::vec2(8.0, 8.0)),
            2,
            jingga,
        );

        // Mikrofon bergaya garis.
        let m = egui::pos2(x0 + 128.0, y);
        pendar(m, klik_suara.hovered() || self.pendengar.is_some());
        // Jingga selama mikrofon aktif.
        let pena = if self.pendengar.is_some() {
            egui::Stroke::new(1.8_f32, Color32::from_rgb(255, 138, 52))
        } else {
            pena
        };
        pelukis.rect_stroke(
            egui::Rect::from_center_size(m - egui::vec2(0.0, 3.5), egui::vec2(7.5, 12.5)),
            4,
            pena,
            egui::StrokeKind::Middle,
        );
        let lengkung: Vec<egui::Pos2> = (0..=12)
            .map(|i| {
                let sudut = std::f32::consts::PI * i as f32 / 12.0;
                m + egui::vec2(sudut.cos() * 7.5, sudut.sin() * 7.5 - 2.0)
            })
            .collect();
        pelukis.add(egui::Shape::line(lengkung, pena));
        pelukis.line_segment([m + egui::vec2(0.0, 5.5), m + egui::vec2(0.0, 9.5)], pena);
        pelukis.line_segment([m + egui::vec2(-4.0, 9.5), m + egui::vec2(4.0, 9.5)], pena);

        // Titik status: hijau siap, ungu berdenyut saat bekerja, kuning saat bertanya.
        let titik_status = if self.tanya.is_some() {
            Color32::from_rgb(255, 196, 66)
        } else if self.bekerja {
            let waktu = ui.input(|i| i.time) as f32;
            let denyut = (150.0 + 105.0 * (waktu * 6.0).sin()) as u8;
            Color32::from_rgba_unmultiplied(178, 142, 255, denyut)
        } else {
            Color32::from_rgb(74, 222, 158)
        };
        pelukis.circle_filled(egui::pos2(x0 + 427.0, y), 3.5, titik_status);

        let teks = if self.tanya.is_some() {
            "Menunggu jawaban".to_string()
        } else {
            self.status.clone()
        };
        // Satu baris; yang kepanjangan dipotong dengan "…" dan lengkapnya ada di riwayat.
        let mut susunan = egui::text::LayoutJob::simple_singleline(
            teks,
            egui::FontId::proportional(13.5),
            Color32::from_gray(225),
        );
        susunan.wrap = egui::text::TextWrapping::truncate_at_width(236.0);
        let tulisan = pelukis.layout_job(susunan);
        pelukis.galley(
            egui::pos2(x0 + 437.0, y - tulisan.size().y / 2.0),
            tulisan,
            Color32::from_gray(225),
        );

        // Rumah kursor. Selagi bekerja, lingkaran inilah yang berputar.
        pelukis.circle(
            rumah,
            15.0,
            Color32::from_rgb(10, 10, 14),
            egui::Stroke::new(2.0_f32, UNGU),
        );
        if self.bekerja && self.tanya.is_none() {
            let waktu = ui.input(|i| i.time) as f32;
            for i in 0..24 {
                let titik = |n: i32| {
                    let sudut = waktu * 4.0 + n as f32 * 0.16;
                    rumah + egui::vec2(sudut.cos(), sudut.sin()) * 15.0
                };
                let alfa = (i * 255 / 23) as u8;
                let warna = Color32::from_rgba_unmultiplied(230, 215, 255, alfa);
                pelukis.line_segment([titik(i), titik(i + 1)], egui::Stroke::new(3.0_f32, warna));
            }
        }

        if kotak.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            let teks = self.ketikan.trim().to_string();
            // Selagi bekerja hanya jawaban atas pertanyaan yang diterima.
            if !teks.is_empty() && (!self.bekerja || self.tanya.is_some()) {
                self.kirim(&teks);
                self.ketikan.clear();
            }
            kotak.request_focus();
        }
        if kotak.clicked() {
            self.buka_riwayat = false;
        }
        if klik_status.clicked() {
            self.buka_riwayat = !self.buka_riwayat;
        }
        if klik_suara
            .on_hover_text("Nyalakan atau matikan mikrofon")
            .clicked()
        {
            let ctx = ui.ctx().clone();
            self.tombol_mikrofon(&ctx);
        }
        if klik_henti.clicked() && self.bekerja {
            let ctx = ui.ctx().clone();
            self.berhenti(&ctx);
        }
        if klik_tutup.on_hover_text("Tutup Axon").clicked() {
            self.tutup = true;
        }
    }

    // Lingkaran berlogo turun dari atas, lalu membuka ke kiri dan kanan seperti tirai.
    fn animasi_pembuka(&mut self, ctx: &egui::Context) {
        const TURUN: f32 = 0.45;
        const JEDA: f32 = 0.2;
        const MEKAR: f32 = 0.6;
        let lama = (ctx.input(|i| i.time) - self.pembuka.unwrap_or(0.0)) as f32;

        // Turun: jendelanya digeser, dengan sedikit pantulan di akhir.
        let t = (lama / TURUN).clamp(0.0, 1.0) - 1.0;
        let turun = 1.0 + 2.2 * t * t * t + 1.2 * t * t;
        let k = self.kotak;
        let tinggi = k.bawah - k.atas;
        // Dari -tinggi (tersembunyi) sampai posisi akhirnya.
        let y = -tinggi + ((k.atas + tinggi) as f32 * turun) as i32;
        unsafe { SetWindowPos(self.hwnd, -1, k.kiri, y, k.kanan - k.kiri, tinggi, 0x10) };

        // Mekar: lebar kapsul tumbuh dari lingkaran menjadi selebar bilah.
        let m = ((lama - TURUN - JEDA) / MEKAR).clamp(0.0, 1.0);
        let m = m * m * (3.0 - 2.0 * m);
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| {
                let penuh = ui.ctx().screen_rect().shrink(TEPI);
                let lebar = penuh.height() + (penuh.width() - penuh.height()) * m;
                let kapsul =
                    egui::Rect::from_center_size(penuh.center(), egui::vec2(lebar, penuh.height()));
                ui.painter().rect(
                    kapsul,
                    26,
                    LATAR,
                    egui::Stroke::new(1.5_f32, UNGU),
                    egui::StrokeKind::Inside,
                );
                if m > 0.0 {
                    // Isi bilah tersingkap sebatas lebar kapsul saat ini.
                    ui.set_clip_rect(kapsul.shrink(3.0));
                    self.isi_bilah(ui);
                }
                let pudar = (1.0 - m * 2.5).clamp(0.0, 1.0);
                if pudar > 0.0 {
                    let pelukis = ui.ctx().layer_painter(egui::LayerId::new(
                        egui::Order::Foreground,
                        egui::Id::new("logo_pembuka"),
                    ));
                    logo(&pelukis, penuh.center(), 1.5, pudar);
                }
            });

        if lama >= TURUN + JEDA + MEKAR {
            self.pembuka = None;
            // Axon dinyalakan setelah bilah terbuka, supaya kursornya tidak muncul duluan.
            self.mulai(ctx);
        }
        ctx.request_repaint();
    }

    // Riwayat dan pertanyaan tampil sebagai kartu ringkas di atas bilah. Bilahnya sendiri
    // tidak pernah berubah ukuran.
    fn kartu(&mut self, ctx: &egui::Context) {
        if self.tanya.is_none() && !self.buka_riwayat {
            return;
        }
        let skala = ctx.pixels_per_point();
        if self.tanya.is_none() && self.diklik_di_luar(skala) {
            self.buka_riwayat = false;
            return;
        }
        // Klik di luar tidak mengirim kabar ke bilah, jadi mouse diperiksa berkala.
        ctx.request_repaint_after(std::time::Duration::from_millis(40));
        let posisi = egui::pos2(
            self.kotak.kiri as f32 / skala + TEPI,
            self.kotak.bawah as f32 / skala + 6.0,
        );
        let jendela = egui::ViewportBuilder::default()
            .with_title("Axon Riwayat")
            .with_decorations(false)
            .with_always_on_top()
            .with_taskbar(false)
            .with_resizable(false)
            .with_active(false)
            .with_transparent(true)
            .with_position(posisi)
            .with_inner_size(KARTU);
        let id = egui::ViewportId::from_hash_of("kartu");
        ctx.show_viewport_immediate(id, jendela, |ctx, _| {
            let bingkai = egui::Frame::new()
                .fill(LATAR)
                .corner_radius(14)
                .stroke(egui::Stroke::new(1.0_f32, UNGU))
                .inner_margin(12);
            egui::CentralPanel::default()
                .frame(bingkai)
                .show(ctx, |ui| self.isi_kartu(ui));
            if ctx.input(|i| i.viewport().close_requested()) {
                self.buka_riwayat = false;
            }
        });
    }

    // true tepat saat tombol kiri mouse mulai ditekan di luar bilah dan kartu.
    fn diklik_di_luar(&mut self, skala: f32) -> bool {
        let ditekan = unsafe { GetAsyncKeyState(1) } < 0;
        let baru = ditekan && !self.mouse_ditekan;
        self.mouse_ditekan = ditekan;
        let mut titik = Titik::default();
        if !baru || unsafe { GetCursorPos(&mut titik) } == 0 {
            return false;
        }
        let Titik { x, y } = titik;
        let bilah = self.kotak;
        let di_bilah = x >= bilah.kiri && x < bilah.kanan && y >= bilah.atas && y < bilah.bawah;
        let kiri = bilah.kiri + (TEPI * skala) as i32;
        let atas = bilah.bawah + (6.0 * skala) as i32;
        let di_kartu = x >= kiri
            && x < kiri + (KARTU[0] * skala) as i32
            && y >= atas
            && y < atas + (KARTU[1] * skala) as i32;
        !di_bilah && !di_kartu
    }

    fn isi_kartu(&mut self, ui: &mut egui::Ui) {
        let tanya = self.tanya.clone();
        ui.horizontal(|ui| {
            let judul = if tanya.is_some() {
                "Axon bertanya"
            } else {
                "Riwayat"
            };
            ui.label(RichText::new(judul).strong().color(UNGU));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if tanya.is_none() && tombol_ikon(ui, "Tutup", Ikon::Tutup).clicked() {
                    self.buka_riwayat = false;
                }
                if tombol_ikon(ui, "Salin semua", Ikon::Salin).clicked() {
                    ui.ctx().copy_text(self.riwayat.join("\n"));
                }
            });
        });
        ui.separator();
        if let Some(tanya) = &tanya {
            let jawaban: &[(&str, &str)] = if tanya.ends_with("(y/n) ") {
                &[("Ya", "y"), ("Tidak", "n")]
            } else if tanya.ends_with("Jawabanmu: ") {
                &[("Simpan", "s"), ("Jangan simpan", "t"), ("Biarkan", "b")]
            } else {
                &[]
            };
            ui.horizontal(|ui| {
                for (nama, isi) in jawaban {
                    let tombol = egui::Button::new(*nama)
                        .corner_radius(14)
                        .min_size([80.0, 28.0].into());
                    if ui.add(tombol).clicked() {
                        self.kirim(isi);
                    }
                }
            });
            ui.add_space(6.0);
        }
        egui::ScrollArea::vertical()
            .auto_shrink(false)
            .stick_to_bottom(true)
            .show(ui, |ui| {
                if self.riwayat.is_empty() {
                    ui.label(RichText::new("Belum ada riwayat.").weak());
                }
                let mulai = self.riwayat.len().saturating_sub(30);
                for baris in &self.riwayat[mulai..] {
                    let teks = RichText::new(baris).size(12.5);
                    if baris.starts_with("> ") {
                        ui.label(teks.color(UNGU));
                    } else {
                        ui.label(teks);
                    }
                }
            });
    }
}

// Jari-jari ujung bagian (setengah tingginya), jarak antarbagian, dan jarak antarpusat tombol.
const JARI: f32 = 20.0;
const CELAH: f32 = 5.0;
const LANGKAH: f32 = 47.0;

// Sisi berupa busur lingkaran: (x pusatnya, jari-jari). Jari-jari negatif melengkung ke kiri.
#[derive(Clone, Copy)]
struct Sisi(f32, f32);

// Satu bagian bilah. Sisi yang bertetangga memakai pusat yang sama, sehingga celahnya rata.
// Diisi per irisan mendatar dengan gradasi (warna atas, warna bawah).
fn bentuk(
    pelukis: &egui::Painter,
    kiri: Sisi,
    kanan: Sisi,
    y: f32,
    (atas, bawah): (Color32, Color32),
    garis: egui::Stroke,
) {
    const N: u32 = 36;
    // Dicuplik menurut sudut, supaya lengkungan di ujung atas dan bawah tetap halus.
    let titik = |Sisi(pusat, jari): Sisi, i: u32| {
        let sudut = (i as f32 / N as f32 - 0.5) * std::f32::consts::PI;
        let dy = JARI * sudut.sin();
        let dx = (jari * jari - dy * dy).max(0.0).sqrt();
        egui::pos2(pusat + jari.signum() * dx, y + dy)
    };
    let mut isian = egui::Mesh::default();
    for i in 0..=N {
        let t = (titik(kiri, i).y - y + JARI) / (2.0 * JARI);
        let campur = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t) as u8;
        let warna = Color32::from_rgb(
            campur(atas.r(), bawah.r()),
            campur(atas.g(), bawah.g()),
            campur(atas.b(), bawah.b()),
        );
        isian.colored_vertex(titik(kiri, i), warna);
        isian.colored_vertex(titik(kanan, i), warna);
    }
    for i in 0..N {
        let a = i * 2;
        isian.add_triangle(a, a + 1, a + 3);
        isian.add_triangle(a, a + 3, a + 2);
    }
    pelukis.add(egui::Shape::mesh(isian));
    let tepi: Vec<egui::Pos2> = (0..=N)
        .map(|i| titik(kiri, i))
        .chain((0..=N).rev().map(|i| titik(kanan, i)))
        .collect();
    pelukis.add(egui::Shape::closed_line(tepi, garis));
}

// Logo Axon: huruf A dari garis dengan titik-titik saraf.
fn logo(pelukis: &egui::Painter, pusat: egui::Pos2, skala: f32, pudar: f32) {
    let terang = Color32::from_rgb(226, 218, 255).gamma_multiply(pudar);
    let di = |x: f32, y: f32| pusat + egui::vec2(x, y) * skala;
    let (puncak, kiri, kanan) = (di(0.0, -9.0), di(-8.5, 8.0), di(8.5, 8.0));
    pelukis.add(egui::Shape::line(
        vec![kiri, puncak, kanan],
        egui::Stroke::new(2.2 * skala, terang),
    ));
    pelukis.circle_filled(di(0.0, 3.0), 2.6 * skala, UNGU.gamma_multiply(pudar));
    for titik in [puncak, kiri, kanan] {
        pelukis.circle_filled(titik, 2.2 * skala, terang);
    }
}

// Titik ke-s di keliling kapsul beserta arah keluarnya.
fn di_tepi(kotak: egui::Rect, s: f32) -> (egui::Pos2, egui::Vec2) {
    let r = kotak.height() / 2.0;
    let lurus = kotak.width() - 2.0 * r;
    let busur = std::f32::consts::PI * r;
    let s = s.rem_euclid(2.0 * (lurus + busur));
    let (kiri, kanan) = (kotak.left() + r, kotak.right() - r);
    let tengah = kotak.center().y;
    let lengkung = |x: f32, sudut: f32| {
        let arah = egui::vec2(sudut.cos(), sudut.sin());
        (egui::pos2(x, tengah) + arah * r, arah)
    };
    let seperempat = std::f32::consts::FRAC_PI_2;
    if s < lurus {
        (egui::pos2(kiri + s, kotak.top()), egui::vec2(0.0, -1.0))
    } else if s < lurus + busur {
        lengkung(kanan, (s - lurus) / r - seperempat)
    } else if s < 2.0 * lurus + busur {
        let x = kanan - (s - lurus - busur);
        (egui::pos2(x, kotak.bottom()), egui::vec2(0.0, 1.0))
    } else {
        lengkung(kiri, (s - 2.0 * lurus - busur) / r + seperempat)
    }
}

// Garis tepi ungu yang berpendar dan bergelombang selagi Axon bekerja.
fn cahaya(ctx: &egui::Context) {
    let lapisan = egui::LayerId::new(egui::Order::Foreground, egui::Id::new("cahaya"));
    let pelukis = ctx.layer_painter(lapisan);
    let kotak = ctx.screen_rect().shrink(TEPI);
    let keliling = 2.0 * (kotak.width() - kotak.height()) + std::f32::consts::PI * kotak.height();
    let waktu = ctx.input(|i| i.time) as f32;
    const N: usize = 220;
    // Jumlah gelombang dibulatkan supaya sambungan awal dan akhirnya mulus.
    let rapat = std::f32::consts::TAU * 14.0 / keliling;
    let titik: Vec<(egui::Pos2, f32)> = (0..N)
        .map(|i| {
            let s = keliling * i as f32 / N as f32;
            let gelombang = 0.5 + 0.5 * (s * rapat - waktu * 6.0).sin();
            let terang = 0.5 + 0.5 * (s * rapat / 7.0 - waktu * 2.5).sin();
            let (p, arah) = di_tepi(kotak, s);
            (p + arah * gelombang * 2.0, terang)
        })
        .collect();
    let garis: Vec<egui::Pos2> = titik.iter().map(|t| t.0).collect();
    for (tebal, alfa) in [(8.0_f32, 30), (4.5, 60)] {
        let warna = Color32::from_rgba_unmultiplied(139, 92, 246, alfa);
        pelukis.add(egui::Shape::closed_line(
            garis.clone(),
            egui::Stroke::new(tebal, warna),
        ));
    }
    for i in 0..N {
        let (a, terang) = titik[i];
        let campur = |dari: f32, ke: f32| (dari + (ke - dari) * terang) as u8;
        let warna = Color32::from_rgb(
            campur(139.0, 216.0),
            campur(92.0, 190.0),
            campur(246.0, 255.0),
        );
        pelukis.line_segment([a, titik[(i + 1) % N].0], egui::Stroke::new(1.8_f32, warna));
    }
}

enum Ikon {
    Salin,
    Tutup,
}

// Tombol ikon yang digambar sendiri, karena huruf bawaan tidak punya semua simbol.
fn tombol_ikon(ui: &mut egui::Ui, keterangan: &str, ikon: Ikon) -> egui::Response {
    let (petak, tombol) = ui.allocate_exact_size(egui::vec2(26.0, 22.0), egui::Sense::click());
    let pelukis = ui.painter();
    if tombol.hovered() {
        pelukis.rect_filled(petak, 6, Color32::from_rgb(72, 56, 124));
    }
    let c = petak.center();
    let pena = egui::Stroke::new(1.5_f32, Color32::from_rgb(226, 218, 255));
    match ikon {
        Ikon::Tutup => {
            for arah in [1.0_f32, -1.0] {
                let ujung = egui::vec2(5.0, 5.0 * arah);
                pelukis.line_segment([c - ujung, c + ujung], pena);
            }
        }
        Ikon::Salin => {
            let ukuran = egui::vec2(8.0, 10.0);
            let belakang = egui::Rect::from_center_size(c + egui::vec2(2.0, -2.0), ukuran);
            let depan = egui::Rect::from_center_size(c + egui::vec2(-2.0, 2.0), ukuran);
            pelukis.rect_stroke(belakang, 2, pena, egui::StrokeKind::Middle);
            // Isi lembar depan menutupi garis lembar belakang.
            pelukis.rect(depan, 2, LATAR, pena, egui::StrokeKind::Middle);
        }
    }
    tombol.on_hover_text(keterangan)
}

impl eframe::App for Panel {
    // Sudut di luar kapsul dibuat tembus pandang.
    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] {
        [0.0; 4]
    }

    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        if self.hwnd == 0 {
            let judul: Vec<u16> = JUDUL.encode_utf16().chain([0]).collect();
            self.hwnd = unsafe { FindWindowW(std::ptr::null(), judul.as_ptr()) };
            if self.hwnd == 0 {
                ctx.request_repaint();
                return;
            }
            self.kotak = letak(ctx.pixels_per_point());
            let k = self.kotak;
            unsafe {
                SetWindowPos(
                    self.hwnd,
                    -1,
                    k.kiri,
                    -(k.bawah - k.atas), // mulai dari luar layar, di atas
                    k.kanan - k.kiri,
                    k.bawah - k.atas,
                    0x10,
                )
            };
            self.status = "Siap".into();
            self.pembuka = Some(ctx.input(|i| i.time));
        }
        if self.pembuka.is_some() {
            self.animasi_pembuka(ctx);
            return;
        }
        self.baca(ctx);
        self.dengar();
        // Proses Axon bisa selesai sesaat setelah keluaran terakhirnya, jadi diperiksa berkala.
        ctx.request_repaint_after(std::time::Duration::from_millis(500));

        let kapsul = egui::Frame::new()
            .fill(LATAR)
            .stroke(egui::Stroke::new(1.0_f32, UNGU))
            .corner_radius(26)
            .outer_margin(TEPI)
            .inner_margin(egui::Margin::symmetric(6, 0));
        egui::CentralPanel::default()
            .frame(kapsul)
            .show(ctx, |ui| self.isi_bilah(ui));

        if self.bekerja && self.tanya.is_none() {
            cahaya(ctx);
            ctx.request_repaint_after(std::time::Duration::from_millis(30));
        }
        self.kartu(ctx);
        if self.tutup {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        if let Some(mut anak) = self.anak.take() {
            let _ = anak.proses.kill();
        }
    }
}

// Ikon taskbar: logo Axon di kotak gelap bersudut bulat, digambar langsung per piksel.
fn ikon() -> egui::IconData {
    const N: u32 = 64;
    // Jarak titik p ke ruas garis a-b.
    let jarak = |p: egui::Pos2, a: egui::Pos2, b: egui::Pos2| {
        let (ap, ab) = (p - a, b - a);
        let t = (ap.dot(ab) / ab.length_sq().max(0.001)).clamp(0.0, 1.0);
        (ap - ab * t).length()
    };
    let puncak = egui::pos2(32.0, 13.0);
    let (kiri, kanan) = (egui::pos2(14.0, 49.0), egui::pos2(50.0, 49.0));
    let inti = egui::pos2(32.0, 38.0);
    let mut rgba = Vec::with_capacity((N * N * 4) as usize);
    for y in 0..N {
        for x in 0..N {
            let p = egui::pos2(x as f32 + 0.5, y as f32 + 0.5);
            // Seberapa tertutup piksel ini oleh bentuk sejauh d dari tepinya (anti-alias).
            let isi = |d: f32| (0.5 - d).clamp(0.0, 1.0);
            let sudut = egui::vec2((p.x - 32.0).abs() - 18.0, (p.y - 32.0).abs() - 18.0);
            let badan = isi(sudut.max(egui::Vec2::ZERO).length() - 13.0);
            let huruf = isi(jarak(p, kiri, puncak).min(jarak(p, puncak, kanan)) - 3.0);
            let simpul = [puncak, kiri, kanan]
                .iter()
                .fold(0.0_f32, |a, &t| a.max(isi((p - t).length() - 5.5)));
            let mut warna = [22.0, 20.0, 34.0];
            for (cat, tutup) in [
                ([226.0, 218.0, 255.0], huruf.max(simpul)),
                ([139.0, 92.0, 246.0], isi((p - inti).length() - 6.0)),
            ] {
                for i in 0..3 {
                    warna[i] += (cat[i] - warna[i]) * tutup;
                }
            }
            rgba.extend(warna.map(|w| w as u8));
            rgba.push((badan * 255.0) as u8);
        }
    }
    egui::IconData {
        rgba,
        width: N,
        height: N,
    }
}

fn main() -> eframe::Result {
    let pilihan = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_decorations(false)
            .with_always_on_top()
            .with_resizable(false)
            .with_transparent(true)
            .with_icon(ikon())
            .with_inner_size([LEBAR, TINGGI]),
        ..Default::default()
    };
    eframe::run_native(JUDUL, pilihan, Box::new(|_| Ok(Box::new(Panel::default()))))
}

#[cfg(test)]
mod uji_sela {
    use super::*;

    #[test]
    fn kalimat_berhenti_dikenali() {
        for t in [
            "Berhenti.",
            "stop dong",
            "Axon, sudah cukup",
            "udah berhenti aja",
        ] {
            assert!(minta_berhenti(t), "{t}");
        }
        for t in ["jangan berhenti", "buka video lalu berhenti", "sudah"] {
            assert!(!minta_berhenti(t), "{t}");
        }
    }

    #[test]
    fn perintah_pengganti_diambil() {
        assert_eq!(perintah_pengganti("Bukan, buka Word"), Some("buka Word"));
        assert_eq!(perintah_pengganti("buka Word"), None);
    }
}
