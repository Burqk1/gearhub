//! Armoury Crate look-alike building blocks. Every visual asset (icons, nav
//! glyph paths, fonts, background art) is read at runtime from the locally
//! installed Armoury Crate package / Windows fonts; nothing is redistributed.

use crate::icons;
use eframe::egui::{
    self, Align2, Color32, ColorImage, CornerRadius, FontFamily, FontId, Mesh, Pos2, Rect, Sense, Shape, Stroke,
    TextureHandle, TextureOptions, Vec2,
};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

// ---- tokens sampled from AC 6.7.6 (20th Anniversary theme) ----
pub const SIDE_BG: Color32 = Color32::from_rgb(0x18, 0x18, 0x18);
pub const CONTENT_BG: Color32 = Color32::from_rgb(0x10, 0x10, 0x10);
pub const CARD: Color32 = Color32::from_rgb(0x1B, 0x1B, 0x1B);
pub const CARD_ALT: Color32 = Color32::from_rgb(0x27, 0x27, 0x27);
pub const TEXT: Color32 = Color32::from_rgb(0xF2, 0xF2, 0xF2);
pub const NAV_TEXT: Color32 = Color32::from_rgb(0xD5, 0xD4, 0xD2);
pub const TEXT2: Color32 = Color32::from_rgb(0xB3, 0xB3, 0xB3);
pub const DESC: Color32 = Color32::from_rgb(0xA4, 0xA5, 0xB3);
pub const DISABLED: Color32 = Color32::from_rgb(0x4D, 0x4D, 0x4D);
pub const GOLD: Color32 = Color32::from_rgb(0xE0, 0xBE, 0x62);
pub const CREAM: Color32 = Color32::from_rgb(0xF5, 0xF5, 0xDC);
pub const ROG_RED: Color32 = Color32::from_rgb(0xFF, 0x19, 0x29);
pub const BORDER: Color32 = Color32::from_rgb(0xCC, 0xCC, 0xCC);
pub const DIVIDER: Color32 = Color32::from_rgb(0x4D, 0x4D, 0x4D);
pub const TRACK: Color32 = Color32::from_rgb(0x33, 0x33, 0x33);

// ------------------------------------------------------------ fonts

/// Segoe UI (regular/semibold/bold) as the UI font like AC, plus the ROG font
/// (device titles) and Segoe Fluent Icons (hamburger). Missing files are skipped.
pub fn install_fonts(ctx: &egui::Context) {
    let mut defs = egui::FontDefinitions::default();
    let mut add = |name: &str, path: PathBuf, family: FontFamily, front: bool| {
        let Ok(bytes) = std::fs::read(&path) else { return false };
        defs.font_data.insert(name.to_owned(), Arc::new(egui::FontData::from_owned(bytes)));
        let list = defs.families.entry(family).or_default();
        if front {
            list.insert(0, name.to_owned());
        } else {
            list.push(name.to_owned());
        }
        true
    };
    let fonts = PathBuf::from(r"C:\Windows\Fonts");
    add("segoe", fonts.join("segoeui.ttf"), FontFamily::Proportional, true);
    for (n, f) in [("semibold", "seguisb.ttf"), ("bold", "segoeuib.ttf"), ("light", "segoeuil.ttf")] {
        if !add(n, fonts.join(f), FontFamily::Name(n.into()), true) {
            add(&format!("{n}-fb"), fonts.join("segoeui.ttf"), FontFamily::Name(n.into()), true);
        }
    }
    let icons_file = if fonts.join("SegoeIcons.ttf").exists() { "SegoeIcons.ttf" } else { "segmdl2.ttf" };
    add("icons", fonts.join(icons_file), FontFamily::Name("icons".into()), true);
    match icons::package_file(crate::assets::FONT) {
        Some(p) => {
            add("rog", p, FontFamily::Name("rog".into()), true);
        }
        None => {
            add("rog-fb", fonts.join("segoeuib.ttf"), FontFamily::Name("rog".into()), true);
        }
    }
    // Every named family falls back to the default fonts for missing glyphs.
    let fallback = defs.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    for fam in ["semibold", "bold", "light", "rog", "icons"] {
        let list = defs.families.entry(FontFamily::Name(fam.into())).or_default();
        for f in &fallback {
            if !list.contains(f) {
                list.push(f.clone());
            }
        }
    }
    ctx.set_fonts(defs);
}

pub fn f_reg(px: f32) -> FontId {
    FontId::proportional(px)
}
pub fn f_semi(px: f32) -> FontId {
    FontId::new(px, FontFamily::Name("semibold".into()))
}
pub fn f_bold(px: f32) -> FontId {
    FontId::new(px, FontFamily::Name("bold".into()))
}
pub fn f_light(px: f32) -> FontId {
    FontId::new(px, FontFamily::Name("light".into()))
}
pub fn f_rog(px: f32) -> FontId {
    FontId::new(px, FontFamily::Name("rog".into()))
}
pub fn f_icon(px: f32) -> FontId {
    FontId::new(px, FontFamily::Name("icons".into()))
}

// ------------------------------------------------------------ nav glyphs

/// The 38 two-layer 24x24 sidebar glyph paths compiled into ArmouryCrate.dll.
/// Extracted once per AC version and cached in %APPDATA%\GearHub.
pub fn nav_paths() -> Option<Vec<String>> {
    let Some(root) = icons::ac_root() else {
        // AC uninstalled: use the copy saved by `assets::sync`
        let t = std::fs::read_to_string(crate::assets::nav_file()?).ok()?;
        let v: Vec<String> = t.lines().map(str::to_owned).collect();
        return (v.len() >= 34).then_some(v);
    };
    let ver = root.file_name()?.to_string_lossy().split('_').nth(1).unwrap_or("x").to_string();
    let cache = std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("GearHub").join(format!("acnav-{ver}.txt")));
    if let Some(t) = cache.as_ref().and_then(|c| std::fs::read_to_string(c).ok()) {
        let v: Vec<String> = t.lines().map(str::to_owned).collect();
        if v.len() >= 34 {
            return Some(v);
        }
    }
    let bytes = std::fs::read(root.join("ArmouryCrate.dll")).ok()?;
    let v = extract_nav_paths(&bytes)?;
    if let Some(c) = cache {
        if let Some(d) = c.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        let _ = std::fs::write(c, v.join("\n"));
    }
    Some(v)
}

