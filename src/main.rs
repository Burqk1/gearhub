#![windows_subsystem = "windows"]

mod aio;
mod app;
mod assets;
mod config;
mod control;
mod devices;
mod gpu;
mod icons;
mod sys;
mod acui;
mod fwcheck;
mod games;
mod hid;
mod images;
mod micfx;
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

/// Append one line to `%APPDATA%\GearHub\gearhub.log` (rotated at 256 KB).
/// The window build has no console, so this is the only trace of a failed
/// start at logon.
pub fn log(msg: &str) {
    use std::io::Write;
    let Some(dir) = std::env::var_os("APPDATA").map(|a| std::path::PathBuf::from(a).join("GearHub")) else { return };
    let _ = std::fs::create_dir_all(&dir);
    let p = dir.join("gearhub.log");
    if std::fs::metadata(&p).map_or(false, |m| m.len() > 256 * 1024) {
        let _ = std::fs::rename(&p, dir.join("gearhub.old.log"));
    }
    let mut st = unsafe { std::mem::zeroed::<windows_sys::Win32::Foundation::SYSTEMTIME>() };
    unsafe { windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut st) };
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&p) {
        let _ = writeln!(f, "{:04}-{:02}-{:02} {:02}:{:02}:{:02} [{}] {msg}", st.wYear, st.wMonth, st.wDay, st.wHour, st.wMinute, st.wSecond, std::process::id());
    }
}

