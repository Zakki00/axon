//! Kursor ungu milik Axon: jendela tembus klik di atas semua jendela lain.
#![allow(dead_code)] // tidak semua program memakai semua fungsinya
use std::ffi::c_void;
use std::sync::atomic::{
    AtomicBool, AtomicI32, AtomicIsize, AtomicU32, AtomicU8, Ordering::SeqCst,
};
use std::{ptr, thread, time::Duration};

const UKURAN: i32 = 72;
const UJUNG: i32 = 24; // ujung panah; di sekelilingnya ada ruang untuk efek
const AWAL: (f32, f32) = (24.0, 24.0);
// Panah dua sisi: ujung, sayap kanan, lekukan, kaki bawah.
const BENTUK: [(f32, f32); 4] = [AWAL, (59.0, 39.0), (42.0, 43.0), (36.0, 61.0)];

const DIAM: u8 = 0;
const PIKIR: u8 = 1;
const KLIK: u8 = 2;

static JENDELA: AtomicIsize = AtomicIsize::new(0);
static X: AtomicI32 = AtomicI32::new(200);
static Y: AtomicI32 = AtomicI32::new(200);
static MODE: AtomicU8 = AtomicU8::new(DIAM);
static BINGKAI: AtomicU32 = AtomicU32::new(0);
// Mode panel: kursor mengecil dan berdiam di "rumahnya" pada bilah.
static KECIL: AtomicBool = AtomicBool::new(false);
const SKALA_KECIL: f32 = 0.55;

fn rumah() -> Option<(i32, i32)> {
    let isi = std::env::var("AXON_RUMAH").ok()?;
    let (x, y) = isi.split_once(',')?;
    Some((x.parse().ok()?, y.parse().ok()?))
}

#[repr(C)]
struct Pasangan {
    x: i32,
    y: i32,
}

#[repr(C)]
struct Campur {
    operasi: u8,
    bendera: u8,
    alfa: u8,
    format: u8,
}

#[repr(C)]
struct InfoBitmap {
    ukuran: u32,
    lebar: i32,
    tinggi: i32,
    bidang: u16,
    bit: u16,
    kompresi: u32,
    ukuran_gambar: u32,
    ppm_x: i32,
    ppm_y: i32,
    warna_dipakai: u32,
    warna_penting: u32,
}

#[link(name = "user32")]
unsafe extern "system" {
    fn CreateWindowExW(
        gaya_ex: u32,
        kelas: *const u16,
        judul: *const u16,
        gaya: u32,
        x: i32,
        y: i32,
        lebar: i32,
        tinggi: i32,
        induk: isize,
        menu: isize,
        modul: isize,
        data: *const c_void,
    ) -> isize;
    fn UpdateLayeredWindow(
        hwnd: isize,
        dc_layar: isize,
        posisi: *const Pasangan,
        ukuran: *const Pasangan,
        dc_sumber: isize,
        sumber: *const Pasangan,
        kunci: u32,
        campur: *const Campur,
        bendera: u32,
    ) -> i32;
    fn SetWindowPos(
        hwnd: isize,
        di_atas: isize,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        bendera: u32,
    ) -> i32;
    fn ShowWindow(hwnd: isize, perintah: i32) -> i32;
    fn SetTimer(hwnd: isize, id: usize, jeda_ms: u32, fungsi: *const c_void) -> usize;
    fn GetMessageW(pesan: *mut [u64; 8], hwnd: isize, min: u32, maks: u32) -> i32;
    fn DispatchMessageW(pesan: *const [u64; 8]) -> isize;
}

#[link(name = "gdi32")]
unsafe extern "system" {
    fn CreateCompatibleDC(dc: isize) -> isize;
    fn CreateDIBSection(
        dc: isize,
        info: *const InfoBitmap,
        pakai: u32,
        bit: *mut *mut u32,
        bagian: isize,
        geser: u32,
    ) -> isize;
    fn SelectObject(dc: isize, objek: isize) -> isize;
}

fn di_dalam(x: f32, y: f32) -> bool {
    let mut dalam = false;
    for i in 0..4 {
        let (ax, ay) = BENTUK[i];
        let (bx, by) = BENTUK[(i + 1) % 4];
        if (ay > y) != (by > y) && x < (bx - ax) * (y - ay) / (by - ay) + ax {
            dalam = !dalam;
        }
    }
    dalam
}