fn is_path_str(s: &str) -> bool {
    s.len() >= 20 && s.starts_with('M') && s.ends_with(['Z', 'z']) && s.chars().all(|c| "MLHVCSQTAZmlhvcsqtaz0123456789.-, ".contains(c))
}

fn extract_nav_paths(b: &[u8]) -> Option<Vec<String>> {
    for off in 0..2 {
        let mut runs: Vec<String> = Vec::new();
        let mut cur = String::new();
        let mut i = off;
        while i + 1 < b.len() {
            let u = u16::from_le_bytes([b[i], b[i + 1]]);
            if (0x20..0x7f).contains(&u) {
                cur.push(u as u8 as char);
            } else {
                if cur.len() >= 12 {
                    runs.push(std::mem::take(&mut cur));
                }
                cur.clear();
            }
            i += 2;
        }
        if let Some(k) = runs.iter().position(|r| r == "ControlNarture") {
            let v: Vec<String> = runs[k..].iter().filter(|r| is_path_str(r)).take(38).cloned().collect();
            if v.len() >= 34 {
                return Some(v);
            }
        }
    }
    None
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Nav {
    Pano,
    Cihazlar,
    Aura,
    Senaryo,
    Makro,
    Oyun,
    Araclar,
    Icerik,
    Promosyon,
    Ozellik,
    Kullanici,
    Ayarlar,
}

/// (fill layers, outline layers) as indices into `nav_paths()`.
fn nav_layers(n: Nav) -> (&'static [usize], &'static [usize]) {
    match n {
        Nav::Pano => (&[0], &[1]),
        Nav::Cihazlar => (&[27], &[28]),
        Nav::Aura => (&[3], &[2]),
        Nav::Senaryo => (&[12], &[13]),
        Nav::Makro => (&[18], &[19]),
        Nav::Oyun => (&[14], &[15]),
        Nav::Araclar => (&[29, 30], &[31, 32, 33]),
        Nav::Icerik => (&[8], &[9]),
        Nav::Promosyon => (&[10], &[11]),
        Nav::Ozellik => (&[20], &[21]),
        Nav::Kullanici => (&[], &[22]),
        Nav::Ayarlar => (&[23], &[24]),
    }
}

fn hex(c: Color32) -> String {
    format!("#{:02X}{:02X}{:02X}", c.r(), c.g(), c.b())
}

fn rasterize_str(svg: &str, px: u32) -> Option<ColorImage> {
    use resvg::{tiny_skia, usvg};
    let tree = usvg::Tree::from_str(svg, &usvg::Options::default()).ok()?;
    let size = tree.size();
    let scale = px as f32 / size.width().max(size.height());
    let (w, h) = ((size.width() * scale).ceil() as u32, (size.height() * scale).ceil() as u32);
    let mut pix = tiny_skia::Pixmap::new(w.max(1), h.max(1))?;
    resvg::render(&tree, tiny_skia::Transform::from_scale(scale, scale), &mut pix.as_mut());
    Some(ColorImage::from_rgba_premultiplied([w as usize, h as usize], pix.data()))
}

// ------------------------------------------------------------ texture cache

pub struct Assets {
    nav: Option<Vec<String>>,
    tex: HashMap<String, Option<TextureHandle>>,
    /// Raster scale for crisp icons on HiDPI.
    pub ppp: f32,
}

impl Assets {
    pub fn new() -> Self {
        Assets { nav: nav_paths(), tex: HashMap::new(), ppp: 1.0 }
    }

    fn cached(&mut self, ctx: &egui::Context, key: String, make: impl FnOnce() -> Option<ColorImage>) -> Option<&TextureHandle> {
        if !self.tex.contains_key(&key) {
            let t = make().map(|img| ctx.load_texture(&key, img, TextureOptions::LINEAR));
            self.tex.insert(key.clone(), t);
        }
        self.tex.get(&key).and_then(|t| t.as_ref())
    }

    /// Two-tone AC sidebar glyph. `dim` = disabled look.
    pub fn nav_icon(&mut self, ctx: &egui::Context, n: Nav, dim: bool) -> Option<egui::TextureId> {
        let px = (24.0 * self.ppp.max(1.0) * 2.0) as u32;
        let paths = self.nav.clone()?;
        let (fills, outs) = nav_layers(n);
        let (fc, oc) = if dim { (Color32::from_rgb(0x24, 0x24, 0x24), DISABLED) } else { (Color32::from_rgb(0x2E, 0x2E, 0x2E), TEXT) };
        let key = format!("nav:{n:?}:{dim}:{px}");
        self.cached(ctx, key, || {
            let mut svg = String::from(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24">"#);
            for (layer, col) in [(fills, fc), (outs, oc)] {
                for &i in layer {
                    if let Some(d) = paths.get(i) {
                        svg.push_str(&format!(r#"<path fill="{}" fill-rule="evenodd" d="{d}"/>"#, hex(col)));
                    }
                }
            }
            svg.push_str("</svg>");
            rasterize_str(&svg, px)
        })
        .map(|t| t.id())
    }

    /// AC SVG icon (white `_n` variant), drawn tinted at draw time.
    pub fn svg(&mut self, ctx: &egui::Context, cat: &str, name: &str, logical_px: f32) -> Option<egui::TextureId> {
        let px = (logical_px * self.ppp.max(1.0) * 2.0) as u32;
        let key = format!("svg:{cat}:{name}:{px}");
        let (c, n) = (cat.to_owned(), name.to_owned());
        self.cached(ctx, key, move || icons::svg_path(&c, &n).and_then(|p| icons::rasterize(&p, px))).map(|t| t.id())
    }
}

pub fn paint_tex(p: &egui::Painter, id: egui::TextureId, r: Rect, tint: Color32) {
    p.image(id, r, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), tint);
}

// ------------------------------------------------------------ widgets

/// AC's 4-parallelogram red title marker followed by the title text.
pub fn stripe_title(ui: &mut egui::Ui, t: &str) {
    stripe_title_col(ui, t, ROG_RED);
}

pub fn stripe_title_col(ui: &mut egui::Ui, t: &str, col: Color32) {
    let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 28.0), Sense::hover());
    stripes_at(ui.painter(), Pos2::new(r.left(), r.center().y - 5.75), col);
    ui.painter().text(Pos2::new(r.left() + 42.0, r.center().y), Align2::LEFT_CENTER, t, f_semi(15.0), TEXT);
    ui.add_space(6.0);
}

pub fn stripes_at(p: &egui::Painter, at: Pos2, col: Color32) {
    // viewBox 0 0 32 11.5: M5 .5H0L11 12H16Z, +8, +16; leftmost faded (20th theme)
    for (i, dx) in [0.0f32, 8.0, 16.0].iter().enumerate() {
        let a = [0.35, 0.7, 1.0][i];
        let pts = vec![
            Pos2::new(at.x + dx + 5.0, at.y),
            Pos2::new(at.x + dx, at.y),
            Pos2::new(at.x + dx + 11.0, at.y + 11.5),
            Pos2::new(at.x + dx + 16.0, at.y + 11.5),
        ];
        p.add(Shape::convex_polygon(pts, col.gamma_multiply(a), Stroke::NONE));
    }
}

/// Rectangle with AC's cut top-right corner.
pub fn cut_rect(p: &egui::Painter, r: Rect, cut: f32, fill: Color32, stroke: Stroke) {
    let pts = vec![
        r.left_top(),
        Pos2::new(r.right() - cut, r.top()),
        Pos2::new(r.right(), r.top() + cut),
        r.right_bottom(),
        r.left_bottom(),
    ];
    p.add(Shape::convex_polygon(pts.clone(), fill, Stroke::NONE));
    if stroke.width > 0.0 {
        let mut closed = pts;
        closed.push(r.left_top());
        p.add(Shape::line(closed, stroke));
    }
}

/// Full-width setting card: title, grey description, control on the right.
pub fn card_row(ui: &mut egui::Ui, title: &str, desc: Option<&str>, right: impl FnOnce(&mut egui::Ui)) {
    let h = if desc.is_some() { 76.0 } else { 56.0 };
    let w = ui.available_width();
    let (r, _) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
    cut_rect(ui.painter(), r, 14.0, CARD, Stroke::NONE);
    let ty = if desc.is_some() { r.top() + 26.0 } else { r.center().y };
    ui.painter().text(Pos2::new(r.left() + 36.0, ty), Align2::LEFT_CENTER, title, f_semi(15.0), TEXT);
    if let Some(d) = desc {
        let g = ui.painter().layout(d.to_owned(), f_reg(12.5), DESC, (w * 0.62).max(200.0));
        ui.painter().galley(Pos2::new(r.left() + 36.0, r.top() + 40.0), g, DESC);
    }
    let ctl = Rect::from_min_max(Pos2::new(r.left() + w * 0.55, r.top()), Pos2::new(r.right() - 36.0, r.bottom()));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(ctl).layout(egui::Layout::right_to_left(egui::Align::Center)));
    right(&mut child);
    ui.add_space(12.0);
}

