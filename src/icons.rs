//! Armoury Crate's own SVG icons, read at runtime from the locally installed
//! AC package (never shipped with GearHub) and rasterised with resvg.

use eframe::egui::ColorImage;
use std::path::PathBuf;
use std::sync::OnceLock;

const PKG_PREFIX: &str = "B9ECED6F.ArmouryCrate_";
const PKG_SUFFIX: &str = "_x64__qmba6cd70vzyy";

/// Install folder of the Armoury Crate UWP package, if present.
/// `C:\Program Files\WindowsApps` itself is not listable for normal users, so
/// the exact package name is taken from the AppModel repository in HKCU.
pub fn ac_root() -> Option<&'static PathBuf> {
    static ROOT: OnceLock<Option<PathBuf>> = OnceLock::new();
    ROOT.get_or_init(|| {
        if crate::assets::ac_hidden() {
            return None;
        }
        let key = r"HKCU\Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\Repository\Packages";
        let out = crate::worker::hidden("reg", &["query", key])?;
        let mut best: Option<String> = None;
        for line in out.lines() {
            let name = line.rsplit('\\').next().unwrap_or("").trim();
            if name.starts_with(PKG_PREFIX) && name.ends_with(PKG_SUFFIX) && best.as_deref().map_or(true, |b| name > b) {
                best = Some(name.to_string());
            }
        }
        let p = PathBuf::from(r"C:\Program Files\WindowsApps").join(best?);
        p.exists().then_some(p)
    })
    .as_ref()
}

/// `cat` is one of AC's icon folders, e.g. "02_Device icon"; `name` without the
/// state suffix, e.g. "ac_device_keyboard".
pub fn svg_path(cat: &str, name: &str) -> Option<PathBuf> {
    let p = crate::assets::pkg_root()?
        .join(r"ArmouryCrate.Console.Uwp.CommonControl\Assets\Twentieth")
        .join(cat)
        .join(format!("{name}_n.svg"));
    p.exists().then_some(p)
}

pub fn package_file(rel: &str) -> Option<PathBuf> {
    let p = crate::assets::pkg_root()?.join(rel);
    p.exists().then_some(p)
}

/// Rasterise an SVG to a square-ish image whose longer side is `px`.
pub fn rasterize(path: &std::path::Path, px: u32) -> Option<ColorImage> {
    use resvg::{tiny_skia, usvg};
    let data = std::fs::read(path).ok()?;
    let tree = usvg::Tree::from_data(&data, &usvg::Options::default()).ok()?;
    let size = tree.size();
    let scale = px as f32 / size.width().max(size.height());
    let (w, h) = ((size.width() * scale).ceil() as u32, (size.height() * scale).ceil() as u32);
    let mut pix = tiny_skia::Pixmap::new(w.max(1), h.max(1))?;
    resvg::render(&tree, tiny_skia::Transform::from_scale(scale, scale), &mut pix.as_mut());
    Some(ColorImage::from_rgba_premultiplied([w as usize, h as usize], pix.data()))
}

/// Like [`rasterize`] but every pixel becomes white (shape kept in alpha),
/// so the result can be tinted to any colour.
pub fn rasterize_mask(path: &std::path::Path, px: u32) -> Option<ColorImage> {
    let mut img = rasterize(path, px)?;
    for c in img.pixels.iter_mut() {
        let a = c.a();
        *c = eframe::egui::Color32::from_rgba_premultiplied(a, a, a, a);
    }
    Some(img)
}

/// Natural (CSS) size of an SVG from its width/height/viewBox.
pub fn svg_size(path: &std::path::Path) -> Option<(f32, f32)> {
    use resvg::usvg;
    let data = std::fs::read(path).ok()?;
    let tree = usvg::Tree::from_data(&data, &usvg::Options::default()).ok()?;
    Some((tree.size().width(), tree.size().height()))
}
