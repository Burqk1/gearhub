mod aio;
mod hid;
mod probe;

use anyhow::Result;
use std::{thread, time::Duration};

fn aio_quiet() -> Result<()> {
    let api = hidapi::HidApi::new()?;
    println!("Once:");
    aio::print_status(&api)?;
    let fw = aio::set_cooling(&api, 2, aio::PumpMode::Balanced, &aio::QUIET_CURVE)?;
    println!("\nSessiz egri uygulandi (pompa: Dengeli). Cihaz yazilimi: {fw}");
    for (t, d) in aio::QUIET_CURVE {
        println!("  {t} °C -> %{d}");
    }
    println!("\nFanlarin yavaslamasi bekleniyor (8 sn)...");
    thread::sleep(Duration::from_secs(8));
    println!("Sonra:");
    aio::print_status(&api)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |s: &str| args.iter().any(|a| a == s);
    println!("GearHub {}", env!("CARGO_PKG_VERSION"));
    let result = if has("aio-quiet") {
        aio_quiet()
    } else if has("aio") {
        hidapi::HidApi::new().map_err(Into::into).and_then(|api| aio::print_status(&api))
    } else {
        probe::run(has("-v") || has("--verbose"))
    };
    if let Err(e) = result {
        eprintln!("Hata: {e:#}");
        std::process::exit(1);
    }
}
