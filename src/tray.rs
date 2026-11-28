//! System-tray app: shows liquid temperature + peripheral batteries, applies the
//! H100i fan curve at start, on resume and when the cooler reappears.
//! All HID work happens on a worker thread; the tray lives on the main thread
//! with a plain Win32 message loop.

use crate::{aio, config, devices};
use crate::config::{Config, FanProfile};
use crate::aio::PumpMode;
use std::process::Command;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant, SystemTime};
use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
use tray_icon::{Icon, TrayIconBuilder};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, MsgWaitForMultipleObjects, PeekMessageW, TranslateMessage, MSG, PM_REMOVE, QS_ALLINPUT,
};

const POLL: Duration = Duration::from_secs(30);
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

enum Cmd {
    Apply(Config),
    Refresh,
}

#[derive(Default, Clone)]
struct Snapshot {
    aio: Option<aio::Status>,
    aio_note: String,
    mouse: Option<(u8, bool)>,
    keyboard: Option<(u8, bool)>,
    headset: Option<(u8, bool)>,
    applied: Option<String>,
}

fn hidden(cmd: &str, args: &[&str]) -> Option<String> {
    use std::os::windows::process::CommandExt;
    Command::new(cmd).args(args).creation_flags(CREATE_NO_WINDOW).output().ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
}

/// True when Corsair's own service is running (then we must not touch the cooler).
fn corsair_running() -> bool {
    hidden("sc", &["query", "CorsairService"]).map_or(false, |s| s.contains("RUNNING"))
}

fn worker(rx: Receiver<Cmd>, tx: Sender<Snapshot>, mut cfg: Config) {
    let mut api = match hidapi::HidApi::new() {
        Ok(a) => a,
        Err(_) => return,
    };
    let mut seq: u8 = 1;
    let mut next_seq = || {
        seq = seq % 31 + 1;
        seq
    };
    let mut aio_was_present = false;
    let mut need_apply = true;
    let mut last_wall = SystemTime::now();
    let mut corsair_checked = Instant::now() - Duration::from_secs(3600);
    let mut corsair = true;
    let mut snap = Snapshot::default();

    loop {
        match rx.recv_timeout(POLL) {
            Ok(Cmd::Apply(c)) => {
                cfg = c;
                need_apply = true;
            }
            Ok(Cmd::Refresh) | Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => return,
        }
        // A wall-clock jump much longer than the poll interval means we slept/hibernated.
        let now = SystemTime::now();
        if now.duration_since(last_wall).map_or(false, |d| d > POLL * 3) {
            need_apply = true;
        }
        last_wall = now;

        let _ = api.refresh_devices();
        if corsair_checked.elapsed() > Duration::from_secs(120) || need_apply {
            corsair = corsair_running();
            corsair_checked = Instant::now();
        }

        let present = !crate::hid::find(&api, &aio::TARGET).is_empty();
        if present && !aio_was_present {
            need_apply = true;
        }
        aio_was_present = present;

        if !present {
            snap.aio = None;
            snap.aio_note = "Sogutucu bulunamadi".into();
        } else if corsair {
            snap.aio = None;
            snap.aio_note = "Corsair servisi acik: sogutucuya dokunulmuyor".into();
        } else {
            if need_apply {
                match aio::set_cooling(&api, next_seq(), cfg.pump, cfg.fan.curve()) {
                    Ok(fw) => {
                        need_apply = false;
                        snap.applied = Some(fw);
                    }
                    Err(e) => snap.aio_note = format!("Egri uygulanamadi: {e}"),
                }
            }
            match aio::read_status(&api, next_seq()) {
                Ok(s) => {
                    snap.aio = Some(s);
                    snap.aio_note.clear();
                }
                Err(e) => snap.aio_note = format!("Okunamadi: {e}"),
            }
        }
        snap.mouse = devices::mouse_battery(&api);
        snap.keyboard = devices::keyboard_battery(&api);
        snap.headset = devices::headset_battery(&api);
        if tx.send(snap.clone()).is_err() {
            return;
        }
    }
}

