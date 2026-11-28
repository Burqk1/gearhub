//! GearHub window (egui) + tray, styled after Armoury Crate's layout:
//! grey sidebar with gold section headers, black content area, device photo
//! grid, device pages with red-underlined tabs and clipped-corner setting rows.
//! Root window modes: Hidden (tray), Flyout (battery panel), Full.

use crate::aio::PumpMode;
use crate::config::{self, Config, FanProfile};
use crate::images;
use crate::worker::{self, Battery, Cmd, Shared, Snapshot};
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontId, Layout, Margin, Mesh, Pos2, Rect, RichText, Sense, Shape,
    Stroke, TextureHandle, Vec2, ViewportCommand, WindowLevel,
};
use std::collections::HashMap;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Mutex;
use std::thread;
use tray_icon::menu::{Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

// ---- Armoury Crate-like palette ----
const MAIN_BG: Color32 = Color32::from_rgb(13, 13, 13);
const SIDE_BG: Color32 = Color32::from_rgb(32, 32, 32);
const GOLD: Color32 = Color32::from_rgb(227, 176, 75);
const RED: Color32 = Color32::from_rgb(228, 0, 58);
const ROW_BG: Color32 = Color32::from_rgb(28, 28, 28);
const ROW_LINE: Color32 = Color32::from_rgb(48, 48, 48);
const TXT: Color32 = Color32::from_rgb(235, 235, 235);
const DIM: Color32 = Color32::from_rgb(150, 150, 150);
const GOOD: Color32 = Color32::from_rgb(76, 200, 120);
const WARN: Color32 = Color32::from_rgb(255, 168, 38);
const BAD: Color32 = Color32::from_rgb(240, 64, 64);
const COOL: Color32 = Color32::from_rgb(64, 156, 255);

const FLYOUT_W: f32 = 364.0;
const FLYOUT_H: f32 = 560.0;

#[derive(PartialEq, Eq, Clone, Copy)]
enum Page {
    Dashboard,
    Devices,
    Device(Dev),
    Settings,
}

#[derive(PartialEq, Eq, Clone, Copy, Hash)]
enum Dev {
    Gpu,
    Cooler,
    Keyboard,
    Mouse,
    Headset,
}

#[derive(PartialEq, Eq, Clone, Copy)]
enum Mode {
    Hidden,
    Flyout,
    Full,
}

enum TrayMsg {
    Menu(MenuId),
    LeftClick,
    DoubleClick,
}

pub struct GearHubApp {
    shared: Shared,
    cmd: Sender<Cmd>,
    cfg: Config,
    page: Page,
    tabs: HashMap<Dev, usize>,
    mode: Mode,
    flyout_focused_once: bool,
    tray: TrayIcon,
    tray_rx: Receiver<TrayMsg>,
    id_open: MenuId,
    id_quit: MenuId,
    autostart: bool,
    last_tip: String,
    last_band: u8,
    img_rx: Receiver<images::Loaded>,
    img: HashMap<&'static str, TextureHandle>,
}

// ================================================================ helpers

fn temp_color(t: Option<f32>) -> Color32 {
    match t {
        None => Color32::from_rgb(120, 120, 120),
        Some(t) if t < 40.0 => COOL,
        Some(t) if t < 50.0 => WARN,
        Some(_) => BAD,
    }
}

fn bat_color(b: &Battery) -> Color32 {
    if !b.live {
        DIM
    } else if b.charging {
        GOOD
    } else if b.pct <= 20 {
        BAD
    } else {
        TXT
    }
}

fn battery_text(b: Option<&Battery>) -> (String, Color32) {
    match b {
        Some(b) if !b.live => (format!("{}%", b.pct), DIM),
        Some(b) => (format!("{}%", b.pct), bat_color(b)),
        None => ("—".into(), DIM),
    }
}

fn battery_note(b: Option<&Battery>) -> &'static str {
    match b {
        Some(b) if !b.live => "uykuda",
        Some(b) if b.charging => "şarj oluyor",
        Some(_) => "",
        None => "bağlı değil",
    }
}

pub fn icon_rgba(c: Color32, n: u32) -> Vec<u8> {
    let mut px = Vec::with_capacity((n * n * 4) as usize);
    let h = n as f32 / 2.0 - 0.5;
    for y in 0..n {
        for x in 0..n {
            let (dx, dy) = (x as f32 - h, y as f32 - h);
            let d = (dx * dx + dy * dy).sqrt();
            let a = ((h - d).clamp(0.0, 1.0) * 255.0) as u8;
            let inner = d < h * 0.62;
            let (r, g, b) = if inner { (20, 20, 20) } else { (c.r(), c.g(), c.b()) };
            px.extend_from_slice(&[r, g, b, a]);
        }
    }
    px
}

fn tray_icon_for(t: Option<f32>) -> Icon {
    Icon::from_rgba(icon_rgba(temp_color(t), 32), 32, 32).expect("icon")
}

fn autostart_enabled() -> bool {
    worker::hidden("reg", &["query", r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run", "/v", "GearHub"])
        .map_or(false, |s| s.contains("GearHub"))
}

fn set_autostart(on: bool) {
    let key = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
    if on {
        if let Ok(exe) = std::env::current_exe() {
            let val = format!("\"{}\" tray", exe.display());
            let _ = worker::hidden("reg", &["add", key, "/v", "GearHub", "/t", "REG_SZ", "/d", &val, "/f"]);
        }
    } else {
        let _ = worker::hidden("reg", &["delete", key, "/v", "GearHub", "/f"]);
    }
}

fn set_corsair_service(enable: bool) {
    let args = if enable {
        "/c sc config CorsairService start= auto & net start CorsairService"
    } else {
        "/c sc config CorsairService start= demand & net stop CorsairService"
    };
    let _ = worker::hidden(
        "powershell",
        &["-NoProfile", "-Command", &format!("Start-Process cmd -Verb RunAs -WindowStyle Hidden -ArgumentList '{args}'")],
    );
}

fn work_area() -> Rect {
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::UI::WindowsAndMessaging::{SystemParametersInfoW, SPI_GETWORKAREA};
    let mut r = RECT { left: 0, top: 0, right: 1920, bottom: 1040 };
    unsafe { SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut r as *mut RECT as *mut _, 0) };
    Rect::from_min_max(Pos2::new(r.left as f32, r.top as f32), Pos2::new(r.right as f32, r.bottom as f32))
}

// ================================================================ AC-style widgets

fn style(ctx: &egui::Context) {
    let mut v = egui::Visuals::dark();
    v.panel_fill = MAIN_BG;
    v.window_fill = MAIN_BG;
    v.extreme_bg_color = Color32::from_rgb(8, 8, 8);
    v.selection.bg_fill = RED.gamma_multiply(0.45);
    v.selection.stroke = Stroke::new(1.0, RED);
    v.widgets.inactive.weak_bg_fill = Color32::from_rgb(38, 38, 38);
    v.widgets.inactive.bg_fill = Color32::from_rgb(38, 38, 38);
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, Color32::from_rgb(90, 90, 90));
    v.widgets.hovered.weak_bg_fill = Color32::from_rgb(52, 52, 52);
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, Color32::from_rgb(160, 160, 160));
    v.widgets.active.weak_bg_fill = RED.gamma_multiply(0.7);
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, ROW_LINE);
    ctx.set_visuals(v);
    ctx.all_styles_mut(|s| {
        s.spacing.item_spacing = Vec2::new(10.0, 8.0);
        s.spacing.button_padding = Vec2::new(16.0, 7.0);
        s.text_styles.insert(egui::TextStyle::Body, FontId::proportional(15.0));
        s.text_styles.insert(egui::TextStyle::Button, FontId::proportional(15.0));
        s.visuals.widgets.inactive.corner_radius = CornerRadius::same(2);
        s.visuals.widgets.hovered.corner_radius = CornerRadius::same(2);
        s.visuals.widgets.active.corner_radius = CornerRadius::same(2);
    });
}

