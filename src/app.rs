//! GearHub window (egui) + tray icon. Closing the window hides it to the tray.

use crate::aio::PumpMode;
use crate::config::{self, Config, FanProfile};
use crate::worker::{self, Cmd, Shared, Snapshot};
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Margin, Pos2, RichText, Sense, Stroke, Vec2, ViewportCommand,
};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use tray_icon::menu::{Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder, TrayIconEvent};

const BG: Color32 = Color32::from_rgb(18, 20, 26);
const CARD: Color32 = Color32::from_rgb(28, 31, 40);
const CARD2: Color32 = Color32::from_rgb(36, 40, 52);
const TEXT_DIM: Color32 = Color32::from_rgb(150, 156, 172);
const ACCENT: Color32 = Color32::from_rgb(70, 150, 255);
const GOOD: Color32 = Color32::from_rgb(80, 200, 120);
const WARN: Color32 = Color32::from_rgb(255, 170, 40);
const BAD: Color32 = Color32::from_rgb(235, 70, 70);

#[derive(PartialEq, Eq, Clone, Copy)]
enum Page {
    Overview,
    Cooler,
    Mouse,
    Keyboard,
    Headset,
    Settings,
}

enum TrayMsg {
    Menu(MenuId),
    Open,
}

pub struct GearHubApp {
    shared: Shared,
    cmd: Sender<Cmd>,
    cfg: Config,
    page: Page,
    tray: TrayIcon,
    tray_rx: Receiver<TrayMsg>,
    id_open: MenuId,
    id_quit: MenuId,
    visible: bool,
    autostart: bool,
    last_tip: String,
    last_temp_band: u8,
}

fn temp_color(t: Option<f32>) -> Color32 {
    match t {
        None => Color32::from_rgb(130, 130, 140),
        Some(t) if t < 40.0 => ACCENT,
        Some(t) if t < 50.0 => WARN,
        Some(_) => BAD,
    }
}

fn temp_band(t: Option<f32>) -> u8 {
    match t {
        None => 0,
        Some(t) if t < 40.0 => 1,
        Some(t) if t < 50.0 => 2,
        Some(_) => 3,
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
            let inner = d < h * 0.68;
            let (r, g, b) = if inner {
                (c.r() / 3 + 15, c.g() / 3 + 15, c.b() / 3 + 22)
            } else {
                (c.r(), c.g(), c.b())
            };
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

        // Tray: a small menu; everything else lives in the window.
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
            let tx = tray_tx.clone();
            let c = ctx.clone();
            let tx = std::sync::Mutex::new(tx);
            MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |e: MenuEvent| {
                let _ = tx.lock().unwrap().send(TrayMsg::Menu(e.id));
                c.request_repaint();
            })));
        }
        {
            let tx = tray_tx;
            let c = ctx.clone();
            let tx = std::sync::Mutex::new(tx);
            TrayIconEvent::set_event_handler(Some(move |e: TrayIconEvent| {
                if matches!(e, TrayIconEvent::DoubleClick { .. }) {
                    let _ = tx.lock().unwrap().send(TrayMsg::Open);
                    c.request_repaint();
                }
            }));
        }

        GearHubApp {
            shared,
            cmd: cmd_tx,
            cfg,
            page: Page::Overview,
            tray,
            tray_rx,
            id_open: open.id().clone(),
            id_quit: quit.id().clone(),
            visible: start_visible,
            autostart: autostart_enabled(),
            last_tip: String::new(),
            last_temp_band: 255,
        }
    }

    fn show_window(&mut self, ctx: &egui::Context) {
        ctx.send_viewport_cmd(ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(ViewportCommand::Focus);
        if !self.visible {
            self.visible = true;
            let _ = self.cmd.send(Cmd::Fast(true));
        }
    }

    fn apply(&mut self) {
        config::save(&self.cfg);
        let _ = self.cmd.send(Cmd::Apply(self.cfg));
    }

    fn sync_tray(&mut self, s: &Snapshot) {
        let t = s.aio.map(|a| a.liquid_c);
        let band = temp_band(t);
        if band != self.last_temp_band {
            let _ = self.tray.set_icon(Some(tray_icon_for(t)));
            self.last_temp_band = band;
        }
        let pct = |v: Option<(u8, bool)>| v.map_or("-".to_string(), |(p, _)| format!("%{p}"));
        let tip = format!(
            "GearHub\nSıvı: {}\nFare {} · Klavye {} · Kulaklık {}",
            t.map_or("-".into(), |t| format!("{t:.1} °C")),
            pct(s.mouse), pct(s.keyboard), pct(s.headset)
        );
        if tip != self.last_tip {
            let _ = self.tray.set_tooltip(Some(&tip));
            self.last_tip = tip;
        }
    }
}