/// 32x32 round icon, colour by liquid temperature (grey when unknown).
fn make_icon(temp: Option<f32>) -> Icon {
    let (r, g, b) = match temp {
        None => (130, 130, 140),
        Some(t) if t < 40.0 => (60, 150, 255),
        Some(t) if t < 50.0 => (255, 170, 40),
        Some(_) => (235, 60, 60),
    };
    let n = 32u32;
    let mut px = Vec::with_capacity((n * n * 4) as usize);
    for y in 0..n {
        for x in 0..n {
            let dx = x as f32 - 15.5;
            let dy = y as f32 - 15.5;
            let d = (dx * dx + dy * dy).sqrt();
            let a = ((15.5 - d).clamp(0.0, 1.0) * 255.0) as u8;
            let ring = d > 11.0;
            let (rr, gg, bb) = if ring { (r, g, b) } else { (r / 2 + 20, g / 2 + 20, b / 2 + 30) };
            px.extend_from_slice(&[rr, gg, bb, a]);
        }
    }
    Icon::from_rgba(px, n, n).expect("icon")
}

fn bat_text(name: &str, v: Option<(u8, bool)>) -> String {
    match v {
        Some((p, true)) => format!("{name}: %{p} (sarj oluyor)"),
        Some((p, false)) if p <= 20 => format!("{name}: %{p} - DUSUK"),
        Some((p, false)) => format!("{name}: %{p}"),
        None => format!("{name}: baglanti yok / uykuda"),
    }
}