/// AC ON/OFF switch (52x20).
pub fn ac_toggle(ui: &mut egui::Ui, on: &mut bool, enabled: bool) -> bool {
    let (r, resp) = ui.allocate_exact_size(Vec2::new(54.0, 22.0), if enabled { Sense::click() } else { Sense::hover() });
    let p = ui.painter();
    let c = if enabled { TEXT } else { DISABLED };
    p.rect_stroke(r, CornerRadius::same(2), Stroke::new(1.5, c), egui::StrokeKind::Inside);
    let k = 14.0;
    if *on {
        let kr = Rect::from_min_size(Pos2::new(r.right() - k - 4.0, r.top() + 4.0), Vec2::splat(k));
        p.rect_filled(kr, 1.0, c);
        p.text(Pos2::new(r.left() + 15.0, r.center().y), Align2::CENTER_CENTER, "ON", f_semi(11.0), c);
    } else {
        let kr = Rect::from_min_size(Pos2::new(r.left() + 4.0, r.top() + 4.0), Vec2::splat(k));
        p.rect_filled(kr, 1.0, c);
        p.text(Pos2::new(r.right() - 17.0, r.center().y), Align2::CENTER_CENTER, "OFF", f_semi(11.0), c);
    }
    if enabled && resp.clicked() {
        *on = !*on;
        return true;
    }
    false
}

/// Outlined AC button.
pub fn ac_button(ui: &mut egui::Ui, text: &str, enabled: bool) -> bool {
    let g = ui.painter().layout_no_wrap(text.to_owned(), f_reg(14.0), TEXT);
    let size = Vec2::new((g.size().x + 40.0).max(130.0), 32.0);
    let (r, resp) = ui.allocate_exact_size(size, if enabled { Sense::click() } else { Sense::hover() });
    let p = ui.painter();
    let fill = if enabled && resp.is_pointer_button_down_on() {
        Color32::from_rgb(0x2B, 0x2B, 0x2B)
    } else if enabled && resp.hovered() {
        Color32::from_rgb(0x22, 0x22, 0x22)
    } else {
        Color32::TRANSPARENT
    };
    p.rect_filled(r, 2.0, fill);
    p.rect_stroke(r, 2.0, Stroke::new(1.0, if enabled { BORDER } else { DISABLED }), egui::StrokeKind::Inside);
    p.text(r.center(), Align2::CENTER_CENTER, text, f_reg(14.0), if enabled { TEXT } else { DISABLED });
    enabled && resp.clicked()
}

