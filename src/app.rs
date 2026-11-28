//! GearHub window (egui) + tray. One root window with three modes:
//! Hidden (tray only), Flyout (battery panel above the tray, like Armoury
//! Crate's) and Full (the main app). Closing the window hides it to the tray.

use crate::aio::PumpMode;
use crate::config::{self, Config, FanProfile};
use crate::worker::{self, Battery, Cmd, Shared, Snapshot};
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontId, Layout, Margin, Pos2, Rect, RichText, Sense, Stroke, Vec2,
    ViewportCommand, WindowLevel,
};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Mutex;
use std::thread;
use tray_icon::menu::{Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

// ---- palette (dark, ROG-like red accent) ----
const BG: Color32 = Color32::from_rgb(14, 15, 18);
const SIDEBAR: Color32 = Color32::from_rgb(9, 10, 12);
const CARD: Color32 = Color32::from_rgb(23, 25, 30);
const CARD_HI: Color32 = Color32::from_rgb(31, 34, 41);
const LINE: Color32 = Color32::from_rgb(40, 43, 52);
const DIM: Color32 = Color32::from_rgb(140, 144, 154);
const RED: Color32 = Color32::from_rgb(229, 23, 63);
const GOOD: Color32 = Color32::from_rgb(76, 200, 120);
const WARN: Color32 = Color32::from_rgb(255, 168, 38);
const BAD: Color32 = Color32::from_rgb(240, 64, 64);
const COOL: Color32 = Color32::from_rgb(64, 156, 255);

const FLYOUT_W: f32 = 360.0;
const FLYOUT_H: f32 = 520.0;

#[derive(PartialEq, Eq, Clone, Copy)]
enum Page {
    Home,
    Devices,
    Settings,
}

#[derive(PartialEq, Eq, Clone, Copy)]
enum Dev {
    Cooler,
    Mouse,
    Keyboard,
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
    dev: Dev,
    mode: Mode,
    flyout_focused_once: bool,
    tray: TrayIcon,
    tray_rx: Receiver<TrayMsg>,
    id_open: MenuId,
    id_quit: MenuId,
    autostart: bool,
    last_tip: String,
    last_band: u8,
}

// ---------------------------------------------------------------- helpers

fn temp_color(t: Option<f32>) -> Color32 {
    match t {
        None => Color32::from_rgb(120, 122, 130),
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
    } else if b.pct <= 40 {
        WARN
    } else {
        Color32::from_rgb(220, 222, 228)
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
            let (r, g, b) = if inner { (20, 22, 28) } else { (c.r(), c.g(), c.b()) };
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

/// Work area (screen minus taskbar) in physical pixels.
fn work_area() -> Rect {
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::UI::WindowsAndMessaging::{SystemParametersInfoW, SPI_GETWORKAREA};
    let mut r = RECT { left: 0, top: 0, right: 1920, bottom: 1040 };
    unsafe { SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut r as *mut RECT as *mut _, 0) };
    Rect::from_min_max(Pos2::new(r.left as f32, r.top as f32), Pos2::new(r.right as f32, r.bottom as f32))
}

// ---------------------------------------------------------------- drawing

fn style(ctx: &egui::Context) {
    let mut v = egui::Visuals::dark();
    v.panel_fill = BG;
    v.window_fill = BG;
    v.extreme_bg_color = Color32::from_rgb(10, 11, 14);
    v.selection.bg_fill = RED.gamma_multiply(0.4);
    v.selection.stroke = Stroke::new(1.0, RED);
    v.widgets.inactive.weak_bg_fill = CARD_HI;
    v.widgets.inactive.bg_fill = CARD_HI;
    v.widgets.hovered.weak_bg_fill = Color32::from_rgb(44, 48, 58);
    v.widgets.active.weak_bg_fill = RED.gamma_multiply(0.6);
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, LINE);
    ctx.set_visuals(v);
    ctx.all_styles_mut(|s| {
        s.spacing.item_spacing = Vec2::new(10.0, 8.0);
        s.spacing.button_padding = Vec2::new(14.0, 7.0);
        s.text_styles.insert(egui::TextStyle::Body, FontId::proportional(14.5));
        s.text_styles.insert(egui::TextStyle::Button, FontId::proportional(14.5));
    });
}

fn card(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) -> egui::Response {
    egui::Frame::new()
        .fill(CARD)
        .stroke(Stroke::new(1.0, LINE))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::same(18))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .response
}

