//! GearHub window (egui) + tray, styled after Armoury Crate's layout:
//! grey sidebar with gold section headers, black content area, device photo
//! grid, device pages with red-underlined tabs and clipped-corner setting rows.
//! Root window modes: Hidden (tray), Flyout (battery panel), Full.

use crate::aio::PumpMode;
use crate::config::{self, Config, FanProfile};
use crate::images;
use crate::fwcheck;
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
    Aura,
    Scenario,
    Macros,
    Games,
    Tools,
    Features,
    User,
    Settings,
}

#[derive(PartialEq, Eq, Clone, Copy, Hash, Debug)]
enum Dev {
    Motherboard,
    Omni,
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
    assets: crate::acui::Assets,
    collapsed: bool,
    sel: HashMap<&'static str, usize>,
    flags: HashMap<&'static str, bool>,
    texts: HashMap<&'static str, String>,
    keys: HashMap<(Dev, &'static str), &'static str>,
    cpu: String,
    bios: String,
    games: Option<Vec<crate::games::Game>>,
    game_rx: Option<Receiver<crate::games::Art>>,
    game_art: HashMap<String, TextureHandle>,
    titlebar_done: bool,
    /// a mouse settings read was requested for the current visit of the mouse page
    mouse_req: bool,
    hs_req: bool,
    kb_req: bool,
    /// firmware versions + ASUS check requested for this visit
    fw_req: bool,
    /// microphone effects (Fortemedia APO) read requested for this visit
    mic_req: bool,
}

#[path = "acpages.rs"]
mod acpages;
#[path = "devpages.rs"]
mod devpages;

fn bios_version() -> String {
    worker::hidden("reg", &["query", r"HKLM\HARDWARE\DESCRIPTION\System\BIOS", "/v", "BIOSVersion"])
        .and_then(|o| o.lines().find(|l| l.contains("BIOSVersion")).map(|l| l.split("REG_SZ").nth(1).unwrap_or("").trim().to_string()))
        .unwrap_or_default()
}

/// Dark caption like AC (#181818) on Windows 11.
fn dark_titlebar() -> bool {
    use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;
    use windows_sys::Win32::UI::WindowsAndMessaging::FindWindowW;
    let title: Vec<u16> = "GearHub".encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let hwnd = FindWindowW(std::ptr::null(), title.as_ptr());
        if hwnd.is_null() {
            return false;
        }
        let on: i32 = 1;
        DwmSetWindowAttribute(hwnd, 20, &on as *const i32 as _, 4);
        let col: u32 = 0x0018_1818;
        DwmSetWindowAttribute(hwnd, 35, &col as *const u32 as _, 4);
        let txt: u32 = 0x00F2_F2F2;
        DwmSetWindowAttribute(hwnd, 36, &txt as *const u32 as _, 4);
        // no OS frame: ask DWM for Windows 11 rounded corners and the drop shadow
        let round: i32 = 2; // DWMWCP_ROUND
        DwmSetWindowAttribute(hwnd, 33, &round as *const i32 as _, 4);
        let m = windows_sys::Win32::UI::Controls::MARGINS { cxLeftWidth: 0, cxRightWidth: 0, cyTopHeight: 1, cyBottomHeight: 0 };
        windows_sys::Win32::Graphics::Dwm::DwmExtendFrameIntoClientArea(hwnd, &m);
    }
    true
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


/// The GearHub logo (`logo/gearhub-256.png`, embedded) at `n`x`n` RGBA.
/// With `tint`, the white gear takes that colour and the blue dots stay.
pub fn logo_rgba(n: u32, tint: Option<Color32>) -> Vec<u8> {
    static LOGO: std::sync::OnceLock<image::RgbaImage> = std::sync::OnceLock::new();
    let src = LOGO.get_or_init(|| {
        image::load_from_memory(include_bytes!("../logo/gearhub-256.png")).map(|i| i.to_rgba8()).unwrap_or_else(|_| image::RgbaImage::new(256, 256))
    });
    let mut img = image::imageops::resize(src, n, n, image::imageops::FilterType::Lanczos3);
    if let Some(c) = tint {
        for p in img.pixels_mut() {
            let [r, g, b, _] = p.0;
            // near-white, unsaturated pixels belong to the gear body
            if r.min(g).min(b) > 150 && r.max(g).max(b) - r.min(g).min(b) < 40 {
                let k = r.min(g).min(b) as f32 / 255.0;
                p.0[0] = (c.r() as f32 * k) as u8;
                p.0[1] = (c.g() as f32 * k) as u8;
                p.0[2] = (c.b() as f32 * k) as u8;
            }
        }
    }
    img.into_raw()
}

/// Tray icon: the logo, with the gear coloured by the liquid temperature once known.
fn tray_icon_for(t: Option<f32>) -> Icon {
    Icon::from_rgba(logo_rgba(32, t.map(|t| temp_color(Some(t)))), 32, 32).expect("icon")
}

/// eframe does not run `update()` while its window is hidden (Windows sends no
/// paint messages to invisible windows), so a tray click or a "show" request
/// would sit in the channel forever. Make our own top-level window visible
/// without activating it; the next frame then applies the requested mode.
fn wake_window() {
    use windows_sys::Win32::Foundation::{HWND, LPARAM};
    use windows_sys::Win32::UI::WindowsAndMessaging::{EnumWindows, GetWindowThreadProcessId, IsWindowVisible, ShowWindow, GetWindow, GW_OWNER, SW_SHOWNA};
    unsafe extern "system" fn each(h: HWND, out: LPARAM) -> i32 {
        let mut pid = 0u32;
        unsafe {
            GetWindowThreadProcessId(h, &mut pid);
            if pid == std::process::id() && GetWindow(h, GW_OWNER).is_null() {
                let mut title = [0u16; 16];
                let n = windows_sys::Win32::UI::WindowsAndMessaging::GetWindowTextW(h, title.as_mut_ptr(), 16);
                if String::from_utf16_lossy(&title[..n.max(0) as usize]) == "GearHub" {
                    *(out as *mut HWND) = h;
                    return 0;
                }
            }
        }
        1
    }
    let mut hwnd: HWND = std::ptr::null_mut();
    unsafe {
        EnumWindows(Some(each), &mut hwnd as *mut HWND as LPARAM);
        if !hwnd.is_null() && IsWindowVisible(hwnd) == 0 {
            ShowWindow(hwnd, SW_SHOWNA);
        }
    }
}

/// Named event a second instance sets to bring this one's window up.
pub const SHOW_EVENT: &str = r"Local\GearHubShow";

static HIDDEN_GEN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// While only the tray icon is showing, most of the working set is idle
/// OpenGL/NVIDIA driver pages (~100 MB). A few seconds after the window hides
/// (and it is still hidden) hand them back to Windows; the tray itself then
/// runs in about 12 MB. They page back in when the window opens again.
fn trim_when_hidden(hidden: bool) {
    use std::sync::atomic::Ordering;
    let gen = HIDDEN_GEN.fetch_add(1, Ordering::SeqCst) + 1;
    if !hidden {
        return;
    }
    thread::spawn(move || {
        thread::sleep(std::time::Duration::from_secs(3));
        if HIDDEN_GEN.load(Ordering::SeqCst) == gen {
            unsafe {
                windows_sys::Win32::System::ProcessStatus::K32EmptyWorkingSet(windows_sys::Win32::System::Threading::GetCurrentProcess());
            }
        }
    });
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

// ================================================================ app

impl GearHubApp {
    pub fn new(cc: &eframe::CreationContext<'_>, start_visible: bool) -> Self {
        let ctx = cc.egui_ctx.clone();
        style(&ctx);
        crate::acui::install_fonts(&ctx);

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
        // keep a local copy of the AC artwork so the UI survives uninstalling AC
        thread::spawn(crate::assets::sync);

        let menu = Menu::new();
        let open = MenuItem::new("GearHub'ı aç", true, None);
        let quit = MenuItem::new("Çıkış", true, None);
        let _ = menu.append(&open);
        let _ = menu.append(&PredefinedMenuItem::separator());
        let _ = menu.append(&quit);
        // At logon the shell may not accept the icon yet: retry for ~30 s.
        let mut tries = 0;
        let tray = loop {
            match TrayIconBuilder::new()
                .with_menu(Box::new(menu.clone()))
                .with_menu_on_left_click(false)
                .with_tooltip("GearHub")
                .with_icon(tray_icon_for(None))
                .build()
            {
                Ok(t) => break t,
                Err(e) if tries < 30 => {
                    tries += 1;
                    crate::log(&format!("tray icon not ready ({e}), retry {tries}"));
                    thread::sleep(std::time::Duration::from_secs(1));
                }
                Err(e) => panic!("tray icon: {e}"),
            }
        };

        let (tray_tx, tray_rx) = mpsc::channel::<TrayMsg>();
        {
            let tx = Mutex::new(tray_tx.clone());
            let c = ctx.clone();
            MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |e: MenuEvent| {
                let _ = tx.lock().unwrap().send(TrayMsg::Menu(e.id));
                wake_window();
                c.request_repaint();
            })));
        }
        {
            // a second `gearhub.exe` (Start menu, shortcut) signals this event instead
            // of starting another copy; open the window like a tray double-click
            let tx = tray_tx.clone();
            let c = ctx.clone();
            thread::spawn(move || {
                use windows_sys::Win32::System::Threading::{CreateEventW, WaitForSingleObject, INFINITE};
                let name: Vec<u16> = SHOW_EVENT.encode_utf16().chain(std::iter::once(0)).collect();
                let ev = unsafe { CreateEventW(std::ptr::null(), 0, 0, name.as_ptr()) };
                if ev.is_null() {
                    return;
                }
                loop {
                    if unsafe { WaitForSingleObject(ev, INFINITE) } != 0 {
                        return;
                    }
                    if tx.send(TrayMsg::DoubleClick).is_err() {
                        return;
                    }
                    wake_window();
                    c.request_repaint();
                }
            });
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
                    wake_window();
                    c.request_repaint();
                }
            }));
        }

        if !start_visible {
            trim_when_hidden(true);
        }
        GearHubApp {
            shared,
            cmd: cmd_tx,
            cfg,
            page: acpages::page_from_index(if cfg.start_page == 0 { cfg.last_page } else { cfg.start_page }),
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
            assets: crate::acui::Assets::new(),
            collapsed: false,
            sel: HashMap::new(),
            flags: HashMap::new(),
            texts: HashMap::new(),
            keys: HashMap::new(),
            cpu: crate::sys::cpu_name(),
            bios: bios_version(),
            games: None,
            game_rx: None,
            game_art: HashMap::new(),
            titlebar_done: false,
            mouse_req: false,
            hs_req: false,
            kb_req: false,
            fw_req: false,
            mic_req: false,
        }
    }

    fn set_mode(&mut self, ctx: &egui::Context, m: Mode) {
        // Hidden is always re-applied: the window can be shown from outside
        // (ShowWindow by another tool) while we still think it is hidden.
        if m == self.mode && m != Mode::Flyout && m != Mode::Hidden {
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
                let size = Vec2::new(1552.0, 866.0).min(Vec2::new(wa.width() / ppp - 16.0, wa.height() / ppp - 48.0));
                let pos = Pos2::new((wa.center().x / ppp - size.x / 2.0).max(0.0), (wa.center().y / ppp - size.y / 2.0).max(0.0));
                ctx.send_viewport_cmd(ViewportCommand::WindowLevel(WindowLevel::Normal));
                // GearHub draws its own title bar (acpages::title_bar)
                ctx.send_viewport_cmd(ViewportCommand::Decorations(false));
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
        trim_when_hidden(m == Mode::Hidden);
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
        // "a|b": prefer a, fall back to b.
        let tex = key.split('|').find_map(|k| self.img.get(k));
        let key = key.rsplit('|').next().unwrap_or(key);
        match tex {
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
        if let Some(rx) = &self.game_rx {
            while let Ok(a) = rx.try_recv() {
                let ci = egui::ColorImage::from_rgba_unmultiplied(a.size, &a.rgba);
                let tex = ctx.load_texture(format!("game{}", a.appid), ci, egui::TextureOptions::LINEAR);
                self.game_art.insert(a.appid, tex);
            }
        }
        if self.mode == Mode::Full && !self.titlebar_done {
            self.titlebar_done = dark_titlebar();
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
        self.ac_shell(ui, &s);
    }
}

// ================================================================ pages

impl GearHubApp {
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