fn jarak_tepi(x: f32, y: f32) -> f32 {
    (0..4)
        .map(|i| {
            let (ax, ay) = BENTUK[i];
            let (bx, by) = BENTUK[(i + 1) % 4];
            let (dx, dy) = (bx - ax, by - ay);
            let t = (((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
            ((x - ax - t * dx).powi(2) + (y - ay - t * dy).powi(2)).sqrt()
        })
        .fold(f32::MAX, f32::min)
}

// Warna satu piksel panah (ARGB, sudah dikalikan alfa), dihaluskan 16 sampel.
fn piksel(px: i32, py: i32, skala: f32) -> u32 {
    let (mut a, mut r, mut g, mut b) = (0u32, 0u32, 0u32, 0u32);
    let (lx, ly) = BENTUK[2];
    for i in 0..16 {
        let x = px as f32 + (i % 4) as f32 / 4.0 + 0.125;
        let y = py as f32 + (i / 4) as f32 / 4.0 + 0.125;
        // Mengecilkan panah terhadap ujungnya, supaya ujungnya tetap di titik yang sama.
        let x = AWAL.0 + (x - AWAL.0) / skala;
        let y = AWAL.1 + (y - AWAL.1) / skala;
        let warna = if jarak_tepi(x, y) <= 1.6 {
            Some((255, 255, 255)) // garis tepi putih
        } else if di_dalam(x, y) {
            // Garis dari ujung ke lekukan membagi panah jadi sisi terang dan gelap.
            if (lx - AWAL.0) * (y - AWAL.1) - (ly - AWAL.1) * (x - AWAL.0) < 0.0 {
                Some((167, 139, 250))
            } else {
                Some((109, 40, 217))
            }
        } else {
            None
        };
        if let Some((wr, wg, wb)) = warna {
            a += 255;
            r += wr;
            g += wg;
            b += wb;
        }
    }
    (a / 16) << 24 | (r / 16) << 16 | (g / 16) << 8 | (b / 16)
}

// Menaruh warna ungu di belakang panah dengan ketebalan tertentu (0..1).
fn di_belakang(atas: u32, alfa: f32) -> u32 {
    let sisa = 1.0 - (atas >> 24) as f32 / 255.0;
    let k = alfa.clamp(0.0, 1.0) * sisa;
    let tambah =
        |geser: u32, nilai: f32| (((atas >> geser) & 255) as f32 + nilai * k).min(255.0) as u32;
    tambah(24, 255.0) << 24 | tambah(16, 139.0) << 16 | tambah(8, 92.0) << 8 | tambah(0, 246.0)
}

// Kekuatan efek di satu titik: gelombang klik atau cincin berputar.
fn efek(x: f32, y: f32, mode: u8, bingkai: u32) -> f32 {
    let (dx, dy) = (x - AWAL.0, y - AWAL.1);
    let jarak = (dx * dx + dy * dy).sqrt();
    match mode {
        KLIK => {
            let t = (bingkai as f32 / 12.0).min(1.0);
            let cincin = (2.5 - (jarak - (4.0 + 17.0 * t)).abs()).clamp(0.0, 1.0);
            cincin * (1.0 - t)
        }
        // Cincin cahaya berekor yang berputar, dengan pendar lembut yang berdenyut.
        PIKIR => {
            let putaran = std::f32::consts::TAU;
            let ekor = (dy.atan2(dx) / putaran - bingkai as f32 * 0.025).rem_euclid(1.0);
            let cincin = (2.4 - (jarak - 17.0).abs()).clamp(0.0, 1.0) * ekor.powi(2);
            let denyut = 0.5 + 0.5 * (bingkai as f32 * 0.15).sin();
            let pendar = (1.0 - jarak / 22.0).clamp(0.0, 1.0) * (0.2 + 0.35 * denyut);
            cincin.max(pendar)
        }
        _ => 0.0,
    }
}

/// Membuat jendela kursor di thread tersendiri.
pub fn mulai() {
    thread::spawn(|| unsafe {
        let kelas: Vec<u16> = "STATIC\0".encode_utf16().collect();
        // LAYERED | TRANSPARENT | TOPMOST | TOOLWINDOW | NOACTIVATE
        let gaya = 0x0008_0000 | 0x20 | 0x8 | 0x80 | 0x0800_0000;
        let hwnd = CreateWindowExW(
            gaya,
            kelas.as_ptr(),
            ptr::null(),
            0x8000_0000, // WS_POPUP
            0,
            0,
            UKURAN,
            UKURAN,
            0,
            0,
            0,
            ptr::null(),
        );
        if hwnd == 0 {
            return;
        }
        let info = InfoBitmap {
            ukuran: 40,
            lebar: UKURAN,
            tinggi: -UKURAN,
            bidang: 1,
            bit: 32,
            kompresi: 0,
            ukuran_gambar: 0,
            ppm_x: 0,
            ppm_y: 0,
            warna_dipakai: 0,
            warna_penting: 0,
        };
        let dc = CreateCompatibleDC(0);
        let mut bit: *mut u32 = ptr::null_mut();
        let bitmap = CreateDIBSection(dc, &info, 0, &mut bit, 0, 0);
        if bitmap == 0 {
            return;
        }
        // Panah digambar sekali; efeknya ditambahkan tiap bingkai.
        let panah: Vec<u32> = (0..UKURAN * UKURAN)
            .map(|i| piksel(i % UKURAN, i / UKURAN, 1.0))
            .collect();
        let panah_kecil: Vec<u32> = (0..UKURAN * UKURAN)
            .map(|i| piksel(i % UKURAN, i / UKURAN, SKALA_KECIL))
            .collect();
        SelectObject(dc, bitmap);
        let ukuran = Pasangan {
            x: UKURAN,
            y: UKURAN,
        };
        let nol = Pasangan { x: 0, y: 0 };
        let campur = Campur {
            operasi: 0,
            bendera: 0,
            alfa: 255,
            format: 1,
        };
        let gambar = || {
            let mode = MODE.load(SeqCst);
            let bingkai = BINGKAI.fetch_add(1, SeqCst);
            for i in 0..UKURAN * UKURAN {
                let (x, y) = ((i % UKURAN) as f32 + 0.5, (i / UKURAN) as f32 + 0.5);
                let kecil = KECIL.load(SeqCst);
                let dasar = if kecil { &panah_kecil } else { &panah };
                let warna = di_belakang(
                    dasar[i as usize],
                    if kecil && mode == PIKIR {
                        0.0
                    } else {
                        efek(x, y, mode, bingkai)
                    },
                );
                *bit.add(i as usize) = warna;
            }
            UpdateLayeredWindow(hwnd, 0, ptr::null(), &ukuran, dc, &nol, 0, &campur, 2);
        };
        gambar();
        SetTimer(hwnd, 1, 33, ptr::null());
        JENDELA.store(hwnd, SeqCst);
        if let Some((x, y)) = rumah() {
            X.store(x, SeqCst);
            Y.store(y, SeqCst);
            KECIL.store(true, SeqCst);
            taruh(x, y);
        }

        let mut pesan = [0u64; 8];
        while GetMessageW(&mut pesan, 0, 0, 0) > 0 {
            if pesan[1] as u32 == 0x113 {
                gambar(); // WM_TIMER: bingkai animasi berikutnya
                if KECIL.load(SeqCst) {
                    // Bilah juga selalu di atas, jadi kursor di rumah dinaikkan terus.
                    SetWindowPos(hwnd, -1, 0, 0, 0, 0, 0x1 | 0x2 | 0x10);
                }
            }
            DispatchMessageW(&pesan);
        }
    });
}

fn taruh(x: i32, y: i32) {
    let hwnd = JENDELA.load(SeqCst);
    if hwnd != 0 {
        // -1 = paling atas; NOSIZE | NOACTIVATE | SHOWWINDOW
        unsafe { SetWindowPos(hwnd, -1, x - UJUNG, y - UJUNG, 0, 0, 0x1 | 0x10 | 0x40) };
    }
}

fn atur_mode(mode: u8) {
    BINGKAI.store(0, SeqCst);
    MODE.store(mode, SeqCst);
}

/// Cincin cahaya selagi menunggu jawaban model.
pub fn pikir() {
    atur_mode(PIKIR);
    taruh(X.load(SeqCst), Y.load(SeqCst));
}

/// Gelombang klik.
pub fn klik() {
    atur_mode(KLIK);
}

/// Meluncur halus ke titik tujuan.
pub fn gerak(tujuan_x: i32, tujuan_y: i32) {
    KECIL.store(false, SeqCst); // keluar rumah: ukuran biasa
    atur_mode(DIAM);
    let (awal_x, awal_y) = (X.load(SeqCst), Y.load(SeqCst));
    for i in 1..=12 {
        let t = i as f32 / 12.0;
        let halus = t * t * (3.0 - 2.0 * t);
        taruh(
            awal_x + ((tujuan_x - awal_x) as f32 * halus) as i32,
            awal_y + ((tujuan_y - awal_y) as f32 * halus) as i32,
        );
        thread::sleep(Duration::from_millis(9));
    }
    X.store(tujuan_x, SeqCst);
    Y.store(tujuan_y, SeqCst);
}

pub fn sembunyikan() {
    // Di mode panel kursor tidak disembunyikan, melainkan pulang.
    if let Some((x, y)) = rumah() {
        gerak(x, y);
        KECIL.store(true, SeqCst);
        return;
    }
    let hwnd = JENDELA.load(SeqCst);
    if hwnd != 0 {
        unsafe { ShowWindow(hwnd, 0) };
    }
}