fn section(ui: &mut egui::Ui, t: &str) {
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(Vec2::new(3.0, 16.0), Sense::hover());
        ui.painter().rect_filled(r, 0.0, RED);
        ui.label(RichText::new(t).size(13.0).strong().color(DIM));
    });
    ui.add_space(4.0);
}

fn chip(ui: &mut egui::Ui, text: &str) {
    egui::Frame::new()
        .fill(Color32::from_rgb(44, 46, 54))
        .corner_radius(CornerRadius::same(3))
        .inner_margin(Margin::symmetric(8, 3))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(12.0).color(Color32::from_rgb(210, 212, 218)));
        });
}

/// Battery glyph: outline, cap and proportional fill.
fn battery_icon(ui: &mut egui::Ui, b: Option<&Battery>, size: Vec2) {
    let (r, _) = ui.allocate_exact_size(size, Sense::hover());
    let p = ui.painter();
    let body = Rect::from_min_size(r.min, Vec2::new(size.x - 4.0, size.y));
    let col = b.map_or(DIM, bat_color);
    p.rect_stroke(body, CornerRadius::same(2), Stroke::new(1.6, col), egui::StrokeKind::Inside);
    let cap = Rect::from_min_size(Pos2::new(body.right(), body.center().y - size.y * 0.2), Vec2::new(3.0, size.y * 0.4));
    p.rect_filled(cap, 1.0, col);
    if let Some(b) = b {
        let inner = body.shrink(3.0);
        let w = inner.width() * (b.pct as f32 / 100.0).clamp(0.0, 1.0);
        p.rect_filled(Rect::from_min_size(inner.min, Vec2::new(w, inner.height())), 1.0, col);
    }
}

fn battery_text(b: Option<&Battery>) -> (String, Color32) {
    match b {
        Some(b) if !b.live => (format!("{}%  · uykuda", b.pct), DIM),
        Some(b) if b.charging => (format!("{}%  · şarj oluyor", b.pct), GOOD),
        Some(b) => (format!("{}%", b.pct), bat_color(b)),
        None => ("Bağlı değil".into(), DIM),
    }
}

fn gauge(ui: &mut egui::Ui, value: Option<f32>, min: f32, max: f32, label: &str, unit: &str, color: Color32) {
    let size = Vec2::new(ui.available_width().min(190.0), 150.0);
    let (r, _) = ui.allocate_exact_size(size, Sense::hover());
    let p = ui.painter();
    let c = Pos2::new(r.center().x, r.top() + 82.0);
    let rad = 62.0;
    let arc = |from: f32, to: f32| -> Vec<Pos2> {
        let n = 48;
        (0..=n)
            .map(|i| {
                let a = (150.0 + (from + (to - from) * i as f32 / n as f32) * 240.0).to_radians();
                Pos2::new(c.x + rad * a.cos(), c.y + rad * a.sin())
            })
            .collect()
    };
    p.add(egui::Shape::line(arc(0.0, 1.0), Stroke::new(9.0, Color32::from_rgb(38, 41, 50))));
    if let Some(v) = value {
        let f = ((v - min) / (max - min)).clamp(0.0, 1.0);
        if f > 0.0 {
            p.add(egui::Shape::line(arc(0.0, f), Stroke::new(9.0, color)));
        }
    }
    let txt = value.map_or("-".to_string(), |v| format!("{v:.1}"));
    p.text(c, Align2::CENTER_CENTER, txt, FontId::proportional(30.0), Color32::WHITE);
    p.text(c + Vec2::new(0.0, 24.0), Align2::CENTER_CENTER, unit, FontId::proportional(13.0), DIM);
    p.text(Pos2::new(c.x, r.bottom() - 8.0), Align2::CENTER_CENTER, label, FontId::proportional(13.0), DIM);
}

