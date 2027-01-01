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

const JUDUL: &str = "Axon Panel";
const LEBAR: f32 = 620.0;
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

#[link(name = "user32")]
unsafe extern "system" {
    fn FindWindowW(kelas: *const u16, judul: *const u16) -> isize;
    fn GetSystemMetrics(nomor: i32) -> i32;
    fn SetWindowPos(h: isize, di_atas: isize, x: i32, y: i32, w: i32, t: i32, f: u32) -> i32;
    fn AllowSetForegroundWindow(pid: u32) -> i32;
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

#[derive(Default)]
struct Panel {
    anak: Option<Anak>,
    hwnd: isize,
    kotak: Kotak,
    sisa: Vec<u8>,
    riwayat: Vec<String>,
    ketikan: String,
    status: String,
    tanya: Option<String>,
    bekerja: bool,
    // Sudah pernah sampai ke "> ". Kalau belum, Axon tidak dinyalakan ulang terus-menerus.
    siap: bool,
    buka_riwayat: bool,
    tutup: bool,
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
        let skala = ctx.pixels_per_point();
        // Titik ujung kursor di dalam lingkaran rumahnya.
        let rumah = (
            self.kotak.kiri + ((TEPI + 568.0) * skala) as i32,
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
            if baris.starts_with("Axon siap") {
                self.status = "Siap".into();
            } else if !baris.trim().is_empty() && !baris.starts_with("Dihentikan dengan Esc") {
                let baris = ringkas(&baris);
                self.catat(baris);
            }
        }
        let sisa = String::from_utf8_lossy(&self.sisa).into_owned();
        if sisa == "> " {
            self.sisa.clear();
            self.siap = true;
            self.bekerja = false;
            self.tanya = None;
        } else if pertanyaan(&sisa) {
            self.sisa.clear();
            self.catat(sisa.trim().to_string());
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

    fn berhenti(&mut self, ctx: &egui::Context) {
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
        let ketik = petak(155.0, 430.0);
        let status = petak(442.0, 553.0);
        let rumah = egui::pos2(x0 + 574.0, y);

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
        // Tiga tombol kiri melengkung "(" dengan celah yang sama.
        for (kiri, disorot) in [
            (8.0, klik_tutup.hovered()),
            (55.0, klik_henti.hovered() && self.bekerja),
            (102.0, klik_suara.hovered()),
        ] {
            bentuk(
                &pelukis,
                (x0 + kiri, LENGKUNG),
                (x0 + kiri + 42.0, LENGKUNG),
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
        let gelap = (Color32::from_rgb(12, 12, 18), Color32::from_rgb(18, 17, 27));
        bentuk(
            &pelukis,
            (x0 + 149.0, LENGKUNG),
            (x0 + 437.0, -LENGKUNG),
            y,
            gelap,
            tepi,
        );
        bentuk(
            &pelukis,
            (x0 + 442.0, -LENGKUNG),
            (x0 + 600.0, -LENGKUNG),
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
        let puncak = l + egui::vec2(0.0, -9.0);
        let kaki_kiri = l + egui::vec2(-8.5, 8.0);
        let kaki_kanan = l + egui::vec2(8.5, 8.0);
        let inti = l + egui::vec2(0.0, 3.0);
        pelukis.add(egui::Shape::line(
            vec![kaki_kiri, puncak, kaki_kanan],
            egui::Stroke::new(2.2_f32, terang),
        ));
        pelukis.circle_filled(inti, 2.6, UNGU);
        for titik in [puncak, kaki_kiri, kaki_kanan] {
            pelukis.circle_filled(titik, 2.2, terang);
        }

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
        pendar(m, klik_suara.hovered());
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
        pelukis.circle_filled(egui::pos2(x0 + 449.0, y), 3.5, titik_status);

        let teks = if self.tanya.is_some() {
            "Menjawab?".to_string()
        } else {
            self.status.chars().take(12).collect()
        };
        pelukis.text(
            egui::pos2(x0 + 503.0, y),
            egui::Align2::CENTER_CENTER,
            teks,
            egui::FontId::proportional(13.5),
            Color32::from_gray(225),
        );

        // Rumah kursor. Selagi bekerja, lingkaran inilah yang berputar.
        pelukis.circle(
            rumah,
            16.0,
            Color32::from_rgb(10, 10, 14),
            egui::Stroke::new(2.0_f32, UNGU),
        );
        if self.bekerja && self.tanya.is_none() {
            let waktu = ui.input(|i| i.time) as f32;
            for i in 0..24 {
                let titik = |n: i32| {
                    let sudut = waktu * 4.0 + n as f32 * 0.16;
                    rumah + egui::vec2(sudut.cos(), sudut.sin()) * 16.0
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
        if klik_status.clicked() {
            self.buka_riwayat = !self.buka_riwayat;
        }
        klik_suara.on_hover_text("Suara dikerjakan di tahap berikutnya");
        if klik_henti.clicked() && self.bekerja {
            let ctx = ui.ctx().clone();
            self.berhenti(&ctx);
        }
        if klik_tutup.on_hover_text("Tutup Axon").clicked() {
            self.tutup = true;
        }
    }

    // Riwayat dan pertanyaan tampil sebagai kartu ringkas di atas bilah. Bilahnya sendiri
    // tidak pernah berubah ukuran.
    fn kartu(&mut self, ctx: &egui::Context) {
        if self.tanya.is_none() && !self.buka_riwayat {
            return;
        }
        let skala = ctx.pixels_per_point();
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
                if tanya.is_none() && ui.button("Tutup").clicked() {
                    self.buka_riwayat = false;
                }
                if ui.button("Salin").clicked() {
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

// Lengkungan sisi tiap bagian. Semua sisi memakai angka yang sama supaya celahnya rata.
const LENGKUNG: f32 = 13.0;
// Jarak antarbagian di tengah tinggi bilah, sesuai posisi yang dipakai di `isi_bilah`.
const CELAH: f32 = 5.0;

// Satu bagian bilah. Tiap sisi diberi (x di tengah, jarak geser di ujung atas dan bawah).
// Diisi per irisan mendatar dengan gradasi (warna atas, warna bawah).
fn bentuk(
    pelukis: &egui::Painter,
    kiri: (f32, f32),
    kanan: (f32, f32),
    y: f32,
    (atas, bawah): (Color32, Color32),
    garis: egui::Stroke,
) {
    const N: u32 = 24;
    // `arah` 1 untuk sisi kiri dan -1 untuk sisi kanan: ke sisi mana bagian ini menyusut.
    let titik = |(x, geser): (f32, f32), arah: f32, i: u32| {
        let n = i as f32 / N as f32 * 2.0 - 1.0;
        // Di bagian yang miring, jarak mendatar harus diperlebar supaya celah tegak lurusnya
        // tetap sama dengan celah di tengah.
        let miring = 2.0 * geser * n / 20.0;
        let tambah = CELAH / 2.0 * ((1.0 + miring * miring).sqrt() - 1.0);
        egui::pos2(x + geser * n * n + arah * tambah, y + 20.0 * n)
    };
    let mut isian = egui::Mesh::default();
    for i in 0..=N {
        let t = i as f32 / N as f32;
        let campur = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t) as u8;
        let warna = Color32::from_rgb(
            campur(atas.r(), bawah.r()),
            campur(atas.g(), bawah.g()),
            campur(atas.b(), bawah.b()),
        );
        isian.colored_vertex(titik(kiri, 1.0, i), warna);
        isian.colored_vertex(titik(kanan, -1.0, i), warna);
    }
    for i in 0..N {
        let a = i * 2;
        isian.add_triangle(a, a + 1, a + 3);
        isian.add_triangle(a, a + 3, a + 2);
    }
    pelukis.add(egui::Shape::mesh(isian));
    let tepi: Vec<egui::Pos2> = (0..=N)
        .map(|i| titik(kiri, 1.0, i))
        .chain((0..=N).rev().map(|i| titik(kanan, -1.0, i)))
        .collect();
    pelukis.add(egui::Shape::closed_line(tepi, garis));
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
                    k.atas,
                    k.kanan - k.kiri,
                    k.bawah - k.atas,
                    0x10,
                )
            };
            self.status = "Siap".into();
            self.mulai(ctx);
        }
        self.baca(ctx);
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

fn main() -> eframe::Result {
    let pilihan = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_decorations(false)
            .with_always_on_top()
            .with_resizable(false)
            .with_transparent(true)
            .with_inner_size([LEBAR, TINGGI]),
        ..Default::default()
    };
    eframe::run_native(JUDUL, pilihan, Box::new(|_| Ok(Box::new(Panel::default()))))
}
