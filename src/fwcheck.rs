//! Firmware update check. Read-only: it never downloads or installs firmware.
//!
//! 1. Ask ASUS's public support API which firmware updater package is
//!    published for the model (`GetPDBIOS`).
//! 2. Read only the last 32 KB of that zip (its central directory) with an
//!    HTTP range request. ASUS names the images inside by version, e.g.
//!    `P711_MOUSE_V03_00_10.bin`, `OMNI_RECEIVER_V07_00_02.bin`.
//! 3. Compare those versions with what the device reports (`12 00`).
//!
//! HTTP goes through Windows' own `curl.exe` so GearHub needs no TLS crate.

use crate::control::FwVer;
use anyhow::{anyhow, bail, Result};
use std::time::SystemTime;

pub struct Product {
    pub model: &'static str,
    /// Support page opened by the "open ASUS page" button.
    pub page: &'static str,
}

pub const MOUSE: Product = Product {
    model: "ROG GLADIUS III WIRELESS AIMPOINT",
    page: "https://rog.asus.com/mice-mouse-pads/mice/wireless/rog-gladius-iii-wireless-aimpoint-model/helpdesk_bios/",
};
pub const KEYBOARD: Product = Product {
    model: "ROG AZOTH",
    page: "https://rog.asus.com/keyboards/keyboards/compact/rog-azoth-model/helpdesk_bios/",
};
/// ASUS's API returns nothing for this model (checked 2026-11-29); kept so a
/// future listing shows up without a code change.
pub const HEADSET: Product = Product { model: "ROG DELTA II", page: "https://rog.asus.com/support/?keyword=ROG%20DELTA%20II" };

const API: &str = "https://www.asus.com/support/api/product.asmx/GetPDBIOS?website=global&model=";
const CDN: &str = "https://dlcdnets.asus.com/";
const TAIL: u32 = 32 * 1024;

/// One published updater package.
#[derive(Clone, Debug)]
pub struct Package {
    pub title: String,
    /// Version of the updater package itself (e.g. 1.0.0.20), not of the firmware.
    pub version: String,
    pub date: String,
    /// Firmware images inside: (name without version, version).
    pub images: Vec<(String, FwVer)>,
}

impl Package {
    /// Version of the first image whose name contains `kind` (e.g. "_MOUSE").
    pub fn image(&self, kind: &str) -> Option<&FwVer> {
        self.images.iter().find(|(n, _)| n.contains(kind)).map(|(_, v)| v)
    }
}

/// (main firmware, receiver / second firmware) as read from a device.
pub type Vers = (Option<FwVer>, Option<FwVer>);
type Slot<T> = Option<Result<T, String>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Mouse,
    /// The GLADIUS III's own 2.4 GHz receiver (ASUS does not publish its firmware).
    MouseReceiver,
    Keyboard,
    Omni,
    Headset,
}

/// Shared between the worker (device reads), the check thread and the UI.
#[derive(Clone, Default)]
pub struct FwState {
    pub mouse: Slot<Vers>,
    pub keyboard: Slot<Vers>,
    pub headset: Slot<Vers>,
    pub mouse_pkg: Slot<Option<Package>>,
    pub kb_pkg: Slot<Option<Package>>,
    pub hs_pkg: Slot<Option<Package>>,
    pub checking: bool,
    pub checked_at: Option<SystemTime>,
}

pub enum Verdict {
    Checking,
    NotChecked,
    Available(FwVer),
    UpToDate,
    /// ASUS publishes no standalone firmware for this part.
    NotPublished,
    Error(String),
}

impl Verdict {
    pub fn text(&self) -> String {
        match self {
            Verdict::Checking => "Denetleniyor…".into(),
            Verdict::NotChecked => "Denetlenmedi".into(),
            Verdict::Available(v) => format!("Güncelleme var: {v}"),
            Verdict::UpToDate => "Güncel".into(),
            Verdict::NotPublished => "ASUS'ta yayınlanmamış".into(),
            Verdict::Error(e) => e.clone(),
        }
    }
}

impl FwState {
    pub fn installed(&self, p: Part) -> Slot<Option<FwVer>> {
        let pick = |s: &Slot<Vers>, second: bool| s.as_ref().map(|r| r.as_ref().map(|(a, b)| if second { b.clone() } else { a.clone() }).map_err(Clone::clone));
        match p {
            Part::Mouse => pick(&self.mouse, false),
            Part::MouseReceiver => pick(&self.mouse, true),
            Part::Keyboard => pick(&self.keyboard, false),
            Part::Omni => pick(&self.keyboard, true),
            Part::Headset => pick(&self.headset, false),
        }
    }