/// The three slanted red bars Armoury Crate puts in front of section titles.
fn stripes(p: &egui::Painter, at: Pos2) {
    for i in 0..4 {
        let x = at.x + i as f32 * 7.0;
        let pts = vec![
            Pos2::new(x + 6.0, at.y),
            Pos2::new(x + 10.0, at.y),
            Pos2::new(x + 4.0, at.y + 11.0),
            Pos2::new(x, at.y + 11.0),
        ];
        p.add(Shape::convex_polygon(pts, RED, Stroke::NONE));
    }
}

fn section_title(ui: &mut egui::Ui, t: &str) {
    ui.add_space(6.0);
    let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 26.0), Sense::hover());
    stripes(ui.painter(), Pos2::new(r.left(), r.center().y - 5.5));
    ui.painter().text(Pos2::new(r.left() + 40.0, r.center().y), Align2::LEFT_CENTER, t, FontId::proportional(16.5), TXT);
    ui.add_space(4.0);
}

fn ac_row(ui: &mut egui::Ui, title: &str, sub: Option<&str>, right: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .fill(ROW_BG)
        .inner_margin(Margin::symmetric(40, 18))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new(title).size(15.5).strong().color(TXT));
                    if let Some(s) = sub {
                        ui.label(RichText::new(s).size(11.5).color(DIM));
                    }
                });
                ui.with_layout(Layout::right_to_left(Align::Center), right);
            });
        });
    let r = ui.min_rect();
    let _ = r;
    ui.add_space(10.0);
}

fn toggle(ui: &mut egui::Ui, on: &mut bool, enabled: bool) -> bool {
    let (r, resp) = ui.allocate_exact_size(Vec2::new(52.0, 22.0), if enabled { Sense::click() } else { Sense::hover() });
    let p = ui.painter();
    p.rect_stroke(r, CornerRadius::same(3), Stroke::new(1.2, if enabled { TXT } else { DIM }), egui::StrokeKind::Inside);
    let knob = if *on {
        Rect::from_min_size(Pos2::new(r.right() - 18.0, r.top() + 4.0), Vec2::new(14.0, 14.0))
    } else {
        Rect::from_min_size(Pos2::new(r.left() + 4.0, r.top() + 4.0), Vec2::new(14.0, 14.0))
    };
    p.rect_filled(knob, CornerRadius::same(2), if enabled { TXT } else { DIM });
    let label = if *on { "ON" } else { "OFF" };
    let lx = if *on { r.left() + 16.0 } else { r.right() - 16.0 };
    p.text(Pos2::new(lx, r.center().y), Align2::CENTER_CENTER, label, FontId::proportional(11.0), if enabled { TXT } else { DIM });
    if resp.clicked() && enabled {
        *on = !*on;
        return true;
    }
    false
}

/// Text tabs with the red underline + red glow of the selected tab.
fn ac_tabs(ui: &mut egui::Ui, labels: &[&str], sel: &mut usize) {
    let w = ui.available_width();
    let (r, _) = ui.allocate_exact_size(Vec2::new(w, 46.0), Sense::hover());
    let tw = (w / labels.len().max(6) as f32).min(184.0);
    ui.painter().line_segment([r.left_bottom(), r.right_bottom()], Stroke::new(1.0, ROW_LINE));
    for (i, l) in labels.iter().enumerate() {
        let tr = Rect::from_min_size(Pos2::new(r.left() + i as f32 * tw, r.top()), Vec2::new(tw, r.height()));
        let resp = ui.interact(tr, ui.scope_id().with(("tab", i, *l)), Sense::click());
        let p = ui.painter();
        if *sel == i {
            // vertical glow
            let mut mesh = Mesh::default();
            let top = RED.gamma_multiply(0.0);
            let bot = RED.gamma_multiply(0.35);
            mesh.colored_vertex(tr.left_top(), top);
            mesh.colored_vertex(tr.right_top(), top);
            mesh.colored_vertex(tr.right_bottom(), bot);
            mesh.colored_vertex(tr.left_bottom(), bot);
            mesh.add_triangle(0, 1, 2);
            mesh.add_triangle(0, 2, 3);
            p.add(Shape::mesh(mesh));
            p.rect_filled(Rect::from_min_size(Pos2::new(tr.left(), tr.bottom() - 3.0), Vec2::new(tw, 3.0)), 0.0, RED);
        }
        let col = if *sel == i { TXT } else if resp.hovered() { TXT } else { DIM };
        p.text(tr.center(), Align2::CENTER_CENTER, *l, FontId::proportional(15.5), col);
        if resp.clicked() {
            *sel = i;
        }
    }
    ui.add_space(14.0);
}

#[derive(Clone, Copy)]
enum Ico {
    Home,
    Devices,
    Cooler,
    Gear,
}

fn nav_icon(p: &egui::Painter, kind: Ico, c: Pos2, col: Color32) {
    let s = Stroke::new(1.6, col);
    match kind {
        Ico::Home => {
            let pts = vec![c + Vec2::new(-8.0, -1.0), c + Vec2::new(0.0, -8.0), c + Vec2::new(8.0, -1.0)];
            p.add(Shape::line(pts, s));
            p.rect_stroke(Rect::from_min_max(c + Vec2::new(-6.0, -1.0), c + Vec2::new(6.0, 8.0)), 0.0, s, egui::StrokeKind::Middle);
            p.rect_stroke(Rect::from_min_max(c + Vec2::new(-2.0, 3.0), c + Vec2::new(2.0, 8.0)), 0.0, s, egui::StrokeKind::Middle);
        }
        Ico::Devices => {
            p.rect_stroke(Rect::from_min_max(c + Vec2::new(-9.0, -7.0), c + Vec2::new(5.0, 3.0)), 1.0, s, egui::StrokeKind::Middle);
            p.line_segment([c + Vec2::new(-5.0, 7.0), c + Vec2::new(1.0, 7.0)], s);
            p.line_segment([c + Vec2::new(-2.0, 3.0), c + Vec2::new(-2.0, 7.0)], s);
            p.rect_stroke(Rect::from_min_max(c + Vec2::new(4.0, -1.0), c + Vec2::new(10.0, 8.0)), 3.0, s, egui::StrokeKind::Middle);
        }
        Ico::Cooler => {
            p.circle_stroke(c, 8.0, s);
            for k in 0..4 {
                let a = (k as f32 * 90.0 + 20.0).to_radians();
                p.line_segment([c, c + Vec2::new(a.cos(), a.sin()) * 7.0], s);
            }
            p.circle_filled(c, 2.2, col);
        }
        Ico::Gear => {
            p.circle_stroke(c, 5.5, s);
            p.circle_stroke(c, 2.2, s);
            for k in 0..8 {
                let a = (k as f32 * 45.0).to_radians();
                let d = Vec2::new(a.cos(), a.sin());
                p.line_segment([c + d * 5.5, c + d * 8.5], Stroke::new(2.2, col));
            }
        }
    }
}

