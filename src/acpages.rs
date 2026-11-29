//! Armoury Crate replica: window shell (sidebar, background art) and the
//! non-device pages. Child module of `app`, so it can use its private state.

use super::*;
use crate::acui::{self, *};

pub const START_PAGES: &[&str] = &[
    "Son sayfa", "Pano", "Cihazlar", "Aydınlatma ve Aura Sync", "Senaryo Profili", "Makrolar", "Oyun Kitaplığı", "Araçlar",
    "Özellik Kitaplığı", "Kullanıcı merkezi", "Ayarlar",
];

pub fn page_index(p: Page) -> u8 {
    match p {
        Page::Dashboard => 1,
        Page::Devices | Page::Device(_) => 2,
        Page::Aura => 3,
        Page::Scenario => 4,
        Page::Macros => 5,
        Page::Games => 6,
        Page::Tools => 7,
        Page::Features => 8,
        Page::User => 9,
        Page::Settings => 10,
    }
}

pub fn page_from_index(i: u8) -> Page {
    match i {
        1 => Page::Dashboard,
        3 => Page::Aura,
        4 => Page::Scenario,
        5 => Page::Macros,
        6 => Page::Games,
        7 => Page::Tools,
        8 => Page::Features,
        9 => Page::User,
        10 => Page::Settings,
        _ => Page::Devices,
    }
}

/// Turkish number formatting ("43,06").
pub fn tr(v: f32, dec: usize) -> String {
    format!("{v:.dec$}").replace('.', ",")
}

fn open_url(url: &str) {
    let _ = worker::hidden("cmd", &["/c", "start", "", url]);
}

impl GearHubApp {
    // ============================================================ shell