/// AC dropdown (outlined box with a filled chevron). Returns the new index.
pub fn ac_combo(ui: &mut egui::Ui, id: &str, width: f32, opts: &[&str], sel: usize, enabled: bool) -> Option<usize> {
    let mut out = None;
    let cur = opts.get(sel).copied().unwrap_or("---");
    let (r, resp) = ui.allocate_exact_size(Vec2::new(width, 34.0), if enabled { Sense::click() } else { Sense::hover() });
    let p = ui.painter();
    let c = if enabled { TEXT } else { DISABLED };
    p.rect_filled(r, 2.0, CONTENT_BG);
    p.rect_stroke(r, 2.0, Stroke::new(1.0, if enabled { Color32::from_rgb(0xCB, 0xCB, 0xCB) } else { DISABLED }), egui::StrokeKind::Inside);
    p.text(Pos2::new(r.left() + 12.0, r.center().y), Align2::LEFT_CENTER, cur, f_reg(14.0), c);
    let cx = Pos2::new(r.right() - 18.0, r.center().y);
    p.add(Shape::convex_polygon(vec![cx + Vec2::new(-5.0, -2.5), cx + Vec2::new(5.0, -2.5), cx + Vec2::new(0.0, 3.0)], c, Stroke::NONE));
    let pid = ui.make_persistent_id(("ac_combo", id));
    if enabled && resp.clicked() {
        egui::Popup::toggle_id(ui.ctx(), pid);
    }
    egui::Popup::from_response(&resp)
        .id(pid)
        .open_memory(None)
        .width(width)
        .frame(egui::Frame::new().fill(Color32::from_rgb(0x2B, 0x2B, 0x2B)).inner_margin(egui::Margin::same(4)))
        .show(|ui| {
            // long lists (key codes) scroll instead of running off the window
            egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
                for (i, o) in opts.iter().enumerate() {
                    let (ir, iresp) = ui.allocate_exact_size(Vec2::new(width - 8.0, 32.0), Sense::click());
                    if i == sel || iresp.hovered() {
                        ui.painter().rect_filled(ir, 4.0, if iresp.hovered() { Color32::from_rgb(0x3A, 0x3A, 0x3A) } else { CARD });
                    }
                    ui.painter().text(Pos2::new(ir.left() + 10.0, ir.center().y), Align2::LEFT_CENTER, *o, f_reg(14.0), TEXT);
                    if iresp.clicked() {
                        out = Some(i);
                        egui::Popup::close_id(ui.ctx(), pid);
                    }
                }
            });
        });
    out
}

/// Device-page tab strip: 184 px tabs, red underline + dark-red glow.
/// `gold` = the gold style used on Aura / Ayarlar / Oyun Kitaplığı.
pub fn tab_strip(ui: &mut egui::Ui, labels: &[&str], sel: &mut usize, gold: bool) {
    tab_strip_accent(ui, labels, sel, gold, if gold { GOLD } else { ROG_RED });
}

pub fn tab_strip_accent(ui: &mut egui::Ui, labels: &[&str], sel: &mut usize, gold: bool, accent: Color32) {
    let tw = if gold { 196.0 } else { 184.0 };
    let w = ui.available_width();
    let (r, _) = ui.allocate_exact_size(Vec2::new(w, 48.0), Sense::hover());
    ui.painter().line_segment([r.left_bottom(), r.right_bottom()], Stroke::new(1.0, Color32::from_rgb(0x3A, 0x3A, 0x3A)));
    // Overflow like AC: when the tabs do not fit, the last visible slot shows the
    // selected hidden tab (if any) and a "•••" button lists the hidden ones.
    let fit = ((w - 70.0) / tw).floor().max(1.0) as usize;
    let overflow = labels.len() > fit;
    let mut slots: Vec<usize> = (0..labels.len().min(fit)).collect();
    if overflow && *sel >= fit {
        if let Some(last) = slots.last_mut() {
            *last = *sel;
        }
    }
    if overflow {
        let br = Rect::from_center_size(Pos2::new(r.left() + slots.len() as f32 * tw + 30.0, r.center().y), Vec2::new(44.0, 34.0));
        let bresp = ui.interact(br, ui.scope_id().with("acstrip_more"), Sense::click());
        ui.painter().text(br.center(), Align2::CENTER_CENTER, "•••", f_reg(14.0), if bresp.hovered() { TEXT } else { TEXT2 });
        let pid = ui.make_persistent_id("acstrip_more_pop");
        if bresp.clicked() {
            egui::Popup::toggle_id(ui.ctx(), pid);
        }
        egui::Popup::from_response(&bresp)
            .id(pid)
            .open_memory(None)
            .width(220.0)
            .frame(egui::Frame::new().fill(Color32::from_rgb(0x2B, 0x2B, 0x2B)).inner_margin(egui::Margin::same(4)))
            .show(|ui| {
                for (i, l) in labels.iter().enumerate() {
                    if slots.contains(&i) {
                        continue;
                    }
                    let (ir, iresp) = ui.allocate_exact_size(Vec2::new(212.0, 32.0), Sense::click());
                    if iresp.hovered() {
                        ui.painter().rect_filled(ir, 4.0, Color32::from_rgb(0x3A, 0x3A, 0x3A));
                    }
                    ui.painter().text(Pos2::new(ir.left() + 10.0, ir.center().y), Align2::LEFT_CENTER, *l, f_reg(14.0), TEXT);
                    if iresp.clicked() {
                        *sel = i;
                        egui::Popup::close_id(ui.ctx(), pid);
                    }
                }
            });
    }
    for (slot, &i) in slots.iter().enumerate() {
        let l = &labels[i];
        let tr = Rect::from_min_size(Pos2::new(r.left() + slot as f32 * tw, r.top()), Vec2::new(tw, r.height()));
        let resp = ui.interact(tr, ui.scope_id().with(("acstrip", i, *l)), Sense::click());
        let p = ui.painter();
        if *sel == i {
            let mut mesh = Mesh::default();
            let top = accent.gamma_multiply(0.0);
            let bot = if gold {
                Color32::from_rgba_unmultiplied(0x41, 0x3B, 0x2B, 200)
            } else if accent == ROG_RED {
                Color32::from_rgba_unmultiplied(0x50, 0x10, 0x14, 200)
            } else {
                Color32::from_rgba_unmultiplied(accent.r() / 4, accent.g() / 4, accent.b() / 4, 200)
            };
            mesh.colored_vertex(tr.left_top(), top);
            mesh.colored_vertex(tr.right_top(), top);
            mesh.colored_vertex(tr.right_bottom(), bot);
            mesh.colored_vertex(tr.left_bottom(), bot);
            mesh.add_triangle(0, 1, 2);
            mesh.add_triangle(0, 2, 3);
            p.add(Shape::mesh(mesh));
            p.rect_filled(Rect::from_min_size(Pos2::new(tr.left(), tr.bottom() - 3.0), Vec2::new(tw, 3.0)), 0.0, accent);
        } else if resp.hovered() {
            p.rect_filled(tr, 0.0, Color32::from_rgb(0x1A, 0x1A, 0x1A));
        }
        let font = if gold { f_semi(15.0) } else { f_reg(15.0) };
        p.text(tr.center(), Align2::CENTER_CENTER, *l, font, if *sel == i { TEXT } else { TEXT2 });
        if resp.clicked() {
            *sel = i;
        }
    }
    ui.add_space(18.0);
}