fn battery_glyph(p: &egui::Painter, r: Rect, b: Option<&Battery>) {
    let col = b.map_or(DIM, bat_color);
    let body = Rect::from_min_max(r.min, Pos2::new(r.right() - 4.0, r.bottom()));
    p.rect_stroke(body, CornerRadius::same(2), Stroke::new(1.8, col), egui::StrokeKind::Inside);
    p.rect_filled(Rect::from_min_size(Pos2::new(body.right(), r.center().y - r.height() * 0.2), Vec2::new(3.5, r.height() * 0.4)), 1.0, col);
    if let Some(b) = b {
        let inner = body.shrink(3.5);
        let w = inner.width() * (b.pct as f32 / 100.0).clamp(0.02, 1.0);
        p.rect_filled(Rect::from_min_size(inner.min, Vec2::new(w, inner.height())), 1.0, col);
    }
}

fn big_battery(ui: &mut egui::Ui, b: Option<&Battery>) {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(Vec2::new(44.0, 24.0), Sense::hover());
        battery_glyph(ui.painter(), r, b);
        let (t, c) = battery_text(b);
        ui.label(RichText::new(t).size(20.0).strong().color(c));
        let n = battery_note(b);
        if !n.is_empty() {
            ui.label(RichText::new(n).size(13.0).color(DIM));
        }
    });
}

fn wireless_badge(p: &egui::Painter, c: Pos2) {
    let r = 13.0;
    let pts: Vec<Pos2> = (0..6)
        .map(|i| {
            let a = (60.0 * i as f32 - 90.0).to_radians();
            Pos2::new(c.x + r * a.cos(), c.y + r * a.sin())
        })
        .collect();
    p.add(Shape::convex_polygon(pts, Color32::from_rgb(20, 20, 20), Stroke::new(1.2, TXT)));
    for (i, rad) in [3.5f32, 6.5].iter().enumerate() {
        let arc: Vec<Pos2> = (0..=10)
            .map(|k| {
                let a = (225.0 + 90.0 * k as f32 / 10.0).to_radians();
                Pos2::new(c.x + rad * a.cos(), c.y + 3.0 + rad * a.sin())
            })
            .collect();
        let _ = i;
        p.add(Shape::line(arc, Stroke::new(1.4, TXT)));
    }
    p.circle_filled(Pos2::new(c.x, c.y + 3.0), 1.4, TXT);
}

fn gauge(ui: &mut egui::Ui, value: Option<f32>, min: f32, max: f32, label: &str, unit: &str, color: Color32) {
    let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 160.0), Sense::hover());
    let p = ui.painter();
    let c = Pos2::new(r.center().x, r.top() + 84.0);
    let rad = 64.0;
    let arc = |from: f32, to: f32| -> Vec<Pos2> {
        (0..=48)
            .map(|i| {
                let a = (150.0 + (from + (to - from) * i as f32 / 48.0) * 240.0).to_radians();
                Pos2::new(c.x + rad * a.cos(), c.y + rad * a.sin())
            })
            .collect()
    };
    p.add(Shape::line(arc(0.0, 1.0), Stroke::new(8.0, Color32::from_rgb(40, 40, 40))));
    if let Some(v) = value {
        let f = ((v - min) / (max - min)).clamp(0.0, 1.0);
        if f > 0.0 {
            p.add(Shape::line(arc(0.0, f), Stroke::new(8.0, color)));
        }
    }
    p.text(c, Align2::CENTER_CENTER, value.map_or("—".into(), |v| format!("{v:.0}")), FontId::proportional(32.0), TXT);
    p.text(c + Vec2::new(0.0, 26.0), Align2::CENTER_CENTER, unit, FontId::proportional(13.0), DIM);
    p.text(Pos2::new(c.x, r.bottom() - 6.0), Align2::CENTER_CENTER, label, FontId::proportional(14.0), DIM);
}

fn gpu_temp_color(t: Option<f32>) -> Color32 {
    match t {
        None => Color32::from_rgb(120, 120, 120),
        Some(t) if t < 65.0 => COOL,
        Some(t) if t < 80.0 => WARN,
        Some(_) => BAD,
    }
}

fn gpu_status(ui: &mut egui::Ui, s: &Snapshot) {
    section_title(ui, "Durum");
    let Some(g) = s.gpu.as_ref() else {
        ac_row(ui, "Ekran kartı okunamadı", Some("NVIDIA sürücüsü (NVML) bulunamadı"), |_| {});
        return;
    };
    ui.columns(3, |c| {
        c[0].push_id("gt", |ui| gauge(ui, Some(g.temp_c as f32), 20.0, 90.0, "Sıcaklık", "°C", gpu_temp_color(Some(g.temp_c as f32))));
        c[1].push_id("gu", |ui| gauge(ui, Some(g.util_pct as f32), 0.0, 100.0, "Kullanım", "%", RED));
        c[2].push_id("gf", |ui| gauge(ui, g.fan_pct.map(|f| f as f32), 0.0, 100.0, "Fan", "%", COOL));
    });
    egui::Frame::new().fill(ROW_BG).inner_margin(Margin::same(16)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(RichText::new("Sıcaklık · son 15 dakika").size(13.0).color(DIM));
        temp_chart(ui, &s.gpu_history, 140.0);
    });
    ui.add_space(10.0);
    let val = |ui: &mut egui::Ui, t: String| {
        ui.label(RichText::new(t).size(17.0).color(TXT));
    };
    ac_row(ui, "Model", None, |ui| val(ui, g.name.clone()));
    ac_row(ui, "Video belleği", None, |ui| val(ui, format!("{:.1} / {:.1} GB", g.mem_used_mb as f32 / 1024.0, g.mem_total_mb as f32 / 1024.0)));
    ac_row(ui, "Güç tüketimi", None, |ui| val(ui, g.power_w.map_or("—".into(), |w| format!("{w:.0} W"))));
    ac_row(ui, "Çekirdek saati", None, |ui| val(ui, g.clock_mhz.map_or("—".into(), |c| format!("{c} MHz"))));
    ac_row(ui, "Bellek saati", None, |ui| val(ui, g.mem_clock_mhz.map_or("—".into(), |c| format!("{c} MHz"))));
}

fn temp_chart(ui: &mut egui::Ui, hist: &[(f32, f32)], h: f32) {
    let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), h), Sense::hover());
    let p = ui.painter();
    if hist.len() < 2 {
        p.text(r.center(), Align2::CENTER_CENTER, "Veri toplanıyor…", FontId::proportional(13.0), DIM);
        return;
    }
    let t0 = hist[0].0;
    let t1 = hist.last().unwrap().0.max(t0 + 1.0);
    let lo = hist.iter().map(|p| p.1).fold(f32::MAX, f32::min).floor() - 1.0;
    let hi = hist.iter().map(|p| p.1).fold(f32::MIN, f32::max).ceil() + 1.0;
    let to = |(x, y): (f32, f32)| {
        Pos2::new(
            r.left() + 44.0 + (x - t0) / (t1 - t0) * (r.width() - 56.0),
            r.bottom() - 10.0 - (y - lo) / (hi - lo) * (r.height() - 20.0),
        )
    };
    for k in 0..=2 {
        let v = lo + (hi - lo) * k as f32 / 2.0;
        let y = to((t0, v)).y;
        p.line_segment([Pos2::new(r.left() + 44.0, y), Pos2::new(r.right() - 12.0, y)], Stroke::new(1.0, ROW_LINE));
        p.text(Pos2::new(r.left() + 4.0, y), Align2::LEFT_CENTER, format!("{v:.0}°"), FontId::proportional(11.0), DIM);
    }
    p.add(Shape::line(hist.iter().map(|&q| to(q)).collect(), Stroke::new(2.0, RED)));
}

