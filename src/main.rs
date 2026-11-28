#![windows_subsystem = "windows"]

mod aio;
mod app;
mod config;
mod control;
mod devices;
mod gpu;
mod icons;
mod sys;
mod acui;
mod games;
mod hid;
mod images;
mod probe;
mod worker;

use anyhow::Result;
use eframe::egui;
use std::{thread, time::Duration};
use windows_sys::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
use windows_sys::Win32::System::Console::{AttachConsole, ATTACH_PARENT_PROCESS};
use windows_sys::Win32::System::Threading::CreateMutexW;

fn aio_quiet() -> Result<()> {
    let api = hidapi::HidApi::new()?;
    println!("Once:");
    aio::print_status(&api)?;
    let fw = aio::set_cooling(&api, 2, aio::PumpMode::Balanced, &aio::QUIET_CURVE)?;
    println!("\nSessiz egri uygulandi (pompa: Dengeli). Cihaz yazilimi: {fw}");
    println!("\nFanlarin yavaslamasi bekleniyor (8 sn)...");
    thread::sleep(Duration::from_secs(8));
    println!("Sonra:");
    aio::print_status(&api)
}

/// Only one instance at a time.
fn already_running() -> bool {
    let name: Vec<u16> = "Local\\GearHubTray\0".encode_utf16().collect();
    unsafe {
        CreateMutexW(std::ptr::null(), 0, name.as_ptr());
        GetLastError() == ERROR_ALREADY_EXISTS
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |s: &str| args.iter().any(|a| a == s);
    let cli = has("probe") || has("aio") || has("aio-quiet") || has("-v") || has("batt") || has("navicons") || has("svgpng") || has("mouse");

    if cli {
        unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
        println!("GearHub {}", env!("CARGO_PKG_VERSION"));
        let r = if has("mouse") {
            (|| -> Result<()> {
                let a: Vec<String> = std::env::args().collect();
                let api = hidapi::HidApi::new()?;
                let m = control::mouse::Mouse::open(&api)?;
                match a.get(2).map(String::as_str) {
                    Some("read") => println!("{:#?}", m.read_settings()?),
                    Some("poll") => {
                        let hz: u16 = a.get(3).ok_or_else(|| anyhow::anyhow!("hz gerekli"))?.parse()?;
                        println!("once: {:?}", m.read_general()?);
                        println!("yazildi, geri okunan: {} Hz", m.set_polling(hz)?);
                    }
                    Some("profile") => {
                        let pf: u8 = a.get(3).ok_or_else(|| anyhow::anyhow!("profil (0-4) gerekli"))?.parse()?;
                        println!("once: {:?} dpi {:?}", m.read_profile()?, m.read_dpis()?);
                        println!("geri okunan profil: {}", m.set_profile(pf)?);
                        println!("yeni profil dpi: {:?}", m.read_dpis()?);
                    }
                    Some("save") => {
                        m.save()?;
                        println!("50 03 kaydet: tamam; geri okuma {:?}", m.read_general()?);
                    }
                    Some("snap") => {
                        let on = a.get(3).map(String::as_str) == Some("on");
                        println!("once: {:?}", m.read_general()?);
                        println!("geri okunan aci duzeltme: {}", m.set_angle_snap(on)?);
                    }
                    Some("stage") => {
                        let st: u8 = a.get(3).ok_or_else(|| anyhow::anyhow!("kademe gerekli"))?.parse()?;
                        println!("once: {:?}", m.read_profile()?);
                        println!("geri okunan kademe: {}", m.set_dpi_stage(st)?);
                    }
                    Some("dpi") => {
                        let st: u8 = a.get(3).ok_or_else(|| anyhow::anyhow!("kademe gerekli"))?.parse()?;
                        let v: u32 = a.get(4).ok_or_else(|| anyhow::anyhow!("dpi gerekli"))?.parse()?;
                        println!("once: {:?} renk {:?}", m.read_dpis()?, m.read_dpi_colors()?);
                        println!("geri okunan: {} DPI", m.set_dpi(st, v)?);
                        println!("sonra renkler: {:?}", m.read_dpi_colors()?);
                    }
                    Some("light") => {
                        // mouse light <zone> <mode> <bright> <r> <g> <b>
                        let n = |i: usize| -> Result<u8> { Ok(a.get(i).ok_or_else(|| anyhow::anyhow!("arguman eksik"))?.parse()?) };
                        let zone = n(3)?;
                        let l = control::mouse::Lighting::solid(n(4)?, n(5)?, control::Rgb::new(n(6)?, n(7)?, n(8)?));
                        println!("once: {:?}", m.read_lighting(zone)?);
                        println!("geri okunan: {:?}", m.set_lighting(zone, &l)?);
                    }
                    _ => println!("kullanim: gearhub mouse read | poll <hz> | snap on/off | stage <1-4> | dpi <kademe> <deger> | light <bolge> <mod> <parlaklik> <r> <g> <b>"),
                }
                Ok(())
            })()
        } else if has("svgpng") {
            let a: Vec<String> = std::env::args().collect();
            match icons::rasterize(std::path::Path::new(&a[2]), 600) {
                Some(img) => {
                    let mut buf = image::RgbaImage::new(img.size[0] as u32, img.size[1] as u32);
                    for (i, px) in img.pixels.iter().enumerate() {
                        let [r, g, b, al] = px.to_array();
                        buf.put_pixel((i % img.size[0]) as u32, (i / img.size[0]) as u32, image::Rgba([r, g, b, al]));
                    }
                    buf.save(&a[3]).map_err(|e| anyhow::anyhow!("{e}"))
                }
                None => Err(anyhow::anyhow!("svg okunamadi")),
            }
        } else if has("navicons") {
            match acui::nav_paths() {
                Some(v) => {
                    for (i, p) in v.iter().enumerate() {
                        println!("A{i}: {}", &p[..p.len().min(60)]);
                    }
                    Ok(())
                }
                None => Err(anyhow::anyhow!("AC paketi / ikon yollari bulunamadi")),
            }
        } else if has("batt") {
            (|| -> Result<()> {
                let mut api = hidapi::HidApi::new()?;
                for i in 0..3 {
                    let _ = api.refresh_devices();
                    println!("tur {i}: fare {:?} klavye {:?} kulaklik {:?}", devices::mouse_battery(&api), devices::keyboard_battery(&api), devices::headset_battery(&api));
                }
                Ok(())
            })()
        } else if has("aio-quiet") {
            aio_quiet()
        } else if has("aio") {
            hidapi::HidApi::new().map_err(Into::into).and_then(|api| aio::print_status(&api))
        } else {
            probe::run(has("-v"))
        };
        if let Err(e) = r {
            eprintln!("Hata: {e:#}");
            std::process::exit(1);
        }
        return;
    }

    if already_running() {
        return;
    }
    // "tray" = started by Windows at logon: stay hidden in the tray.
    let start_visible = !has("tray");
    let icon = egui::IconData { rgba: app::icon_rgba(egui::Color32::from_rgb(70, 150, 255), 64), width: 64, height: 64 };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("GearHub")
            .with_inner_size([1552.0, 800.0])
            .with_min_inner_size([980.0, 640.0])
            .with_visible(start_visible)
            .with_icon(icon),
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
    let _ = eframe::run_native("GearHub", options, Box::new(move |cc| Ok(Box::new(app::GearHubApp::new(cc, start_visible)))));
}