/// Segmented sub-tabs (selected = white pill with black text).
pub fn segmented(ui: &mut egui::Ui, labels: &[&str], sel: &mut usize) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        for (i, l) in labels.iter().enumerate() {
            let g = ui.painter().layout_no_wrap(l.to_string(), f_reg(14.0), TEXT);
            let (r, resp) = ui.allocate_exact_size(Vec2::new(g.size().x + 36.0, 32.0), Sense::click());
            let p = ui.painter();
            p.rect_stroke(r, 0.0, Stroke::new(1.0, Color32::from_rgb(0x80, 0x80, 0x80)), egui::StrokeKind::Inside);
            if *sel == i {
                p.rect_filled(r.shrink(3.0), 2.0, TEXT);
            }
            p.text(r.center(), Align2::CENTER_CENTER, *l, f_reg(14.0), if *sel == i { Color32::BLACK } else { TEXT });
            if resp.clicked() {
                *sel = i;
            }
        }
    });
    ui.add_space(16.0);
}

/// Underlined sub-tabs (Ekolayzer | Optimize edildi | ...).
pub fn underline_tabs(ui: &mut egui::Ui, labels: &[&str], sel: &mut usize) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 26.0;
        for (i, l) in labels.iter().enumerate() {
            let g = ui.painter().layout_no_wrap(l.to_string(), f_reg(14.0), TEXT);
            let (r, resp) = ui.allocate_exact_size(Vec2::new(g.size().x, 30.0), Sense::click());
            let p = ui.painter();
            p.text(Pos2::new(r.left(), r.center().y), Align2::LEFT_CENTER, *l, f_reg(14.0), if *sel == i { TEXT } else { TEXT2 });
            if *sel == i {
                p.rect_filled(Rect::from_min_size(Pos2::new(r.left(), r.bottom() - 3.0), Vec2::new(r.width(), 3.0)), 0.0, ROG_RED);
            }
            if resp.clicked() {
                *sel = i;
            }
        }
    });
    ui.add_space(10.0);
}

/// Stepped slider with labelled stops ("Yavaş Normal Hızlı", "0% … 100%").
/// Returns the new index when the user picks a stop.
pub fn step_slider(ui: &mut egui::Ui, id: &str, stops: &[&str], sel: usize, width: f32, gold: bool, enabled: bool) -> Option<usize> {
    let (r, resp) = ui.allocate_exact_size(Vec2::new(width, 44.0), if enabled { Sense::click_and_drag() } else { Sense::hover() });
    let _ = id;
    let p = ui.painter();
    let n = stops.len().max(2);
    let y = r.top() + 12.0;
    let x0 = r.left() + 10.0;
    let x1 = r.right() - 10.0;
    let xs = |i: usize| x0 + (x1 - x0) * i as f32 / (n - 1) as f32;
    p.line_segment([Pos2::new(x0, y), Pos2::new(x1, y)], Stroke::new(2.0, TRACK));
    let sx = xs(sel.min(n - 1));
    let a = if gold { GOLD } else { Color32::from_rgb(0xFF, 0x1A, 0x2A) };
    if enabled {
        gradient_line(p, Pos2::new(x0, y), Pos2::new(sx, y), 2.0, a, CREAM);
    }
    for i in 0..n {
        p.circle_filled(Pos2::new(xs(i), y - 8.0), 1.5, TEXT2);
        if let Some(l) = stops.get(i) {
            p.text(Pos2::new(xs(i), r.bottom() - 6.0), Align2::CENTER_BOTTOM, *l, f_reg(12.0), if enabled { TEXT2 } else { DISABLED });
        }
    }
    p.circle_filled(Pos2::new(sx, y), 7.0, if enabled { TEXT } else { DISABLED });
    if enabled && (resp.clicked() || resp.dragged()) {
        if let Some(pos) = resp.interact_pointer_pos() {
            let t = ((pos.x - x0) / (x1 - x0)).clamp(0.0, 1.0);
            let i = (t * (n - 1) as f32).round() as usize;
            if i != sel {
                return Some(i);
            }
        }
    }
    None
}

pub fn gradient_line(p: &egui::Painter, a: Pos2, b: Pos2, w: f32, ca: Color32, cb: Color32) {
    if (b.x - a.x).abs() < 0.5 {
        return;
    }
    let r = Rect::from_min_max(Pos2::new(a.x, a.y - w / 2.0), Pos2::new(b.x, b.y + w / 2.0));
    let mut mesh = Mesh::default();
    mesh.colored_vertex(r.left_top(), ca);
    mesh.colored_vertex(r.right_top(), cb);
    mesh.colored_vertex(r.right_bottom(), cb);
    mesh.colored_vertex(r.left_bottom(), ca);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    p.add(Shape::mesh(mesh));
}

/// The wifi hexagon badge AC draws on wireless device pictures.
pub fn wifi_badge(p: &egui::Painter, c: Pos2) {
    let r = 13.0;
    let pts: Vec<Pos2> = (0..6).map(|i| {
        let a = std::f32::consts::PI / 3.0 * i as f32 + std::f32::consts::PI / 6.0;
        c + Vec2::new(a.cos() * r, a.sin() * r)
    }).collect();
    p.add(Shape::convex_polygon(pts, Color32::BLACK, Stroke::new(1.3, TEXT)));
    let base = c + Vec2::new(0.0, 4.0);
    for (i, rad) in [4.0f32, 7.0].iter().enumerate() {
        let _ = i;
        let arc: Vec<Pos2> = (0..=10).map(|k| {
            let a = -std::f32::consts::PI * (0.25 + 0.5 * k as f32 / 10.0);
            base + Vec2::new(a.cos() * rad, a.sin() * rad)
        }).collect();
        p.add(Shape::line(arc, Stroke::new(1.4, TEXT)));
    }
    p.circle_filled(base, 1.4, TEXT);
}