fn temp_chart(ui: &mut egui::Ui, hist: &[(f32, f32)], h: f32) {
    let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), h), Sense::hover());
    let p = ui.painter();
    p.rect_filled(r, CornerRadius::same(4), Color32::from_rgb(17, 18, 22));
    if hist.len() < 2 {
        p.text(r.center(), Align2::CENTER_CENTER, "Veri toplanıyor…", FontId::proportional(13.0), DIM);
        return;
    }
    let t0 = hist[0].0;
    let t1 = hist.last().unwrap().0.max(t0 + 1.0);
    let lo = hist.iter().map(|p| p.1).fold(f32::MAX, f32::min).floor() - 1.0;
    let hi = hist.iter().map(|p| p.1).fold(f32::MIN, f32::max).ceil() + 1.0;
    let pad = Vec2::new(44.0, 12.0);
    let to = |(x, y): (f32, f32)| {
        Pos2::new(
            r.left() + pad.x + (x - t0) / (t1 - t0) * (r.width() - pad.x - 12.0),
            r.bottom() - pad.y - (y - lo) / (hi - lo) * (r.height() - 2.0 * pad.y),
        )
    };
    for k in 0..=2 {
        let v = lo + (hi - lo) * k as f32 / 2.0;
        let y = to((t0, v)).y;
        p.line_segment([Pos2::new(r.left() + pad.x, y), Pos2::new(r.right() - 12.0, y)], Stroke::new(1.0, LINE));
        p.text(Pos2::new(r.left() + 8.0, y), Align2::LEFT_CENTER, format!("{v:.0}°"), FontId::proportional(11.0), DIM);
    }
    let pts: Vec<Pos2> = hist.iter().map(|&q| to(q)).collect();
    p.add(egui::Shape::line(pts, Stroke::new(2.0, RED)));
}

fn curve_chart(ui: &mut egui::Ui, curve: &[(u8, u8)], now_c: Option<f32>) {
    let (outer, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 230.0), Sense::hover());
    let p = ui.painter();
    p.rect_filled(outer, CornerRadius::same(4), Color32::from_rgb(17, 18, 22));
    let r = Rect::from_min_max(outer.min + Vec2::new(48.0, 16.0), outer.max - Vec2::new(18.0, 30.0));
    let (x0, x1) = (25.0f32, 65.0f32);
    let to = |t: f32, d: f32| Pos2::new(r.left() + (t - x0) / (x1 - x0) * r.width(), r.bottom() - d / 100.0 * r.height());
    for d in [0.0, 25.0, 50.0, 75.0, 100.0] {
        let y = to(x0, d).y;
        p.line_segment([Pos2::new(r.left(), y), Pos2::new(r.right(), y)], Stroke::new(1.0, LINE));
        p.text(Pos2::new(r.left() - 8.0, y), Align2::RIGHT_CENTER, format!("{d:.0}%"), FontId::proportional(11.0), DIM);
    }
    for t in [30.0, 40.0, 50.0, 60.0] {
        let x = to(t, 0.0).x;
        p.text(Pos2::new(x, r.bottom() + 8.0), Align2::CENTER_TOP, format!("{t:.0} °C"), FontId::proportional(11.0), DIM);
    }
    let mut pts = vec![to(x0, curve[0].1 as f32)];
    pts.extend(curve.iter().map(|&(t, d)| to(t as f32, d as f32)));
    pts.push(to(x1, 100.0));
    let mut fill = pts.clone();
    fill.push(to(x1, 0.0));
    fill.push(to(x0, 0.0));
    p.add(egui::Shape::convex_polygon(fill, RED.gamma_multiply(0.08), Stroke::NONE));
    p.add(egui::Shape::line(pts.clone(), Stroke::new(2.5, RED)));
    for q in &pts[1..pts.len() - 1] {
        p.circle_filled(*q, 4.5, Color32::WHITE);
        p.circle_filled(*q, 3.0, RED);
    }
    if let Some(t) = now_c {
        let x = to(t.clamp(x0, x1), 0.0).x;
        p.line_segment([Pos2::new(x, r.top()), Pos2::new(x, r.bottom())], Stroke::new(1.5, WARN));
        p.text(Pos2::new(x + 5.0, r.top()), Align2::LEFT_TOP, format!("şu an {t:.1} °C"), FontId::proportional(11.0), WARN);
    }
}

fn seg_button(ui: &mut egui::Ui, selected: bool, text: &str, w: f32) -> bool {
    let b = egui::Button::new(RichText::new(text).size(14.5).color(if selected { Color32::WHITE } else { DIM }))
        .fill(if selected { RED } else { CARD_HI })
        .corner_radius(CornerRadius::same(4))
        .min_size(Vec2::new(w, 36.0));
    ui.add(b).clicked()
}