    /// Newest firmware ASUS publishes for this part, with its package.
    pub fn published(&self, p: Part) -> Slot<Option<(FwVer, Package)>> {
        fn from(pkg: &Slot<Option<Package>>, kind: &str) -> Slot<Option<(FwVer, Package)>> {
            pkg.as_ref().map(|r| r.clone().map(|o| o.and_then(|p| p.image(kind).cloned().map(|v| (v, p)))))
        }
        match p {
            Part::Mouse => from(&self.mouse_pkg, "_MOUSE"),
            Part::MouseReceiver => self.mouse_pkg.as_ref().map(|_| Ok(None)),
            Part::Keyboard => from(&self.kb_pkg, "_KEYBOARD"),
            Part::Headset => from(&self.hs_pkg, "DELTA"),
            // both the mouse and the keyboard updater carry OMNI receiver firmware
            Part::Omni => match (from(&self.mouse_pkg, "OMNI_RECEIVER"), from(&self.kb_pkg, "OMNI_RECEIVER")) {
                (None, None) => None,
                (Some(Err(a)), Some(Err(_))) | (Some(Err(a)), None) | (None, Some(Err(a))) => Some(Err(a)),
                (a, b) => {
                    let ok = |s: Slot<Option<(FwVer, Package)>>| s.and_then(|r| r.ok()).flatten();
                    Some(Ok([ok(a), ok(b)].into_iter().flatten().max_by(|x, y| x.0.cmp(&y.0))))
                }
            },
        }
    }

    pub fn verdict(&self, p: Part) -> Verdict {
        let installed = match self.installed(p) {
            None => return if self.checking { Verdict::Checking } else { Verdict::NotChecked },
            Some(Err(e)) => return Verdict::Error(e),
            Some(Ok(None)) => return Verdict::Error("Cihaz sürüm bildirmedi".into()),
            Some(Ok(Some(v))) => v,
        };
        match self.published(p) {
            None => if self.checking { Verdict::Checking } else { Verdict::NotChecked },
            Some(Err(e)) => Verdict::Error(e),
            Some(Ok(None)) => Verdict::NotPublished,
            Some(Ok(Some((v, _)))) if v > installed => Verdict::Available(v),
            Some(Ok(Some(_))) => Verdict::UpToDate,
        }
    }
}

/// Run the online part of the check for all three products.
pub fn check_all() -> [Result<Option<Package>, String>; 3] {
    let f = |p: &Product| fetch(p.model).map_err(|e| format!("İnternet: {e:#}"));
    [f(&MOUSE), f(&KEYBOARD), f(&HEADSET)]
}

/// Latest published firmware package for `model`, or None if ASUS lists none.
pub fn fetch(model: &str) -> Result<Option<Package>> {
    let json = String::from_utf8_lossy(&http(&format!("{API}{}", model.replace(' ', "%20")), None)?).into_owned();
    if !json.contains("\"Status\":\"SUCCESS\"") || json.contains("\"Count\":0") {
        return Ok(None);
    }
    let url = json_str(&json, "Global").ok_or_else(|| anyhow!("indirme adresi yok"))?;
    let url = url.split('?').next().unwrap_or("").replace(' ', "%20");
    if !url.starts_with(CDN) || !url.ends_with(".zip") {
        bail!("beklenmeyen adres: {url}");
    }
    let tail = http(&url, Some(TAIL))?;
    Ok(Some(Package {
        title: json_str(&json, "Title").unwrap_or_default(),
        version: json_str(&json, "Version").unwrap_or_default(),
        date: json_str(&json, "ReleaseDate").unwrap_or_default(),
        images: zip_names(&tail).iter().filter_map(|n| image_version(n)).collect(),
    }))
}

/// GET `url` (only the last `tail` bytes when given) via Windows' curl.exe.
fn http(url: &str, tail: Option<u32>) -> Result<Vec<u8>> {
    use std::os::windows::process::CommandExt;
    let curl = std::env::var("SystemRoot").map(|r| format!(r"{r}\System32\curl.exe")).ok().filter(|p| std::path::Path::new(p).exists()).unwrap_or_else(|| "curl.exe".into());
    let ua = concat!("GearHub/", env!("CARGO_PKG_VERSION"));
    let mut c = std::process::Command::new(curl);
    c.args(["-s", "-f", "-L", "--proto", "=https", "-m", "20", "-A", ua]);
    if let Some(n) = tail {
        c.args(["-r", &format!("-{n}")]);
    }
    let out = c.arg(url).creation_flags(0x0800_0000).output().map_err(|e| anyhow!("curl calismadi: {e}"))?;
    if !out.status.success() {
        bail!("baglanti kurulamadi (curl {})", out.status.code().unwrap_or(-1));
    }
    Ok(out.stdout)
}

/// First `"key":"value"` string in `json` (handles `\"` and `\/` only).
fn json_str(json: &str, key: &str) -> Option<String> {
    let start = json.find(&format!("\"{key}\":\""))? + key.len() + 4;
    let mut out = String::new();
    let mut esc = false;
    for c in json[start..].chars() {
        match (esc, c) {
            (true, c) => {
                out.push(c);
                esc = false;
            }
            (false, '\\') => esc = true,
            (false, '"') => return Some(out),
            (false, c) => out.push(c),
        }
    }
    None
}

