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

/// Tile pictures AC shows on its "Cihazlar" page (black + white product pairs).
fn tile_sources() -> Vec<(&'static str, Vec<PathBuf>)> {
    let mut v = Vec::new();
    if let Some(la) = std::env::var_os("LOCALAPPDATA") {
        let pp = PathBuf::from(la).join(r"Packages\B9ECED6F.ArmouryCrate_qmba6cd70vzyy\LocalState\ProductPNG");
        for (key, part) in [("tile_mouse", "90MP02Y0-BMUA00"), ("tile_kb", "90MP0316-BKUA00"), ("tile_hs", "90YH03W0-BHUA00")] {
            v.push((key, vec![pp.join(format!("{part}_crop.png")), pp.join(format!("{part}.png"))]));
        }
    }
    for (key, rel) in [
        ("omni", r"DevicePlugin\Assets\Omni Receiver_1.png"),
        ("mb_line", r"ArmouryCrate.Console.Uwp.CommonControl\Assets\ROG\06_Devices\ac_device default_img_motherboard.png"),
        ("gpu_line", r"ArmouryCrate.Console.Uwp.CommonControl\Assets\ROG\06_Devices\ac_device default_img_graphic card.png"),
        ("kb_line", r"ArmouryCrate.Console.Uwp.CommonControl\Assets\ROG\06_Devices\ac_device default_img_keyboard.png"),
        ("mouse_line", r"ArmouryCrate.Console.Uwp.CommonControl\Assets\ROG\06_Devices\ac_device default_img_mouse.png"),
        ("hs_line", r"ArmouryCrate.Console.Uwp.CommonControl\Assets\ROG\06_Devices\ac_device default_img_headset.png"),
        ("aio_line", r"ArmouryCrate.Console.Uwp.CommonControl\Assets\ROG\06_Devices\ac_device default_img_aio cooler.png"),
        ("bg_lu", r"ArmouryCrate.Console.Uwp.Core\Assets\Twentieth\ac_common_background_lu.png"),
        ("bg_rd", r"ArmouryCrate.Console.Uwp.Core\Assets\Twentieth\ac_common_background_rd.png"),
        ("feat_playground", r"ArmouryCrate.Console.Uwp.Core\Assets\ac_featureset_img_playground.png"),
        ("feat_intelligent", r"ArmouryCrate.Console.Uwp.Core\Assets\ac_featureset_img_intelligent.png"),
        ("feat_content", r"ArmouryCrate.Console.Uwp.Core\Assets\ac_featureset_img_content.png"),
        ("theme_rog", r"ArmouryCrate.Console.Uwp.Core\Assets\ac_settings_img_rogtheme.png"),
        ("theme_tuf", r"ArmouryCrate.Console.Uwp.Core\Assets\ac_settings_img_tuftheme.png"),
        ("theme_asus", r"ArmouryCrate.Console.Uwp.Core\Assets\ac_settings_img_asustheme.png"),
        ("theme_proart", r"ArmouryCrate.Console.Uwp.Core\Assets\ac_settings_img_proarttheme.png"),
        ("theme_20th", r"ArmouryCrate.Console.Uwp.Core\Assets\ac_settings_img_20th.png"),
        ("theme_light", r"ArmouryCrate.Console.Uwp.Core\Assets\ac_settings_img_lighttheme.png"),
        ("theme_sys", r"ArmouryCrate.Console.Uwp.Core\Assets\ac_settings_img_follow system.png"),
        ("ac_logo", r"ArmouryCrate.Console.Uwp.Core\Assets\AC Logo.png"),
    ] {
        if let Some(p) = crate::icons::package_file(rel) {
            v.push((key, vec![p]));
        }
    }
    v
}

pub fn spawn_loader(max_w: u32) -> Receiver<Loaded> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let mut all: Vec<(&'static str, Vec<PathBuf>)> = DEVICES.iter().map(|&(k, n)| (k, candidates(n))).collect();
        all.extend(tile_sources());
        for (key, cands) in all {
            let Some(path) = cands.into_iter().find(|p| p.exists()) else { continue };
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
            // Backgrounds are full-canvas overlays: keep their framing.
            let full = key.starts_with("bg_");
            let max_w = if full { 1600 } else { max_w };
            let img = if !full && x1 > x0 && y1 > y0 {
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