/// AC-style effect icon grid. `effects` = (label, icon base name without
/// "ac_aura_" prefix). Returns the clicked index.
pub fn effect_grid(ui: &mut egui::Ui, a: &mut Assets, effects: &[(&str, &str)], sel: Option<usize>, cols: usize, accent: Color32, enabled: bool) -> Option<usize> {
    let mut out = None;
    let (cw, rh) = (120.0, 118.0);
    let rows = effects.len().div_ceil(cols);
    let (r, _) = ui.allocate_exact_size(Vec2::new(cw * cols as f32, rh * rows as f32), Sense::hover());
    for (i, (label, icon)) in effects.iter().enumerate() {
        let cell = Rect::from_min_size(r.min + Vec2::new((i % cols) as f32 * cw, (i / cols) as f32 * rh), Vec2::new(cw, rh));
        let resp = ui.interact(cell, ui.scope_id().with(("fx", i)), if enabled { Sense::click() } else { Sense::hover() });
        let selected = sel == Some(i);
        let col = if !enabled {
            DISABLED
        } else if selected {
            accent
        } else if resp.hovered() {
            Color32::WHITE
        } else {
            TEXT2
        };
        let ir = Rect::from_center_size(Pos2::new(cell.center().x, cell.top() + 34.0), Vec2::splat(56.0));
        if let Some(t) = a.svg(ui.ctx(), "03_Aura Lighting icon", &format!("ac_aura_{icon}"), 56.0) {
            paint_tex(ui.painter(), t, ir, col);
        } else {
            ui.painter().rect_stroke(ir.shrink(8.0), 2.0, Stroke::new(1.0, col), egui::StrokeKind::Inside);
        }
        let g = ui.painter().layout(label.to_string(), f_reg(13.0), col, cw - 8.0);
        let gx = cell.center().x - g.size().x / 2.0;
        ui.painter().galley(Pos2::new(gx, cell.top() + 70.0), g, col);
        if resp.clicked() {
            out = Some(i);
        }
    }
    out
}

/// Bordered right-hand settings panel (effect options).
pub fn side_panel(ui: &mut egui::Ui, title: &str, width: f32, body: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .stroke(Stroke::new(1.0, BORDER))
        .inner_margin(egui::Margin::symmetric(22, 18))
        .show(ui, |ui| {
            // Frame inherits the parent's (horizontal) layout; force a column.
            ui.vertical(|ui| {
                ui.set_width(width - 44.0);
                ui.set_min_height(420.0);
                ui.label(egui::RichText::new(title).font(f_semi(17.0)).color(TEXT));
                ui.add_space(8.0);
                let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
                ui.painter().line_segment([r.left_center(), r.right_center()], Stroke::new(1.0, DIVIDER));
                ui.add_space(14.0);
                body(ui);
            });
        });
}

pub fn label(ui: &mut egui::Ui, t: &str, font: FontId, col: Color32) {
    ui.label(egui::RichText::new(t).font(font).color(col));
}

pub fn wrap_text(ui: &mut egui::Ui, t: &str, px: f32, col: Color32, width: f32) {
    let g = ui.painter().layout(t.to_owned(), f_reg(px), col, width);
    let (r, _) = ui.allocate_exact_size(g.size(), Sense::hover());
    ui.painter().galley(r.min, g, col);
}

// ------------------------------------------------------------ AC device web-view assets

/// Armoury Crate's per-device pages are web apps in
/// `C:\Program Files (x86)\ASUS\ArmouryDevice\View\<device key>\resources`
/// with content-hashed file names (`p711_pic-ecad2.svg`). Find one by prefix.
pub fn device_view_file(device_key: &str, prefix: &str) -> Option<PathBuf> {
    let dir = crate::assets::view_resources(device_key);
    std::fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).find(|p| {
        p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with(&format!("{prefix}-")) || n == prefix)
    })
}

impl Assets {
    /// Any SVG file on disk, rasterised so its longer side is `logical_px`.
    pub fn svg_file(&mut self, ctx: &egui::Context, path: &std::path::Path, logical_px: f32) -> Option<(egui::TextureId, Vec2)> {
        let px = (logical_px * self.ppp.max(1.0) * 2.0) as u32;
        let key = format!("file:{}:{px}", path.display());
        let p = path.to_path_buf();
        self.cached(ctx, key, move || icons::rasterize(&p, px)).map(|t| (t.id(), t.size_vec2()))
    }

    /// SVG as a white mask (tint with the paint colour).
    pub fn svg_file_mask(&mut self, ctx: &egui::Context, path: &std::path::Path, logical_px: f32) -> Option<(egui::TextureId, Vec2)> {
        let px = (logical_px * self.ppp.max(1.0) * 2.0) as u32;
        let key = format!("mask:{}:{px}", path.display());
        let p = path.to_path_buf();
        self.cached(ctx, key, move || icons::rasterize_mask(&p, px)).map(|t| (t.id(), t.size_vec2()))
    }
}

/// AC device-page button slot: dark box, light border, notched top-right corner.
pub fn button_slot(ui: &mut egui::Ui, r: Rect, text: &str, selected: bool, enabled: bool, accent: Color32) -> egui::Response {
    let resp = ui.interact(r, ui.scope_id().with(("slot", text)), if enabled { Sense::click() } else { Sense::hover() });
    let p = ui.painter();
    let border = if !enabled {
        Color32::from_rgb(0x55, 0x55, 0x55)
    } else if selected {
        accent
    } else if resp.hovered() {
        Color32::WHITE
    } else {
        Color32::from_rgb(0xC8, 0xC8, 0xC8)
    };
    let fill = if selected { accent.gamma_multiply(0.22) } else { Color32::from_rgb(0x08, 0x08, 0x08) };
    p.rect_filled(r, 0.0, fill);
    p.rect_stroke(r, 0.0, Stroke::new(1.0, border), egui::StrokeKind::Inside);
    let n = 9.0;
    p.add(Shape::convex_polygon(vec![r.right_top() + Vec2::new(-n, 0.0), r.right_top(), r.right_top() + Vec2::new(0.0, n)], border, Stroke::NONE));
    p.text(r.center(), Align2::CENTER_CENTER, text, f_reg(14.0), if enabled { TEXT } else { Color32::from_rgb(0x80, 0x80, 0x80) });
    resp
}

/// Hatched, corner-marked panel used on AC device pages.
pub fn hatched_panel(p: &egui::Painter, r: Rect) {
    p.rect_filled(r, 0.0, Color32::from_rgba_unmultiplied(0x10, 0x10, 0x10, 200));
    let clip = p.with_clip_rect(r);
    let step = 7.0;
    let mut x = r.left() - r.height();
    while x < r.right() {
        clip.line_segment([Pos2::new(x, r.bottom()), Pos2::new(x + r.height(), r.top())], Stroke::new(1.0, Color32::from_rgb(0x1E, 0x1E, 0x1E)));
        x += step;
    }
    p.rect_stroke(r, 0.0, Stroke::new(1.0, Color32::from_rgb(0x3A, 0x3A, 0x3A)), egui::StrokeKind::Inside);
    let c = 10.0;
    let s = Stroke::new(1.5, Color32::from_rgb(0xC8, 0xC8, 0xC8));
    p.line_segment([r.left_bottom(), r.left_bottom() + Vec2::new(c, 0.0)], s);
    p.line_segment([r.left_bottom(), r.left_bottom() - Vec2::new(0.0, c)], s);
}