fn curve_chart(ui: &mut egui::Ui, curve: &[(u8, u8)], now_c: Option<f32>) {
    let (outer, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 240.0), Sense::hover());
    let p = ui.painter();
    let r = Rect::from_min_max(outer.min + Vec2::new(50.0, 14.0), outer.max - Vec2::new(20.0, 30.0));
    let (x0, x1) = (25.0f32, 65.0f32);
    let to = |t: f32, d: f32| Pos2::new(r.left() + (t - x0) / (x1 - x0) * r.width(), r.bottom() - d / 100.0 * r.height());
    for d in [0.0, 25.0, 50.0, 75.0, 100.0] {
        let y = to(x0, d).y;
        p.line_segment([Pos2::new(r.left(), y), Pos2::new(r.right(), y)], Stroke::new(1.0, ROW_LINE));
        p.text(Pos2::new(r.left() - 8.0, y), Align2::RIGHT_CENTER, format!("{d:.0}%"), FontId::proportional(11.0), DIM);
    }
    for t in [30.0, 40.0, 50.0, 60.0] {
        p.text(Pos2::new(to(t, 0.0).x, r.bottom() + 8.0), Align2::CENTER_TOP, format!("{t:.0} °C"), FontId::proportional(11.0), DIM);
    }
    let mut pts = vec![to(x0, curve[0].1 as f32)];
    pts.extend(curve.iter().map(|&(t, d)| to(t as f32, d as f32)));
    pts.push(to(x1, 100.0));
    p.add(Shape::line(pts.clone(), Stroke::new(2.5, RED)));
    for q in &pts[1..pts.len() - 1] {
        p.circle_filled(*q, 4.5, TXT);
        p.circle_filled(*q, 3.0, RED);
    }
    if let Some(t) = now_c {
        let x = to(t.clamp(x0, x1), 0.0).x;
        p.line_segment([Pos2::new(x, r.top()), Pos2::new(x, r.bottom())], Stroke::new(1.5, WARN));
        p.text(Pos2::new(x + 5.0, r.top()), Align2::LEFT_TOP, format!("şu an {t:.1} °C"), FontId::proportional(11.0), WARN);
    }
}

fn option_buttons<T: PartialEq + Copy>(ui: &mut egui::Ui, cur: T, opts: &[(T, &str)]) -> Option<T> {
    let mut out = None;
    ui.horizontal(|ui| {
        for &(v, l) in opts {
            let sel = cur == v;
            let b = egui::Button::new(RichText::new(l).size(14.5).color(if sel { TXT } else { DIM }))
                .fill(if sel { RED } else { Color32::from_rgb(38, 38, 38) })
                .stroke(Stroke::new(1.0, if sel { RED } else { Color32::from_rgb(80, 80, 80) }))
                .corner_radius(CornerRadius::same(2))
                .min_size(Vec2::new(120.0, 34.0));
            if ui.add(b).clicked() && !sel {
                out = Some(v);
            }
        }
    });
    out
}

fn disabled_combo(ui: &mut egui::Ui, text: &str) {
    let (r, _) = ui.allocate_exact_size(Vec2::new(200.0, 34.0), Sense::hover());
    let p = ui.painter();
    p.rect_stroke(r, CornerRadius::same(2), Stroke::new(1.0, Color32::from_rgb(80, 80, 80)), egui::StrokeKind::Inside);
    p.text(Pos2::new(r.left() + 12.0, r.center().y), Align2::LEFT_CENTER, text, FontId::proportional(14.5), DIM);
    let a = Pos2::new(r.right() - 18.0, r.center().y - 2.0);
    p.add(Shape::convex_polygon(vec![a, a + Vec2::new(10.0, 0.0), a + Vec2::new(5.0, 6.0)], DIM, Stroke::NONE));
}

// ================================================================ app