fn style(ctx: &egui::Context) {
    let mut v = egui::Visuals::dark();
    v.panel_fill = BG;
    v.window_fill = BG;
    v.extreme_bg_color = Color32::from_rgb(12, 13, 17);
    v.selection.bg_fill = ACCENT.gamma_multiply(0.35);
    v.selection.stroke = Stroke::new(1.0, ACCENT);
    v.widgets.inactive.bg_fill = CARD2;
    v.widgets.inactive.weak_bg_fill = CARD2;
    v.widgets.hovered.weak_bg_fill = Color32::from_rgb(48, 54, 70);
    v.widgets.active.weak_bg_fill = ACCENT.gamma_multiply(0.5);
    ctx.set_visuals(v);
    ctx.all_styles_mut(|s| {
        s.spacing.item_spacing = Vec2::new(10.0, 8.0);
        s.spacing.button_padding = Vec2::new(12.0, 6.0);
        s.text_styles.insert(egui::TextStyle::Body, FontId::proportional(14.5));
        s.text_styles.insert(egui::TextStyle::Button, FontId::proportional(14.5));
        s.text_styles.insert(egui::TextStyle::Heading, FontId::proportional(22.0));
    });
}

fn card(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .fill(CARD)
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(16))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        });
}

fn title(ui: &mut egui::Ui, t: &str) {
    ui.label(RichText::new(t).size(13.0).color(TEXT_DIM));
}

fn battery_row(ui: &mut egui::Ui, name: &str, v: Option<(u8, bool)>) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(name).size(15.0).strong());
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| match v {
            Some((p, chg)) => {
                let col = if chg { GOOD } else if p <= 20 { BAD } else if p <= 40 { WARN } else { GOOD };
                ui.label(RichText::new(format!("%{p}{}", if chg { "  ⚡" } else { "" })).size(15.0).color(col).strong());
            }
            None => {
                ui.label(RichText::new("bağlı değil / uykuda").color(TEXT_DIM));
            }
        });
    });
    if let Some((p, chg)) = v {
        let col = if chg { GOOD } else if p <= 20 { BAD } else if p <= 40 { WARN } else { GOOD };
        ui.add(egui::ProgressBar::new(p as f32 / 100.0).fill(col).desired_height(8.0));
    }
}

fn temp_chart(ui: &mut egui::Ui, hist: &[(f32, f32)], h: f32) {
    let (resp, painter) = ui.allocate_painter(Vec2::new(ui.available_width(), h), Sense::hover());
    let r = resp.rect;
    painter.rect_filled(r, CornerRadius::same(8), Color32::from_rgb(20, 22, 29));
    if hist.len() < 2 {
        painter.text(r.center(), Align2::CENTER_CENTER, "Veri toplanıyor…", FontId::proportional(13.0), TEXT_DIM);
        return;
    }
    let (t0, t1) = (hist.first().unwrap().0, hist.last().unwrap().0.max(hist.first().unwrap().0 + 1.0));
    let lo = hist.iter().map(|p| p.1).fold(f32::MAX, f32::min).floor() - 1.0;
    let hi = hist.iter().map(|p| p.1).fold(f32::MIN, f32::max).ceil() + 1.0;
    let pad = 8.0;
    let to = |(x, y): (f32, f32)| {
        Pos2::new(
            r.left() + pad + (x - t0) / (t1 - t0) * (r.width() - 2.0 * pad),
            r.bottom() - pad - (y - lo) / (hi - lo) * (r.height() - 2.0 * pad),
        )
    };
    let pts: Vec<Pos2> = hist.iter().map(|&p| to(p)).collect();
    painter.add(egui::Shape::line(pts, Stroke::new(2.0, ACCENT)));
    painter.text(r.left_top() + Vec2::new(8.0, 6.0), Align2::LEFT_TOP, format!("{hi:.0} °C"), FontId::proportional(11.0), TEXT_DIM);
    painter.text(r.left_bottom() + Vec2::new(8.0, -6.0), Align2::LEFT_BOTTOM, format!("{lo:.0} °C"), FontId::proportional(11.0), TEXT_DIM);
}

