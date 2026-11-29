//! Device worker thread: owns HidApi, polls devices, applies cooling settings.
//! The UI and tray talk to it through `Cmd` and read `Shared`.

use crate::{aio, config::Config, devices, hid};
use std::process::Command;
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const SLOW: Duration = Duration::from_secs(30);
const FAST: Duration = Duration::from_secs(2);
const BATTERY_EVERY: Duration = Duration::from_secs(30);
const HISTORY: Duration = Duration::from_secs(15 * 60);

pub enum Cmd {
    Apply(Config),
    Refresh,
    /// UI window visible: poll the cooler every 2 s instead of 30 s.
    Fast(bool),
    /// Mouse write (hardware-verified setters only), followed by a read-back.
    Mouse(MouseOp),
    /// Headset write (verified on DELTA II), followed by a read-back.
    Headset(HeadsetOp),
    /// Keyboard write (verified on AZOTH via OMNI), followed by a read-back.
    Keyboard(KbOp),
    /// DELTA II microphone effects in the Fortemedia APO (not HID), followed by a read-back.
    MicFx(crate::micfx::MicOp),
    /// Read firmware versions (`12 00`, read-only) and check ASUS for newer
    /// ones in the background. Never downloads or writes firmware.
    Firmware,
}

#[derive(Clone, Debug)]
pub enum KbOp {
    Read,
    Sleep(u8),
    Effect(u8, crate::control::keyboard::Speed, u8, crate::control::Rgb),
    /// `51 3A` (verified)
    LowBattery(u8),
    /// `51 39` (verified)
    PowerSaving(bool),
    OledOn(bool),
    OledBrightness(u8),
    /// built-in animation 0..5 (verified via `21 00`)
    OledAnimation(u8),
    /// push the current local time to the OLED clock
    OledTime,
    /// key code -> target code (`dst == src` restores)
    KeyBind(u8, u16),
}

#[derive(Clone, Debug)]
pub struct KbCfg {
    pub state: crate::control::keyboard::KbState,
    /// (battery %, sleep id, charging)
    pub power: (u8, u8, bool),
    pub low_battery: u8,
    pub power_saving: bool,
    pub oled_animation: Option<u8>,
}

fn kb_op(api: &hidapi::HidApi, op: &KbOp) -> anyhow::Result<KbCfg> {
    use crate::config::devstate_set;
    let k = crate::control::keyboard::Keyboard::open(api)?;
    match op {
        KbOp::Read => {}
        KbOp::Sleep(id) => {
            k.set_sleep(*id)?;
        }
        KbOp::Effect(mode, speed, bright, rgb) => {
            k.set_effect(*mode, *speed, *bright, *rgb)?;
            // persist (`50 55`, verified)
            k.save_lighting()?;
        }
        KbOp::LowBattery(p) => {
            k.set_low_battery(*p)?;
        }
        KbOp::PowerSaving(on) => {
            k.set_power_saving(*on)?;
        }
        KbOp::OledOn(on) => {
            k.set_oled_on(*on)?;
            devstate_set("kb_oled_on", Some(if *on { "1" } else { "0" }));
        }
        KbOp::OledBrightness(p) => {
            k.set_oled_brightness(*p)?;
            devstate_set("kb_oled_bright", Some(&p.to_string()));
        }
        KbOp::OledAnimation(i) => {
            k.set_oled_animation(*i)?;
        }
        KbOp::OledTime => {
            let t = local_time();
            k.set_oled_time(t.0, t.1, t.2, t.3, t.4)?;
        }
        KbOp::KeyBind(src, dst) => {
            k.set_key_binding(*src, *dst)?;
            k.save_lighting()?;
            let key = format!("kb_bind_{src:02X}");
            if *dst == *src as u16 {
                devstate_set(&key, None);
            } else {
                devstate_set(&key, Some(&format!("{dst:04X}")));
            }
        }
    }
    let power = k.read_power()?;
    Ok(KbCfg {
        state: k.read_state()?,
        power,
        low_battery: k.read_low_battery()?,
        power_saving: k.read_power_saving()?,
        oled_animation: k.read_oled_animation().ok().filter(|a| *a < crate::control::keyboard::OLED_ANIMATIONS),
    })
}

