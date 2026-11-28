mod hid;
mod probe;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let verbose = args.iter().any(|a| a == "-v" || a == "--verbose");
    println!("GearHub {} - salt-okunur cihaz yoklamasi", env!("CARGO_PKG_VERSION"));
    if let Err(e) = probe::run(verbose) {
        eprintln!("Hata: {e:#}");
        std::process::exit(1);
    }
}