fn curve_chart(ui: &mut egui::Ui, curve: &[(u8, u8)], now_c: Option<f32>) {
    let h = 200.0;
    let (resp, painter) = ui.allocate_painter(Vec2::new(ui.available_width(), h), Sense::hover());
    let r = resp.rect.shrink2(Vec2::new(36.0, 18.0));
    painter.rect_filled(resp.rect, CornerRadius::same(8), Color32::from_rgb(20, 22, 29));
    let (x0, x1) = (25.0f32, 65.0f32);
    let to = |t: f32, d: f32| Pos2::new(r.left() + (t - x0) / (x1 - x0) * r.width(), r.bottom() - d / 100.0 * r.height());
    for d in [0.0, 25.0, 50.0, 75.0, 100.0] {
        let y = to(x0, d).y;
        painter.line_segment([Pos2::new(r.left(), y), Pos2::new(r.right(), y)], Stroke::new(1.0, Color32::from_gray(40)));
        painter.text(Pos2::new(r.left() - 6.0, y), Align2::RIGHT_CENTER, format!("%{d:.0}"), FontId::proportional(11.0), TEXT_DIM);
    }
    for t in [30.0, 40.0, 50.0, 60.0] {
        let x = to(t, 0.0).x;
        painter.text(Pos2::new(x, r.bottom() + 4.0), Align2::CENTER_TOP, format!("{t:.0}°"), FontId::proportional(11.0), TEXT_DIM);
    }
    let mut pts: Vec<Pos2> = vec![to(x0, curve[0].1 as f32)];
    pts.extend(curve.iter().map(|&(t, d)| to(t as f32, d as f32)));
    pts.push(to(x1, 100.0));
    painter.add(egui::Shape::line(pts.clone(), Stroke::new(2.5, ACCENT)));
    for p in &pts[1..pts.len() - 1] {
        painter.circle_filled(*p, 4.0, ACCENT);
    }
    if let Some(t) = now_c {
        let x = to(t.clamp(x0, x1), 0.0).x;
        painter.line_segment([Pos2::new(x, r.top()), Pos2::new(x, r.bottom())], Stroke::new(1.5, WARN));
        painter.text(Pos2::new(x + 4.0, r.top()), Align2::LEFT_TOP, format!("şu an {t:.1}°"), FontId::proportional(11.0), WARN);
    }
}

