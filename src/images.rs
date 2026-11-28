//! Device product photos. They are NOT shipped with GearHub: they are read at
//! runtime from the owner's local Armoury Crate / ROG Live Service cache (if
//! present), downscaled on a background thread and handed to the UI.

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::thread;

pub struct Loaded {
    pub key: &'static str,
    pub size: [usize; 2],
    pub rgba: Vec<u8>,
}

/// (key, folder/file name used by ASUS)
const DEVICES: &[(&str, &str)] = &[
    ("azoth", "ROG AZOTH"),
    ("gladius", "ROG GLADIUS III WIRELESS AIMPOINT"),
    ("delta", "ROG DELTA II"),
    ("gpu", "TUF-RTX3080"),
    ("mb", "ALL MB"),
    ("argb", "AddressableHeader"),
];

fn candidates(name: &str) -> Vec<PathBuf> {
    let mut v = vec![PathBuf::from(format!(r"C:\ProgramData\ASUS\ROG Live Service\DeviceContent\{name}\{name}.png"))];
    if let Some(la) = std::env::var_os("LOCALAPPDATA") {
        v.push(PathBuf::from(la).join(format!(r"Packages\B9ECED6F.ArmouryCrate_qmba6cd70vzyy\LocalState\Devices\{name}\{name}.png")));
    }
    v
}

pub fn spawn_loader(max_w: u32) -> Receiver<Loaded> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        for &(key, name) in DEVICES {
            let Some(path) = candidates(name).into_iter().find(|p| p.exists()) else { continue };
            let Ok(img) = image::open(&path) else { continue };
            let img = img.to_rgba8();
            let (w, h) = img.dimensions();
            // Trim fully transparent borders so photos sit nicely in tiles.
            let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
            for (x, y, p) in img.enumerate_pixels() {
                if p[3] > 8 {
                    x0 = x0.min(x);
                    y0 = y0.min(y);
                    x1 = x1.max(x);
                    y1 = y1.max(y);
                }
            }
            let img = if x1 > x0 && y1 > y0 {
                image::imageops::crop_imm(&img, x0, y0, x1 - x0 + 1, y1 - y0 + 1).to_image()
            } else {
                img
            };
            let (w, h) = img.dimensions();
            let scale = (max_w as f32 / w as f32).min(1.0);
            let (nw, nh) = (((w as f32 * scale) as u32).max(1), ((h as f32 * scale) as u32).max(1));
            let small = image::imageops::resize(&img, nw, nh, image::imageops::FilterType::Triangle);
            if tx.send(Loaded { key, size: [nw as usize, nh as usize], rgba: small.into_raw() }).is_err() {
                return;
            }
        }
    });
    rx
}