pub const DEVICE_TEAL: Color32 = Color32::from_rgb(0x1E, 0xB4, 0xD2);

// ------------------------------------------------------------ AC device-page controls (round 2)

impl Assets {
    /// PNG/JPG (or the middle frame of a GIF) from disk, scaled to `max_w` px wide.
    pub fn bitmap_file(&mut self, ctx: &egui::Context, path: &std::path::Path, max_w: u32, gray: bool) -> Option<(egui::TextureId, Vec2)> {
        let key = format!("bmp:{}:{max_w}:{gray}", path.display());
        let p = path.to_path_buf();
        self.cached(ctx, key, move || {
            let img: image::DynamicImage = if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("gif")) {
                use image::AnimationDecoder;
                let f = std::io::BufReader::new(std::fs::File::open(&p).ok()?);
                let dec = image::codecs::gif::GifDecoder::new(f).ok()?;
                let frames: Vec<image::Frame> = dec.into_frames().take(120).filter_map(Result::ok).collect();
                let fr = frames.get(frames.len() * 2 / 3).or(frames.first())?;
                image::DynamicImage::ImageRgba8(fr.buffer().clone())
            } else {
                image::open(&p).ok()?
            };
            let img = if img.width() > max_w { img.resize(max_w, u32::MAX, image::imageops::FilterType::Triangle) } else { img };
            let img = if gray { image::DynamicImage::ImageLumaA8(img.to_luma_alpha8()).to_rgba8() } else { img.to_rgba8() };
            Some(ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw()))
        })
        .map(|t| (t.id(), t.size_vec2()))
    }
}

/// Paint a texture fitted (contain) into `r`.
pub fn paint_fit(p: &egui::Painter, id: egui::TextureId, size: Vec2, r: Rect, tint: Color32) {
    let k = (r.width() / size.x).min(r.height() / size.y);
    paint_tex(p, id, Rect::from_center_size(r.center(), size * k), tint);
}

/// AC device-page stepped slider: hollow circles on a line, selected = ring + white dot.
/// `unit` is drawn above the right end ("Hz", "Dakika").
pub fn dot_slider(ui: &mut egui::Ui, id: &str, labels: &[&str], sel: usize, width: f32, unit: Option<&str>, ticks: bool) -> Option<usize> {
    let h = if unit.is_some() { 82.0 } else { 56.0 };
    let (r, _) = ui.allocate_exact_size(Vec2::new(width, h), Sense::hover());
    let p = ui.painter().clone();
    let y = r.top() + if unit.is_some() { 40.0 } else { 14.0 };
    let n = labels.len().max(2);
    let (x0, x1) = (r.left() + 12.0, r.right() - 12.0);
    let xs = |i: usize| x0 + (x1 - x0) * i as f32 / (n - 1) as f32;
    if let Some(u) = unit {
        p.text(Pos2::new(x1, r.top() + 6.0), Align2::CENTER_TOP, u, f_reg(14.0), TEXT2);
    }
    p.line_segment([Pos2::new(x0, y), Pos2::new(x1, y)], Stroke::new(2.0, Color32::from_rgb(0xBF, 0xBF, 0xBF)));
    let mut out = None;
    for (i, l) in labels.iter().enumerate() {
        let c = Pos2::new(xs(i), y);
        let resp = ui.interact(Rect::from_center_size(c, Vec2::splat(24.0)), ui.scope_id().with((id, i)), Sense::click());
        p.circle_filled(c, 9.0, CONTENT_BG);
        p.circle_stroke(c, 9.0, Stroke::new(1.5, if resp.hovered() { Color32::WHITE } else { Color32::from_rgb(0xBF, 0xBF, 0xBF) }));
        if i == sel {
            p.circle_stroke(c, 9.0, Stroke::new(2.0, Color32::WHITE));
            p.circle_filled(c, 6.0, Color32::WHITE);
        }
        if ticks {
            p.line_segment([c + Vec2::new(0.0, 14.0), c + Vec2::new(0.0, 19.0)], Stroke::new(1.0, TEXT2));
        }
        let ly = c.y + if ticks { 30.0 } else { 23.0 };
        p.text(Pos2::new(c.x, ly), Align2::CENTER_CENTER, *l, if ticks { f_semi(12.5) } else { f_reg(12.5) }, TEXT2);
        if resp.clicked() && i != sel {
            out = Some(i);
        }
    }
    out
}

/// AC battery glyph (outlined cell with bars) followed by a bold percentage.
pub fn ac_battery(ui: &mut egui::Ui, pct: Option<u8>, charging: bool, bars: usize) {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(Vec2::new(78.0, 38.0), Sense::hover());
        let body = Rect::from_min_size(r.min + Vec2::new(0.0, 3.0), Vec2::new(70.0, 32.0));
        let p = ui.painter();
        p.rect_stroke(body, 2.0, Stroke::new(2.0, TEXT), egui::StrokeKind::Inside);
        p.rect_filled(Rect::from_min_size(Pos2::new(body.right() + 1.0, body.center().y - 6.0), Vec2::new(5.0, 12.0)), 1.0, TEXT);
        let lit = pct.map_or(0, |v| ((v as f32 / 100.0) * bars as f32).ceil() as usize).min(bars);
        let inner = body.shrink(5.0);
        let bw = inner.width() / bars as f32;
        for i in 0..lit {
            p.rect_filled(Rect::from_min_size(Pos2::new(inner.left() + i as f32 * bw + 1.0, inner.top()), Vec2::new(bw - 3.0, inner.height())), 0.0, TEXT);
        }
        ui.add_space(10.0);
        let t = pct.map_or("—".to_string(), |v| format!("{v}%"));
        ui.label(egui::RichText::new(t).font(f_bold(20.0)).color(TEXT));
        if charging {
            ui.label(egui::RichText::new("şarj oluyor").font(f_reg(12.0)).color(TEXT2));
        }
    });
}