/// File names from zip central-directory records (`PK 01 02`) in `b`.
fn zip_names(b: &[u8]) -> Vec<String> {
    let mut out = Vec::new();
    let mut i = 0;
    while i + 46 <= b.len() {
        if b[i..i + 4] == [0x50, 0x4B, 0x01, 0x02] {
            let n = u16::from_le_bytes([b[i + 28], b[i + 29]]) as usize;
            if let Some(name) = b.get(i + 46..i + 46 + n) {
                out.push(String::from_utf8_lossy(name).into_owned());
                i += 46 + n;
                continue;
            }
        }
        i += 1;
    }
    out
}

/// `dir/P711_MOUSE_V03_00_10.bin` -> ("P711_MOUSE", 3.00.10).
fn image_version(path: &str) -> Option<(String, FwVer)> {
    let file = path.rsplit('/').next()?;
    let stem = file.strip_suffix(".bin").or_else(|| file.strip_suffix(".BIN"))?;
    let (name, ver) = stem.rsplit_once("_V")?;
    Some((name.to_string(), FwVer::parse(ver)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn central(name: &str) -> Vec<u8> {
        let mut r = vec![0x50, 0x4B, 0x01, 0x02];
        r.resize(46, 0);
        r[28..30].copy_from_slice(&(name.len() as u16).to_le_bytes());
        r.extend_from_slice(name.as_bytes());
        r
    }

    #[test]
    fn reads_image_versions_from_zip_tail() {
        let mut b = vec![1, 2, 3];
        for n in ["P711/Firmware/", "P711/Firmware/omni_receiver_ec_config_V0102.bin", "P711/Firmware/OMNI_RECEIVER_V07_00_02.bin", "P711/Firmware/P711_MOUSE_V03_00_10.bin", "P711/FirmwareAutoUpdate.exe"] {
            b.extend(central(n));
        }
        b.extend([0x50, 0x4B, 0x05, 0x06, 0, 0]);
        let imgs: Vec<_> = zip_names(&b).iter().filter_map(|n| image_version(n)).collect();
        assert_eq!(imgs.len(), 2);
        let p = Package { title: String::new(), version: String::new(), date: String::new(), images: imgs };
        assert_eq!(p.image("_MOUSE").unwrap().to_string(), "3.00.10");
        assert_eq!(p.image("OMNI_RECEIVER").unwrap().to_string(), "7.00.02");
        assert!(zip_names(&b[..50]).is_empty());
    }

    #[test]
    fn json_fields() {
        let j = r#"{"Files":[{"Version":"1.0.0.14","Title":"ROG AZOTH FW \"update\"","ReleaseDate":"2025/02/20","DownloadUrl":{"Global":"https://dlcdnets.asus.com/pub/x.zip?model=ROG AZOTH","China":null}}]}"#;
        assert_eq!(json_str(j, "Version").unwrap(), "1.0.0.14");
        assert_eq!(json_str(j, "Title").unwrap(), "ROG AZOTH FW \"update\"");
        assert_eq!(json_str(j, "Global").unwrap(), "https://dlcdnets.asus.com/pub/x.zip?model=ROG AZOTH");
        assert!(json_str(j, "Missing").is_none());
    }

    #[test]
    fn verdicts() {
        let pkg = |imgs: &[(&str, &str)]| Some(Ok(Some(Package { title: "t".into(), version: "1".into(), date: "d".into(), images: imgs.iter().map(|(n, v)| (n.to_string(), FwVer::parse(v).unwrap())).collect() })));
        let s = FwState {
            mouse: Some(Ok((FwVer::parse("3.00.05"), FwVer::parse("2.00.11")))),
            keyboard: Some(Ok((FwVer::parse("4.00.18"), FwVer::parse("7.00.08")))),
            headset: Some(Err("uykuda".into())),
            mouse_pkg: pkg(&[("P711_MOUSE", "03_00_10"), ("OMNI_RECEIVER", "07_00_02")]),
            kb_pkg: pkg(&[("M701_KEYBOARD", "04_00_13"), ("OMNI_RECEIVER", "06_00_25")]),
            hs_pkg: Some(Ok(None)),
            ..Default::default()
        };
        assert!(matches!(s.verdict(Part::Mouse), Verdict::Available(v) if v.to_string() == "3.00.10"));
        assert!(matches!(s.verdict(Part::MouseReceiver), Verdict::NotPublished));
        assert!(matches!(s.verdict(Part::Keyboard), Verdict::UpToDate));
        assert!(matches!(s.verdict(Part::Omni), Verdict::UpToDate));
        assert_eq!(s.published(Part::Omni).unwrap().unwrap().unwrap().0.to_string(), "7.00.02");
        assert!(matches!(s.verdict(Part::Headset), Verdict::Error(_)));
        assert!(matches!(FwState::default().verdict(Part::Mouse), Verdict::NotChecked));
    }
}
