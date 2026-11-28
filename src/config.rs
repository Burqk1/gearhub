//! Tiny key=value settings file in %APPDATA%\GearHub\config.txt.

use crate::aio::PumpMode;
use std::{fs, path::PathBuf};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FanProfile {
    Quiet,
    Balanced,
    Performance,
}

impl FanProfile {
    pub fn curve(self) -> &'static [(u8, u8)] {
        match self {
            FanProfile::Quiet => &[(30, 25), (35, 30), (40, 45), (45, 65), (50, 85), (55, 100)],
            FanProfile::Balanced => &[(30, 35), (35, 45), (40, 60), (45, 75), (50, 90), (55, 100)],
            FanProfile::Performance => &[(30, 50), (35, 60), (40, 75), (45, 90), (50, 100)],
        }
    }
    fn key(self) -> &'static str {
        match self {
            FanProfile::Quiet => "quiet",
            FanProfile::Balanced => "balanced",
            FanProfile::Performance => "performance",
        }
    }
    fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "quiet" => FanProfile::Quiet,
            "balanced" => FanProfile::Balanced,
            "performance" => FanProfile::Performance,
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
}

impl Default for Config {
    fn default() -> Self {
        Config { fan: FanProfile::Quiet, pump: PumpMode::Balanced }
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