    pub(super) fn ac_shell(&mut self, ui: &mut egui::Ui, s: &Snapshot) {
        self.assets.ppp = ui.ctx().pixels_per_point();
        let w = if self.collapsed { 48.0 } else { 248.0 };
        egui::Panel::left("acnav")
            .exact_size(w)
            .resizable(false)
            .frame(egui::Frame::new().fill(acui::SIDE_BG))
            .show(ui, |ui| {
                self.title_bar(ui, false);
                self.ac_sidebar(ui)
            });
        egui::CentralPanel::default().frame(egui::Frame::new().fill(acui::CONTENT_BG)).show(ui, |ui| {
            self.paint_background(ui);
            self.title_bar(ui, true);
            egui::Frame::new().inner_margin(Margin { left: 36, right: 40, top: 22, bottom: 16 }).show(ui, |ui| {
                egui::ScrollArea::vertical().auto_shrink(false).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| match self.page {
                    Page::Dashboard => self.ac_pano(ui, s),
                    Page::Devices => self.ac_devices(ui, s),
                    Page::Device(d) => self.ac_device(ui, s, d),
                    Page::Aura => self.ac_aura(ui),
                    Page::Scenario => self.ac_scenario(ui),
                    Page::Macros => self.ac_macros(ui),
                    Page::Games => self.ac_games(ui),
                    Page::Tools => self.ac_tools(ui),
                    Page::Features => self.ac_features(ui),
                    Page::User => self.ac_user(ui),
                    Page::Settings => self.ac_settings(ui, s),
                });
            });
        });
        self.edge_resize(ui);
        if self.page != Page::Device(Dev::Mouse) {
            self.mouse_req = false;
        }
        if self.page != Page::Device(Dev::Headset) {
            self.hs_req = false;
            self.mic_req = false;
        }
        if self.page != Page::Device(Dev::Keyboard) {
            self.kb_req = false;
        }
        // re-check firmware when a device or the settings page is visited again
        if !matches!(self.page, Page::Device(_) | Page::Settings) {
            self.fw_req = false;
        }
        let idx = page_index(self.page);
        if idx != self.cfg.last_page {
            self.cfg.last_page = idx;
            config::save(&self.cfg);
        }
    }

    /// Our own title bar (the window has no OS decorations), so the sidebar and
    /// the content run up to the top edge like Armoury Crate. The sidebar half
    /// shows the logo and name; the content half carries the window buttons.
    /// The whole strip drags the window; double-click maximizes.
    fn title_bar(&mut self, ui: &mut egui::Ui, buttons: bool) {
        const H: f32 = 32.0;
        const BW: f32 = 46.0;
        let ctx = ui.ctx().clone();
        let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), H), Sense::hover());
        let btn_w = if buttons { BW * 3.0 } else { 0.0 };
        let drag_rect = Rect::from_min_max(r.min, Pos2::new(r.right() - btn_w, r.bottom()));
        let drag = ui.interact(drag_rect, ui.scope_id().with(("titlebar", buttons)), Sense::click_and_drag());
        if drag.double_clicked() {
            ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized));
        } else if drag.drag_started_by(egui::PointerButton::Primary) {
            ctx.send_viewport_cmd(ViewportCommand::StartDrag);
        }
        if !buttons {
            if !self.img.contains_key("logo") {
                let ci = egui::ColorImage::from_rgba_unmultiplied([32, 32], &crate::app::logo_rgba(32, None));
                self.img.insert("logo", ctx.load_texture("logo", ci, egui::TextureOptions::LINEAR));
            }
            let icon = Rect::from_center_size(Pos2::new(r.left() + 24.0, r.center().y), Vec2::splat(16.0));
            if let Some(t) = self.img.get("logo") {
                ui.painter().image(t.id(), icon, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
            }
            if !self.collapsed {
                ui.painter().text(Pos2::new(r.left() + 44.0, r.center().y), Align2::LEFT_CENTER, "GearHub", f_reg(12.5), acui::TEXT2);
            }
            return;
        }
        // minimize, maximize/restore, close (Segoe Fluent glyphs, Windows 11 sizes)
        let glyphs = [("\u{E921}", 0), ("\u{E922}", 1), ("\u{E8BB}", 2)];
        for (i, (g, kind)) in glyphs.into_iter().enumerate() {
            let br = Rect::from_min_size(Pos2::new(r.right() - BW * (3 - i) as f32, r.top()), Vec2::new(BW, H));
            let resp = ui.interact(br, ui.scope_id().with(("winbtn", kind)), Sense::click());
            let close = kind == 2;
            if resp.hovered() {
                let fill = if close { Color32::from_rgb(0xC4, 0x2B, 0x1C) } else { Color32::from_white_alpha(18) };
                ui.painter().rect_filled(br, 0.0, fill);
            }
            let glyph = if kind == 1 && maximized { "\u{E923}" } else { g };
            let col = if close && resp.hovered() { Color32::WHITE } else { acui::TEXT };
            ui.painter().text(br.center(), Align2::CENTER_CENTER, glyph, f_icon(10.0), col);
            if resp.clicked() {
                match kind {
                    0 => ctx.send_viewport_cmd(ViewportCommand::Minimized(true)),
                    1 => ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized)),
                    // like the old OS close button: hide to the tray, keep running
                    _ => self.set_mode(&ctx, Mode::Hidden),
                }
            }
        }
    }

    /// Resize from the window edges, since the window has no OS frame.
    fn edge_resize(&self, ui: &egui::Ui) {
        use egui::viewport::ResizeDirection as D;
        let ctx = ui.ctx();
        if ctx.input(|i| i.viewport().maximized.unwrap_or(false)) {
            return;
        }
        let Some(p) = ctx.input(|i| i.pointer.hover_pos()) else { return };
        let r = ctx.content_rect();
        const M: f32 = 6.0;
        let (l, rt, t, b) = (p.x - r.left() < M, r.right() - p.x < M, p.y - r.top() < M, r.bottom() - p.y < M);
        let dir = match (l, rt, t, b) {
            (true, _, true, _) => D::NorthWest,
            (_, true, true, _) => D::NorthEast,
            (true, _, _, true) => D::SouthWest,
            (_, true, _, true) => D::SouthEast,
            (true, ..) => D::West,
            (_, true, ..) => D::East,
            (_, _, true, _) => D::North,
            (_, _, _, true) => D::South,
            _ => return,
        };
        ctx.set_cursor_icon(match dir {
            D::North | D::South => egui::CursorIcon::ResizeVertical,
            D::East | D::West => egui::CursorIcon::ResizeHorizontal,
            D::NorthWest | D::SouthEast => egui::CursorIcon::ResizeNwSe,
            D::NorthEast | D::SouthWest => egui::CursorIcon::ResizeNeSw,
        });
        if ctx.input(|i| i.pointer.primary_pressed()) {
            ctx.send_viewport_cmd(ViewportCommand::BeginResize(dir));
        }
    }

    fn paint_background(&self, ui: &mut egui::Ui) {
        let r = ui.max_rect();
        let p = ui.painter();
        for (key, top_left) in [("bg_rd", false), ("bg_lu", true)] {
            if let Some(t) = self.img.get(key) {
                let ts = t.size_vec2();
                let k = (r.width() / ts.x).max(r.height() / ts.y);
                let size = ts * k;
                let rect = if top_left { Rect::from_min_size(r.min, size) } else { Rect::from_min_size(r.max - size, size) };
                paint_tex(p, t.id(), rect, Color32::WHITE);
            }
        }
    }

    fn nav_row(&mut self, ui: &mut egui::Ui, n: acui::Nav, label: &str, selected: bool, enabled: bool) -> bool {
        let (r, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 42.0), if enabled { Sense::click() } else { Sense::hover() });
        let p = ui.painter().clone();
        if selected {
            let mut mesh = Mesh::default();
            let (a, b) = (Color32::from_rgb(0x41, 0x3B, 0x2B), Color32::from_rgb(0x23, 0x22, 0x21));
            mesh.colored_vertex(r.left_top(), a);
            mesh.colored_vertex(r.right_top(), b);
            mesh.colored_vertex(r.right_bottom(), b);
            mesh.colored_vertex(r.left_bottom(), a);
            mesh.add_triangle(0, 1, 2);
            mesh.add_triangle(0, 2, 3);
            p.add(Shape::mesh(mesh));
            p.rect_filled(Rect::from_min_size(r.min, Vec2::new(3.0, r.height())), 0.0, acui::GOLD);
        } else if enabled && resp.hovered() {
            p.rect_filled(r, 0.0, Color32::from_rgb(0x26, 0x26, 0x26));
        }
        let ic = Rect::from_center_size(Pos2::new(r.left() + 24.0, r.center().y), Vec2::splat(24.0));
        match self.assets.nav_icon(ui.ctx(), n, !enabled) {
            Some(t) => paint_tex(&p, t, ic, Color32::WHITE),
            None => {
                p.rect_stroke(ic.shrink(3.0), 2.0, Stroke::new(1.2, if enabled { acui::TEXT } else { acui::DISABLED }), egui::StrokeKind::Inside);
            }
        }
        if !self.collapsed {
            p.text(Pos2::new(r.left() + 52.0, r.center().y), Align2::LEFT_CENTER, label, f_reg(15.0), if enabled { acui::NAV_TEXT } else { acui::DISABLED });
        } else if resp.hovered() {
            resp.clone().on_hover_text(label);
        }
        enabled && resp.clicked()
    }

    fn nav_header(&mut self, ui: &mut egui::Ui, t: &str, download: bool) {
        let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 39.0), Sense::hover());
        let p = ui.painter().clone();
        if self.collapsed {
            p.line_segment([Pos2::new(r.left() + 12.0, r.center().y), Pos2::new(r.left() + 36.0, r.center().y)], Stroke::new(1.0, acui::DIVIDER));
            return;
        }
        p.text(Pos2::new(r.left() + 8.0, r.center().y), Align2::LEFT_CENTER, t, f_reg(13.0), acui::GOLD);
        if download {
            if let Some(tid) = self.assets.svg(ui.ctx(), "01_Function icon", "ac_function_download", 20.0) {
                paint_tex(&p, tid, Rect::from_center_size(Pos2::new(r.right() - 27.0, r.center().y), Vec2::splat(20.0)), acui::TEXT);
            }
        }
    }

    fn ac_sidebar(&mut self, ui: &mut egui::Ui) {
        use acui::Nav;
        ui.spacing_mut().item_spacing.y = 0.0;
        ui.add_space(6.0);
        let (r, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 44.0), Sense::click());
        if resp.hovered() {
            ui.painter().rect_filled(Rect::from_center_size(Pos2::new(r.left() + 24.0, r.center().y), Vec2::new(40.0, 36.0)), 4.0, Color32::from_rgb(0x26, 0x26, 0x26));
        }
        ui.painter().text(Pos2::new(r.left() + 24.0, r.center().y), Align2::CENTER_CENTER, "\u{E700}", f_icon(16.0), acui::TEXT);
        if resp.clicked() {
            self.collapsed = !self.collapsed;
        }
        let pg = self.page;
        let on_dev = matches!(pg, Page::Devices | Page::Device(_));
        let items: [(Option<&str>, Nav, &str, Page, bool); 11] = [
            (None, Nav::Pano, "Pano", Page::Dashboard, true),
            (None, Nav::Cihazlar, "Cihazlar", Page::Devices, true),
            (Some("Deneme alanı"), Nav::Aura, "Aydınlatma ve Aura Sync", Page::Aura, true),
            (Some("Asistan"), Nav::Senaryo, "Senaryo Profili", Page::Scenario, true),
            (None, Nav::Makro, "Makrolar", Page::Macros, true),
            (None, Nav::Oyun, "Oyun Kitaplığı", Page::Games, true),
            (None, Nav::Araclar, "Araçlar", Page::Tools, true),
            (Some("İçerikler"), Nav::Icerik, "İçerik platformu", Page::Tools, false),
            (None, Nav::Promosyon, "Promosyon", Page::Tools, false),
            (None, Nav::Ozellik, "", Page::Features, true), // footer, drawn below
            (None, Nav::Kullanici, "", Page::User, true),
        ];
        for (hdr, n, label, page, enabled) in items.iter().take(9) {
            if let Some(h) = hdr {
                self.nav_header(ui, h, *h == "İçerikler");
            }
            let sel = if *page == Page::Devices { on_dev } else { enabled & (pg == *page) };
            if self.nav_row(ui, *n, label, sel, *enabled) {
                self.page = *page;
            }
        }
        ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.add_space(18.0);
            for (n, label, page) in [(Nav::Ayarlar, "Ayarlar", Page::Settings), (Nav::Kullanici, "Kullanıcı merkezi", Page::User), (Nav::Ozellik, "Özellik Kitaplığı", Page::Features)] {
                if self.nav_row(ui, n, label, pg == page, true) {
                    self.page = page;
                }
            }
            ui.add_space(18.0);
            let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
            let (x0, x1) = if self.collapsed { (r.left() + 12.0, r.left() + 36.0) } else { (r.left() + 12.0, r.right() - 6.0) };
            ui.painter().line_segment([Pos2::new(x0, r.center().y), Pos2::new(x1, r.center().y)], Stroke::new(1.0, acui::DIVIDER));
        });
    }

    fn page_title(ui: &mut egui::Ui, t: &str, px: f32) {
        ui.label(RichText::new(t).font(f_bold(px)).color(acui::TEXT));
        ui.add_space(18.0);
    }

    // ============================================================ Pano

    fn ac_pano(&mut self, ui: &mut egui::Ui, s: &Snapshot) {
        Self::page_title(ui, "Pano", 32.0);
        let total = ui.available_width();
        let left_w = (total * 0.36).max(380.0);
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(Vec2::new(left_w, 700.0), Layout::top_down(Align::Center), |ui| {
                ui.set_width(left_w);
                let key = if self.cfg.line_art { "mb_line" } else { "mb_line|mb" };
                self.photo(ui, key, Vec2::new(250.0, 250.0));
                ui.add_space(14.0);
                ui.label(RichText::new("ROG MAXIMUS XI FORMULA").font(f_rog(17.0)).color(acui::TEXT));
                ui.add_space(4.0);
                ui.label(RichText::new(&self.cpu).font(f_reg(12.0)).color(acui::TEXT2));
                let ram = if s.sys.ram_total_gb > 0.0 { format!("DRAM ({:.0}GB)", s.sys.ram_total_gb.round()) } else { "DRAM".into() };
                ui.label(RichText::new(format!("{ram} | BIOS ver.{}", self.bios)).font(f_reg(12.0)).color(acui::TEXT2));
                ui.add_space(40.0);
                self.pano_devices(ui, s, left_w);
            });
            ui.add_space(36.0);
            let rw = ui.available_width();
            ui.allocate_ui_with_layout(Vec2::new(rw, 700.0), Layout::top_down(Align::Min), |ui| {
                ui.set_width(rw);
                ui.add_space(46.0);
                self.pano_monitor(ui, s, rw);
            });
        });
    }

    fn pano_devices(&mut self, ui: &mut egui::Ui, s: &Snapshot, w: f32) {
        let devs: [(Dev, &str, &str, bool); 4] = [
            (Dev::Keyboard, "tile_kb|azoth", "ROG AZOTH", true),
            (Dev::Mouse, "tile_mouse|gladius", "ROG GLADIUS III WIRELESS AIMPOINT", true),
            (Dev::Headset, "tile_hs|delta", "ROG DELTA II", true),
            (Dev::Cooler, "aio_line|cooler", "CORSAIR H100i PLATINUM", false),
        ];
        let _ = s;
        ui.allocate_ui_with_layout(Vec2::new(w, 30.0), Layout::left_to_right(Align::Center), |ui| {
            ui.set_width(w);
            stripe_title(ui, &format!("Cihazlar ({})", devs.len() + 3));
        });
        let (r, _) = ui.allocate_exact_size(Vec2::new(w, 218.0), Sense::hover());
        let p = ui.painter().clone();
        let st = Stroke::new(1.0, Color32::from_rgb(0x66, 0x66, 0x66));
        for y in [r.top(), r.bottom()] {
            p.line_segment([Pos2::new(r.left(), y), Pos2::new(r.right(), y)], st);
        }
        for x in [r.left(), r.right()] {
            p.line_segment([Pos2::new(x, r.top()), Pos2::new(x, r.top() + 12.0)], st);
            p.line_segment([Pos2::new(x, r.bottom() - 12.0), Pos2::new(x, r.bottom())], st);
        }
        let tw = (w - 20.0) / devs.len() as f32;
        for (i, (d, key, name, wireless)) in devs.iter().enumerate() {
            let cell = Rect::from_min_size(Pos2::new(r.left() + 10.0 + i as f32 * tw, r.top() + 14.0), Vec2::new(tw, 190.0));
            let resp = ui.interact(cell, ui.scope_id().with(("pano_dev", i)), Sense::click());
            if resp.hovered() {
                p.rect_filled(cell, 2.0, Color32::from_rgb(0x1E, 0x1E, 0x1E));
            }
            let ir = Rect::from_min_size(cell.min + Vec2::new(8.0, 6.0), Vec2::new(tw - 16.0, 110.0));
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(ir));
            self.photo(&mut child, key, ir.size());
            if *wireless {
                wifi_badge(&p, Pos2::new(ir.right() - 12.0, ir.bottom() - 10.0));
            }
            let g = p.layout(name.to_string(), f_reg(13.0), acui::TEXT, tw - 10.0);
            p.galley(Pos2::new(cell.center().x - g.size().x / 2.0, ir.bottom() + 10.0), g, acui::TEXT);
            if resp.clicked() {
                self.page = Page::Device(*d);
            }
        }
    }

    fn monitor_group(ui: &mut egui::Ui, title: &str, rows: &[(String, String, Option<f32>)], w: f32) {
        ui.allocate_ui_with_layout(Vec2::new(w, 210.0), Layout::top_down(Align::Min), |ui| {
            ui.set_width(w);
            let (r, _) = ui.allocate_exact_size(Vec2::new(w, 40.0), Sense::hover());
            ui.painter().text(Pos2::new(r.left(), r.center().y), Align2::LEFT_CENTER, title, f_light(28.0), acui::TEXT);
            ui.painter().text(Pos2::new(r.right() - 4.0, r.center().y), Align2::RIGHT_CENTER, "\\\\\\\\", f_reg(14.0), Color32::from_rgb(0x55, 0x55, 0x55));
            for (i, (name, val, frac)) in rows.iter().enumerate() {
                let (rr, _) = ui.allocate_exact_size(Vec2::new(w, if i < 2 { 33.0 } else { 29.0 }), Sense::hover());
                let p = ui.painter();
                let cy = rr.top() + 14.0;
                p.text(Pos2::new(rr.left(), cy), Align2::LEFT_CENTER, name, f_reg(13.0), acui::TEXT2);
                p.text(Pos2::new(rr.right(), cy), Align2::RIGHT_CENTER, val, f_reg(13.0), acui::TEXT);
                if i < 2 {
                    let y = rr.bottom() - 4.0;
                    p.line_segment([Pos2::new(rr.left(), y), Pos2::new(rr.right(), y)], Stroke::new(2.0, Color32::from_rgb(0x2A, 0x2A, 0x2A)));
                    if let Some(f) = frac {
                        let x = rr.left() + rr.width() * f.clamp(0.0, 1.0);
                        gradient_line(p, Pos2::new(rr.left(), y), Pos2::new(x, y), 2.0, acui::GOLD, acui::CREAM);
                    }
                }
            }
        });
    }

    fn pano_monitor(&mut self, ui: &mut egui::Ui, s: &Snapshot, w: f32) {
        stripe_title(ui, "Sistem Monitörü");
        ui.add_space(4.0);
        let g = s.gpu.as_ref();
        let a = s.aio;
        let na = || "—".to_string();
        let sik = vec![
            ("GPU Clock".to_string(), g.and_then(|g| g.clock_mhz).map_or_else(na, |c| format!("{c} MHz")), g.and_then(|g| g.clock_mhz).map(|c| c as f32 / 2100.0)),
            ("GPU Memory Clock".to_string(), g.and_then(|g| g.mem_clock_mhz).map_or_else(na, |c| format!("{c} MHz")), g.and_then(|g| g.mem_clock_mhz).map(|c| c as f32 / 10000.0)),
            ("GPU Memory".to_string(), g.map_or_else(na, |g| format!("{} / {} MB", g.mem_used_mb, g.mem_total_mb)), None),
        ];
        let sic = vec![
            ("GPU".to_string(), g.map_or_else(na, |g| format!("{},00 °C", g.temp_c)), g.map(|g| g.temp_c as f32 / 100.0)),
            ("Sıvı (H100i)".to_string(), a.map_or_else(na, |a| format!("{} °C", tr(a.liquid_c, 2))), a.map(|a| a.liquid_c / 100.0)),
        ];
        let kul = vec![
            ("CPU (Average) Usage".to_string(), format!("{} %", tr(s.sys.cpu_pct, 0)), Some(s.sys.cpu_pct / 100.0)),
            ("GPU".to_string(), g.map_or_else(na, |g| format!("{} %", g.util_pct)), g.map(|g| g.util_pct as f32 / 100.0)),
            ("RAM Usage".to_string(), format!("{} %", tr(s.sys.ram_pct, 0)), None),
            ("Disc (C:)".to_string(), format!("{} %", tr(s.sys.disk_c_pct, 0)), None),
        ];
        let yel = vec![
            ("Radyatör Fan 1".to_string(), a.map_or_else(na, |a| format!("{} RPM", a.fan1_rpm)), a.map(|a| a.fan1_rpm as f32 / 2500.0)),
            ("Radyatör Fan 2".to_string(), a.map_or_else(na, |a| format!("{} RPM", a.fan2_rpm)), a.map(|a| a.fan2_rpm as f32 / 2500.0)),
            ("Pompa".to_string(), a.map_or_else(na, |a| format!("{} RPM", a.pump_rpm)), None),
            ("GPU Fan".to_string(), g.and_then(|g| g.fan_pct).map_or_else(na, |f| format!("{f} %")), None),
        ];
        let guc = vec![
            ("GPU Power".to_string(), g.and_then(|g| g.power_w).map_or_else(na, |p| format!("{} W", tr(p, 1))), g.and_then(|g| g.power_w).map(|p| p / 340.0)),
        ];
        let gap = 46.0;
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            let cw = (w - gap) / 2.0;
            Self::monitor_group(ui, "Sıklık", &sik, cw);
            Self::monitor_group(ui, "Sıcaklık", &sic, cw);
        });
        ui.add_space(8.0);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 26.0;
            let cw = (w - 52.0) / 3.0;
            Self::monitor_group(ui, "Kullanım", &kul, cw);
            Self::monitor_group(ui, "Yelpaze", &yel, cw);
            Self::monitor_group(ui, "Güç", &guc, cw);
        });
        ui.add_space(10.0);
        stripe_title(ui, "Fan Modu");
        ui.add_space(10.0);
        let modes = [
            (FanProfile::Quiet, "Sessiz", "ac_function_mb mode_quiet"),
            (FanProfile::Balanced, "Standart", "ac_function_mb mode_standard"),
            (FanProfile::Performance, "Turbo", "ac_function_mb mode_turbo"),
            (FanProfile::Full, "Tam hız", "ac_function_mode_full_speed"),
        ];
        let blocked = s.corsair_running || !s.aio_present;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            for (i, (prof, label, icon)) in modes.iter().enumerate() {
                let (r, resp) = ui.allocate_exact_size(Vec2::new(136.0, 90.0), if blocked { Sense::hover() } else { Sense::click() });
                let sel = self.cfg.fan == *prof;
                let col = if blocked {
                    acui::DISABLED
                } else if sel {
                    acui::GOLD
                } else if resp.hovered() {
                    Color32::WHITE
                } else {
                    acui::TEXT2
                };
                let ir = Rect::from_center_size(Pos2::new(r.center().x, r.top() + 26.0), Vec2::splat(32.0));
                if let Some(t) = self.assets.svg(ui.ctx(), "01_Function icon", icon, 32.0) {
                    paint_tex(ui.painter(), t, ir, col);
                }
                ui.painter().text(Pos2::new(r.center().x, r.top() + 66.0), Align2::CENTER_CENTER, *label, f_reg(15.0), col);
                if resp.clicked() && !sel {
                    self.cfg.fan = *prof;
                    self.apply();
                }
                let _ = i;
            }
        });
        if blocked {
            ui.label(RichText::new(if s.corsair_running { "Corsair servisi açıkken fan modu değiştirilemez." } else { "Soğutucu bulunamadı." }).font(f_reg(12.0)).color(acui::DESC));
        }
    }

    // ============================================================ Cihazlar

    fn ac_devices(&mut self, ui: &mut egui::Ui, _s: &Snapshot) {
        Self::page_title(ui, "Cihazlar", 24.0);
        ui.add_space(30.0);
        let la = self.cfg.line_art;
        let tiles: [(Dev, &str, &str, bool); 7] = [
            (Dev::Motherboard, "mb_line|mb", "ROG MAXIMUS XI FORMULA", false),
            (Dev::Keyboard, if la { "kb_line|tile_kb" } else { "tile_kb|azoth" }, "ROG AZOTH", true),
            (Dev::Mouse, if la { "mouse_line|tile_mouse" } else { "tile_mouse|gladius" }, "ROG GLADIUS III WIRELESS AIMPOINT", true),
            (Dev::Headset, if la { "hs_line|tile_hs" } else { "tile_hs|delta" }, "ROG DELTA II", true),
            (Dev::Gpu, if la { "gpu_line" } else { "gpu_line|gpu" }, "TUF-RTX3080", false),
            (Dev::Omni, "omni", "ROG OMNI RECEIVER", false),
            (Dev::Cooler, "aio_line|cooler", "CORSAIR H100i PLATINUM", false),
        ];
        let tile = Vec2::new(210.0, 260.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(0.0, 0.0);
            for (d, key, name, wireless) in tiles.iter() {
                let (r, resp) = ui.allocate_exact_size(tile, Sense::click());
                if resp.hovered() {
                    ui.painter().rect_filled(r.shrink(4.0), 2.0, Color32::from_rgba_unmultiplied(255, 255, 255, 10));
                }
                let ir = Rect::from_min_size(r.min + Vec2::new(14.0, 0.0), Vec2::new(r.width() - 28.0, 190.0));
                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(ir));
                self.photo(&mut child, key, ir.size());
                if *wireless {
                    wifi_badge(ui.painter(), Pos2::new(ir.right() - 8.0, ir.bottom() - 16.0));
                }
                let g = ui.painter().layout(name.to_string(), f_reg(13.5), acui::TEXT, r.width() - 20.0);
                let pos = Pos2::new(r.center().x - g.size().x / 2.0, ir.bottom() + 14.0);
                ui.painter().galley(pos, g, acui::TEXT);
                if resp.clicked() {
                    self.page = Page::Device(*d);
                }
            }
        });
    }

    // ============================================================ Aura

    fn ac_aura(&mut self, ui: &mut egui::Ui) {
        Self::page_title(ui, "Aydınlatma ve Aura Sync", 24.0);
        let mut tab = self.ui_sel("aura_tab", 0);
        tab_strip(ui, &["Aygıtları Eşitle", "Aura Efektleri", "AI Aura Aydınlatma"], &mut tab, true);
        self.set_sel("aura_tab", tab);
        match tab {
            0 => self.aura_sync(ui),
            1 => self.aura_effects(ui),
            _ => self.aura_ai(ui),
        }
    }

    fn aura_sync(&mut self, ui: &mut egui::Ui) {
        acui::wrap_text(ui, "Aura Sync uyumlu aygıtlarınızı senkronize edin ve aynı aydınlatma efektini paylaşmalarını sağlayın. Senkronizasyondan çıkarılan aygıtlar kendi aydınlatma ayarlarını kullanır. Aygıtınız listede görünmüyorsa FAQ sayfasına bakın.", 13.0, acui::TEXT2, ui.available_width() - 40.0);
        ui.add_space(14.0);
        let devs: [(&str, &str, &str, bool); 6] = [
            ("sync_mb", "ac_device_motherboard", "ROG MAXIMUS XI FORMULA", true),
            ("sync_kb", "ac_device_keyboard", "ROG AZOTH", true),
            ("sync_ms", "ac_device_mouse", "ROG GLADIUS III WIRELESS AIMPOINT", true),
            ("sync_hs", "ac_device_headset", "ROG DELTA II", false),
            ("sync_gpu", "ac_device_graphic card", "TUF-RTX3080", true),
            ("sync_led", "ac_device_led", "Adreslenebilir LED Şeridi", true),
        ];
        let mut all = devs.iter().filter(|d| d.3).all(|d| self.flag(d.0, true));
        ui.horizontal(|ui| {
            if ui.checkbox(&mut all, RichText::new("Tümünü seç").font(f_reg(14.0)).color(acui::TEXT)).changed() {
                for d in devs.iter().filter(|d| d.3) {
                    self.flags.insert(d.0, all);
                }
            }
        });
        ui.add_space(10.0);
        let cw = 285.0;
        let ch = 232.0;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(14.0, 14.0);
            for (key, icon, name, enabled) in devs {
                let (r, resp) = ui.allocate_exact_size(Vec2::new(cw, ch), if enabled { Sense::click() } else { Sense::hover() });
                let on = enabled && self.flag(key, true);
                let p = ui.painter().clone();
                cut_rect(&p, r, 16.0, if enabled { acui::CARD_ALT } else { Color32::from_rgb(0x1E, 0x1E, 0x1E) }, Stroke::NONE);
                // checkbox
                let cb = Rect::from_min_size(r.min + Vec2::new(14.0, 14.0), Vec2::splat(18.0));
                p.rect_stroke(cb, 2.0, Stroke::new(1.2, if enabled { acui::TEXT } else { acui::DISABLED }), egui::StrokeKind::Inside);
                if on {
                    p.rect_filled(cb, 2.0, acui::GOLD);
                    p.add(Shape::line(vec![cb.left_center() + Vec2::new(4.0, 0.0), cb.center_bottom() + Vec2::new(-1.0, -4.0), cb.right_top() + Vec2::new(-4.0, 4.0)], Stroke::new(2.0, Color32::BLACK)));
                }
                let col = if enabled { acui::TEXT } else { acui::DISABLED };
                if let Some(t) = self.assets.svg(ui.ctx(), "02_Device icon", icon, 64.0) {
                    paint_tex(&p, t, Rect::from_center_size(Pos2::new(r.center().x, r.top() + 84.0), Vec2::splat(64.0)), col);
                }
                let g = p.layout(name.to_string(), f_reg(15.0), col, cw - 30.0);
                p.galley(Pos2::new(r.center().x - g.size().x / 2.0, r.top() + 134.0), g, col);
                let link = p.text(Pos2::new(r.center().x, r.bottom() - 34.0), Align2::CENTER_CENTER, "Aygıt ışığını ayarlayın", f_reg(13.0), col);
                p.line_segment([link.left_bottom(), link.right_bottom()], Stroke::new(1.0, col));
                if !enabled {
                    p.text(Pos2::new(r.right() - 22.0, r.top() + 22.0), Align2::CENTER_CENTER, "ⓘ", f_reg(15.0), Color32::from_rgb(0xF5, 0xB8, 0x00));
                }
                if on {
                    let y = r.bottom() - 1.5;
                    let n = 6;
                    let cols = [Color32::RED, Color32::YELLOW, Color32::GREEN, Color32::from_rgb(0, 200, 255), Color32::BLUE, Color32::from_rgb(255, 0, 200)];
                    for i in 0..n {
                        let x0 = r.left() + r.width() * i as f32 / n as f32;
                        let x1 = r.left() + r.width() * (i + 1) as f32 / n as f32;
                        gradient_line(&p, Pos2::new(x0, y), Pos2::new(x1, y), 3.0, cols[i], cols[(i + 1) % n]);
                    }
                }
                if resp.clicked() {
                    self.flags.insert(key, !on);
                }
            }
        });
        ui.add_space(14.0);
        let mut perf = self.flag("aura_perf", false);
        card_row(ui, "Aura Performans Modu", Some("Etkinleştirildiğinde, sistem performansını artırmak için bazı aydınlatma efektleri basitleştirilir."), |ui| {
            ac_toggle(ui, &mut perf, true);
        });
        self.flags.insert("aura_perf", perf);
        self.preview_note(ui);
    }

    pub(super) fn preview_note(&self, ui: &mut egui::Ui) {
        ui.add_space(6.0);
        ui.label(RichText::new("Önizleme: bu sayfadaki ayarlar henüz cihaza gönderilmiyor; her ayar cihaz üzerinde test edildikçe etkinleşecek.").font(f_reg(12.0)).color(acui::DESC));
    }

    fn aura_effects(&mut self, ui: &mut egui::Ui) {
        const FX: &[(&str, &str)] = &[
            ("Sabit", "static"), ("Nefes Alma", "breathing"), ("Flaş", "strobing"), ("Renk döngüsü", "colorcycle"), ("Gökkuşağı", "rainbow"), ("Yıldızlı Gece", "starrynight"),
            ("Müzik", "musiceffect"), ("Akıllı", "smart"), ("Uyarlamalı Renk", "screenextension"), ("Sürükleyici", "immersion"), ("Koyu (Kapalı)", "dark"), ("AI Aura Aydınl...", "ai lighting"),
        ];
        ui.horizontal(|ui| {
            stripe_title_col(ui, "Temel Efektler", acui::ROG_RED);
        });
        let sel = self.ui_sel("aura_fx", 4);
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                if let Some(i) = effect_grid(ui, &mut self.assets, FX, Some(sel), 6, acui::GOLD, true) {
                    self.set_sel("aura_fx", i);
                }
                ui.add_space(16.0);
                stripe_title(ui, "Gelişmiş efktlr");
                ui.horizontal(|ui| {
                    ac_combo(ui, "adv_fx", 300.0, &["---"], 0, false);
                    ui.add_space(30.0);
                    ac_button(ui, "Aura Creator", false);
                });
            });
            ui.add_space(24.0);
            let name = FX[sel.min(FX.len() - 1)].0;
            side_panel(ui, name, 380.0, |ui| {
                label(ui, "Hız", f_reg(14.0), acui::TEXT);
                let sp = self.ui_sel("aura_speed", 2);
                if let Some(i) = step_slider(ui, "aura_speed", &["", "", "", "", ""], sp, 320.0, true, true) {
                    self.set_sel("aura_speed", i);
                }
            });
        });
        ui.add_space(16.0);
        let mut ingame = self.flag("aura_ingame", true);
        card_row(ui, "Oyun içi aydınlatma", Some("Desteklenen oyunlarda oyun içi aydınlatma efektlerini etkinleştirin."), |ui| {
            ac_toggle(ui, &mut ingame, true);
            ui.add_space(14.0);
            ac_button(ui, "Oyun listesi", false);
        });
        self.flags.insert("aura_ingame", ingame);
        self.preview_note(ui);
    }

    fn aura_ai(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            label(ui, "Aydınlatma Oluşturma Paneli", f_semi(17.0), acui::TEXT);
            egui::Frame::new().stroke(Stroke::new(1.0, acui::GOLD)).inner_margin(Margin::symmetric(8, 2)).show(ui, |ui| {
                label(ui, "Deneysel", f_reg(12.0), acui::GOLD);
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ac_button(ui, "Aydınlatma Galerisi", false);
                ac_button(ui, "Yeni oluştur", false);
            });
        });
        ui.add_space(14.0);
        let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 520.0), Sense::hover());
        let p = ui.painter();
        let mut mesh = Mesh::default();
        mesh.colored_vertex(r.left_top(), Color32::from_rgb(0xE8, 0x6A, 0x1E));
        mesh.colored_vertex(r.right_top(), Color32::from_rgb(0x5B, 0x2B, 0xC8));
        mesh.colored_vertex(r.right_bottom(), Color32::from_rgb(0x1B, 0x10, 0x40));
        mesh.colored_vertex(r.left_bottom(), Color32::from_rgb(0x2E, 0x8C, 0x4A));
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(0, 2, 3);
        p.add(Shape::mesh(mesh));
        p.text(r.center() - Vec2::new(0.0, 40.0), Align2::CENTER_CENTER, "Sizin Tarzınız, Parlayan Işıltınız!", f_bold(48.0), Color32::WHITE);
        p.text(r.center() + Vec2::new(0.0, 16.0), Align2::CENTER_CENTER, "AI Aura Aydınlatma, ASUS hesabıyla giriş ve bulut hizmeti gerektirir; GearHub'da kullanılamaz.", f_reg(15.0), Color32::WHITE);
    }

    // ============================================================ Asistan

    fn ac_scenario(&mut self, ui: &mut egui::Ui) {
        Self::page_title(ui, "Senaryo Profili", 24.0);
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(375.0);
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(72.0), Sense::hover());
                    ui.painter().rect_filled(r, 2.0, Color32::BLACK);
                    ui.painter().text(r.center(), Align2::CENTER_CENTER, "D▷", f_bold(26.0), acui::GOLD);
                    ui.vertical(|ui| {
                        label(ui, "Profil Adı", f_reg(13.0), acui::TEXT2);
                        let mut name = self.texts.get("scen_name").cloned().unwrap_or_else(|| "Profile 1".into());
                        ui.add(egui::TextEdit::singleline(&mut name).desired_width(260.0));
                        self.texts.insert("scen_name", name);
                    });
                });
                ui.add_space(16.0);
                egui::Frame::new().stroke(Stroke::new(1.0, acui::BORDER)).inner_margin(Margin::same(18)).show(ui, |ui| {
                    ui.set_min_height(480.0);
                    ui.set_width(339.0);
                    label(ui, "Bağlanacak Uygulamaları Seçin", f_semi(15.0), acui::TEXT);
                    ui.add_space(10.0);
                    ac_button(ui, "Seçeneklere Bakın", false);
                    ui.add_space(10.0);
                    acui::wrap_text(ui, "Bir uygulama başlatıldığında bu profil otomatik olarak uygulanır.", 12.0, acui::DESC, 320.0);
                });
            });
            ui.add_space(36.0);
            ui.vertical(|ui| {
                stripe_title(ui, "Konfigürasyon");
                label(ui, "▲ Bağlı Aygıt Yapılandırması", f_semi(14.0), acui::GOLD);
                ui.add_space(8.0);
                for (i, (icon, name)) in [("ac_device_keyboard", "ROG AZOTH"), ("ac_device_mouse", "ROG GLADIUS III WIRELESS AIMPOINT"), ("ac_device_headset", "ROG DELTA II")].iter().enumerate() {
                    let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 52.0), Sense::hover());
                    if i % 2 == 0 {
                        ui.painter().rect_filled(r, 0.0, acui::CARD);
                    }
                    if let Some(t) = self.assets.svg(ui.ctx(), "02_Device icon", icon, 28.0) {
                        paint_tex(ui.painter(), t, Rect::from_center_size(Pos2::new(r.left() + 40.0, r.center().y), Vec2::splat(28.0)), acui::TEXT);
                    }
                    ui.painter().text(Pos2::new(r.left() + 70.0, r.center().y), Align2::LEFT_CENTER, *name, f_reg(14.0), acui::TEXT);
                    let cr = Rect::from_min_size(Pos2::new(r.right() - 250.0, r.top() + 9.0), Vec2::new(240.0, 34.0));
                    let mut c = ui.new_child(egui::UiBuilder::new().max_rect(cr));
                    ac_combo(&mut c, &format!("scen_dev{i}"), 240.0, &["Yeni Cihaz"], 0, false);
                }
                ui.add_space(14.0);
                label(ui, "▲ Uygulama Yapılandırması", f_semi(14.0), acui::GOLD);
                ui.add_space(8.0);
                card_row(ui, "Aura Sync", None, |ui| {
                    ac_combo(ui, "scen_aura", 240.0, &["Gökkuşağı"], 0, false);
                });
                let mut cache = false;
                card_row(ui, "Önbelleği Temizle", None, |ui| {
                    ac_toggle(ui, &mut cache, false);
                });
                ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                    ac_button(ui, "Uygula ve Kaydet", false);
                    ac_button(ui, "Kaydet", false);
                });
            });
        });
    }

    fn ac_macros(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            label(ui, "Makrolar", f_bold(24.0), acui::TEXT);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                label(ui, "\u{E712}", f_icon(16.0), acui::TEXT);
                ac_combo(ui, "macro_sel", 295.0, &["Macro01"], 0, true);
            });
        });
        ui.add_space(18.0);
        ui.horizontal_top(|ui| {
            let lw = ui.available_width() - 330.0;
            ui.vertical(|ui| {
                ui.set_width(lw);
                ui.horizontal(|ui| {
                    ac_button(ui, "● Kayıt", false);
                    ac_button(ui, "Insert (Ekle)", false);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ac_button(ui, "Tümünü sil", false);
                    });
                });
                ui.add_space(12.0);
                let (r, _) = ui.allocate_exact_size(Vec2::new(lw, 36.0), Sense::hover());
                ui.painter().rect_filled(r, 0.0, acui::CARD);
                ui.painter().text(Pos2::new(r.left() + 16.0, r.center().y), Align2::LEFT_CENTER, "Süre", f_semi(13.0), acui::TEXT2);
                ui.painter().text(Pos2::new(r.left() + 140.0, r.center().y), Align2::LEFT_CENTER, "İşlem (0/100)", f_semi(13.0), acui::TEXT2);
                ui.painter().text(Pos2::new(r.right() - 16.0, r.center().y), Align2::RIGHT_CENTER, "Toplam süre: 0,000 sn", f_reg(13.0), acui::TEXT2);
                ui.add_space(120.0);
                ui.vertical_centered(|ui| {
                    acui::wrap_text(ui, "Macro dosyasını düzenlemeye başlamak için lütfen \"Kayıt\" veya \"Ekle\" düğmesine basın. Makro profil başına eylem sayısı 100 ile sınırlıdır.", 14.0, acui::TEXT2, lw * 0.7);
                });
            });
            ui.add_space(20.0);
            egui::Frame::new().stroke(Stroke::new(1.0, acui::BORDER)).inner_margin(Margin::same(18)).show(ui, |ui| {
                ui.set_width(266.0);
                ui.set_min_height(560.0);
                label(ui, "Özellikler", f_semi(16.0), acui::TEXT);
                ui.add_space(150.0);
                ui.vertical_centered(|ui| {
                    if let Some(t) = self.assets.svg(ui.ctx(), "01_Function icon", "ac_function_marco", 64.0) {
                        let (r, _) = ui.allocate_exact_size(Vec2::splat(64.0), Sense::hover());
                        paint_tex(ui.painter(), t, r, acui::TEXT2);
                    }
                    ui.add_space(10.0);
                    label(ui, "Özelliklerini ayarlamak için bir öğe seçin.", f_reg(13.0), acui::TEXT2);
                });
            });
        });
        ui.add_space(10.0);
        ui.label(RichText::new("Not: makrolar klavye/fare belleğine yazılır; GearHub bu yazma komutlarını güvenlik nedeniyle göndermez.").font(f_reg(12.0)).color(acui::DESC));
    }

    fn ac_games(&mut self, ui: &mut egui::Ui) {
        Self::page_title(ui, "Oyun Kitaplığı", 24.0);
        let mut tab = self.ui_sel("games_tab", 0);
        tab_strip(ui, &["Cihazda", "Remote Play (Beta)"], &mut tab, true);
        self.set_sel("games_tab", tab);
        if tab == 1 {
            ui.add_space(60.0);
            ui.vertical_centered(|ui| {
                label(ui, "Remote Play, ASUS GlideX uygulamasını gerektirir.", f_semi(17.0), acui::TEXT);
                ui.add_space(12.0);
                if ac_button(ui, "GlideX'i aç", true) {
                    open_url("https://www.asus.com/content/glidex/");
                }
            });
            return;
        }
        if self.games.is_none() {
            let list = crate::games::scan();
            self.game_rx = Some(crate::games::spawn_art(list.clone()));
            self.games = Some(list);
        }
        ui.horizontal(|ui| {
            label(ui, "Kategori", f_reg(13.0), acui::TEXT2);
            ac_combo(ui, "game_cat", 160.0, &["Tümü", "Steam"], self.ui_sel("game_cat", 0), true).map(|i| self.set_sel("game_cat", i));
            ui.add_space(16.0);
            label(ui, "Sıralama ölçütü", f_reg(13.0), acui::TEXT2);
            ac_combo(ui, "game_sort", 220.0, &["Yakınlarda Çalınanlar", "Ad"], self.ui_sel("game_sort", 0), true).map(|i| self.set_sel("game_sort", i));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let mut q = self.texts.get("game_q").cloned().unwrap_or_default();
                ui.add(egui::TextEdit::singleline(&mut q).hint_text("Ara").desired_width(240.0));
                self.texts.insert("game_q", q);
            });
        });
        ui.add_space(16.0);
        let q = self.texts.get("game_q").cloned().unwrap_or_default().to_lowercase();
        let mut list: Vec<crate::games::Game> = self.games.clone().unwrap_or_default().into_iter().filter(|g| q.is_empty() || g.name.to_lowercase().contains(&q)).collect();
        if self.ui_sel("game_sort", 0) == 1 {
            list.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        }
        if list.is_empty() {
            label(ui, "Steam kitaplığında yüklü oyun bulunamadı.", f_reg(14.0), acui::TEXT2);
            return;
        }
        let gap = 12.0;
        let tw = ((ui.available_width() - 2.0 * gap) / 3.0).floor();
        let th = (tw * 213.0 / 383.0).floor();
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(gap, gap);
            for g in list {
                let (r, resp) = ui.allocate_exact_size(Vec2::new(tw, th), Sense::click());
                let p = ui.painter();
                p.rect_filled(r, 0.0, acui::CARD);
                if let Some(t) = self.game_art.get(&g.appid) {
                    paint_tex(p, t.id(), r, if resp.hovered() { Color32::WHITE } else { Color32::from_gray(225) });
                }
                let mut mesh = Mesh::default();
                let gr = Rect::from_min_max(Pos2::new(r.left(), r.bottom() - 60.0), r.max);
                mesh.colored_vertex(gr.left_top(), Color32::TRANSPARENT);
                mesh.colored_vertex(gr.right_top(), Color32::TRANSPARENT);
                mesh.colored_vertex(gr.right_bottom(), Color32::from_black_alpha(230));
                mesh.colored_vertex(gr.left_bottom(), Color32::from_black_alpha(230));
                mesh.add_triangle(0, 1, 2);
                mesh.add_triangle(0, 2, 3);
                p.add(Shape::mesh(mesh));
                p.text(Pos2::new(r.left() + 14.0, r.bottom() - 18.0), Align2::LEFT_CENTER, &g.name, f_semi(14.0), Color32::WHITE);
                if resp.hovered() {
                    p.rect_stroke(r, 0.0, Stroke::new(1.0, acui::GOLD), egui::StrokeKind::Inside);
                }
                if resp.on_hover_text("Oyunu başlat").clicked() {
                    crate::games::launch(&g.appid);
                }
            }
        });
    }

    fn ac_tools(&mut self, ui: &mut egui::Ui) {
        Self::page_title(ui, "Araçlar", 24.0);
        ui.add_space(150.0);
        ui.vertical_centered(|ui| {
            if let Some(t) = self.assets.svg(ui.ctx(), "00_Common icon", "ac_common_settings", 96.0) {
                let (r, _) = ui.allocate_exact_size(Vec2::splat(96.0), Sense::hover());
                paint_tex(ui.painter(), t, r, Color32::from_rgb(0x3D, 0x8B, 0xFF));
            }
            ui.add_space(18.0);
            acui::wrap_text(ui, "Araçlar sayfası yakında hizmet vermeyecek. Bilgisayarınız için en son sürücü güncellemelerini edinmek için lütfen ASUS DriverHub web sitesini ziyaret edin.", 15.0, acui::TEXT, 640.0);
            ui.add_space(18.0);
            if ac_button(ui, "Şimdi kontrol et", true) {
                open_url("https://driverhub.asus.com/");
            }
        });
    }

    fn ac_features(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            label(ui, "Özellik Kitaplığı", f_bold(24.0), acui::TEXT);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ac_button(ui, "Özellikleri seçin", false);
            });
        });
        ui.add_space(20.0);
        let sections: [(&str, &str, &str, &[(&str, &str)]); 3] = [
            ("Deneme alanı", "Aydınlatma efektleri ve kişiselleştirme özellikleri.", "feat_playground", &[("Deneme Alanı Çekirdeği", "Aydınlatma ve Aura Sync sayfasını içerir."), ("Aura Duvar Kağıdı", "Masaüstü duvar kağıdınızı aydınlatmayla eşleştirin.")]),
            ("Asistan", "Daha üretken bir yaşam tarzı için Senaryo Profili, Makrolar ve Oyun Kitaplığı.", "feat_intelligent", &[("Asistan Çekirdeği", "Senaryo Profili, Makrolar, Oyun Kitaplığı ve Araçlar.")]),
            ("İçerikler", "İçerik platformu ve promosyonlar.", "feat_content", &[("İçerik Çekirdeği", "İçerik platformu ve Promosyon sayfaları.")]),
        ];
        for (title, desc, img, items) in sections {
            let w = ui.available_width();
            egui::Frame::new().fill(acui::CARD).inner_margin(Margin::same(24)).show(ui, |ui| {
                ui.set_width(w - 48.0);
                label(ui, title, f_semi(20.0), acui::TEXT);
                label(ui, desc, f_reg(13.0), acui::DESC);
                ui.add_space(12.0);
                ui.horizontal_top(|ui| {
                    self.photo(ui, img, Vec2::new(480.0, 260.0));
                    ui.add_space(24.0);
                    ui.vertical(|ui| {
                        label(ui, "Dahil Olan Özellikler", f_semi(15.0), acui::TEXT);
                        ui.add_space(10.0);
                        for (n, d) in items {
                            ui.horizontal(|ui| {
                                label(ui, "●", f_reg(10.0), acui::ROG_RED);
                                label(ui, n, f_semi(14.0), acui::TEXT);
                            });
                            label(ui, d, f_reg(12.5), acui::DESC);
                            ui.label(RichText::new("Yüklü").font(f_reg(12.0)).color(acui::GOLD));
                            ui.add_space(10.0);
                        }
                    });
                });
            });
            ui.add_space(16.0);
        }
    }

    fn ac_user(&mut self, ui: &mut egui::Ui) {
        Self::page_title(ui, "Kullanıcı merkezi", 24.0);
        let w = ui.available_width();
        egui::Frame::new().fill(acui::CARD).inner_margin(Margin::same(28)).show(ui, |ui| {
            ui.set_width(w - 56.0);
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(Vec2::splat(128.0), Sense::hover());
                ui.painter().circle_stroke(r.center(), 63.0, Stroke::new(1.0, Color32::from_gray(0x80)));
                if let Some(t) = self.assets.nav_icon(ui.ctx(), acui::Nav::Kullanici, false) {
                    paint_tex(ui.painter(), t, Rect::from_center_size(r.center(), Vec2::splat(64.0)), Color32::WHITE);
                }
                ui.add_space(30.0);
                ui.vertical(|ui| {
                    ui.add_space(20.0);
                    label(ui, "ASUS hesabına oturum aç", f_reg(22.0), acui::TEXT);
                    ui.horizontal(|ui| {
                        label(ui, "●", f_reg(9.0), acui::GOLD);
                        label(ui, "Senaryonuzu yedekleyin. Profil Ayarları", f_reg(13.0), acui::TEXT2);
                    });
                    ui.add_space(8.0);
                    ac_button(ui, "Oturum Aç", false);
                });
            });
        });
        ui.add_space(20.0);
        let mut t = self.ui_sel("user_tab", 0);
        segmented(ui, &["Ürünüm", "Ödeme", "Kayıtlı etkinlikler", "Gelen Kutusu"], &mut t);
        self.set_sel("user_tab", t);
        if t == 0 {
            let (r, _) = ui.allocate_exact_size(Vec2::new(285.0, 255.0), Sense::hover());
            cut_rect(ui.painter(), r, 16.0, acui::CARD, Stroke::NONE);
            ui.painter().text(r.center() - Vec2::new(0.0, 20.0), Align2::CENTER_CENTER, "+", f_light(48.0), acui::TEXT2);
            ui.painter().text(r.center() + Vec2::new(0.0, 40.0), Align2::CENTER_CENTER, "Yeni ürün kaydı yap", f_reg(14.0), acui::TEXT);
        } else {
            label(ui, "Bu bölüm ASUS hesabıyla oturum açmayı gerektirir.", f_reg(14.0), acui::TEXT2);
        }
    }

    // ============================================================ Ayarlar

    fn ac_settings(&mut self, ui: &mut egui::Ui, s: &Snapshot) {
        Self::page_title(ui, "Ayarlar", 24.0);
        let mut tab = self.ui_sel("set_tab", 0);
        tab_strip(ui, &["Genel Ayarlar", "Güncelleme Merkezi", "Hakkında"], &mut tab, true);
        self.set_sel("set_tab", tab);
        match tab {
            0 => self.settings_general(ui, s),
            1 => self.settings_updates(ui, s),
            _ => self.settings_about(ui),
        }
    }

    fn settings_general(&mut self, ui: &mut egui::Ui, s: &Snapshot) {
        let mut auto = self.autostart;
        card_row(ui, "Birlikte başlat", Some("GearHub, Windows açıldığında bildirim alanında başlar."), |ui| {
            if ac_toggle(ui, &mut auto, true) {
                set_autostart(auto);
            }
        });
        if auto != self.autostart {
            self.autostart = autostart_enabled();
        }
        let mut sp = None;
        card_row(ui, "Giriş sayfanızı seçin", None, |ui| {
            sp = ac_combo(ui, "start_page", 300.0, START_PAGES, self.cfg.start_page as usize, true);
        });
        if let Some(i) = sp {
            self.cfg.start_page = i as u8;
            config::save(&self.cfg);
        }
        card_row(ui, "Düşük pil bildirimi", Some("Pil %20 ve %10'un altına düştüğünde Windows bildirimi gösterilir."), |ui| {
            let mut on = true;
            ac_toggle(ui, &mut on, false);
        });
        let running = s.corsair_running;
        let mut click = false;
        card_row(
            ui,
            if running { "Corsair servisi: Açık" } else { "Corsair servisi: Kapalı" },
            Some("Corsair servisi açıkken GearHub sıvı soğutucuya ayar göndermez."),
            |ui| {
                click = ac_button(ui, if running { "Kapat (yönetici)" } else { "Geri aç" }, true);
            },
        );
        if click {
            set_corsair_service(!running);
            let _ = self.cmd.send(Cmd::Refresh);
        }
        // Temayı Özelleştir
        let mut open_theme = self.flag("exp_theme", true);
        if expander_row(ui, "Temayı Özelleştir", None, &mut open_theme) {
            ui.add_space(4.0);
            label(ui, "Koyu mod", f_semi(14.0), acui::TEXT);
            ui.horizontal_wrapped(|ui| {
                for (key, name, sel) in [("theme_rog", "ROG", false), ("theme_tuf", "TUF GAMING", false), ("theme_asus", "ASUS PRIME", false), ("theme_proart", "ProArt", false), ("theme_20th", "20th Anniversary", true)] {
                    self.theme_card(ui, key, name, sel);
                }
            });
            label(ui, "Açık mod", f_semi(14.0), acui::TEXT);
            ui.horizontal(|ui| self.theme_card(ui, "theme_light", "ROG", false));
            label(ui, "Sistem ayarını kullan", f_semi(14.0), acui::TEXT);
            ui.horizontal(|ui| self.theme_card(ui, "theme_sys", "ROG", false));
            ui.label(RichText::new("GearHub şimdilik yalnızca 20th Anniversary temasını kullanır.").font(f_reg(12.0)).color(acui::DESC));
            ui.add_space(12.0);
        }
        self.flags.insert("exp_theme", open_theme);
        let mut open_style = self.flag("exp_style", false);
        if expander_row(ui, "Cihaz Görüntü Stili", Some("Bir görüntü stili seçin. Fotoğrafik stili seçerseniz ve bu stil yüklenemezse bunun yerine Çizim stilinde bir görüntü gösterilir."), &mut open_style) {
            ui.horizontal(|ui| {
                for (la, name, key) in [(false, "Fotoğrafik", "tile_kb|azoth"), (true, "Çizim", "kb_line|azoth")] {
                    let (r, resp) = ui.allocate_exact_size(Vec2::splat(200.0), Sense::click());
                    let sel = self.cfg.line_art == la;
                    ui.painter().rect_filled(r, 2.0, acui::CARD);
                    ui.painter().rect_stroke(r, 2.0, Stroke::new(1.0, if sel { acui::GOLD } else { acui::DIVIDER }), egui::StrokeKind::Inside);
                    let mut c = ui.new_child(egui::UiBuilder::new().max_rect(r.shrink2(Vec2::new(20.0, 40.0))));
                    self.photo(&mut c, key, r.shrink2(Vec2::new(20.0, 40.0)).size());
                    ui.painter().text(Pos2::new(r.left() + 16.0, r.top() + 18.0), Align2::LEFT_CENTER, if sel { "◉" } else { "○" }, f_reg(15.0), acui::TEXT);
                    ui.painter().text(Pos2::new(r.center().x, r.bottom() - 16.0), Align2::CENTER_CENTER, name, f_reg(13.0), acui::TEXT);
                    if resp.clicked() && !sel {
                        self.cfg.line_art = la;
                        config::save(&self.cfg);
                    }
                    ui.add_space(12.0);
                }
            });
            ui.add_space(12.0);
        }
        self.flags.insert("exp_style", open_style);
    }

    fn theme_card(&self, ui: &mut egui::Ui, key: &str, name: &str, sel: bool) {
        ui.vertical(|ui| {
            let (r, _) = ui.allocate_exact_size(Vec2::new(200.0, 72.0), Sense::hover());
            match self.img.get(key) {
                Some(t) => paint_tex(ui.painter(), t.id(), r, Color32::WHITE),
                None => {
                    ui.painter().rect_filled(r, 0.0, acui::CARD);
                }
            }
            ui.painter().rect_stroke(r, 0.0, Stroke::new(if sel { 2.0 } else { 1.0 }, if sel { acui::GOLD } else { acui::DIVIDER }), egui::StrokeKind::Inside);
            ui.horizontal(|ui| {
                label(ui, if sel { "◉" } else { "○" }, f_reg(14.0), if sel { acui::GOLD } else { acui::TEXT2 });
                label(ui, name, f_reg(13.0), acui::TEXT);
            });
        });
        ui.add_space(10.0);
    }

    fn settings_updates(&mut self, ui: &mut egui::Ui, s: &Snapshot) {
        use fwcheck::Part;
        self.fw_request(false);
        let fw = self.shared.fw.lock().unwrap().clone();
        let checked = fw.checked_at.and_then(|t| t.elapsed().ok()).map_or(String::new(), |d| match d.as_secs() / 60 {
            0 => "  ·  Son denetim: az önce".into(),
            m if m < 60 => format!("  ·  Son denetim: {m} dk önce"),
            m => format!("  ·  Son denetim: {} sa önce", m / 60),
        });
        card_row(ui, "Aygıt ve Bileşen", Some(&format!("GearHub aygıt yazılımını indirmez ve yüklemez; yalnızca ASUS'ta yeni sürüm olup olmadığını denetler.{checked}")), |ui| {
            if ac_button(ui, if fw.checking { "Denetleniyor…" } else { "Güncellemeleri Denetle" }, !fw.checking) {
                self.fw_request(true);
            }
        });
        let ver = |p: Part| match fw.installed(p) {
            Some(Ok(Some(v))) => v.to_string(),
            Some(Err(e)) => e,
            _ => "—".into(),
        };
        let gver = env!("CARGO_PKG_VERSION");
        let rows: Vec<(String, &str, String, Option<fwcheck::Verdict>)> = vec![
            ("GearHub".into(), "Application", gver.into(), None),
            ("ROG MAXIMUS XI FORMULA".into(), "Motherboard", format!("BIOS {}", self.bios), None),
            ("TUF-RTX3080".into(), "VGA card", s.gpu.as_ref().map_or("—".into(), |g| g.name.clone()), None),
            ("ROG OMNI RECEIVER".into(), "Dongle", ver(Part::Omni), Some(fw.verdict(Part::Omni))),
            ("ROG DELTA II".into(), "Headset", ver(Part::Headset), Some(fw.verdict(Part::Headset))),
            ("ROG GLADIUS III WIRELESS AIMPOINT".into(), "Mouse", ver(Part::Mouse), Some(fw.verdict(Part::Mouse))),
            ("ROG GLADIUS III alıcısı".into(), "Dongle", ver(Part::MouseReceiver), Some(fw.verdict(Part::MouseReceiver))),
            ("ROG AZOTH".into(), "Keyboard", ver(Part::Keyboard), Some(fw.verdict(Part::Keyboard))),
            ("CORSAIR H100i PLATINUM".into(), "AIO", s.aio_fw.clone().unwrap_or_else(|| "—".into()), None),
        ];
        let w = ui.available_width();
        let (h, _) = ui.allocate_exact_size(Vec2::new(w, 34.0), Sense::hover());
        for (x, t) in [(0.0, "Ad"), (0.38, "Module"), (0.52, "Sürüm"), (0.72, "Durum")] {
            ui.painter().text(Pos2::new(h.left() + 20.0 + w * x, h.center().y), Align2::LEFT_CENTER, t, f_semi(13.0), acui::TEXT2);
        }
        for (i, (n, m, v, st)) in rows.iter().enumerate() {
            let (r, _) = ui.allocate_exact_size(Vec2::new(w, 40.0), Sense::hover());
            if i % 2 == 0 {
                ui.painter().rect_filled(r, 0.0, acui::CARD);
            }
            let p = ui.painter();
            p.text(Pos2::new(r.left() + 20.0, r.center().y), Align2::LEFT_CENTER, n, f_reg(13.5), acui::TEXT);
            p.text(Pos2::new(r.left() + 20.0 + w * 0.38, r.center().y), Align2::LEFT_CENTER, *m, f_reg(13.5), acui::TEXT2);
            p.text(Pos2::new(r.left() + 20.0 + w * 0.52, r.center().y), Align2::LEFT_CENTER, v, f_reg(13.5), acui::TEXT2);
            if let Some(st) = st {
                p.text(Pos2::new(r.left() + 20.0 + w * 0.72, r.center().y), Align2::LEFT_CENTER, st.text(), f_reg(13.5), devpages::verdict_color(st));
            }
        }
        if [Part::Mouse, Part::Keyboard, Part::Omni].iter().any(|&p| matches!(fw.verdict(p), fwcheck::Verdict::Available(_))) {
            ui.add_space(14.0);
            card_row(ui, "Güncelleme nasıl yapılır?", Some("ASUS sayfasından cihazın \"FW update\" aracını indirip çalıştırın. Öncesinde GearHub'ı tepsiden kapatın, kablosuz cihazı mümkünse kabloyla bağlayın ve güncelleme bitene kadar çıkarmayın."), |ui| {
                if ac_button(ui, "Klavye Sayfası", true) {
                    devpages::open_url(fwcheck::KEYBOARD.page);
                }
                ui.add_space(10.0);
                if ac_button(ui, "Fare Sayfası", true) {
                    devpages::open_url(fwcheck::MOUSE.page);
                }
            });
        }
    }

    fn settings_about(&mut self, ui: &mut egui::Ui) {
        card_row(ui, "Uygulama Sürümü", None, |ui| label(ui, &format!("GearHub {}", env!("CARGO_PKG_VERSION")), f_reg(14.0), acui::TEXT));
        let acv = crate::icons::ac_root().and_then(|p| p.file_name().map(|n| n.to_string_lossy().split('_').nth(1).unwrap_or("").to_string())).unwrap_or_else(|| "bulunamadı".into());
        card_row(ui, "Armoury Crate varlıkları", Some("İkonlar ve görseller yerel Armoury Crate kurulumundan okunur."), |ui| label(ui, &acv, f_reg(14.0), acui::TEXT2));
        card_row(ui, "Hizmet sürümü", Some("Cihazları yenile"), |ui| {
            if ac_button(ui, "Denetim", true) {
                let _ = self.cmd.send(Cmd::Refresh);
            }
        });
        card_row(ui, "Güvenlik", Some("GearHub aygıt yazılımı yüklemez; yalnızca belgelenmiş ayar komutlarını gönderir."), |_| {});
    }

    // ============================================================ small state helpers

    pub(super) fn ui_sel(&self, k: &'static str, def: usize) -> usize {
        *self.sel.get(k).unwrap_or(&def)
    }
    pub(super) fn set_sel(&mut self, k: &'static str, v: usize) {
        self.sel.insert(k, v);
    }
    pub(super) fn flag(&self, k: &'static str, def: bool) -> bool {
        *self.flags.get(k).unwrap_or(&def)
    }
}