/// (year, month, day, hour, minute) in local time.
fn local_time() -> (u16, u8, u8, u8, u8) {
    let mut st = unsafe { std::mem::zeroed::<windows_sys::Win32::Foundation::SYSTEMTIME>() };
    unsafe { windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut st) };
    (st.wYear, st.wMonth as u8, st.wDay as u8, st.wHour as u8, st.wMinute as u8)
}

#[derive(Clone, Debug)]
pub enum HeadsetOp {
    Read,
    LightOn(bool),
    Lighting(u8, u8, crate::control::Rgb),
    Sleep(u8),
    LowBattery(u8),
    EqOn(bool),
    Eq([u8; 10]),
    Sidetone(bool, u8),
    NoiseReduction(bool, u8),
}

#[derive(Clone, Debug)]
pub struct HeadsetCfg {
    pub lighting: crate::control::headset::HeadsetLighting,
    pub power: crate::control::headset::HeadsetPower,
    /// None if the audio reads failed (kept separate so lighting/power still show)
    pub audio: Option<crate::control::headset::HeadsetAudio>,
}

fn headset_op(api: &hidapi::HidApi, op: &HeadsetOp) -> anyhow::Result<HeadsetCfg> {
    let h = crate::control::headset::Headset::open(api)?;
    match op {
        HeadsetOp::Read => {}
        HeadsetOp::LightOn(on) => {
            h.set_light_on(*on)?;
        }
        HeadsetOp::Lighting(mode, bright, rgb) => {
            h.set_lighting(*mode, *bright, *rgb)?;
        }
        HeadsetOp::Sleep(m) => {
            h.set_sleep(*m)?;
        }
        HeadsetOp::LowBattery(p) => {
            h.set_low_battery(*p)?;
        }
        HeadsetOp::EqOn(on) => {
            h.set_eq_on(*on)?;
        }
        HeadsetOp::Eq(g) => {
            h.set_eq(*g)?;
        }
        HeadsetOp::Sidetone(on, lv) => {
            h.set_sidetone(*on, *lv)?;
        }
        HeadsetOp::NoiseReduction(on, lv) => {
            h.set_noise_reduction(*on, *lv)?;
        }
    }
    Ok(HeadsetCfg { lighting: h.read_lighting()?, power: h.read_power()?, audio: h.read_audio().ok() })
}

/// Mouse operations exposed to the UI. Each one was verified on the
/// GLADIUS III (write -> read back -> restore) before being enabled.
#[derive(Clone, Debug)]
pub enum MouseOp {
    Read,
    Polling(u16),
    AngleSnap(bool),
    Stage(u8),
    Dpi(u8, u32),
    Lighting(u8, crate::control::mouse::Lighting),
    Profile(u8),
    Energy(u8, u8),
    LiftOff(u8),
    Bind(u16, u16),
}

fn mouse_op(api: &hidapi::HidApi, op: &MouseOp) -> anyhow::Result<crate::control::mouse::MouseSettings> {
    let m = crate::control::mouse::Mouse::open(api)?;
    match op {
        MouseOp::Read => {}
        MouseOp::Polling(hz) => {
            m.set_polling(*hz)?;
        }
        MouseOp::AngleSnap(on) => {
            m.set_angle_snap(*on)?;
        }
        MouseOp::Stage(st) => {
            m.set_dpi_stage(*st)?;
        }
        MouseOp::Dpi(st, v) => {
            m.set_dpi(*st, *v)?;
        }
        MouseOp::Lighting(zone, l) => {
            m.set_lighting(*zone, l)?;
        }
        MouseOp::Profile(p) => {
            m.set_profile(*p)?;
        }
        MouseOp::Energy(off, low) => {
            m.set_energy(*off, *low)?;
        }
        MouseOp::LiftOff(v) => {
            m.set_lift_off(*v)?;
        }
        MouseOp::Bind(src, dst) => {
            m.set_binding(*src, *dst)?;
        }
    }
    // Persist like Armoury Crate / G-Helper do after every change (`50 03`, verified).
    if !matches!(op, MouseOp::Read) {
        m.save()?;
    }
    m.read_settings()
}