impl eframe::App for GearHubApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Close button hides to tray instead of quitting.
        if ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(ViewportCommand::Visible(false));
            if self.visible {
                self.visible = false;
                let _ = self.cmd.send(Cmd::Fast(false));
            }
        }
        while let Ok(m) = self.tray_rx.try_recv() {
            match m {
                TrayMsg::Open => self.show_window(ctx),
                TrayMsg::Menu(id) if id == self.id_open => self.show_window(ctx),
                TrayMsg::Menu(id) if id == self.id_quit => std::process::exit(0),
                TrayMsg::Menu(_) => {}
            }
        }
        let snap = self.shared.snap.lock().unwrap().clone();
        self.sync_tray(&snap);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let s = self.shared.snap.lock().unwrap().clone();

        egui::Panel::left("nav")
            .exact_size(190.0)
            .resizable(false)
            .frame(egui::Frame::new().fill(Color32::from_rgb(14, 15, 20)).inner_margin(Margin::same(14)))
            .show(ui, |ui| {
                ui.add_space(4.0);
                ui.label(RichText::new("GearHub").size(22.0).strong().color(Color32::WHITE));
                ui.label(RichText::new(format!("v{}", env!("CARGO_PKG_VERSION"))).size(11.0).color(TEXT_DIM));
                ui.add_space(18.0);
                for (p, label) in [
                    (Page::Overview, "Genel Bakış"),
                    (Page::Cooler, "Soğutucu"),
                    (Page::Mouse, "Fare"),
                    (Page::Keyboard, "Klavye"),
                    (Page::Headset, "Kulaklık"),
                    (Page::Settings, "Ayarlar"),
                ] {
                    let sel = self.page == p;
                    let b = egui::Button::new(RichText::new(label).size(15.0).color(if sel { Color32::WHITE } else { TEXT_DIM }))
                        .fill(if sel { CARD2 } else { Color32::TRANSPARENT })
                        .corner_radius(CornerRadius::same(8))
                        .min_size(Vec2::new(ui.available_width(), 36.0));
                    if ui.add(b).clicked() {
                        self.page = p;
                    }
                }
                ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                    let t = s.aio.map(|a| a.liquid_c);
                    ui.label(RichText::new(t.map_or("Sıvı: -".into(), |t| format!("Sıvı: {t:.1} °C"))).color(temp_color(t)));
                });
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(BG).inner_margin(Margin::same(22)))
            .show(ui, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| match self.page {
                    Page::Overview => self.page_overview(ui, &s),
                    Page::Cooler => self.page_cooler(ui, &s),
                    Page::Mouse => page_device(ui, "Fare", "ROG Gladius III Wireless AimPoint", s.mouse),
                    Page::Keyboard => page_device(ui, "Klavye", "ROG Azoth (OMNI alıcısı)", s.keyboard),
                    Page::Headset => page_device(ui, "Kulaklık", "ROG Delta II", s.headset),
                    Page::Settings => self.page_settings(ui, &s),
                });
            });
    }
}

