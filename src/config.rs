//! Tiny key=value settings file in %APPDATA%\GearHub\config.txt.

use crate::aio::PumpMode;
use std::{fs, path::PathBuf};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FanProfile {
    Quiet,
    Balanced,
    Performance,
    /// Fans pinned at 100 %.
    Full,
}

impl FanProfile {
    pub fn curve(self) -> &'static [(u8, u8)] {
        match self {
            FanProfile::Quiet => &[(30, 25), (35, 30), (40, 45), (45, 65), (50, 85), (55, 100)],
            FanProfile::Balanced => &[(30, 35), (35, 45), (40, 60), (45, 75), (50, 90), (55, 100)],
            FanProfile::Performance => &[(30, 50), (35, 60), (40, 75), (45, 90), (50, 100)],
            FanProfile::Full => &[(20, 100), (60, 100)],
        }
    }
    fn key(self) -> &'static str {
        match self {
            FanProfile::Quiet => "quiet",
            FanProfile::Balanced => "balanced",
            FanProfile::Performance => "performance",
            FanProfile::Full => "full",
        }
    }
    fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "quiet" => FanProfile::Quiet,
            "balanced" => FanProfile::Balanced,
            "performance" => FanProfile::Performance,
            "full" => FanProfile::Full,
            _ => return None,
        })
    }
}

fn pump_key(p: PumpMode) -> &'static str {
    match p {
        PumpMode::Quiet => "quiet",
        PumpMode::Balanced => "balanced",
        PumpMode::Extreme => "extreme",
    }
}

fn pump_parse(s: &str) -> Option<PumpMode> {
    Some(match s {
        "quiet" => PumpMode::Quiet,
        "balanced" => PumpMode::Balanced,
        "extreme" => PumpMode::Extreme,
        _ => return None,
    })
}

#[derive(Clone, Copy, Debug)]
pub struct Config {
    pub fan: FanProfile,
    pub pump: PumpMode,
    /// Ayarlar > Giriş sayfanızı seçin (index into the AC list; 0 = last page).
    pub start_page: u8,
    pub last_page: u8,
    /// Ayarlar > Cihaz Görüntü Stili: true = line drawings.
    pub line_art: bool,
}

impl Default for Config {
    fn default() -> Self {
        Config { fan: FanProfile::Quiet, pump: PumpMode::Balanced, start_page: 0, last_page: 2, line_art: false }
    }
}

fn path() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("GearHub").join("config.txt"))
}

pub fn load() -> Config {
    let mut c = Config::default();
    if let Some(text) = path().and_then(|p| fs::read_to_string(p).ok()) {
        for line in text.lines() {
            if let Some((k, v)) = line.split_once('=') {
                match k.trim() {
                    "fan_profile" => c.fan = FanProfile::parse(v.trim()).unwrap_or(c.fan),
                    "pump_mode" => c.pump = pump_parse(v.trim()).unwrap_or(c.pump),
                    "start_page" => c.start_page = v.trim().parse().unwrap_or(0),
                    "last_page" => c.last_page = v.trim().parse().unwrap_or(2),
                    "line_art" => c.line_art = v.trim() == "1",
                    _ => {}
                }
            }
        }
    }
    c
}

pub fn save(c: &Config) {
    if let Some(p) = path() {
        if let Some(dir) = p.parent() {
            let _ = fs::create_dir_all(dir);
        }
        let _ = fs::write(p, format!("fan_profile={}\npump_mode={}\n", c.fan.key(), pump_key(c.pump)));
    }
}

// ---------------------------------------------------------------------------
// Device state the hardware cannot report back (OLED on/brightness, keyboard
// key bindings). Written only after the device accepted the command.
// ---------------------------------------------------------------------------

fn devstate_path() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("GearHub").join("devstate.txt"))
}

pub fn devstate() -> std::collections::BTreeMap<String, String> {
    let mut m = std::collections::BTreeMap::new();
    if let Some(text) = devstate_path().and_then(|p| fs::read_to_string(p).ok()) {
        for line in text.lines() {
            if let Some((k, v)) = line.split_once('=') {
                m.insert(k.trim().to_string(), v.trim().to_string());
            }
        }
    }
    m
}

/// Set (or with `None` remove) one key.
pub fn devstate_set(key: &str, val: Option<&str>) {
    let mut m = devstate();
    match val {
        Some(v) => {
            m.insert(key.to_string(), v.to_string());
        }
        None => {
            m.remove(key);
        }
    }
    if let Some(p) = devstate_path() {
        if let Some(dir) = p.parent() {
            let _ = fs::create_dir_all(dir);
        }
        let text: String = m.iter().map(|(k, v)| format!("{k}={v}\n")).collect();
        let _ = fs::write(p, text);
    }
}