fn autostart_enabled() -> bool {
    hidden("reg", &["query", r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run", "/v", "GearHub"])
        .map_or(false, |s| s.contains("GearHub"))
}

fn set_autostart(on: bool) {
    let key = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
    if on {
        if let Ok(exe) = std::env::current_exe() {
            let val = format!("\"{}\" tray", exe.display());
            let _ = hidden("reg", &["add", key, "/v", "GearHub", "/t", "REG_SZ", "/d", &val, "/f"]);
        }
    } else {
        let _ = hidden("reg", &["delete", key, "/v", "GearHub", "/f"]);
    }
}

/// Stop Corsair's service and set it to manual start (UAC prompt).
fn disable_corsair_service() {
    let _ = hidden(
        "powershell",
        &["-NoProfile", "-Command",
          "Start-Process cmd -Verb RunAs -WindowStyle Hidden -ArgumentList '/c sc config CorsairService start= demand & net stop CorsairService'"],
    );
}

pub fn run() -> anyhow::Result<()> {
    let mut cfg = config::load();

    let (cmd_tx, cmd_rx) = mpsc::channel::<Cmd>();
    let (snap_tx, snap_rx) = mpsc::channel::<Snapshot>();
    let worker_cfg = cfg;
    thread::spawn(move || worker(cmd_rx, snap_tx, worker_cfg));

    // --- menu ---
    let menu = Menu::new();
    let l_aio = MenuItem::new("Sogutucu: okunuyor...", false, None);
    let l_fans = MenuItem::new("", false, None);
    let l_mouse = MenuItem::new("Fare: okunuyor...", false, None);
    let l_kb = MenuItem::new("Klavye: okunuyor...", false, None);
    let l_hs = MenuItem::new("Kulaklik: okunuyor...", false, None);

    let fan_menu = Submenu::new("Fan profili", true);
    let f_quiet = CheckMenuItem::new("Sessiz", true, cfg.fan == FanProfile::Quiet, None);
    let f_bal = CheckMenuItem::new("Dengeli", true, cfg.fan == FanProfile::Balanced, None);
    let f_perf = CheckMenuItem::new("Performans", true, cfg.fan == FanProfile::Performance, None);
    fan_menu.append(&f_quiet)?;
    fan_menu.append(&f_bal)?;
    fan_menu.append(&f_perf)?;

    let pump_menu = Submenu::new("Pompa", true);
    let p_quiet = CheckMenuItem::new("Sessiz", true, cfg.pump == PumpMode::Quiet, None);
    let p_bal = CheckMenuItem::new("Dengeli", true, cfg.pump == PumpMode::Balanced, None);
    let p_ext = CheckMenuItem::new("Ekstrem", true, cfg.pump == PumpMode::Extreme, None);
    pump_menu.append(&p_quiet)?;
    pump_menu.append(&p_bal)?;
    pump_menu.append(&p_ext)?;

    let i_corsair = MenuItem::new("Corsair servisini kapat (yonetici)", true, None);
    let i_auto = CheckMenuItem::new("Windows ile baslat", true, autostart_enabled(), None);
    let i_refresh = MenuItem::new("Simdi yenile", true, None);
    let i_quit = MenuItem::new("Cikis", true, None);

    for it in [&l_aio as &dyn tray_icon::menu::IsMenuItem, &l_fans] {
        menu.append(it)?;
    }
    menu.append(&PredefinedMenuItem::separator())?;
    menu.append(&l_mouse)?;
    menu.append(&l_kb)?;
    menu.append(&l_hs)?;
    menu.append(&PredefinedMenuItem::separator())?;
    menu.append(&fan_menu)?;
    menu.append(&pump_menu)?;
    menu.append(&i_corsair)?;
    menu.append(&PredefinedMenuItem::separator())?;
    menu.append(&i_auto)?;
    menu.append(&i_refresh)?;
    menu.append(&i_quit)?;

    let tray = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_tooltip("GearHub")
        .with_icon(make_icon(None))
        .build()?;

    let menu_rx = MenuEvent::receiver();
    let mut msg: MSG = unsafe { std::mem::zeroed() };
    loop {
        unsafe {
            MsgWaitForMultipleObjects(0, std::ptr::null(), 0, 250, QS_ALLINPUT);
            while PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }

        while let Ok(ev) = menu_rx.try_recv() {
            let id = ev.id;
            let mut changed = false;
            if id == *f_quiet.id() { cfg.fan = FanProfile::Quiet; changed = true; }
            if id == *f_bal.id() { cfg.fan = FanProfile::Balanced; changed = true; }
            if id == *f_perf.id() { cfg.fan = FanProfile::Performance; changed = true; }
            if id == *p_quiet.id() { cfg.pump = PumpMode::Quiet; changed = true; }
            if id == *p_bal.id() { cfg.pump = PumpMode::Balanced; changed = true; }
            if id == *p_ext.id() { cfg.pump = PumpMode::Extreme; changed = true; }
            if changed {
                f_quiet.set_checked(cfg.fan == FanProfile::Quiet);
                f_bal.set_checked(cfg.fan == FanProfile::Balanced);
                f_perf.set_checked(cfg.fan == FanProfile::Performance);
                p_quiet.set_checked(cfg.pump == PumpMode::Quiet);
                p_bal.set_checked(cfg.pump == PumpMode::Balanced);
                p_ext.set_checked(cfg.pump == PumpMode::Extreme);
                config::save(&cfg);
                let _ = cmd_tx.send(Cmd::Apply(cfg));
            }
            if id == *i_auto.id() {
                let on = !autostart_enabled();
                set_autostart(on);
                i_auto.set_checked(autostart_enabled());
            }
            if id == *i_corsair.id() {
                disable_corsair_service();
                let _ = cmd_tx.send(Cmd::Refresh);
            }
            if id == *i_refresh.id() {
                let _ = cmd_tx.send(Cmd::Refresh);
            }
            if id == *i_quit.id() {
                return Ok(());
            }
        }

        while let Ok(s) = snap_rx.try_recv() {
            let temp = s.aio.as_ref().map(|a| a.liquid_c);
            match &s.aio {
                Some(a) => {
                    l_aio.set_text(format!("Sivi: {:.1} °C   Pompa: {} rpm", a.liquid_c, a.pump_rpm));
                    l_fans.set_text(format!("Fanlar: {} / {} rpm", a.fan1_rpm, a.fan2_rpm));
                }
                None => {
                    l_aio.set_text(format!("Sogutucu: {}", s.aio_note));
                    l_fans.set_text("");
                }
            }
            l_mouse.set_text(bat_text("Fare", s.mouse));
            l_kb.set_text(bat_text("Klavye", s.keyboard));
            l_hs.set_text(bat_text("Kulaklik", s.headset));
            let pct = |v: Option<(u8, bool)>| v.map_or("-".to_string(), |(p, _)| format!("%{p}"));
            let tip = format!(
                "GearHub\nSivi: {}\nFare {} | Klavye {} | Kulaklik {}",
                temp.map_or("-".into(), |t| format!("{t:.1} °C")),
                pct(s.mouse), pct(s.keyboard), pct(s.headset)
            );
            let _ = tray.set_tooltip(Some(tip));
            let _ = tray.set_icon(Some(make_icon(temp)));
        }
    }
}
