//! Local copy of the Armoury Crate artwork GearHub shows, so the interface
//! keeps its icons, photos and drawings after Armoury Crate is uninstalled.
//!
//! While AC is installed, `sync` copies the files GearHub uses into
//! `%APPDATA%\GearHub\assets` once per AC version. When AC is missing, the
//! lookups in `icons`, `images` and `acui` fall back to that copy. The copy
//! stays on this computer; ASUS artwork is never put in the repository.

use std::path::{Path, PathBuf};

/// AC device-page web apps GearHub draws from (GLADIUS III, AZOTH, DELTA II).
pub const VIEW_KEYS: &[&str] = &["6770", "6789", "6906"];
pub const VIEW_DIR: &str = r"C:\Program Files (x86)\ASUS\ArmouryDevice\View";
pub const RLS_DIR: &str = r"C:\ProgramData\ASUS\ROG Live Service\DeviceContent";
const PKG_ICON_DIR: &str = r"ArmouryCrate.Console.Uwp.CommonControl\Assets\Twentieth";
pub const FONT: &str = r"ArmouryCrate.Console.Uwp.CommonControl\ROGFonts-Regular_0.ttf";
const IMAGE_EXT: &[&str] = &["svg", "png", "jpg", "jpeg", "gif", "webp", "ttf", "otf"];

/// `GEARHUB_NO_AC=1`: behave as if Armoury Crate were uninstalled (to test the local copy).
pub fn ac_hidden() -> bool {
    std::env::var_os("GEARHUB_NO_AC").is_some_and(|v| v == "1")
}

pub fn dir() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("GearHub").join("assets"))
}

/// AC package folder, or its local copy when AC is not installed.
pub fn pkg_root() -> Option<PathBuf> {
    crate::icons::ac_root().cloned().or_else(|| dir().map(|d| d.join("pkg")).filter(|p| p.exists()))
}

/// `ArmouryDevice\View\<key>\resources`, or its local copy.
pub fn view_resources(key: &str) -> PathBuf {
    let real = Path::new(VIEW_DIR).join(key).join("resources");
    if real.exists() && !ac_hidden() {
        return real;
    }
    dir().map(|d| d.join("view").join(key)).unwrap_or(real)
}

/// Local copy of an AC LocalState / ROG Live Service file (`rel` as stored by `sync`).
pub fn local(rel: &str) -> Option<PathBuf> {
    dir().map(|d| d.join(rel))
}

/// Saved sidebar glyph paths (extracted from ArmouryCrate.dll, which is not copied).
pub fn nav_file() -> Option<PathBuf> {
    local("acnav.txt")
}

fn is_asset(p: &Path) -> bool {
    p.extension().and_then(|e| e.to_str()).is_some_and(|e| IMAGE_EXT.iter().any(|x| e.eq_ignore_ascii_case(x)))
}

/// Copy `src` to `dst` unless an identical-size copy is already there.
fn copy(src: &Path, dst: &Path) -> u64 {
    let Ok(m) = std::fs::metadata(src) else { return 0 };
    if std::fs::metadata(dst).is_ok_and(|d| d.len() == m.len()) {
        return 0;
    }
    if let Some(parent) = dst.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    std::fs::copy(src, dst).unwrap_or(0)
}

fn copy_tree(src: &Path, dst: &Path) -> (usize, u64) {
    let (mut n, mut bytes) = (0, 0);
    let Ok(rd) = std::fs::read_dir(src) else { return (0, 0) };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            let (a, b) = copy_tree(&p, &dst.join(e.file_name()));
            n += a;
            bytes += b;
        } else if is_asset(&p) {
            let b = copy(&p, &dst.join(e.file_name()));
            if b > 0 {
                n += 1;
                bytes += b;
            }
        }
    }
    (n, bytes)
}

/// Refresh the local copy while Armoury Crate is installed. Runs in the background.
pub fn sync() {
    let (Some(root), Some(out)) = (crate::icons::ac_root(), dir()) else { return };
    // bump the suffix when the set of copied files changes
    let version = format!("{} v2", root.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default());
    let marker = out.join("source.txt");
    if std::fs::read_to_string(&marker).is_ok_and(|v| v.trim() == version) {
        return;
    }
    let (mut n, mut bytes) = (0usize, 0u64);
    let mut add = |(a, b): (usize, u64)| {
        n += a;
        bytes += b;
    };
    let pkg = out.join("pkg");
    add(copy_tree(&root.join(PKG_ICON_DIR), &pkg.join(PKG_ICON_DIR)));
    for rel in crate::images::PKG_FILES.iter().map(|(_, r)| *r).chain([FONT]) {
        let b = copy(&root.join(rel), &pkg.join(rel));
        add((usize::from(b > 0), b));
    }
    for key in VIEW_KEYS {
        add(copy_tree(&Path::new(VIEW_DIR).join(key).join("resources"), &out.join("view").join(key)));
    }
    for (rel, src) in crate::images::local_sources() {
        let b = copy(&src, &out.join(rel));
        add((usize::from(b > 0), b));
    }
    // vendor audio-effect libraries (see micfx.rs): needed once AC is gone
    let b = copy(&crate::micfx::ac_dll(), &out.join(crate::micfx::VENDOR_COPY));
    add((usize::from(b > 0), b));
    if let (Some(v), Some(f)) = (crate::acui::nav_paths(), nav_file()) {
        let _ = std::fs::write(f, v.join("\n"));
    }
    let _ = std::fs::write(&marker, &version);
    crate::log(&format!("assets: copied {n} files ({:.1} MB) from Armoury Crate {version}", bytes as f64 / 1048576.0));
}