impl GearHubApp {
    fn page_overview(&mut self, ui: &mut egui::Ui, s: &Snapshot) {
        ui.heading("Genel Bakış");
        ui.add_space(10.0);
        card(ui, |ui| {
            title(ui, "SIVI SOĞUTUCU · H100i Platinum");
            match s.aio {
                Some(a) => {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(format!("{:.1} °C", a.liquid_c)).size(40.0).strong().color(temp_color(Some(a.liquid_c))));
                        ui.add_space(24.0);
                        ui.vertical(|ui| {
                            ui.label(RichText::new(format!("Fan 1   {} rpm", a.fan1_rpm)).size(15.0));
                            ui.label(RichText::new(format!("Fan 2   {} rpm", a.fan2_rpm)).size(15.0));
                            ui.label(RichText::new(format!("Pompa   {} rpm", a.pump_rpm)).size(15.0));
                        });
                    });
                    ui.add_space(6.0);
                    temp_chart(ui, &s.temp_history, 110.0);
                }
                None => {
                    ui.label(RichText::new(&s.aio_note).color(WARN));
                }
            }
        });
        ui.add_space(12.0);
        card(ui, |ui| {
            title(ui, "PİL DURUMU");
            ui.add_space(4.0);
            battery_row(ui, "Fare", s.mouse);
            ui.add_space(6.0);
            battery_row(ui, "Klavye", s.keyboard);
            ui.add_space(6.0);
            battery_row(ui, "Kulaklık", s.headset);
        });
    }

    fn page_cooler(&mut self, ui: &mut egui::Ui, s: &Snapshot) {
        ui.heading("Soğutucu");
        ui.add_space(10.0);
        if s.corsair_running {
            card(ui, |ui| {
                ui.label(RichText::new("Corsair servisi açık. Çakışma olmaması için GearHub soğutucuya ayar göndermiyor.").color(WARN));
            });
            ui.add_space(12.0);
        }
        card(ui, |ui| {
            title(ui, "FAN PROFİLİ (sıvı sıcaklığına göre)");
            ui.horizontal(|ui| {
                let mut changed = false;
                for (p, label) in [(FanProfile::Quiet, "Sessiz"), (FanProfile::Balanced, "Dengeli"), (FanProfile::Performance, "Performans")] {
                    if ui.add(egui::Button::selectable(self.cfg.fan == p, RichText::new(label).size(15.0)).min_size(Vec2::new(120.0, 34.0))).clicked() && self.cfg.fan != p {
                        self.cfg.fan = p;
                        changed = true;
                    }
                }
                if changed {
                    self.apply();
                }
            });
            ui.add_space(8.0);
            curve_chart(ui, self.cfg.fan.curve(), s.aio.map(|a| a.liquid_c));
            ui.label(RichText::new("Güvenlik: sıvı 60 °C'ye ulaşırsa fanlar her durumda %100 çalışır.").size(12.0).color(TEXT_DIM));
        });
        ui.add_space(12.0);
        card(ui, |ui| {
            title(ui, "POMPA");
            ui.horizontal(|ui| {
                let mut changed = false;
                for (p, label) in [(PumpMode::Quiet, "Sessiz"), (PumpMode::Balanced, "Dengeli"), (PumpMode::Extreme, "Ekstrem")] {
                    if ui.add(egui::Button::selectable(self.cfg.pump == p, RichText::new(label).size(15.0)).min_size(Vec2::new(120.0, 34.0))).clicked() && self.cfg.pump != p {
                        self.cfg.pump = p;
                        changed = true;
                    }
                }
                if changed {
                    self.apply();
                }
            });
            if let Some(a) = s.aio {
                ui.label(RichText::new(format!("Pompa şu an {} rpm", a.pump_rpm)).color(TEXT_DIM));
            }
            if let Some(fw) = &s.aio_fw {
                ui.label(RichText::new(format!("Cihaz yazılımı {fw}")).size(12.0).color(TEXT_DIM));
            }
        });
    }

    fn page_settings(&mut self, ui: &mut egui::Ui, s: &Snapshot) {
        ui.heading("Ayarlar");
        ui.add_space(10.0);
        card(ui, |ui| {
            title(ui, "BAŞLANGIÇ");
            if ui.checkbox(&mut self.autostart, "Windows ile birlikte başlat (tepside)").changed() {
                set_autostart(self.autostart);
                self.autostart = autostart_enabled();
            }
        });
        ui.add_space(12.0);
        card(ui, |ui| {
            title(ui, "CORSAIR SERVİSİ");
            if s.corsair_running {
                ui.label(RichText::new("Açık — soğutucuyu Corsair yönetiyor.").color(WARN));
                if ui.button("Corsair servisini kapat (yönetici izni ister)").clicked() {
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
        ui.add_space(12.0);
        card(ui, |ui| {
            title(ui, "HAKKINDA");
            ui.label("GearHub — Armoury Crate ve Corsair servislerinin yerine hafif kontrol uygulaması.");
            ui.label(RichText::new("Yazılım güncellemesi (firmware) yüklemez; cihazlara yalnızca belgelenmiş ayar komutları gönderir.").color(TEXT_DIM));
            if ui.button("Şimdi yenile").clicked() {
                let _ = self.cmd.send(Cmd::Refresh);
            }
        });
    }
}

fn page_device(ui: &mut egui::Ui, name: &str, model: &str, bat: Option<(u8, bool)>) {
    ui.heading(name);
    ui.label(RichText::new(model).color(TEXT_DIM));
    ui.add_space(10.0);
    card(ui, |ui| {
        title(ui, "PİL");
        battery_row(ui, name, bat);
    });
    ui.add_space(12.0);
    card(ui, |ui| {
        title(ui, "AYARLAR");
        ui.label(RichText::new("DPI, ışık ve uyku ayarları test edildikten sonra buraya eklenecek.").color(TEXT_DIM));
    });
}