/// Continuous AC slider with a red→pink fill and the flat pointed thumb.
pub fn red_slider(ui: &mut egui::Ui, id: &str, value: &mut f32, width: f32, enabled: bool) -> bool {
    let (r, resp) = ui.allocate_exact_size(Vec2::new(width, 24.0), if enabled { Sense::click_and_drag() } else { Sense::hover() });
    let _ = id;
    let p = ui.painter();
    let y = r.center().y;
    p.line_segment([Pos2::new(r.left(), y), Pos2::new(r.right(), y)], Stroke::new(3.0, Color32::from_rgb(0x55, 0x55, 0x55)));
    let x = r.left() + r.width() * value.clamp(0.0, 1.0);
    if enabled && *value > 0.0 {
        gradient_line(p, Pos2::new(r.left(), y), Pos2::new(x, y), 3.0, Color32::from_rgb(0xD0, 0x10, 0x20), Color32::from_rgb(0xF0, 0xC8, 0xC8));
    }
    let c = if enabled { Color32::WHITE } else { Color32::from_rgb(0x70, 0x70, 0x70) };
    p.add(Shape::convex_polygon(
        vec![Pos2::new(x - 5.0, y - 3.0), Pos2::new(x, y - 8.0), Pos2::new(x + 5.0, y - 3.0), Pos2::new(x + 5.0, y + 7.0), Pos2::new(x - 5.0, y + 7.0)],
        c,
        Stroke::NONE,
    ));
    if enabled && (resp.dragged() || resp.clicked()) {
        if let Some(pos) = resp.interact_pointer_pos() {
            *value = ((pos.x - r.left()) / r.width()).clamp(0.0, 1.0);
            return true;
        }
    }
    false
}

/// AC square checkbox (white border; checked = white fill + dark tick).
pub fn ac_check(ui: &mut egui::Ui, text: &str, on: &mut bool, bold: bool) -> bool {
    let g = ui.painter().layout_no_wrap(text.to_owned(), if bold { f_semi(14.0) } else { f_reg(15.0) }, TEXT);
    let (r, resp) = ui.allocate_exact_size(Vec2::new(30.0 + g.size().x, 26.0), Sense::click());
    let b = Rect::from_min_size(Pos2::new(r.left(), r.center().y - 10.0), Vec2::splat(20.0));
    let p = ui.painter();
    if *on {
        p.rect_filled(b, 3.0, TEXT);
        p.add(Shape::line(vec![b.left_center() + Vec2::new(4.5, 0.5), b.center_bottom() + Vec2::new(-1.5, -5.0), b.right_top() + Vec2::new(-4.0, 5.0)], Stroke::new(1.8, Color32::BLACK)));
    } else {
        p.rect_stroke(b, 3.0, Stroke::new(1.5, TEXT), egui::StrokeKind::Inside);
    }
    p.galley(Pos2::new(r.left() + 30.0, r.center().y - g.size().y / 2.0), g, TEXT);
    if resp.clicked() {
        *on = !*on;
        return true;
    }
    false
}

/// AC radio button with label.
pub fn ac_radio(ui: &mut egui::Ui, text: &str, on: bool, bold: bool, enabled: bool) -> bool {
    let col = if enabled { TEXT } else { DISABLED };
    let g = ui.painter().layout_no_wrap(text.to_owned(), if bold { f_semi(15.0) } else { f_reg(15.0) }, col);
    let (r, resp) = ui.allocate_exact_size(Vec2::new(34.0 + g.size().x, 28.0), if enabled { Sense::click() } else { Sense::hover() });
    let c = Pos2::new(r.left() + 11.0, r.center().y);
    let p = ui.painter();
    p.circle_stroke(c, 10.0, Stroke::new(1.5, col));
    if on {
        p.circle_filled(c, 6.0, col);
    }
    p.galley(Pos2::new(r.left() + 34.0, r.center().y - g.size().y / 2.0), g, col);
    enabled && resp.clicked()
}

/// Small red circled glyph ("?" or "i") used next to AC section titles.
pub fn red_badge(p: &egui::Painter, c: Pos2, glyph: &str) {
    p.circle_stroke(c, 8.5, Stroke::new(1.4, Color32::from_rgb(0xE0, 0x1E, 0x4A)));
    p.text(c, Align2::CENTER_CENTER, glyph, f_bold(11.0), Color32::from_rgb(0xE0, 0x1E, 0x4A));
}

/// AC list card (dark, cut corner, light bottom edge).
pub fn list_card(ui: &mut egui::Ui, r: Rect, text: &str, selected: bool, current: bool) -> egui::Response {
    let resp = ui.interact(r, ui.scope_id().with(("lcard", text)), Sense::click());
    let p = ui.painter();
    let fill = if selected { Color32::from_rgb(0x3A, 0x14, 0x18) } else if resp.hovered() { Color32::from_rgb(0x2E, 0x2E, 0x2E) } else { Color32::from_rgb(0x26, 0x26, 0x26) };
    cut_rect(p, r, 10.0, fill, Stroke::NONE);
    p.line_segment([r.left_bottom(), r.right_bottom() - Vec2::new(0.0, 0.0)], Stroke::new(1.0, Color32::from_rgb(0x70, 0x70, 0x70)));
    let tx = if current {
        let c = Pos2::new(r.left() + 16.0, r.center().y);
        for dx in [0.0, 5.0] {
            p.add(Shape::line(vec![c + Vec2::new(dx - 2.0, -4.0), c + Vec2::new(dx + 2.0, 0.0), c + Vec2::new(dx - 2.0, 4.0)], Stroke::new(1.5, ROG_RED)));
        }
        r.left() + 58.0
    } else {
        r.left() + 34.0
    };
    p.text(Pos2::new(tx, r.center().y), Align2::LEFT_CENTER, text, f_reg(15.0), TEXT);
    resp
}

/// Bordered empty-state panel with centred text.
pub fn message_panel(p: &egui::Painter, r: Rect, text: &str) {
    p.rect_stroke(r, 4.0, Stroke::new(1.0, Color32::from_rgb(0xE0, 0xE0, 0xE0)), egui::StrokeKind::Inside);
    let g = p.layout(text.to_owned(), f_reg(15.0), TEXT, r.width() - 80.0);
    p.galley(r.center() - g.size() / 2.0, g, TEXT);
}