impl GearHubApp {
    pub fn new(cc: &eframe::CreationContext<'_>, start_visible: bool) -> Self {
        let ctx = cc.egui_ctx.clone();
        style(&ctx);

        let cfg = config::load();
        let shared = Shared::default();
        *shared.ctx.lock().unwrap() = Some(ctx.clone());
        let (cmd_tx, cmd_rx) = mpsc::channel::<Cmd>();
        {
            let s = shared.clone();
            thread::spawn(move || worker::run(cmd_rx, s, cfg));
        }
        if start_visible {
            let _ = cmd_tx.send(Cmd::Fast(true));
        }

        let menu = Menu::new();
        let open = MenuItem::new("GearHub'ı aç", true, None);
        let quit = MenuItem::new("Çıkış", true, None);
        let _ = menu.append(&open);
        let _ = menu.append(&PredefinedMenuItem::separator());
        let _ = menu.append(&quit);
        let tray = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .with_tooltip("GearHub")
            .with_icon(tray_icon_for(None))
            .build()
            .expect("tray icon");

        let (tray_tx, tray_rx) = mpsc::channel::<TrayMsg>();
        {
            let tx = Mutex::new(tray_tx.clone());
            let c = ctx.clone();
            MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |e: MenuEvent| {
                let _ = tx.lock().unwrap().send(TrayMsg::Menu(e.id));
                c.request_repaint();
            })));
        }
        {
            let tx = Mutex::new(tray_tx);
            let c = ctx.clone();
            TrayIconEvent::set_event_handler(Some(move |e: TrayIconEvent| {
                let msg = match e {
                    TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } => Some(TrayMsg::LeftClick),
                    TrayIconEvent::DoubleClick { button: MouseButton::Left, .. } => Some(TrayMsg::DoubleClick),
                    _ => None,
                };
                if let Some(m) = msg {
                    let _ = tx.lock().unwrap().send(m);
                    c.request_repaint();
                }
            }));
        }

        GearHubApp {
            shared,
            cmd: cmd_tx,
            cfg,
            page: Page::Devices,
            tabs: HashMap::new(),
            mode: if start_visible { Mode::Full } else { Mode::Hidden },
            flyout_focused_once: false,
            tray,
            tray_rx,
            id_open: open.id().clone(),
            id_quit: quit.id().clone(),
            autostart: autostart_enabled(),
            last_tip: String::new(),
            last_band: 255,
            img_rx: images::spawn_loader(520),
            img: HashMap::new(),
        }
    }

    fn set_mode(&mut self, ctx: &egui::Context, m: Mode) {
        if m == self.mode && m != Mode::Flyout {
            if m == Mode::Full {
                ctx.send_viewport_cmd(ViewportCommand::Focus);
            }
            return;
        }
        let ppp = ctx.input(|i| i.viewport().native_pixels_per_point).unwrap_or(1.0);
        let wa = work_area();
        match m {
            Mode::Hidden => ctx.send_viewport_cmd(ViewportCommand::Visible(false)),
            Mode::Flyout => {
                let pos = Pos2::new(wa.right() / ppp - FLYOUT_W - 12.0, wa.bottom() / ppp - FLYOUT_H - 12.0);
                ctx.send_viewport_cmd(ViewportCommand::Decorations(false));
                ctx.send_viewport_cmd(ViewportCommand::WindowLevel(WindowLevel::AlwaysOnTop));
                ctx.send_viewport_cmd(ViewportCommand::InnerSize(Vec2::new(FLYOUT_W, FLYOUT_H)));
                ctx.send_viewport_cmd(ViewportCommand::OuterPosition(pos));
                ctx.send_viewport_cmd(ViewportCommand::Visible(true));
                ctx.send_viewport_cmd(ViewportCommand::Focus);
                self.flyout_focused_once = false;
            }
            Mode::Full => {
                let size = Vec2::new(1280.0, 800.0);
                let pos = Pos2::new((wa.center().x / ppp - size.x / 2.0).max(0.0), (wa.center().y / ppp - size.y / 2.0).max(0.0));
                ctx.send_viewport_cmd(ViewportCommand::WindowLevel(WindowLevel::Normal));
                ctx.send_viewport_cmd(ViewportCommand::Decorations(true));
                if self.mode != Mode::Full {
                    ctx.send_viewport_cmd(ViewportCommand::InnerSize(size));
                    ctx.send_viewport_cmd(ViewportCommand::OuterPosition(pos));
                }
                ctx.send_viewport_cmd(ViewportCommand::Visible(true));
                ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
                ctx.send_viewport_cmd(ViewportCommand::Focus);
            }
        }
        let fast = m != Mode::Hidden;
        if fast != (self.mode != Mode::Hidden) {
            let _ = self.cmd.send(Cmd::Fast(fast));
        }
        self.mode = m;
    }

    fn apply(&mut self) {
        config::save(&self.cfg);
        let _ = self.cmd.send(Cmd::Apply(self.cfg));
    }

    fn sync_tray(&mut self, s: &Snapshot) {
        let t = s.aio.map(|a| a.liquid_c);
        let band = match t {
            None => 0,
            Some(t) if t < 40.0 => 1,
            Some(t) if t < 50.0 => 2,
            Some(_) => 3,
        };
        if band != self.last_band {
            let _ = self.tray.set_icon(Some(tray_icon_for(t)));
            self.last_band = band;
        }
        let b = |v: Option<Battery>| v.map_or("-".to_string(), |b| format!("%{}{}", b.pct, if b.live { "" } else { " (uyku)" }));
        let tip = format!(
            "GearHub · Sıvı {}\nFare {} · Klavye {} · Kulaklık {}",
            t.map_or("-".into(), |t| format!("{t:.1} °C")),
            b(s.mouse), b(s.keyboard), b(s.headset)
        );
        if tip != self.last_tip {
            let _ = self.tray.set_tooltip(Some(&tip));
            self.last_tip = tip;
        }
    }

    fn photo(&self, ui: &mut egui::Ui, key: &str, max: Vec2) {
        let (r, _) = ui.allocate_exact_size(max, Sense::hover());
        match self.img.get(key) {
            Some(tex) => {
                let s = tex.size_vec2();
                let k = (max.x / s.x).min(max.y / s.y);
                let size = s * k;
                let rect = Rect::from_center_size(r.center(), size);
                ui.painter().image(tex.id(), rect, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
            }
            None if key == "cooler" => draw_cooler(ui.painter(), r.shrink(4.0)),
            None => {}
        }
    }
}

/// Line-art AIO (no product photo is available for the H100i).
fn draw_cooler(p: &egui::Painter, r: Rect) {
    let s = Stroke::new(1.6, Color32::from_rgb(200, 200, 200));
    let rad = Rect::from_center_size(r.center() - Vec2::new(0.0, 18.0), Vec2::new(r.width() * 0.86, r.height() * 0.42));
    p.rect_stroke(rad, CornerRadius::same(3), s, egui::StrokeKind::Inside);
    for i in 0..2 {
        let c = Pos2::new(rad.left() + rad.width() * (0.27 + 0.46 * i as f32), rad.center().y);
        p.circle_stroke(c, rad.height() * 0.42, s);
        p.circle_stroke(c, rad.height() * 0.12, s);
    }
    let pump = Pos2::new(r.center().x, r.bottom() - 26.0);
    p.circle_stroke(pump, 22.0, s);
    p.circle_stroke(pump, 12.0, Stroke::new(1.6, RED));
    p.line_segment([Pos2::new(rad.left() + 20.0, rad.bottom()), Pos2::new(pump.x - 16.0, pump.y - 14.0)], s);
    p.line_segment([Pos2::new(rad.right() - 20.0, rad.bottom()), Pos2::new(pump.x + 16.0, pump.y - 14.0)], s);
}

impl eframe::App for GearHubApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        while let Ok(l) = self.img_rx.try_recv() {
            let ci = egui::ColorImage::from_rgba_unmultiplied(l.size, &l.rgba);
            let tex = ctx.load_texture(l.key, ci, egui::TextureOptions::LINEAR);
            self.img.insert(l.key, tex);
        }
        if ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.set_mode(ctx, Mode::Hidden);
        }
        while let Ok(m) = self.tray_rx.try_recv() {
            match m {
                TrayMsg::LeftClick => {
                    let next = if self.mode == Mode::Flyout { Mode::Hidden } else { Mode::Flyout };
                    self.set_mode(ctx, next);
                }
                TrayMsg::DoubleClick => self.set_mode(ctx, Mode::Full),
                TrayMsg::Menu(id) if id == self.id_open => self.set_mode(ctx, Mode::Full),
                TrayMsg::Menu(id) if id == self.id_quit => std::process::exit(0),
                TrayMsg::Menu(_) => {}
            }
        }
        if self.mode == Mode::Flyout {
            match ctx.input(|i| i.viewport().focused) {
                Some(true) => self.flyout_focused_once = true,
                Some(false) if self.flyout_focused_once => self.set_mode(ctx, Mode::Hidden),
                _ => {}
            }
        }
        let snap = self.shared.snap.lock().unwrap().clone();
        self.sync_tray(&snap);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let s = self.shared.snap.lock().unwrap().clone();
        if self.mode == Mode::Flyout {
            self.flyout(ui, &s);
            return;
        }
        egui::Panel::left("nav")
            .exact_size(250.0)
            .resizable(false)
            .frame(egui::Frame::new().fill(SIDE_BG).inner_margin(Margin::symmetric(0, 14)))
            .show(ui, |ui| self.sidebar(ui, &s));
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(MAIN_BG).inner_margin(Margin { left: 36, right: 36, top: 24, bottom: 16 }))
            .show(ui, |ui| {
                egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| match self.page {
                    Page::Dashboard => self.page_dashboard(ui, &s),
                    Page::Devices => self.page_devices(ui, &s),
                    Page::Device(d) => self.page_device(ui, &s, d),
                    Page::Settings => self.page_settings(ui, &s),
                });
            });
    }
}

// ================================================================ pages

