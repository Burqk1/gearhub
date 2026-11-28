mod aio;
mod hid;
mod probe;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let verbose = args.iter().any(|a| a == "-v" || a == "--verbose");
    let result = if args.iter().any(|a| a == "aio") {
        println!("GearHub {} - H100i durum okuma (salt-okunur)", env!("CARGO_PKG_VERSION"));
        hidapi::HidApi::new().map_err(Into::into).and_then(|api| aio::print_status(&api))
    } else {
        println!("GearHub {} - salt-okunur cihaz yoklamasi", env!("CARGO_PKG_VERSION"));
        probe::run(verbose)
    };
    if let Err(e) = result {
        eprintln!("Hata: {e:#}");
        std::process::exit(1);
    }
}
