use uiautomation::{Result, UIAutomation, UIElement, UITreeWalker};

fn main() -> Result<()> {
    let automation = UIAutomation::new()?;

    // Cari jendela Notepad, tunggu paling lama 5 detik.
    let notepad = automation
        .create_matcher()
        .classname("Notepad")
        .timeout(5000)
        .find_first()?;

    let walker = automation.get_control_view_walker()?;
    cetak(&walker, &notepad, 0)
}

// Mencetak satu elemen, lalu semua anaknya.
fn cetak(walker: &UITreeWalker, elemen: &UIElement, level: usize) -> Result<()> {
    println!(
        "{}{:?} \"{}\"",
        "  ".repeat(level),
        elemen.get_control_type()?,
        elemen.get_name()?
    );

    if let Ok(mut anak) = walker.get_first_child(elemen) {
        cetak(walker, &anak, level + 1)?;
        while let Ok(berikutnya) = walker.get_next_sibling(&anak) {
            cetak(walker, &berikutnya, level + 1)?;
            anak = berikutnya;
        }
    }
    Ok(())
}
