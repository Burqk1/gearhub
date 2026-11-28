//! "Oyun Kitaplığı": installed Steam games + their cached library art.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::thread;

#[derive(Clone, Debug)]
pub struct Game {
    pub appid: String,
    pub name: String,
    pub last_played: u64,
}

pub struct Art {
    pub appid: String,
    pub size: [usize; 2],
    pub rgba: Vec<u8>,
}

fn steam_root() -> Option<PathBuf> {
    let out = crate::worker::hidden("reg", &["query", r"HKCU\Software\Valve\Steam", "/v", "SteamPath"])?;
    let line = out.lines().find(|l| l.contains("SteamPath"))?;
    let p = PathBuf::from(line.split("REG_SZ").nth(1)?.trim());
    p.exists().then_some(p)
}

fn vdf_value(line: &str) -> Option<(&str, &str)> {
    let mut parts = line.split('"').filter(|s| !s.trim().is_empty());
    Some((parts.next()?, parts.next()?))
}

fn libraries(root: &Path) -> Vec<PathBuf> {
    let mut v = vec![root.to_path_buf()];
    if let Ok(t) = std::fs::read_to_string(root.join(r"steamapps\libraryfolders.vdf")) {
        for line in t.lines() {
            if let Some(("path", p)) = vdf_value(line) {
                let p = PathBuf::from(p.replace("\\\\", "\\"));
                if !v.iter().any(|x| x.to_string_lossy().eq_ignore_ascii_case(&p.to_string_lossy())) {
                    v.push(p);
                }
            }
        }
    }
    v
}

const SKIP: &[&str] = &["Steamworks Common Redistributables", "Steam Linux Runtime", "Proton"];

pub fn scan() -> Vec<Game> {
    let Some(root) = steam_root() else { return Vec::new() };
    let mut out = Vec::new();
    for lib in libraries(&root) {
        let Ok(rd) = std::fs::read_dir(lib.join("steamapps")) else { continue };
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().to_string();
            if !(n.starts_with("appmanifest_") && n.ends_with(".acf")) {
                continue;
            }
            let Ok(t) = std::fs::read_to_string(e.path()) else { continue };
            let (mut appid, mut name, mut last) = (String::new(), String::new(), 0u64);
            for line in t.lines() {
                match vdf_value(line) {
                    Some(("appid", v)) => appid = v.into(),
                    Some(("name", v)) => name = v.into(),
                    Some(("LastPlayed", v)) => last = v.parse().unwrap_or(0),
                    _ => {}
                }
            }
            if !appid.is_empty() && !SKIP.iter().any(|s| name.starts_with(s)) {
                out.push(Game { appid, name, last_played: last });
            }
        }
    }
    out.sort_by(|a, b| b.last_played.cmp(&a.last_played));
    out
}

fn find_file(dir: &Path, name: &str, depth: u32) -> Option<PathBuf> {
    let p = dir.join(name);
    if p.exists() {
        return Some(p);
    }
    if depth == 0 {
        return None;
    }
    for e in std::fs::read_dir(dir).ok()?.flatten() {
        if e.path().is_dir() {
            if let Some(f) = find_file(&e.path(), name, depth - 1) {
                return Some(f);
            }
        }
    }
    None
}

/// Loads 383x213-ish banner art for each game on a background thread.
pub fn spawn_art(games: Vec<Game>) -> Receiver<Art> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let Some(root) = steam_root() else { return };
        let cache = root.join(r"appcache\librarycache");
        for g in games {
            let dir = cache.join(&g.appid);
            let path = find_file(&dir, "header.jpg", 2)
                .or_else(|| find_file(&dir, "library_hero.jpg", 0))
                .or_else(|| Some(cache.join(format!("{}_header.jpg", g.appid))).filter(|p| p.exists()));
            let Some(path) = path else { continue };
            let Ok(img) = image::open(&path) else { continue };
            // cover-crop to 16:9 then shrink
            let (w, h) = (img.width(), img.height());
            let target = 383.0 / 213.0;
            let (cw, ch) = if w as f32 / h as f32 > target { ((h as f32 * target) as u32, h) } else { (w, (w as f32 / target) as u32) };
            let img = img.crop_imm((w - cw) / 2, (h - ch) / 2, cw, ch).resize_exact(460, 256, image::imageops::FilterType::Triangle).to_rgba8();
            if tx.send(Art { appid: g.appid, size: [460, 256], rgba: img.into_raw() }).is_err() {
                return;
            }
        }
    });
    rx
}

pub fn launch(appid: &str) {
    let _ = crate::worker::hidden("cmd", &["/c", "start", "", &format!("steam://rungameid/{appid}")]);
}