/// Battery reading. `live == false` means the device is asleep / out of range
/// and the value is the last one we saw (Armoury Crate shows it the same way).
#[derive(Clone, Copy, Debug)]
pub struct Battery {
    pub pct: u8,
    pub charging: bool,
    pub live: bool,
}

#[derive(Default)]
struct BatTrack {
    last: Option<Battery>,
    warned_at: u8, // lowest threshold already notified (100 = none)
}

impl BatTrack {
    fn update(&mut self, name: &str, read: Option<(u8, bool)>) -> Option<Battery> {
        match read {
            Some((pct, charging)) => {
                let b = Battery { pct, charging, live: true };
                if charging || pct > 25 {
                    self.warned_at = 100;
                } else {
                    for th in [10u8, 20] {
                        if pct <= th && self.warned_at > th {
                            notify(&format!("{name} pili azaldı: %{pct}"), "Şarja takmayı unutma.");
                            self.warned_at = th;
                            break;
                        }
                    }
                }
                self.last = Some(b);
            }
            None => {
                if let Some(b) = self.last.as_mut() {
                    b.live = false;
                }
            }
        }
        self.last
    }
}

fn cache_path() -> Option<std::path::PathBuf> {
    std::env::var_os("APPDATA").map(|a| std::path::PathBuf::from(a).join("GearHub").join("battery.txt"))
}

/// Last known battery levels survive restarts (devices are often asleep at logon).
fn load_cache() -> [Option<Battery>; 3] {
    let mut out = [None, None, None];
    if let Some(t) = cache_path().and_then(|p| std::fs::read_to_string(p).ok()) {
        for line in t.lines() {
            if let Some((k, v)) = line.split_once('=') {
                let i = match k { "mouse" => 0, "keyboard" => 1, "headset" => 2, _ => continue };
                if let Ok(p) = v.trim().parse::<u8>() {
                    out[i] = Some(Battery { pct: p, charging: false, live: false });
                }
            }
        }
    }
    out
}

fn save_cache(b: [Option<Battery>; 3]) {
    let Some(p) = cache_path() else { return };
    let mut t = String::new();
    for (k, v) in ["mouse", "keyboard", "headset"].iter().zip(b) {
        if let Some(v) = v {
            t.push_str(&format!("{k}={}\n", v.pct));
        }
    }
    if let Some(d) = p.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let _ = std::fs::write(p, t);
}

pub fn notify(title: &str, text: &str) {
    use tauri_winrt_notification::Toast;
    let _ = Toast::new(Toast::POWERSHELL_APP_ID).title(title).text1(text).show();
}

#[derive(Default, Clone)]
pub struct Snapshot {
    pub aio: Option<aio::Status>,
    pub aio_present: bool,
    pub aio_note: String,
    pub aio_fw: Option<String>,
    pub corsair_running: bool,
    pub mouse: Option<Battery>,
    pub keyboard: Option<Battery>,
    pub headset: Option<Battery>,
    /// (seconds since start, liquid °C)
    pub temp_history: Vec<(f32, f32)>,
    pub gpu: Option<crate::gpu::GpuStats>,
    /// (seconds since start, GPU °C)
    pub gpu_history: Vec<(f32, f32)>,
    pub sys: crate::sys::SysStats,
    /// Last settings read from the mouse (None until the mouse page asks).
    pub mouse_cfg: Option<crate::control::mouse::MouseSettings>,
    /// Last mouse error ("uykuda" etc.), empty when fine.
    pub mouse_err: String,
    pub hs_cfg: Option<HeadsetCfg>,
    pub hs_err: String,
    pub kb_cfg: Option<KbCfg>,
    pub kb_err: String,
    pub mic: Option<crate::micfx::MicFx>,
    pub mic_err: String,
    pub updated: Option<Instant>,
}

#[derive(Clone, Default)]
pub struct Shared {
    pub snap: Arc<Mutex<Snapshot>>,
    pub ctx: Arc<Mutex<Option<eframe::egui::Context>>>,
    /// Kept outside `Snapshot`: the online check thread writes it directly.
    pub fw: Arc<Mutex<crate::fwcheck::FwState>>,
}

impl Shared {
    fn publish(&self, s: &Snapshot) {
        *self.snap.lock().unwrap() = s.clone();
        if let Some(ctx) = self.ctx.lock().unwrap().as_ref() {
            ctx.request_repaint();
        }
    }
}