// ---------------------------------------------------------------- app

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
            page: Page::Home,
            dev: Dev::Cooler,
            mode: if start_visible { Mode::Full } else { Mode::Hidden },
            flyout_focused_once: false,
            tray,
            tray_rx,
            id_open: open.id().clone(),
            id_quit: quit.id().clone(),
            autostart: autostart_enabled(),
            last_tip: String::new(),
            last_band: 255,
        }
    }

    fn set_mode(&mut self, ctx: &egui::Context, m: Mode) {
        if m == self.mode && m != Mode::Flyout {
            if m == Mode::Full {
                ctx.send_viewport_cmd(ViewportCommand::Focus);
            }
            return;
        }
        match m {
            Mode::Hidden => {
                ctx.send_viewport_cmd(ViewportCommand::Visible(false));
            }
            Mode::Flyout => {
                let ppp = ctx.input(|i| i.viewport().native_pixels_per_point).unwrap_or(1.0);
                let wa = work_area();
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
                let ppp = ctx.input(|i| i.viewport().native_pixels_per_point).unwrap_or(1.0);
                let wa = work_area();
                let size = Vec2::new(1120.0, 740.0);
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
}

impl eframe::App for GearHubApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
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
        // Flyout closes when it loses focus (click anywhere else).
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
            .exact_size(220.0)
            .resizable(false)
            .frame(egui::Frame::new().fill(SIDEBAR).inner_margin(Margin::symmetric(0, 18)))
            .show(ui, |ui| self.sidebar(ui, &s));

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(BG).inner_margin(Margin::symmetric(28, 22)))
            .show(ui, |ui| {
                egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| match self.page {
                    Page::Home => self.page_home(ui, &s),
                    Page::Devices => self.page_devices(ui, &s),
                    Page::Settings => self.page_settings(ui, &s),
                });
            });
    }
}

// ---------------------------------------------------------------- pages