/// At logon the Run key can fire before the taskbar and GPU driver are fully
/// up. Wait (max ~60 s) for the taskbar window, then a short settle delay.
fn wait_for_desktop() {
    use windows_sys::Win32::System::SystemInformation::GetTickCount64;
    use windows_sys::Win32::UI::WindowsAndMessaging::FindWindowW;
    let uptime = Duration::from_millis(unsafe { GetTickCount64() });
    if uptime > Duration::from_secs(180) {
        return;
    }
    let class: Vec<u16> = "Shell_TrayWnd\0".encode_utf16().collect();
    let start = std::time::Instant::now();
    while unsafe { FindWindowW(class.as_ptr(), std::ptr::null()) }.is_null() && start.elapsed() < Duration::from_secs(60) {
        thread::sleep(Duration::from_millis(500));
    }
    thread::sleep(Duration::from_secs(5));
    log(&format!("logon start: uptime {} s, waited {} ms for the desktop", uptime.as_secs(), start.elapsed().as_millis()));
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
    let cli = has("probe") || has("aio") || has("aio-quiet") || has("-v") || has("batt") || has("navicons") || has("svgpng") || has("mouse") || has("kb") || has("hs") || has("fw");

    if cli {
        unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
        println!("GearHub {}", env!("CARGO_PKG_VERSION"));
        let r = if has("hs") {
            (|| -> Result<()> {
                let a: Vec<String> = std::env::args().collect();
                let api = hidapi::HidApi::new()?;
                let h = control::headset::Headset::open(&api)?;
                match a.get(2).map(String::as_str) {
                    Some("read") => {
                        println!("isik: {:?}", h.read_lighting()?);
                        println!("guc: {:?}", h.read_power()?);
                    }
                    Some("sleep") => {
                        let m: u8 = a.get(3).ok_or_else(|| anyhow::anyhow!("dakika gerekli"))?.parse()?;
                        println!("once: {:?}", h.read_power()?);
                        println!("geri okunan: {:?}", h.set_sleep(m)?);
                    }
                    Some("audio") => println!("{:?}", h.read_audio()?),
                    // microphone effects in the Fortemedia APO (micfx.rs)
                    Some(w @ ("mic" | "ng" | "pv")) => {
                        use micfx::MicOp;
                        println!("once: {:?}", micfx::apply(MicOp::Read)?);
                        if w != "mic" {
                            let on = a.get(3).map(String::as_str) != Some("off");
                            let ng = w == "ng";
                            println!("geri okunan: {:?}", micfx::apply(if ng { MicOp::NoiseGate(on) } else { MicOp::PerfectVoice(on) })?);
                            if let Some(lv) = a.get(4) {
                                let lv: u8 = lv.parse()?;
                                println!("geri okunan: {:?}", micfx::apply(if ng { MicOp::NoiseGateLevel(lv) } else { MicOp::PerfectVoiceLevel(lv) })?);
                            }
                        }
                    }
                    Some("eqon") => {
                        let on = a.get(3).map(String::as_str) == Some("on");
                        println!("once: {:?}", h.read_audio()?);
                        println!("geri okunan: {:?}", h.set_eq_on(on)?);
                    }
                    Some("eq") => {
                        // hs eq g0 .. g9
                        let mut g = [0u8; 10];
                        for (i, x) in g.iter_mut().enumerate() {
                            *x = a.get(3 + i).ok_or_else(|| anyhow::anyhow!("10 kazanc gerekli"))?.parse()?;
                        }
                        println!("once: {:?}", h.read_audio()?);
                        println!("geri okunan: {:?}", h.set_eq(g)?);
                    }
                    Some("sidetone") => {
                        let on = a.get(3).map(String::as_str) == Some("on");
                        let lv: u8 = a.get(4).map(|x| x.parse()).transpose()?.unwrap_or(0);
                        println!("once: {:?}", h.read_audio()?);
                        println!("geri okunan: {:?}", h.set_sidetone(on, lv)?);
                    }
                    Some("nr") => {
                        let on = a.get(3).map(String::as_str) == Some("on");
                        let lv: u8 = a.get(4).map(|x| x.parse()).transpose()?.unwrap_or(0);
                        println!("once: {:?}", h.read_audio()?);
                        println!("geri okunan: {:?}", h.set_noise_reduction(on, lv)?);
                    }
                    Some("lowbat") => {
                        let v: u8 = a.get(3).ok_or_else(|| anyhow::anyhow!("yuzde gerekli"))?.parse()?;
                        println!("once: {:?}", h.read_power()?);
                        println!("geri okunan: {:?}", h.set_low_battery(v)?);
                    }
                    Some("lighton") => {
                        let on = a.get(3).map(String::as_str) == Some("on");
                        println!("once: {:?}", h.read_lighting()?);
                        println!("geri okunan isik acik: {}", h.set_light_on(on)?);
                    }
                    Some("light") => {
                        let n = |i: usize| -> Result<u8> { Ok(a.get(i).ok_or_else(|| anyhow::anyhow!("arguman eksik"))?.parse()?) };
                        println!("once: {:?}", h.read_lighting()?);
                        println!("geri okunan: {:?}", h.set_lighting(n(3)?, n(4)?, control::Rgb::new(n(5)?, n(6)?, n(7)?))?);
                    }
                    _ => println!("kullanim: gearhub hs read | hs sleep <2|3|5|10|15|0> | hs lighton on/off"),
                }
                Ok(())
            })()
        } else if has("kb") {
            (|| -> Result<()> {
                let a: Vec<String> = std::env::args().collect();
                let api = hidapi::HidApi::new()?;
                let k = control::keyboard::Keyboard::open(&api)?;
                match a.get(2).map(String::as_str) {
                    Some("read") => {
                        println!("durum (profil, efekt): {:?}", k.read_state()?);
                        println!("guc (pil, uyku id, sarj): {:?}", k.read_power()?);
                    }
                    Some("raw") => {
                        for q in [[0x12u8, 0x00], [0x12, 0x01]] {
                            println!("{}: {}", hid::hex(&q), hid::hex(&k.raw(&q)?));
                        }
                    }
                    Some("psave") => {
                        let on = a.get(3).map(String::as_str) == Some("on");
                        println!("once: {}", k.read_power_saving()?);
                        println!("geri okunan: {}", k.set_power_saving(on)?);
                    }
                    Some("anim") => {
                        println!("once: {}", k.read_oled_animation()?);
                        if let Some(v) = a.get(3) {
                            println!("geri okunan: {}", k.set_oled_animation(v.parse()?)?);
                        }
                    }
                    Some("oled") => {
                        let on = a.get(3).map(String::as_str) != Some("off");
                        k.set_oled_on(on)?;
                        println!("OLED {}: tamam", if on { "acik" } else { "kapali" });
                    }
                    Some("oledbright") => {
                        let v: u8 = a.get(3).ok_or_else(|| anyhow::anyhow!("yuzde gerekli"))?.parse()?;
                        k.set_oled_brightness(v)?;
                        println!("OLED parlaklik {v}: tamam");
                    }
                    Some("bind") => {
                        let src = u8::from_str_radix(a.get(3).ok_or_else(|| anyhow::anyhow!("kaynak gerekli"))?, 16)?;
                        let dst = u16::from_str_radix(a.get(4).ok_or_else(|| anyhow::anyhow!("hedef gerekli"))?, 16)?;
                        k.set_key_binding(src, dst)?;
                        println!("tus 0x{src:02X} -> 0x{dst:04X}: tamam");
                    }
                    Some("send") => {
                        // kb send <hex bytes...> (allow-list enforced in the connection)
                        let bytes: Vec<u8> = a[3..].iter().map(|x| u8::from_str_radix(x, 16)).collect::<std::result::Result<_, _>>()?;
                        match k.raw(&bytes) {
                            Ok(r) => println!("cevap: {}", hid::hex(&r)),
                            Err(e) => println!("hata: {e:#}"),
                        }
                        for q in [[0x12u8, 0x00], [0x12, 0x01]] {
                            println!("{}: {}", hid::hex(&q), hid::hex(&k.raw(&q)?));
                        }
                    }
                    Some("sleep") => {
                        let id: u8 = a.get(3).ok_or_else(|| anyhow::anyhow!("id gerekli (0-4, 255)"))?.parse()?;
                        println!("once: {:?}", k.read_power()?);
                        println!("geri okunan uyku id: {}", k.set_sleep(id)?);
                    }
                    Some("lowbat") => {
                        let v: u8 = a.get(3).ok_or_else(|| anyhow::anyhow!("yuzde gerekli"))?.parse()?;
                        println!("once P9: {}", k.read_low_battery()?);
                        println!("geri okunan P9: {}", k.set_low_battery(v)?);
                    }
                    Some("save") => {
                        k.save_lighting()?;
                        println!("50 55 kaydet: tamam; durum {:?}", k.read_state()?);
                    }
                    Some("fx") => {
                        // kb fx <mode> <slow|normal|fast> <bright> <r> <g> <b>
                        let n = |i: usize| -> Result<u8> { Ok(a.get(i).ok_or_else(|| anyhow::anyhow!("arguman eksik"))?.parse()?) };
                        let sp = match a.get(4).map(String::as_str) {
                            Some("slow") => control::keyboard::Speed::Slow,
                            Some("fast") => control::keyboard::Speed::Fast,
                            _ => control::keyboard::Speed::Normal,
                        };
                        println!("once: {:?}", k.read_state()?);
                        println!("geri okunan: {:?}", k.set_effect(n(3)?, sp, n(5)?, control::Rgb::new(n(6)?, n(7)?, n(8)?))?);
                    }
                    _ => println!("kullanim: gearhub kb read | kb sleep <0-4|255> | kb fx <mod> <slow|normal|fast> <parlaklik> <r> <g> <b>"),
                }
                Ok(())
            })()
        } else if has("mouse") {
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
                    Some("buttons") => {
                        let b = m.read_bindings()?;
                        for (i, (src, name)) in control::mouse::BUTTONS.iter().enumerate() {
                            let act = control::mouse::ACTIONS.iter().find(|x| x.0 == b[i]).map_or("?", |x| x.1);
                            println!("{name:18} (0x{src:04X}) -> 0x{:04X} {act}", b[i]);
                        }
                    }
                    Some("bind") => {
                        let p = |i: usize| -> Result<u16> { Ok(u16::from_str_radix(a.get(i).ok_or_else(|| anyhow::anyhow!("arguman eksik"))?.trim_start_matches("0x"), 16)?) };
                        println!("once: {:04X?}", m.read_bindings()?);
                        println!("geri okunan: {:04X?}", m.set_binding(p(3)?, p(4)?)?);
                    }
                    Some("energy") => {
                        println!("enerji (kapanma kodu, dusuk pil %): {:?}", m.read_energy()?);
                        println!("kaldirma yuksekligi: {}", m.read_lift_off()?);
                        if let (Some(o), Some(l)) = (a.get(3), a.get(4)) {
                            println!("geri okunan: {:?}", m.set_energy(o.parse()?, l.parse()?)?);
                        }
                    }
                    Some("lod") => {
                        let v: u8 = a.get(3).ok_or_else(|| anyhow::anyhow!("0/1 gerekli"))?.parse()?;
                        println!("once: {}", m.read_lift_off()?);
                        println!("geri okunan: {}", m.set_lift_off(v)?);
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
        } else if has("fw") {
            // Read-only: device versions (12 00) + what ASUS publishes. Never downloads firmware.
            (|| -> Result<()> {
                use fwcheck::Part;
                let api = hidapi::HidApi::new()?;
                let s = |r: Result<fwcheck::Vers>| Some(r.map_err(|e| format!("{e:#}")));
                let [m, k, h] = fwcheck::check_all();
                let st = fwcheck::FwState {
                    mouse: s(control::mouse::Mouse::open(&api).and_then(|d| d.read_versions())),
                    keyboard: s(control::keyboard::Keyboard::open(&api).and_then(|d| d.read_versions())),
                    headset: s(control::headset::Headset::open(&api).and_then(|d| d.read_versions())),
                    mouse_pkg: Some(m),
                    kb_pkg: Some(k),
                    hs_pkg: Some(h),
                    ..Default::default()
                };
                for (name, p) in [("GLADIUS III fare", Part::Mouse), ("GLADIUS III alicisi", Part::MouseReceiver), ("AZOTH klavye", Part::Keyboard), ("OMNI alicisi", Part::Omni), ("DELTA II kulaklik", Part::Headset)] {
                    let inst = match st.installed(p) {
                        Some(Ok(Some(v))) => v.to_string(),
                        Some(Err(e)) => e,
                        _ => "-".into(),
                    };
                    let publ = match st.published(p) {
                        Some(Ok(Some((v, pkg)))) => format!("{v} ({} {}, {})", pkg.title, pkg.version, pkg.date),
                        Some(Ok(None)) => "-".into(),
                        Some(Err(e)) => e,
                        None => "?".into(),
                    };
                    println!("{name:<20} cihazda: {inst:<14} ASUS: {publ}\n{:<20} -> {}", "", st.verdict(p).text());
                }
                println!("\nNot: GearHub firmware indirmez veya yuklemez; yalnizca karsilastirir.");
                Ok(())
            })()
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

    std::panic::set_hook(Box::new(|info| log(&format!("panic: {info}"))));
    // `--retry N`: relaunched after a failed start; let the old copy exit first
    let attempt: u32 = args.iter().position(|a| a == "--retry").and_then(|i| args.get(i + 1)).and_then(|n| n.parse().ok()).unwrap_or(0);
    if attempt > 0 {
        thread::sleep(Duration::from_secs(5));
    }
    if already_running() {
        // started again by hand: ask the running copy to show its window
        if !has("tray") {
            use windows_sys::Win32::System::Threading::{OpenEventW, SetEvent, EVENT_MODIFY_STATE};
            let name: Vec<u16> = app::SHOW_EVENT.encode_utf16().chain(std::iter::once(0)).collect();
            unsafe {
                let ev = OpenEventW(EVENT_MODIFY_STATE, 0, name.as_ptr());
                if !ev.is_null() {
                    SetEvent(ev);
                    windows_sys::Win32::Foundation::CloseHandle(ev);
                }
            }
        }
        return;
    }
    // "tray" = started by Windows at logon: stay hidden in the tray.
    let start_visible = !has("tray");
    log(&format!("start {} {}", env!("CARGO_PKG_VERSION"), args.join(" ")));
    if !start_visible {
        wait_for_desktop();
    }
    let icon = egui::IconData { rgba: app::logo_rgba(64, None), width: 64, height: 64 };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("GearHub")
            .with_inner_size([1552.0, 800.0])
            .with_min_inner_size([980.0, 640.0])
            .with_visible(start_visible)
            .with_decorations(false)
            .with_icon(icon),
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
    match eframe::run_native("GearHub", options, Box::new(move |cc| Ok(Box::new(app::GearHubApp::new(cc, start_visible))))) {
        Ok(()) => log("exit"),
        Err(e) => {
            log(&format!("window failed to start: {e}"));
            // the event loop cannot be created twice in one process: relaunch instead
            if attempt < 3 {
                if let Ok(exe) = std::env::current_exe() {
                    let mut a: Vec<String> = if start_visible { vec![] } else { vec!["tray".into()] };
                    a.extend(["--retry".into(), (attempt + 1).to_string()]);
                    match std::process::Command::new(exe).args(&a).spawn() {
                        Ok(_) => log(&format!("relaunched (attempt {})", attempt + 1)),
                        Err(e) => log(&format!("relaunch failed: {e}")),
                    }
                }
            }
        }
    }
}