pub fn hidden(cmd: &str, args: &[&str]) -> Option<String> {
    use std::os::windows::process::CommandExt;
    Command::new(cmd).args(args).creation_flags(CREATE_NO_WINDOW).output().ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
}

pub fn corsair_running() -> bool {
    hidden("sc", &["query", "CorsairService"]).map_or(false, |s| s.contains("RUNNING"))
}

pub fn run(rx: Receiver<Cmd>, shared: Shared, mut cfg: Config) {
    let Ok(mut api) = hidapi::HidApi::new() else { return };
    let gpu = crate::gpu::Gpu::init();
    let mut sampler = crate::sys::Sampler::default();
    sampler.read();
    let start = Instant::now();
    let mut seq: u8 = 1;
    let mut next_seq = move || {
        seq = seq % 31 + 1;
        seq
    };
    let mut aio_was_present = false;
    let mut need_apply = true;
    let mut fast = false;
    let mut last_wall = SystemTime::now();
    let mut corsair_checked: Option<Instant> = None;
    let mut battery_at: Option<Instant> = None;
    let mut snap = Snapshot::default();
    let cached = load_cache();
    let (mut t_mouse, mut t_kb, mut t_hs) = (
        BatTrack { warned_at: 100, last: cached[0] },
        BatTrack { warned_at: 100, last: cached[1] },
        BatTrack { warned_at: 100, last: cached[2] },
    );
    snap.mouse = cached[0];
    snap.keyboard = cached[1];
    snap.headset = cached[2];

    loop {
        let wait = if fast { FAST } else { SLOW };
        let mut force_battery = false;
        match rx.recv_timeout(wait) {
            Ok(Cmd::Apply(c)) => {
                cfg = c;
                need_apply = true;
            }
            Ok(Cmd::Refresh) => {
                force_battery = true;
                corsair_checked = None;
            }
            Ok(Cmd::Fast(f)) => {
                fast = f;
                force_battery = f;
            }
            Ok(Cmd::MicFx(op)) => {
                match crate::micfx::apply(op) {
                    Ok(m) => {
                        snap.mic = Some(m);
                        snap.mic_err.clear();
                    }
                    Err(e) => snap.mic_err = format!("{e:#}"),
                }
                shared.publish(&snap);
                continue;
            }
            Ok(Cmd::Firmware) => {
                let _ = api.refresh_devices();
                let err = |e: anyhow::Error| {
                    if crate::control::is_nak(&e) {
                        "Cihaz uykuda".to_string()
                    } else if format!("{e:#}").contains("bulunamadi") {
                        "Cihaz bağlı değil".to_string()
                    } else {
                        "Cihaz okunamadı".to_string()
                    }
                };
                use crate::control::{headset::Headset, keyboard::Keyboard, mouse::Mouse};
                let m = Mouse::open(&api).and_then(|d| d.read_versions()).map_err(err);
                let k = Keyboard::open(&api).and_then(|d| d.read_versions()).map_err(err);
                let h = Headset::open(&api).and_then(|d| d.read_versions()).map_err(err);
                let start = {
                    let mut f = shared.fw.lock().unwrap();
                    (f.mouse, f.keyboard, f.headset) = (Some(m), Some(k), Some(h));
                    !std::mem::replace(&mut f.checking, true)
                };
                if start {
                    let (fw, ctx) = (shared.fw.clone(), shared.ctx.clone());
                    std::thread::spawn(move || {
                        let [m, k, h] = crate::fwcheck::check_all();
                        let mut f = fw.lock().unwrap();
                        (f.mouse_pkg, f.kb_pkg, f.hs_pkg) = (Some(m), Some(k), Some(h));
                        f.checking = false;
                        f.checked_at = Some(SystemTime::now());
                        drop(f);
                        if let Some(c) = ctx.lock().unwrap().as_ref() {
                            c.request_repaint();
                        }
                    });
                }
                shared.publish(&snap);
                continue;
            }
            Ok(Cmd::Keyboard(op)) => {
                let _ = api.refresh_devices();
                match kb_op(&api, &op) {
                    Ok(c) => {
                        snap.kb_cfg = Some(c);
                        snap.kb_err.clear();
                    }
                    Err(e) => {
                        snap.kb_err = if crate::control::is_nak(&e) || format!("{e:#}").contains("profil degeri") {
                            "Klavye uykuda: uyandırmak için bir tuşa basın.".into()
                        } else {
                            format!("{e:#}")
                        };
                    }
                }
                shared.publish(&snap);
                continue;
            }
            Ok(Cmd::Headset(op)) => {
                let _ = api.refresh_devices();
                match headset_op(&api, &op) {
                    Ok(c) => {
                        snap.hs_cfg = Some(c);
                        snap.hs_err.clear();
                    }
                    Err(e) => {
                        snap.hs_err = if crate::control::is_nak(&e) {
                            "Kulaklık uykuda veya kapalı.".into()
                        } else {
                            format!("{e:#}")
                        };
                    }
                }
                shared.publish(&snap);
                continue;
            }
            Ok(Cmd::Mouse(op)) => {
                let _ = api.refresh_devices();
                match mouse_op(&api, &op) {
                    Ok(ms) => {
                        snap.mouse_cfg = Some(ms);
                        snap.mouse_err.clear();
                    }
                    Err(e) => {
                        snap.mouse_err = if crate::control::is_nak(&e) {
                            "Fare uykuda: uyandırmak için fareyi hareket ettirin.".into()
                        } else {
                            format!("{e:#}")
                        };
                    }
                }
                shared.publish(&snap);
                continue;
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => return,
        }

        // A wall-clock jump much longer than the poll interval means sleep/hibernate.
        let now = SystemTime::now();
        if now.duration_since(last_wall).map_or(false, |d| d > wait * 3 + Duration::from_secs(10)) {
            need_apply = true;
            corsair_checked = None;
        }
        last_wall = now;

        let _ = api.refresh_devices();
        if corsair_checked.map_or(true, |t| t.elapsed() > Duration::from_secs(120)) || need_apply {
            snap.corsair_running = corsair_running();
            corsair_checked = Some(Instant::now());
        }

        let present = !hid::find(&api, &aio::TARGET).is_empty();
        if present && !aio_was_present {
            need_apply = true;
        }
        aio_was_present = present;
        snap.aio_present = present;

        if !present {
            snap.aio = None;
            snap.aio_note = "Soğutucu bulunamadı".into();
        } else if snap.corsair_running {
            snap.aio = None;
            snap.aio_note = "Corsair servisi açık, soğutucuya dokunulmuyor".into();
        } else {
            if need_apply {
                match aio::set_cooling(&api, next_seq(), cfg.pump, cfg.fan.curve()) {
                    Ok(fw) => {
                        need_apply = false;
                        snap.aio_fw = Some(fw);
                    }
                    Err(e) => snap.aio_note = format!("Eğri uygulanamadı: {e}"),
                }
            }
            match aio::read_status(&api, next_seq()) {
                Ok(s) => {
                    snap.aio = Some(s);
                    snap.aio_note.clear();
                    let t = start.elapsed().as_secs_f32();
                    snap.temp_history.push((t, s.liquid_c));
                    snap.temp_history.retain(|&(x, _)| t - x <= HISTORY.as_secs_f32());
                }
                Err(e) => snap.aio_note = format!("Okunamadı: {e}"),
            }
        }

        if force_battery || battery_at.map_or(true, |t| t.elapsed() >= BATTERY_EVERY) {
            snap.mouse = t_mouse.update("Fare", devices::mouse_battery(&api));
            snap.keyboard = t_kb.update("Klavye", devices::keyboard_battery(&api));
            snap.headset = t_hs.update("Kulaklık", devices::headset_battery(&api));
            save_cache([snap.mouse, snap.keyboard, snap.headset]);
            battery_at = Some(Instant::now());
        }
        if let Some(g) = gpu.as_ref().and_then(|g| g.read()) {
            let t = start.elapsed().as_secs_f32();
            snap.gpu_history.push((t, g.temp_c as f32));
            snap.gpu_history.retain(|&(x, _)| t - x <= HISTORY.as_secs_f32());
            snap.gpu = Some(g);
        }
        snap.sys = sampler.read();
        snap.updated = Some(Instant::now());
        shared.publish(&snap);
    }
}