impl GearHubApp {
    fn sidebar(&mut self, ui: &mut egui::Ui, s: &Snapshot) {
        ui.horizontal(|ui| {
            ui.add_space(20.0);
            let (r, _) = ui.allocate_exact_size(Vec2::new(6.0, 26.0), Sense::hover());
            ui.painter().rect_filled(r, 0.0, RED);
            ui.label(RichText::new("GEARHUB").size(21.0).strong().color(Color32::WHITE));
        });
        ui.add_space(26.0);
        for (p, label) in [(Page::Home, "Ana Sayfa"), (Page::Devices, "Cihazlar"), (Page::Settings, "Ayarlar")] {
            let sel = self.page == p;
            let (r, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 44.0), Sense::click());
            let painter = ui.painter();
            if sel {
                painter.rect_filled(r, 0.0, Color32::from_rgb(24, 26, 32));
                painter.rect_filled(Rect::from_min_size(r.min, Vec2::new(4.0, r.height())), 0.0, RED);
            } else if resp.hovered() {
                painter.rect_filled(r, 0.0, Color32::from_rgb(18, 19, 24));
            }
            painter.text(
                Pos2::new(r.left() + 26.0, r.center().y),
                Align2::LEFT_CENTER,
                label,
                FontId::proportional(15.5),
                if sel { Color32::WHITE } else { DIM },
            );
            if resp.clicked() {
                self.page = p;
            }
        }
        ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.add_space(22.0);
                ui.label(RichText::new(format!("v{}", env!("CARGO_PKG_VERSION"))).size(11.0).color(DIM));
            });
            let t = s.aio.map(|a| a.liquid_c);
            ui.horizontal(|ui| {
                ui.add_space(22.0);
                ui.label(RichText::new(t.map_or("Sıvı -".into(), |t| format!("Sıvı {t:.1} °C"))).size(14.0).color(temp_color(t)));
            });
        });
    }

    fn page_home(&mut self, ui: &mut egui::Ui, s: &Snapshot) {
        ui.label(RichText::new("Ana Sayfa").size(26.0).strong().color(Color32::WHITE));
        ui.add_space(8.0);
        section(ui, "SİSTEM DURUMU");
        let t = s.aio.map(|a| a.liquid_c);
        ui.columns(3, |c| {
            card(&mut c[0], |ui| {
                ui.vertical_centered(|ui| gauge(ui, t, 20.0, 70.0, "Sıvı sıcaklığı", "°C", temp_color(t)));
            });
            card(&mut c[1], |ui| {
                let avg = s.aio.map(|a| (a.fan1_rpm as f32 + a.fan2_rpm as f32) / 2.0);
                ui.vertical_centered(|ui| gauge(ui, avg, 0.0, 2500.0, "Radyatör fanları", "rpm", COOL));
            });
            card(&mut c[2], |ui| {
                let pump = s.aio.map(|a| a.pump_rpm as f32);
                ui.vertical_centered(|ui| gauge(ui, pump, 0.0, 3000.0, "Pompa", "rpm", GOOD));
            });
        });
        if s.aio.is_none() && !s.aio_note.is_empty() {
            ui.label(RichText::new(&s.aio_note).color(WARN));
        }
        ui.add_space(10.0);
        card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Sıvı sıcaklığı · son 15 dakika").size(13.0).color(DIM));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if let Some(a) = s.aio {
                        ui.label(RichText::new(format!("Fan 1 {} · Fan 2 {} rpm", a.fan1_rpm, a.fan2_rpm)).size(12.0).color(DIM));
                    }
                });
            });
            temp_chart(ui, &s.temp_history, 150.0);
        });

        ui.add_space(14.0);
        section(ui, "CİHAZLAR");
        let items: [(Dev, &str, &str, Option<Battery>); 3] = [
            (Dev::Headset, "ROG DELTA II", "RF 2.4GHz", s.headset),
            (Dev::Keyboard, "ROG AZOTH", "RF 2.4GHz · OMNI", s.keyboard),
            (Dev::Mouse, "ROG GLADIUS III WIRELESS AIMPOINT", "RF 2.4GHz", s.mouse),
        ];
        ui.columns(3, |c| {
            for (i, (d, name, link, bat)) in items.iter().enumerate() {
                let resp = card(&mut c[i], |ui| {
                    ui.label(RichText::new(*name).size(14.5).strong().color(Color32::WHITE));
                    chip(ui, link);
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        battery_icon(ui, bat.as_ref(), Vec2::new(34.0, 17.0));
                        let (txt, col) = battery_text(bat.as_ref());
                        ui.label(RichText::new(txt).size(18.0).color(col));
                    });
                });
                if resp.interact(Sense::click()).clicked() {
                    self.page = Page::Devices;
                    self.dev = *d;
                }
            }
        });
    }

    fn page_devices(&mut self, ui: &mut egui::Ui, s: &Snapshot) {
        ui.label(RichText::new("Cihazlar").size(26.0).strong().color(Color32::WHITE));
        ui.add_space(10.0);
        // device tabs
        ui.horizontal(|ui| {
            for (d, name, sub) in [
                (Dev::Cooler, "H100i PLATINUM", s.aio.map_or("—".into(), |a| format!("{:.1} °C", a.liquid_c))),
                (Dev::Mouse, "GLADIUS III", battery_text(s.mouse.as_ref()).0),
                (Dev::Keyboard, "AZOTH", battery_text(s.keyboard.as_ref()).0),
                (Dev::Headset, "DELTA II", battery_text(s.headset.as_ref()).0),
            ] {
                let sel = self.dev == d;
                let (r, resp) = ui.allocate_exact_size(Vec2::new(188.0, 64.0), Sense::click());
                let p = ui.painter();
                p.rect_filled(r, CornerRadius::same(4), if sel { CARD_HI } else { CARD });
                if sel {
                    p.rect_filled(Rect::from_min_size(Pos2::new(r.left(), r.bottom() - 3.0), Vec2::new(r.width(), 3.0)), 0.0, RED);
                }
                p.text(r.left_top() + Vec2::new(14.0, 14.0), Align2::LEFT_TOP, name, FontId::proportional(14.5), if sel { Color32::WHITE } else { DIM });
                p.text(r.left_top() + Vec2::new(14.0, 36.0), Align2::LEFT_TOP, sub, FontId::proportional(12.5), DIM);
                if resp.clicked() {
                    self.dev = d;
                }
            }
        });
        ui.add_space(14.0);
        match self.dev {
            Dev::Cooler => self.dev_cooler(ui, s),
            Dev::Mouse => dev_peripheral(ui, "ROG Gladius III Wireless AimPoint", "Fare", s.mouse, "DPI kademeleri, polling hızı, ışık ve güç ayarları"),
            Dev::Keyboard => dev_peripheral(ui, "ROG Azoth (OMNI alıcısı)", "Klavye", s.keyboard, "Işık efektleri, profil ve uyku süresi"),
            Dev::Headset => dev_peripheral(ui, "ROG Delta II", "Kulaklık", s.headset, "Işık ve uyku süresi"),
        }
    }

    fn dev_cooler(&mut self, ui: &mut egui::Ui, s: &Snapshot) {
        if s.corsair_running {
            card(ui, |ui| {
                ui.label(RichText::new("Corsair servisi açık — çakışma olmaması için GearHub soğutucuya ayar göndermiyor. Ayarlar sayfasından kapatabilirsin.").color(WARN));
            });
            ui.add_space(10.0);
        }
        section(ui, "FAN PROFİLİ");
        card(ui, |ui| {
            ui.horizontal(|ui| {
                let mut ch = None;
                for (p, l) in [(FanProfile::Quiet, "Sessiz"), (FanProfile::Balanced, "Dengeli"), (FanProfile::Performance, "Performans")] {
                    if seg_button(ui, self.cfg.fan == p, l, 140.0) && self.cfg.fan != p {
                        ch = Some(p);
                    }
                }
                if let Some(p) = ch {
                    self.cfg.fan = p;
                    self.apply();
                }
            });
            ui.add_space(8.0);
            curve_chart(ui, self.cfg.fan.curve(), s.aio.map(|a| a.liquid_c));
            ui.label(RichText::new("Fan hızı sıvı sıcaklığına göre ayarlanır. Güvenlik: 60 °C'de fanlar her durumda %100.").size(12.0).color(DIM));
        });
        ui.add_space(10.0);
        section(ui, "POMPA");
        card(ui, |ui| {
            ui.horizontal(|ui| {
                let mut ch = None;
                for (p, l) in [(PumpMode::Quiet, "Sessiz"), (PumpMode::Balanced, "Dengeli"), (PumpMode::Extreme, "Ekstrem")] {
                    if seg_button(ui, self.cfg.pump == p, l, 140.0) && self.cfg.pump != p {
                        ch = Some(p);
                    }
                }
                if let Some(p) = ch {
                    self.cfg.pump = p;
                    self.apply();
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if let Some(fw) = &s.aio_fw {
                        ui.label(RichText::new(format!("Cihaz yazılımı {fw}")).size(12.0).color(DIM));
                    }
                    if let Some(a) = s.aio {
                        ui.label(RichText::new(format!("{} rpm", a.pump_rpm)).size(15.0).color(Color32::WHITE));
                    }
                });
            });
        });
    }

    fn page_settings(&mut self, ui: &mut egui::Ui, s: &Snapshot) {
        ui.label(RichText::new("Ayarlar").size(26.0).strong().color(Color32::WHITE));
        ui.add_space(8.0);
        section(ui, "GENEL");
        card(ui, |ui| {
            if ui.checkbox(&mut self.autostart, "Windows ile birlikte başlat (tepside)").changed() {
                set_autostart(self.autostart);
                self.autostart = autostart_enabled();
            }
            ui.label(RichText::new("Pil %20 ve %10'un altına düşünce Windows bildirimi gösterilir.").size(12.0).color(DIM));
        });
        ui.add_space(10.0);
        section(ui, "CORSAIR SERVİSİ");
        card(ui, |ui| {
            if s.corsair_running {
                ui.label(RichText::new("Açık — soğutucuyu Corsair yönetiyor.").color(WARN));
                if ui.button("Corsair servisini kapat (yönetici izni)").clicked() {
                    set_corsair_service(false);
                    let _ = self.cmd.send(Cmd::Refresh);
                }
            } else {
                ui.label(RichText::new("Kapalı — soğutucuyu GearHub yönetiyor.").color(GOOD));
                if ui.button("Corsair servisini geri aç").clicked() {
                    set_corsair_service(true);
                    let _ = self.cmd.send(Cmd::Refresh);
                }
            }
        });
        ui.add_space(10.0);
        section(ui, "HAKKINDA");
        card(ui, |ui| {
            ui.label("GearHub, Armoury Crate ve Corsair servislerinin yerine çalışan hafif kontrol uygulaması.");
            ui.label(RichText::new("Cihaz yazılımı (firmware) yüklemez; yalnızca belgelenmiş ayar komutları gönderir.").size(12.0).color(DIM));
            if ui.button("Şimdi yenile").clicked() {
                let _ = self.cmd.send(Cmd::Refresh);
            }
        });
    }

    /// Tray flyout, modelled on Armoury Crate's battery panel.
    fn flyout(&mut self, ui: &mut egui::Ui, s: &Snapshot) {
        let full = ui.max_rect();
        ui.painter().rect_filled(full, 0.0, Color32::from_rgb(32, 33, 37));
        ui.painter().rect_stroke(full, 0.0, Stroke::new(1.0, Color32::from_rgb(60, 62, 70)), egui::StrokeKind::Inside);
        let mut open_dev: Option<Dev> = None;
        egui::Frame::new().inner_margin(Margin::symmetric(18, 14)).show(ui, |ui| {
            ui.set_width(FLYOUT_W - 36.0);
            let block = |ui: &mut egui::Ui, name: &str, link: &str, body: &mut dyn FnMut(&mut egui::Ui)| -> bool {
                ui.label(RichText::new(name).size(15.0).color(Color32::WHITE));
                ui.add_space(2.0);
                chip(ui, link);
                ui.add_space(4.0);
                body(ui);
                let mut clicked = false;
                ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                    if ui.add(egui::Label::new(RichText::new("Ayrıntılar için  ▶").size(12.5).underline().color(Color32::WHITE)).sense(Sense::click())).clicked() {
                        clicked = true;
                    }
                });
                ui.add_space(4.0);
                ui.separator();
                ui.add_space(4.0);
                clicked
            };
            // cooler
            if block(ui, "H100i PLATINUM", "USB", &mut |ui| {
                ui.horizontal(|ui| {
                    let t = s.aio.map(|a| a.liquid_c);
                    ui.label(RichText::new(t.map_or("—".into(), |t| format!("{t:.1} °C"))).size(20.0).color(temp_color(t)));
                    if let Some(a) = s.aio {
                        ui.label(RichText::new(format!("  fan {} · pompa {} rpm", a.fan1_rpm, a.pump_rpm)).size(12.5).color(DIM));
                    }
                });
            }) {
                open_dev = Some(Dev::Cooler);
            }
            for (d, name, bat) in [
                (Dev::Headset, "ROG DELTA II", s.headset),
                (Dev::Keyboard, "ROG AZOTH", s.keyboard),
                (Dev::Mouse, "ROG GLADIUS III WIRELESS AIMPOINT", s.mouse),
            ] {
                if block(ui, name, "RF 2.4GHz", &mut |ui| {
                    ui.horizontal(|ui| {
                        battery_icon(ui, bat.as_ref(), Vec2::new(30.0, 15.0));
                        let (txt, col) = battery_text(bat.as_ref());
                        ui.label(RichText::new(txt).size(18.0).color(col));
                    });
                }) {
                    open_dev = Some(d);
                }
            }
        });
        if let Some(d) = open_dev {
            self.page = Page::Devices;
            self.dev = d;
            let ctx = ui.ctx().clone();
            self.set_mode(&ctx, Mode::Full);
        }
    }
}

fn dev_peripheral(ui: &mut egui::Ui, model: &str, kind: &str, bat: Option<Battery>, coming: &str) {
    section(ui, &kind.to_uppercase());
    card(ui, |ui| {
        ui.label(RichText::new(model).size(17.0).strong().color(Color32::WHITE));
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            battery_icon(ui, bat.as_ref(), Vec2::new(40.0, 20.0));
            let (txt, col) = battery_text(bat.as_ref());
            ui.label(RichText::new(txt).size(22.0).color(col));
        });
        if let Some(b) = bat {
            if !b.live {
                ui.label(RichText::new("Cihaz uykuda veya kapsama dışında; son okunan değer gösteriliyor.").size(12.0).color(DIM));
            }
        }
    });
    ui.add_space(10.0);
    section(ui, "AYARLAR");
    card(ui, |ui| {
        ui.label(RichText::new(format!("{coming} — cihaz üzerinde test edildikten sonra burada açılacak.")).color(DIM));
    });
}