/// Setting card with an expand chevron; returns whether it is open.
pub fn expander_row(ui: &mut egui::Ui, title: &str, desc: Option<&str>, open: &mut bool) -> bool {
    let h = if desc.is_some() { 76.0 } else { 56.0 };
    let w = ui.available_width();
    let (r, resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click());
    cut_rect(ui.painter(), r, 14.0, acui::CARD, Stroke::NONE);
    let ty = if desc.is_some() { r.top() + 26.0 } else { r.center().y };
    ui.painter().text(Pos2::new(r.left() + 36.0, ty), Align2::LEFT_CENTER, title, f_semi(15.0), acui::TEXT);
    if let Some(d) = desc {
        let g = ui.painter().layout(d.to_owned(), f_reg(12.5), acui::DESC, w * 0.75);
        ui.painter().galley(Pos2::new(r.left() + 36.0, r.top() + 40.0), g, acui::DESC);
    }
    let c = Pos2::new(r.right() - 48.0, r.center().y);
    let pts = if *open { vec![c + Vec2::new(-6.0, 3.0), c + Vec2::new(0.0, -3.0), c + Vec2::new(6.0, 3.0)] } else { vec![c + Vec2::new(-6.0, -3.0), c + Vec2::new(0.0, 3.0), c + Vec2::new(6.0, -3.0)] };
    ui.painter().add(Shape::line(pts, Stroke::new(1.5, acui::TEXT)));
    if resp.clicked() {
        *open = !*open;
    }
    ui.add_space(if *open { 4.0 } else { 12.0 });
    *open
}