impl GearHubApp {
    fn nav_item(&mut self, ui: &mut egui::Ui, icon: Ico, label: &str, sel: bool) -> bool {
        let (r, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 44.0), Sense::click());
        let p = ui.painter();
        if sel {
            let mut mesh = Mesh::default();
            let a = Color32::from_rgba_unmultiplied(120, 90, 30, 130);
            let b = Color32::from_rgba_unmultiplied(120, 90, 30, 0);
            mesh.colored_vertex(r.left_top(), a);
            mesh.colored_vertex(r.right_top(), b);
            mesh.colored_vertex(r.right_bottom(), b);
            mesh.colored_vertex(r.left_bottom(), a);
            mesh.add_triangle(0, 1, 2);
            mesh.add_triangle(0, 2, 3);
            p.add(Shape::mesh(mesh));
            p.rect_filled(Rect::from_min_size(r.min, Vec2::new(4.0, r.height())), 0.0, GOLD);
        } else if resp.hovered() {
            p.rect_filled(r, 0.0, Color32::from_rgb(40, 40, 40));
        }
        nav_icon(p, icon, Pos2::new(r.left() + 32.0, r.center().y), TXT);
        p.text(Pos2::new(r.left() + 54.0, r.center().y), Align2::LEFT_CENTER, label, FontId::proportional(16.0), TXT);
        resp.clicked()
    }

    fn nav_header(ui: &mut egui::Ui, t: &str) {
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.add_space(18.0);
            ui.label(RichText::new(t).size(14.0).color(GOLD));
        });
        ui.add_space(2.0);
    }

    fn sidebar(&mut self, ui: &mut egui::Ui, s: &Snapshot) {
        ui.horizontal(|ui| {
            ui.add_space(22.0);
            let (r, _) = ui.allocate_exact_size(Vec2::new(5.0, 24.0), Sense::hover());
            ui.painter().rect_filled(r, 0.0, RED);
            ui.label(RichText::new("GearHub").size(20.0).strong().color(TXT));
        });
        ui.add_space(18.0);
        let on_dev = matches!(self.page, Page::Devices) || matches!(self.page, Page::Device(d) if d != Dev::Cooler && d != Dev::Gpu);
        if self.nav_item(ui, Ico::Home, "Pano", self.page == Page::Dashboard) {
            self.page = Page::Dashboard;
        }
        if self.nav_item(ui, Ico::Devices, "Cihazlar", on_dev) {
            self.page = Page::Devices;
        }
        Self::nav_header(ui, "Sistem");
        if self.nav_item(ui, Ico::Cooler, "Sıvı Soğutma", self.page == Page::Device(Dev::Cooler)) {
            self.page = Page::Device(Dev::Cooler);
        }
        if self.nav_item(ui, Ico::Devices, "Ekran Kartı", self.page == Page::Device(Dev::Gpu)) {
            self.page = Page::Device(Dev::Gpu);
        }
        ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
            if self.nav_item(ui, Ico::Gear, "Ayarlar", self.page == Page::Settings) {
                self.page = Page::Settings;
            }
            let t = s.aio.map(|a| a.liquid_c);
            ui.horizontal(|ui| {
                ui.add_space(22.0);
                ui.label(RichText::new(t.map_or("Sıvı —".into(), |t| format!("Sıvı {t:.1} °C"))).size(13.5).color(temp_color(t)));
            });
            ui.add_space(4.0);
            let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
            ui.painter().line_segment([r.left_center() + Vec2::new(20.0, 0.0), r.right_center() - Vec2::new(10.0, 0.0)], Stroke::new(1.0, Color32::from_rgb(70, 70, 70)));
        });
    }

    fn page_dashboard(&mut self, ui: &mut egui::Ui, s: &Snapshot) {
        ui.label(RichText::new("Pano").size(26.0).strong().color(TXT));
        ui.add_space(14.0);
        section_title(ui, "Sistem durumu");
        let t = s.aio.map(|a| a.liquid_c);
        let gt = s.gpu.as_ref().map(|g| g.temp_c as f32);
        ui.columns(4, |c| {
            c[3].push_id("g3", |ui| gauge(ui, gt, 20.0, 90.0, "Ekran kartı", "°C", gpu_temp_color(gt)));
            c[0].push_id("g0", |ui| gauge(ui, t, 20.0, 70.0, "Sıvı sıcaklığı", "°C", temp_color(t)));
            c[1].push_id("g1", |ui| {
                let avg = s.aio.map(|a| (a.fan1_rpm as f32 + a.fan2_rpm as f32) / 2.0);
                gauge(ui, avg, 0.0, 2500.0, "Radyatör fanları", "rpm", COOL)
            });
            c[2].push_id("g2", |ui| gauge(ui, s.aio.map(|a| a.pump_rpm as f32), 0.0, 3000.0, "Pompa", "rpm", GOOD));
        });
        if s.aio.is_none() && !s.aio_note.is_empty() {
            ui.label(RichText::new(&s.aio_note).color(WARN));
        }
        ui.add_space(8.0);
        egui::Frame::new().fill(ROW_BG).inner_margin(Margin::same(16)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new("Sıvı sıcaklığı · son 15 dakika").size(13.0).color(DIM));
            temp_chart(ui, &s.temp_history, 150.0);
        });
        ui.add_space(16.0);
        section_title(ui, "Pil durumu");
        ui.columns(3, |c| {
            for (i, (key, name, b)) in [("delta", "ROG DELTA II", s.headset), ("azoth", "ROG AZOTH", s.keyboard), ("gladius", "ROG GLADIUS III", s.mouse)].into_iter().enumerate() {
                let ui = &mut c[i];
                egui::Frame::new().fill(ROW_BG).inner_margin(Margin::same(14)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        self.photo(ui, key, Vec2::new(90.0, 64.0));
                        ui.vertical(|ui| {
                            ui.label(RichText::new(name).size(13.5).strong().color(TXT));
                            big_battery(ui, b.as_ref());
                        });
                    });
                });
            }
        });
    }

    fn page_devices(&mut self, ui: &mut egui::Ui, s: &Snapshot) {
        ui.label(RichText::new("Cihazlar").size(26.0).strong().color(TXT));
        ui.add_space(24.0);
        let tiles: [(Dev, &str, &str, bool, String); 5] = [
            (Dev::Gpu, "gpu", "TUF-RTX3080", false, s.gpu.as_ref().map_or(String::new(), |g| format!("{} °C · %{}", g.temp_c, g.util_pct))),
            (Dev::Cooler, "cooler", "CORSAIR H100i PLATINUM", false, s.aio.map_or(String::new(), |a| format!("{:.1} °C", a.liquid_c))),
            (Dev::Keyboard, "azoth", "ROG AZOTH", true, battery_text(s.keyboard.as_ref()).0),
            (Dev::Mouse, "gladius", "ROG GLADIUS III WIRELESS AIMPOINT", true, battery_text(s.mouse.as_ref()).0),
            (Dev::Headset, "delta", "ROG DELTA II", true, battery_text(s.headset.as_ref()).0),
        ];
        let tile = Vec2::new(210.0, 250.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(14.0, 18.0);
            for (d, key, name, wireless, sub) in tiles.iter() {
                let (r, resp) = ui.allocate_exact_size(tile, Sense::click());
                if resp.hovered() {
                    ui.painter().rect_filled(r, CornerRadius::same(2), Color32::from_rgb(24, 24, 24));
                }
                let img_rect = Rect::from_min_size(r.min + Vec2::new(10.0, 10.0), Vec2::new(r.width() - 20.0, 170.0));
                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(img_rect));
                self.photo(&mut child, key, img_rect.size());
                if *wireless {
                    wireless_badge(ui.painter(), Pos2::new(img_rect.right() - 16.0, img_rect.bottom() - 10.0));
                }
                let galley = ui.painter().layout(name.to_string(), FontId::proportional(14.5), Color32::from_rgb(210, 210, 210), r.width() - 16.0);
                let text_pos = Pos2::new(r.center().x - galley.size().x / 2.0, img_rect.bottom() + 12.0);
                ui.painter().galley(text_pos, galley, TXT);
                if !sub.is_empty() {
                    ui.painter().text(Pos2::new(r.center().x, r.bottom() - 10.0), Align2::CENTER_BOTTOM, sub, FontId::proportional(13.0), DIM);
                }
                if resp.clicked() {
                    self.page = Page::Device(*d);
                }
            }
        });
    }

    fn device_header(&mut self, ui: &mut egui::Ui, name: &str, key: &str, bat: Option<&Battery>) {
        ui.horizontal(|ui| {
            ui.label(RichText::new(name).size(28.0).strong().color(TXT));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if bat.is_some() {
                    big_battery(ui, bat);
                }
                self.photo(ui, key, Vec2::new(110.0, 52.0));
            });
        });
        ui.add_space(6.0);
    }

    fn page_device(&mut self, ui: &mut egui::Ui, s: &Snapshot, d: Dev) {
        let mut tab = *self.tabs.get(&d).unwrap_or(&0);
        match d {
            Dev::Gpu => {
                self.device_header(ui, "TUF-RTX3080", "none", None);
                ac_tabs(ui, &["Durum", "Aydınlatma"], &mut tab);
                match tab {
                    0 => gpu_status(ui, s),
                    _ => coming(ui, "Aydınlatma", &["Statik", "Nefes Alıp Verme", "Renk döngüsü", "Gökkuşağı"], "Kartın RGB ışıkları"),
                }
            }
            Dev::Cooler => {
                self.device_header(ui, "H100i PLATINUM", "none", None);
                ac_tabs(ui, &["Soğutma", "Pompa", "Durum"], &mut tab);
                match tab {
                    0 => self.cooler_fans(ui, s),
                    1 => self.cooler_pump(ui, s),
                    _ => self.cooler_status(ui, s),
                }
            }
            Dev::Keyboard => {
                self.device_header(ui, "ROG AZOTH", "azoth", s.keyboard.as_ref());
                ac_tabs(ui, &["Aydınlatma", "Güç", "Performans"], &mut tab);
                match tab {
                    0 => coming(ui, "Temel efektler", &["Statik", "Nefes Alıp Verme", "Renk döngüsü", "Tepkili", "Gökkuşağı", "Dalgacık", "Yıldızlı Gece", "Akar Kum", "Yağmur damlası"], "Renk, LED parlaklığı ve hız"),
                    1 => power_tab(ui, s.keyboard.as_ref(), &["1 Dakika", "2 Dakika", "3 Dakika", "5 Dakika", "10 Dakika", "Kapalı"]),
                    _ => {
                        section_title(ui, "Performans");
                        ac_row(ui, "Titreşim bastırma (Debounce) süresi", Some("Bu değerin çok yüksek ayarlanması tuş algılama sorunlarına neden olabilir."), |ui| disabled_combo(ui, "yakında"));
                    }
                }
            }
            Dev::Mouse => {
                self.device_header(ui, "ROG GLADIUS III WIRELESS AIMPOINT", "gladius", s.mouse.as_ref());
                ac_tabs(ui, &["Performans", "Aydınlatma", "Güç"], &mut tab);
                match tab {
                    0 => {
                        section_title(ui, "Performans");
                        ac_row(ui, "DPI kademeleri", Some("4 kademe · 100–36000 DPI"), |ui| disabled_combo(ui, "yakında"));
                        ac_row(ui, "Yoklama hızı (Polling)", Some("125 / 250 / 500 / 1000 Hz"), |ui| disabled_combo(ui, "yakında"));
                        ac_row(ui, "Açı düzeltme", None, |ui| {
                            let mut off = false;
                            toggle(ui, &mut off, false);
                        });
                    }
                    1 => coming(ui, "Aydınlatma", &["Statik", "Nefes Alıp Verme", "Renk döngüsü", "Tepkili", "Pil"], "Logo · tekerlek · alt ışık bölgeleri"),
                    _ => power_tab(ui, s.mouse.as_ref(), &["1 Dakika", "2 Dakika", "3 Dakika", "5 Dakika", "10 Dakika", "Kapalı"]),
                }
            }
            Dev::Headset => {
                self.device_header(ui, "ROG DELTA II", "delta", s.headset.as_ref());
                ac_tabs(ui, &["Aydınlatma", "Güç"], &mut tab);
                match tab {
                    0 => coming(ui, "Aydınlatma", &["Statik", "Nefes Alıp Verme", "Yanıp sönme", "Renk döngüsü", "Gökkuşağı"], "Parlaklık ve renk"),
                    _ => power_tab(ui, s.headset.as_ref(), &["2 Dakika", "3 Dakika", "5 Dakika", "10 Dakika", "15 Dakika", "Kapalı"]),
                }
            }
        }
        self.tabs.insert(d, tab);
    }

    fn cooler_fans(&mut self, ui: &mut egui::Ui, s: &Snapshot) {
        if s.corsair_running {
            ac_row(ui, "Corsair servisi açık", Some("Çakışma olmaması için GearHub soğutucuya ayar göndermiyor. Ayarlar sayfasından kapatabilirsin."), |_| {});
        }
        section_title(ui, "Fan profili");
        ac_row(ui, "Profil", Some("Fan hızı sıvı sıcaklığına göre ayarlanır"), |ui| {
            let opts = [(FanProfile::Performance, "Performans"), (FanProfile::Balanced, "Dengeli"), (FanProfile::Quiet, "Sessiz")];
            if let Some(p) = option_buttons(ui, self.cfg.fan, &opts) {
                self.cfg.fan = p;
                self.apply();
            }
        });
        egui::Frame::new().fill(ROW_BG).inner_margin(Margin::symmetric(24, 16)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            curve_chart(ui, self.cfg.fan.curve(), s.aio.map(|a| a.liquid_c));
            ui.label(RichText::new("Güvenlik: sıvı 60 °C'ye ulaşırsa fanlar her durumda %100 çalışır.").size(12.0).color(DIM));
        });
    }

    fn cooler_pump(&mut self, ui: &mut egui::Ui, s: &Snapshot) {
        section_title(ui, "Pompa");
        ac_row(ui, "Pompa modu", s.aio.map(|a| format!("Şu an {} rpm", a.pump_rpm)).as_deref(), |ui| {
            let opts = [(PumpMode::Extreme, "Ekstrem"), (PumpMode::Balanced, "Dengeli"), (PumpMode::Quiet, "Sessiz")];
            if let Some(p) = option_buttons(ui, self.cfg.pump, &opts) {
                self.cfg.pump = p;
                self.apply();
            }
        });
    }

    fn cooler_status(&mut self, ui: &mut egui::Ui, s: &Snapshot) {
        section_title(ui, "Durum");
        let a = s.aio;
        ac_row(ui, "Sıvı sıcaklığı", None, |ui| {
            ui.label(RichText::new(a.map_or("—".into(), |a| format!("{:.1} °C", a.liquid_c))).size(18.0).color(temp_color(a.map(|a| a.liquid_c))));
        });
        ac_row(ui, "Fan 1", None, |ui| {
            ui.label(RichText::new(a.map_or("—".into(), |a| format!("{} rpm", a.fan1_rpm))).size(18.0).color(TXT));
        });
        ac_row(ui, "Fan 2", None, |ui| {
            ui.label(RichText::new(a.map_or("—".into(), |a| format!("{} rpm", a.fan2_rpm))).size(18.0).color(TXT));
        });
        ac_row(ui, "Pompa", None, |ui| {
            ui.label(RichText::new(a.map_or("—".into(), |a| format!("{} rpm", a.pump_rpm))).size(18.0).color(TXT));
        });
        ac_row(ui, "Cihaz yazılımı", None, |ui| {
            ui.label(RichText::new(s.aio_fw.clone().unwrap_or("—".into())).color(DIM));
        });
    }

    fn page_settings(&mut self, ui: &mut egui::Ui, s: &Snapshot) {
        ui.label(RichText::new("Ayarlar").size(26.0).strong().color(TXT));
        ui.add_space(14.0);
        section_title(ui, "Genel");
        let mut auto = self.autostart;
        ac_row(ui, "Windows ile birlikte başlat", Some("Bilgisayar açılınca GearHub tepside başlar"), |ui| {
            if toggle(ui, &mut auto, true) {
                set_autostart(auto);
            }
        });
        if auto != self.autostart {
            self.autostart = autostart_enabled();
        }
        ac_row(ui, "Düşük pil bildirimi", Some("Pil %20 ve %10'un altına düşünce Windows bildirimi gösterilir"), |ui| {
            let mut on = true;
            toggle(ui, &mut on, false);
        });
        section_title(ui, "Corsair servisi");
        let running = s.corsair_running;
        let mut click = false;
        ac_row(
            ui,
            if running { "Açık — soğutucuyu Corsair yönetiyor" } else { "Kapalı — soğutucuyu GearHub yönetiyor" },
            Some("Corsair servisi açıkken GearHub soğutucuya ayar göndermez"),
            |ui| {
                if ui.button(if running { "Kapat (yönetici)" } else { "Geri aç" }).clicked() {
                    click = true;
                }
            },
        );
        if click {
            set_corsair_service(!running);
            let _ = self.cmd.send(Cmd::Refresh);
        }
        section_title(ui, "Hakkında");
        ac_row(ui, &format!("GearHub v{}", env!("CARGO_PKG_VERSION")), Some("Cihaz yazılımı (firmware) yüklemez; yalnızca belgelenmiş ayar komutlarını gönderir"), |ui| {
            if ui.button("Şimdi yenile").clicked() {
                let _ = self.cmd.send(Cmd::Refresh);
            }
        });
    }

    /// Tray flyout, modelled on Armoury Crate's battery panel.
    fn flyout(&mut self, ui: &mut egui::Ui, s: &Snapshot) {
        let full = ui.max_rect();
        ui.painter().rect_filled(full, 0.0, Color32::from_rgb(43, 43, 43));
        ui.painter().rect_stroke(full, 0.0, Stroke::new(1.0, Color32::from_rgb(70, 70, 70)), egui::StrokeKind::Inside);
        let mut open: Option<Dev> = None;
        egui::Frame::new().inner_margin(Margin::symmetric(18, 14)).show(ui, |ui| {
            ui.set_width(FLYOUT_W - 36.0);
            let entries: [(Dev, &str, &str); 4] = [
                (Dev::Headset, "ROG DELTA II", "RF 2.4GHz"),
                (Dev::Keyboard, "ROG AZOTH", "RF 2.4GHz"),
                (Dev::Mouse, "ROG GLADIUS III WIRELESS AIMPOINT", "RF 2.4GHz"),
                (Dev::Cooler, "H100i PLATINUM", "USB"),
            ];
            for (i, (d, name, link)) in entries.iter().enumerate() {
                if i > 0 {
                    ui.add_space(6.0);
                    let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
                    ui.painter().line_segment([r.left_center(), r.right_center()], Stroke::new(1.0, Color32::from_rgb(90, 90, 90)));
                    ui.add_space(8.0);
                }
                ui.label(RichText::new(*name).size(15.0).color(TXT));
                ui.add_space(2.0);
                egui::Frame::new()
                    .fill(Color32::from_rgb(62, 62, 62))
                    .corner_radius(CornerRadius::same(2))
                    .inner_margin(Margin::symmetric(8, 3))
                    .show(ui, |ui| {
                        ui.label(RichText::new(*link).size(12.0).color(TXT));
                    });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.add_space(12.0);
                    match d {
                        Dev::Cooler => {
                            let t = s.aio.map(|a| a.liquid_c);
                            ui.label(RichText::new(t.map_or("—".into(), |t| format!("{t:.1} °C"))).size(20.0).color(temp_color(t)));
                            if let Some(a) = s.aio {
                                ui.label(RichText::new(format!("fan {} · pompa {} rpm", a.fan1_rpm, a.pump_rpm)).size(12.0).color(DIM));
                            }
                        }
                        _ => {
                            let b = match d {
                                Dev::Headset => s.headset,
                                Dev::Keyboard => s.keyboard,
                                _ => s.mouse,
                            };
                            big_battery(ui, b.as_ref());
                        }
                    }
                });
                ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                    if ui.add(egui::Label::new(RichText::new("Ayrıntılar için  ▶").size(12.5).underline().color(TXT)).sense(Sense::click())).clicked() {
                        open = Some(*d);
                    }
                });
            }
        });
        if let Some(d) = open {
            self.page = Page::Device(d);
            let ctx = ui.ctx().clone();
            self.set_mode(&ctx, Mode::Full);
        }
    }
}

