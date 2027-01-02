use std::{error::Error, io, io::Write};

mod agen;
mod berkas;
mod jalur_cepat;
mod jendela;
mod kursor;
mod layanan;
mod layar;
mod luncur;
mod mata;
mod model;
mod notepad;
mod office;
mod petunjuk;
mod pilihan;
mod rencana;
mod sistem;
mod soal;
mod terminal;
mod tutup;
mod word;

use crate::{agen::*, jendela::*, sistem::*};

type Hasil<T> = Result<T, Box<dyn Error>>;

fn main() -> Hasil<()> {
    // `axon` membuka bilah. `axon terminal` memakai mode terminal seperti sebelumnya.
    if !mode_panel() && std::env::args().nth(1).as_deref() != Some("terminal") {
        return luncur::jalankan();
    }
    unsafe { SetProcessDPIAware() };
    pantau_esc();
    kursor::mulai();
    let mut sesi = Sesi::default();
    println!("Axon siap. Contoh: jawab soal ANDA. Tekan Esc untuk berhenti.");
    loop {
        print!("> ");
        io::stdout().flush()?;
        let mut input = String::new();
        if io::stdin().read_line(&mut input)? == 0 {
            break;
        }
        match input.trim() {
            "keluar" => break,
            "" => continue,
            tugas => {
                catat(&format!("TUGAS: {tugas}"));
                // "jawab soal <nama chat>" dikerjakan langsung tanpa bertanya ke model.
                // Di mode panel, bilah itulah "terminal"-nya.
                let hwnd_terminal = std::env::var("AXON_PANEL")
                    .ok()
                    .and_then(|h| h.parse().ok())
                    .unwrap_or_else(|| unsafe { GetForegroundWindow() });
                sesi.terminal = hwnd_terminal;
                sesi.atur_sendiri = false;
                sesi.membuka = false;
                sesi.sasaran = None;
                let hasil = match tugas.strip_prefix("jawab soal ") {
                    Some(nama) => soal::jalankan(nama.trim()),
                    None if tugas == "lanjutkan" => rencana::lanjutkan(&mut sesi),
                    None => match tugas.strip_prefix("tujuan ") {
                        Some(tujuan) => rencana::mulai(tujuan.trim(), &mut sesi),
                        None => kerjakan(tugas, &mut sesi),
                    },
                };
                kursor::sembunyikan();
                if hasil.is_ok() && !sesi.atur_sendiri {
                    if let Err(e) =
                        rapikan_layar(hwnd_terminal, sesi.membuka, sesi.sasaran.as_deref(), false)
                    {
                        println!("Layar tidak diatur: {e}");
                    }
                }
                match hasil {
                    Ok(()) => catat("AKHIR: tugas berakhir"),
                    Err(e) => {
                        println!("Gagal: {e}");
                        catat(&format!("AKHIR GAGAL: {e}"));
                    }
                }
            }
        }
    }
    Ok(())
}