fn power_tab(ui: &mut egui::Ui, b: Option<&Battery>, sleep_opts: &[&str]) {
    section_title(ui, "Kablosuz Güç Tasarrufu Seçenekleri");
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.add_space(30.0);
        big_battery(ui, b);
    });
    ui.add_space(14.0);
    ac_row(ui, "Pil bildirimi", Some("Pil %20 ve %10'un altına düşünce GearHub Windows bildirimi gösterir"), |ui| {
        let mut on = true;
        toggle(ui, &mut on, false);
    });
    ac_row(ui, "Uyku modundan önce boşta kalma süresi", Some(&format!("Seçenekler: {}", sleep_opts.join(", "))), |ui| disabled_combo(ui, "yakında"));
}

fn coming(ui: &mut egui::Ui, title: &str, effects: &[&str], extra: &str) {
    section_title(ui, title);
    ui.horizontal_wrapped(|ui| {
        for e in effects {
            egui::Frame::new()
                .stroke(Stroke::new(1.0, Color32::from_rgb(70, 70, 70)))
                .inner_margin(Margin::symmetric(14, 10))
                .show(ui, |ui| {
                    ui.label(RichText::new(*e).color(DIM));
                });
        }
    });
    ui.add_space(10.0);
    ac_row(ui, extra, Some("Bu ayarlar cihaz üzerinde test edildikten sonra etkinleşecek"), |ui| disabled_combo(ui, "yakında"));
}
