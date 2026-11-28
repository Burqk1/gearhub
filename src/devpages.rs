//! Armoury Crate replica: per-device pages. Child module of `app`.
//! Peripheral controls are a faithful UI preview: nothing is written to a
//! device from these pages until each setter has been hardware-verified.

use super::*;
use super::acpages::{expander_row, tr};
use crate::acui::{self, *};

const KB_FX: &[(&str, &str)] = &[
    ("Statik", "static"), ("Nefes Alıp Verme", "breathing"), ("Renk döngüsü", "colorcycle"), ("Tepkili", "recative"), ("Gökkuşağı", "rainbow"),
    ("Dalgacık", "ripple"), ("Yıldızlı Gece", "starrynight"), ("Akar Kum", "quicksand"), ("Mevcut", "currents"), ("Yağmur damlası", "rain"),
];
const MOUSE_FX: &[(&str, &str)] = &[
    ("Statik", "static"), ("Nefes Alıp Verme", "breathing"), ("Renk döngüsü", "colorcycle"), ("Gökkuşağı", "rainbow"), ("Tepkili", "recative"),
    ("Pil", "battery_mode"), ("Aura Sync", "aurasync"),
];
const HS_FX: &[(&str, &str)] = &[
    ("Statik", "static"), ("Nefes Alıp Verme", "breathing"), ("Hızla yanıp sönme", "strobing"), ("Renk döngüsü", "colorcycle"), ("Gökkuşağı", "rainbow"), ("Aura Sync", "aurasync"),
];
const MB_OFF_FX: &[(&str, &str)] = &[
    ("Statik", "static"), ("Nefes Alıp Verme", "breathing"), ("Hızla yanıp sönme", "strobing"), ("Renk döngüsü", "colorcycle"), ("Gökkuşağı", "rainbow"),
    ("Yıldızlı Gece", "starrynight"), ("Bölüm", "wave_line"),
];
const GPU_FX: &[(&str, &str)] = &[
    ("Statik", "static"), ("Nefes Alıp Verme", "breathing"), ("Renk döngüsü", "colorcycle"), ("Gökkuşağı", "rainbow"), ("Kuyruklu Yıldız", "comet"),
    ("Parlayan Yoyo", "glowing_yo"), ("Yıldızlı Gece", "starrynight"), ("Parlama ve fırlama", "flashanddash"), ("Hızla yanıp sönme", "strobing"), ("Aura Sync", "aurasync"),
];

fn key(d: Dev, what: &str) -> &'static str {
    // Leak-free static keys for the small per-device state maps.
    let s = format!("{d:?}:{what}");
    Box::leak(s.into_boxed_str())
}

impl GearHubApp {
    fn dkey(&mut self, d: Dev, what: &'static str) -> &'static str {
        let id = (d, what);
        if let Some(k) = self.keys.get(&id) {
            return k;
        }
        let k = key(d, what);
        self.keys.insert(id, k);
        k
    }

    fn dsel(&mut self, d: Dev, what: &'static str, def: usize) -> usize {
        let k = self.dkey(d, what);
        self.ui_sel(k, def)
    }
    fn dset(&mut self, d: Dev, what: &'static str, v: usize) {
        let k = self.dkey(d, what);
        self.set_sel(k, v);
    }
    fn dflag(&mut self, d: Dev, what: &'static str, def: bool) -> bool {
        let k = self.dkey(d, what);
        self.flag(k, def)
    }
    fn dset_flag(&mut self, d: Dev, what: &'static str, v: bool) {
        let k = self.dkey(d, what);
        self.flags.insert(k, v);
    }

    /// Device title (ROG font) + profile dropdown / kebab on the right.
    fn dev_header(&mut self, ui: &mut egui::Ui, title: &str, rog_font: bool, profile: Option<&str>) {
        ui.horizontal(|ui| {
            if rog_font {
                ui.label(RichText::new(title).font(f_rog(24.0)).color(acui::TEXT));
            } else {
                ui.label(RichText::new("TUF GAMING").font(f_bold(13.0)).color(Color32::from_rgb(0xF5, 0xB8, 0x00)));
                ui.label(RichText::new(title).font(f_bold(24.0)).color(acui::TEXT));
            }
            if let Some(p) = profile {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if let Some(t) = self.assets.nav_icon(ui.ctx(), acui::Nav::Senaryo, false) {
                        let (r, _) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::hover());
                        paint_tex(ui.painter(), t, r, Color32::WHITE);
                    }
                    ui.add_space(8.0);
                    label(ui, "\u{E712}", f_icon(16.0), acui::TEXT);
                    ui.add_space(8.0);
                    ac_combo(ui, &format!("{title}-profile"), 300.0, &[p], 0, profile != Some("Profile 1"));
                });
            }
        });
        ui.add_space(10.0);
    }

    pub(super) fn ac_device(&mut self, ui: &mut egui::Ui, s: &Snapshot, d: Dev) {
        let mut tab = *self.tabs.get(&d).unwrap_or(&0);
        let top = ui.cursor().min;
        match d {
            Dev::Keyboard => {
                self.dev_header(ui, "ROG AZOTH", true, Some("Default Profile"));
                tab_strip(ui, &["Tuşlar", "Aydınlatma", "Kontrol Düğmesi", "OLED", "Güç", "Gear Link", "Performans", "Aygıt Yazılımı Güncellemesi"], &mut tab, false);
                match tab {
                    0 => self.kb_keys(ui),
                    1 => self.lighting(ui, d, KB_FX, true),
                    2 => self.needs_capture(ui, "Kontrol Düğmesi"),
                    3 => self.needs_capture(ui, "OLED"),
                    4 => self.power(ui, d, s.keyboard.as_ref(), &["1 Dakika", "2 Dakika", "3 Dakika", "5 Dakika", "10 Dakika", "Asla"], 2),
                    5 => gear_link(ui),
                    6 => {
                        let mut i = self.dsel(d, "debounce", 2);
                        card_row(ui, "Titreşim bastırma (Debounce) süresi", Some("Bu değerin çok yüksek ayarlanması anahtar etkinleştirme sorunlarına neden olabilir. Lütfen kullanım ortamınıza daha iyi uyacak şekilde ayarlayın."), |ui| {
                            if let Some(n) = ac_combo(ui, "kb_debounce", 220.0, &["5ms", "10ms", "15ms", "20ms", "25ms", "30ms"], i, true) {
                                i = n;
                            }
                        });
                        self.dset(d, "debounce", i);
                        self.preview_note(ui);
                    }
                    _ => firmware_tab(ui),
                }
                if !s.keyboard.map_or(false, |b| b.live) && tab != 5 && tab != 7 {
                    offline_overlay(ui, top, "Cihaz ayarlarını değiştirmeden önce, cihazınızın aktif olduğundan ve RF 2,4 GHz moduna ayarlandığından emin olun.\n\n1. Klavyeyi uyandırmak için bir tuşa basın.\n2. ROG Omni Alıcı'nın takılı olduğundan emin olun.");
                }
            }
            Dev::Mouse => {
                self.mouse_header(ui);
                tab_strip_accent(ui, &["Düğmeler", "Performans", "Aydınlatma", "Ölçümleme", "Güç", "Aygıt Yazılımı Güncellemesi"], &mut tab, false, acui::DEVICE_TEAL);
                match tab {
                    0 => self.mouse_buttons(ui),
                    1 => self.mouse_perf(ui, d),
                    2 => self.lighting(ui, d, MOUSE_FX, true),
                    3 => {
                        card_row(ui, "Yüzey Ölçümleme", Some("Farenin kullandığınız yüzeye göre algılayıcı ayarını yapın."), |ui| {
                            ac_button(ui, "Ölçümle", false);
                        });
                        card_row(ui, "Kaldırma Mesafesi (LOD)", Some("Fare kaldırıldığında algılamanın duracağı yükseklik."), |ui| {
                            ac_combo(ui, "lod", 200.0, &["Düşük", "Yüksek"], 0, false);
                        });
                        self.preview_note(ui);
                    }
                    4 => self.power(ui, d, s.mouse.as_ref(), &["1 Dakika", "2 Dakika", "3 Dakika", "5 Dakika", "10 Dakika", "Asla"], 3),
                    _ => firmware_tab(ui),
                }
                if !s.mouse.map_or(false, |b| b.live) && tab != 5 {
                    offline_overlay(ui, top, "Aygıt ayarlarınızı değiştirmeden önce farenizin açıldığından ve RF 2.4GHz moduna getirildiğinden emin olun.");
                }
            }
            Dev::Headset => {
                self.dev_header(ui, "ROG DELTA II", true, Some("Default Profile"));
                tab_strip(ui, &["Ses", "Mikrofon", "Ayarlar", "Aydınlatma", "Güç", "Gear Link", "Aygıt Yazılımı Güncellemesi"], &mut tab, false);
                match tab {
                    0 => self.hs_sound(ui, d),
                    1 => self.hs_mic(ui, d),
                    2 => self.hs_settings(ui, d),
                    3 => self.lighting(ui, d, HS_FX, false),
                    4 => self.power(ui, d, s.headset.as_ref(), &["2 Dakika", "3 Dakika", "5 Dakika", "10 Dakika", "15 Dakika", "Asla"], 2),
                    5 => gear_link(ui),
                    _ => firmware_tab(ui),
                }
            }
            Dev::Motherboard => {
                self.dev_header(ui, "ROG MAXIMUS XI FORMULA", true, None);
                tab_strip(ui, &["OLED", "Kapatma efekti", "Adreslenebilir başlıklar", "RGB başlıkları", "Disk Bilgisi"], &mut tab, false);
                match tab {
                    0 => self.mb_oled(ui, d),
                    1 => {
                        let mut on = self.dflag(d, "off_on", true);
                        ac_toggle(ui, &mut on, true);
                        self.dset_flag(d, "off_on", on);
                        ui.add_space(14.0);
                        self.fx_with_panel(ui, d, MB_OFF_FX, on, false);
                        self.preview_note(ui);
                    }
                    2 => {
                        label(ui, "AURA Sync ile uygulanan aydınlatma efektleri.", f_reg(13.0), acui::TEXT2);
                        ui.add_space(12.0);
                        ui.horizontal(|ui| {
                            for (i, n) in ["Gen 1", "Gen 2"].iter().enumerate() {
                                let (r, _) = ui.allocate_exact_size(Vec2::new(260.0, 216.0), Sense::hover());
                                cut_rect(ui.painter(), r, 14.0, acui::CARD, Stroke::NONE);
                                let p = ui.painter();
                                p.text(r.left_top() + Vec2::new(20.0, 26.0), Align2::LEFT_CENTER, *n, f_semi(15.0), acui::TEXT);
                                p.text(r.left_top() + Vec2::new(20.0, 70.0), Align2::LEFT_CENTER, "LED sayısı", f_reg(13.0), acui::TEXT2);
                                p.text(r.right_top() + Vec2::new(-20.0, 70.0), Align2::RIGHT_CENTER, "120 / 500", f_reg(13.0), acui::TEXT);
                                let _ = i;
                                ui.add_space(14.0);
                            }
                        });
                        self.preview_note(ui);
                    }
                    3 => {
                        ui.add_space(20.0);
                        ui.vertical_centered(|ui| {
                            label(ui, "12V  G  R  B", f_bold(26.0), acui::TEXT2);
                            ui.add_space(16.0);
                            label(ui, "• RGB LED şeridinizin doğru bağlandığından emin olun.", f_reg(13.0), acui::TEXT2);
                            label(ui, "• AURA Sync ile uygulanan aydınlatma efektleri.", f_reg(13.0), acui::TEXT2);
                            ui.add_space(16.0);
                            ac_button(ui, "Ölçümleme", false);
                        });
                    }
                    _ => self.mb_disk(ui, s),
                }
            }
            Dev::Gpu => {
                self.dev_header(ui, "TUF-RTX3080", false, Some("Profile 1"));
                tab_strip(ui, &["Durum", "Aydınlatma"], &mut tab, false);
                match tab {
                    0 => gpu_status(ui, s),
                    _ => {
                        let mut on = self.dflag(d, "light_on", true);
                        ac_toggle(ui, &mut on, true);
                        self.dset_flag(d, "light_on", on);
                        ui.add_space(14.0);
                        self.fx_with_panel(ui, d, GPU_FX, on, false);
                        self.preview_note(ui);
                    }
                }
            }
            Dev::Omni => {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("ROG OMNI RECEIVER").font(f_rog(24.0)).color(acui::TEXT));
                });
                ui.add_space(10.0);
                tab_strip(ui, &["Alıcı", "Aygıt Yazılımı Güncellemesi"], &mut tab, false);
                if tab == 0 {
                    self.omni(ui, s);
                } else {
                    firmware_tab(ui);
                }
            }
            Dev::Cooler => {
                ui.label(RichText::new("CORSAIR H100i PLATINUM").font(f_rog(24.0)).color(acui::TEXT));
                ui.add_space(10.0);
                tab_strip(ui, &["Soğutma", "Pompa", "Durum"], &mut tab, false);
                match tab {
                    0 => self.cooler_fans(ui, s),
                    1 => self.cooler_pump(ui, s),
                    _ => self.cooler_status(ui, s),
                }
            }
        }
        self.tabs.insert(d, tab);
    }

    /// ROG eye + ROG-font title, profile dropdown (Profile 1..5), kebab, scenario link.
    fn mouse_header(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if let Some((t, size)) = acui::device_view_file("6770", "aclogo_w").and_then(|p| self.assets.svg_file(ui.ctx(), &p, 40.0)) {
                let k = 40.0 / size.x.max(size.y);
                let (r, _) = ui.allocate_exact_size(size * k, Sense::hover());
                paint_tex(ui.painter(), t, r, Color32::WHITE);
                ui.add_space(14.0);
            }
            ui.label(RichText::new("ROG GLADIUS III WIRELESS AIMPOINT").font(f_rog(24.0)).color(acui::TEXT));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if let Some(t) = self.assets.nav_icon(ui.ctx(), acui::Nav::Senaryo, false) {
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::hover());
                    paint_tex(ui.painter(), t, r, Color32::WHITE);
                }
                ui.add_space(8.0);
                label(ui, "\u{E712}", f_icon(16.0), acui::TEXT);
                ui.add_space(8.0);
                let mut pf = self.dsel(Dev::Mouse, "profile", 0);
                if let Some(i) = ac_combo(ui, "mouse_profile", 300.0, &["Profile 1", "Profile 2", "Profile 3", "Profile 4", "Profile 5"], pf, true) {
                    pf = i;
                }
                self.dset(Dev::Mouse, "profile", pf);
            });
        });
        ui.add_space(10.0);
    }

    fn needs_capture(&mut self, ui: &mut egui::Ui, what: &str) {
        ui.add_space(40.0);
        label(ui, &format!("{what} sekmesinin ayrıntıları, klavye uyanıkken Armoury Crate'ten alınıp eklenecek."), f_reg(14.0), acui::TEXT2);
    }

    /// Effect grid on the left, effect options panel on the right.
    fn fx_with_panel(&mut self, ui: &mut egui::Ui, d: Dev, fx: &[(&str, &str)], enabled: bool, color_opts: bool) {
        stripe_title(ui, "Temel Efektler");
        let sel = self.dsel(d, "fx", 0).min(fx.len() - 1);
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width((ui.available_width() - 400.0).max(600.0));
                if let Some(i) = effect_grid(ui, &mut self.assets, fx, Some(sel), 5, acui::ROG_RED, enabled) {
                    self.dset(d, "fx", i);
                }
                ui.add_space(14.0);
                stripe_title(ui, "Gelişmiş Efektler");
                ui.horizontal(|ui| {
                    ac_button(ui, "Aura Creator", false);
                    ui.add_space(14.0);
                    acui::wrap_text(ui, "Özel aydınlatma efektleri oluşturmak ve bunları uyumlu cihazlar arasında senkronize etmek için Aura Creator'u kullanın.", 13.0, acui::DESC, 420.0);
                });
            });
            ui.add_space(16.0);
            let name = fx[sel].0;
            side_panel(ui, name, 380.0, |ui| {
                if fx[sel].1 == "aurasync" {
                    label(ui, "Aygıt Aura Sync ile eşitlendi.", f_reg(14.0), Color32::from_rgb(0xF5, 0xB8, 0x00));
                    return;
                }
                if color_opts && matches!(fx[sel].1, "static" | "breathing" | "recative" | "ripple" | "starrynight" | "rain") {
                    label(ui, "Renk", f_reg(14.0), acui::TEXT);
                    ui.add_space(6.0);
                    let cols = [Color32::from_rgb(255, 0, 255), Color32::BLUE, Color32::from_rgb(0, 255, 255), Color32::GREEN, Color32::YELLOW, Color32::from_rgb(255, 128, 0), Color32::RED];
                    let ci = self.dsel(d, "color", 6);
                    ui.horizontal(|ui| {
                        for (i, c) in cols.iter().enumerate() {
                            let (r, resp) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::click());
                            ui.painter().rect_filled(r.shrink(3.0), 0.0, *c);
                            ui.painter().rect_stroke(r.shrink(if ci == i { 0.0 } else { 3.0 }), 0.0, Stroke::new(1.0, Color32::WHITE), egui::StrokeKind::Inside);
                            if resp.clicked() {
                                self.dset(d, "color", i);
                            }
                        }
                    });
                    ui.add_space(14.0);
                } else if matches!(fx[sel].1, "rainbow" | "colorcycle" | "currents" | "quicksand") {
                    label(ui, "Önayar modelleri", f_reg(14.0), acui::TEXT);
                    let (r, _) = ui.allocate_exact_size(Vec2::new(320.0, 14.0), Sense::hover());
                    let cols = [Color32::RED, Color32::YELLOW, Color32::GREEN, Color32::from_rgb(0, 255, 255), Color32::BLUE, Color32::from_rgb(255, 0, 255), Color32::RED];
                    for i in 0..6 {
                        let x0 = r.left() + r.width() * i as f32 / 6.0;
                        let x1 = r.left() + r.width() * (i + 1) as f32 / 6.0;
                        gradient_line(ui.painter(), Pos2::new(x0, r.center().y), Pos2::new(x1, r.center().y), 10.0, cols[i], cols[i + 1]);
                    }
                    ui.add_space(14.0);
                }
                label(ui, "LED Parlaklığı", f_reg(14.0), acui::TEXT);
                let b = self.dsel(d, "bright", 2);
                if let Some(i) = step_slider(ui, "bright", &["0%", "25%", "50%", "75%", "100%"], b, 320.0, false, enabled) {
                    self.dset(d, "bright", i);
                }
                if fx[sel].1 != "static" {
                    ui.add_space(10.0);
                    label(ui, "Hız", f_reg(14.0), acui::TEXT);
                    let sp = self.dsel(d, "speed", 1);
                    if let Some(i) = step_slider(ui, "speed", &["Yavaş", "Normal", "Hızlı"], sp, 320.0, false, enabled) {
                        self.dset(d, "speed", i);
                    }
                }
            });
        });
    }

    fn lighting(&mut self, ui: &mut egui::Ui, d: Dev, fx: &[(&str, &str)], color_opts: bool) {
        let mut on = self.dflag(d, "light_on", true);
        ac_toggle(ui, &mut on, true);
        self.dset_flag(d, "light_on", on);
        ui.add_space(14.0);
        self.fx_with_panel(ui, d, fx, on, color_opts);
        self.preview_note(ui);
    }

    fn power(&mut self, ui: &mut egui::Ui, d: Dev, b: Option<&Battery>, sleep: &[&str], sleep_def: usize) {
        stripe_title(ui, "Kablosuz Güç Tasarrufu Seçenekleri:");
        ui.horizontal(|ui| {
            ui.add_space(20.0);
            big_battery(ui, b);
        });
        ui.add_space(12.0);
        card_row(ui, "Pil bildirimi", Some("Düşük pil bildirim afişlerini etkinleştirmek ve görev çubuğu bildirim alanında pil bilgilerini göstermek için düğmeye tıklayın."), |ui| {
            ac_button(ui, "Açık", false);
        });
        let mut w = self.dsel(d, "warn", 1);
        card_row(ui, "Pil Yüzdesine Ulaşıldığında Aydınlatma Uyarısı:", None, |ui| {
            if let Some(i) = ac_combo(ui, &format!("{d:?}warn"), 200.0, &["10%", "20%", "30%", "40%", "50%"], w, true) {
                w = i;
            }
        });
        self.dset(d, "warn", w);
        let mut sl = self.dsel(d, "sleep", sleep_def);
        card_row(ui, "Uyku Modundan Önce Boşta Kalma Süresi:", None, |ui| {
            if let Some(i) = ac_combo(ui, &format!("{d:?}sleep"), 200.0, sleep, sl, true) {
                sl = i;
            }
        });
        self.dset(d, "sleep", sl);
        if d == Dev::Keyboard {
            let mut ps = self.dflag(d, "powersave", false);
            card_row(ui, "Güç tasarrufu modu", None, |ui| {
                ac_toggle(ui, &mut ps, true);
            });
            self.dset_flag(d, "powersave", ps);
        }
        self.preview_note(ui);
    }

    fn kb_keys(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_top(|ui| {
            let (r, _) = ui.allocate_exact_size(Vec2::new(620.0, 250.0), Sense::hover());
            draw_keyboard_75(ui.painter(), r);
            ui.add_space(40.0);
            egui::Frame::new().stroke(Stroke::new(1.0, acui::BORDER)).inner_margin(Margin::same(20)).show(ui, |ui| {
                ui.set_width(380.0);
                ui.set_min_height(380.0);
                acui::wrap_text(ui, "Lütfen bir tekli tuş seçin ve tuşun ayarlarını düzenleyin.", 14.0, acui::TEXT2, 360.0);
                ui.add_space(30.0);
                stripe_title(ui, "Oyun modu tercihi:");
                let mut a = self.flag("kb_alttab", false);
                ui.checkbox(&mut a, RichText::new("Alt + Tab devre dışı bırak").font(f_reg(14.0)).color(acui::TEXT));
                self.flags.insert("kb_alttab", a);
                let mut f4 = self.flag("kb_altf4", false);
                ui.checkbox(&mut f4, RichText::new("Alt + F4 devre dışı bırak").font(f_reg(14.0)).color(acui::TEXT));
                self.flags.insert("kb_altf4", f4);
            });
        });
        self.preview_note(ui);
    }

    /// "Düğmeler" tab, laid out like AC's GLADIUS III page (device key 6770).
    fn mouse_buttons(&mut self, ui: &mut egui::Ui) {
        let d = Dev::Mouse;
        let teal = acui::DEVICE_TEAL;
        let view = self.dsel(d, "view", 1); // 0 = Sol (side), 1 = Üst (top)
        let none = usize::MAX;
        let sel = self.dsel(d, "btn", none);
        let w = ui.available_width();
        let (area, _) = ui.allocate_exact_size(Vec2::new(w, 570.0), Sense::hover());
        let base = area.min;
        // help "?"
        let help_c = base + Vec2::new(273.0, 78.0);
        match acui::device_view_file("6770", "help_n").and_then(|p| self.assets.svg_file(ui.ctx(), &p, 18.0)) {
            Some((t, _)) => paint_tex(ui.painter(), t, Rect::from_center_size(help_c, Vec2::splat(18.0)), Color32::WHITE),
            None => {
                ui.painter().circle_stroke(help_c, 8.0, Stroke::new(1.3, acui::ROG_RED));
                ui.painter().text(help_c, Align2::CENTER_CENTER, "?", f_bold(11.0), acui::ROG_RED);
            }
        }
        // mouse drawing (top or side view)
        let prefix = if view == 1 { "p711_pic" } else { "p711_left_pic" };
        let img_rect = Rect::from_center_size(base + Vec2::new(374.0, 295.0), Vec2::new(230.0, 400.0));
        match acui::device_view_file("6770", prefix).and_then(|p| self.assets.svg_file(ui.ctx(), &p, 400.0)) {
            Some((t, size)) => {
                let k = (img_rect.width() / size.x).min(img_rect.height() / size.y);
                paint_tex(ui.painter(), t, Rect::from_center_size(img_rect.center(), size * k), Color32::WHITE);
            }
            None => {
                let mut c = ui.new_child(egui::UiBuilder::new().max_rect(img_rect));
                self.photo(&mut c, "mouse_line|gladius", img_rect.size());
            }
        }
        // button slots: (label, reassignable)
        let left: Vec<(&str, bool)>;
        let right: Vec<(&str, bool)>;
        if view == 1 {
            left = vec![("Sol düğme", false), ("Yukarı kaydır", true), ("Kaydırma tıklama", true)];
            right = vec![("Aşağı kaydır", true), ("DPI anahtarı", true), ("Sağ düğme", true)];
        } else {
            left = vec![("İleri", true), ("Geri", true)];
            right = vec![];
        }
        let ys = [203.0, 295.0, 387.0];
        let mut clicked = None;
        for (col, (x, list)) in [(22.0f32, &left), (512.0f32, &right)].into_iter().enumerate() {
            for (i, (lbl, enabled)) in list.iter().enumerate() {
                let r = Rect::from_center_size(base + Vec2::new(x + 120.0, ys[i]), Vec2::new(240.0, 32.0));
                let idx = view * 10 + col * 3 + i;
                if button_slot(ui, r, lbl, sel == idx, *enabled, teal).clicked() {
                    clicked = Some(idx);
                }
            }
        }
        if let Some(c) = clicked {
            self.dset(d, "btn", c);
        }
        // right panel
        let panel = Rect::from_min_max(base + Vec2::new(792.0, 65.0), Pos2::new(area.right(), base.y + 483.0));
        hatched_panel(ui.painter(), panel);
        let selected_name: Option<&str> = if sel != none && sel / 10 == view {
            let rest = sel % 10;
            let list = if rest / 3 == 0 { &left } else { &right };
            list.get(rest % 3).map(|x| x.0)
        } else {
            None
        };
        match selected_name {
            None => {
                let g = ui.painter().layout("Ayarlarını düzenlemek için bir fare düğmesi seçin.".into(), f_reg(15.0), acui::TEXT, panel.width() - 60.0);
                ui.painter().galley(panel.center() - g.size() / 2.0, g, acui::TEXT);
            }
            Some(name) => {
                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(panel.shrink(24.0)));
                child.label(RichText::new(name).font(f_semi(17.0)).color(acui::TEXT));
                child.add_space(10.0);
                let mut cat = self.dsel(d, "btn_cat", 0);
                underline_tabs(&mut child, &["Fare işlevi", "Klavye işlevi", "Makro", "Multimedya"], &mut cat);
                self.dset(d, "btn_cat", cat);
                let opts: &[&str] = match cat {
                    0 => &["Sol düğme", "Sağ düğme", "Kaydırma tıklama", "Yukarı kaydır", "Aşağı kaydır", "İleri", "Geri", "DPI anahtarı", "DPI yukarı geçiş", "DPI aşağı geçiş"],
                    1 => &["Bir tuş seçin"],
                    2 => &["Makro"],
                    _ => &["Oynat/Duraklat", "Sonraki parça", "Önceki parça", "Ses düzeyi arttır", "Ses düzeyi azalt", "Sesi Kapat"],
                };
                let cur = opts.iter().position(|o| *o == name).unwrap_or(0);
                ac_combo(&mut child, "btn_fn", panel.width() - 48.0, opts, cur, false);
                child.add_space(10.0);
                child.label(RichText::new("Düğme ataması fareye henüz gönderilmiyor (önizleme).").font(f_reg(12.0)).color(acui::DESC));
            }
        }
        // Sol | Üst switch under the mouse
        let sw = Rect::from_center_size(base + Vec2::new(374.0, 532.0), Vec2::new(260.0, 30.0));
        for (i, l) in ["Sol", "Üst"].iter().enumerate() {
            let r = Rect::from_min_size(Pos2::new(sw.left() + i as f32 * 130.0, sw.top()), Vec2::new(130.0, 30.0));
            let resp = ui.interact(r, ui.scope_id().with(("view", i)), Sense::click());
            let on = view == i;
            ui.painter().text(r.center(), Align2::CENTER_CENTER, *l, f_reg(15.0), if on { acui::TEXT } else { acui::TEXT2 });
            ui.painter().line_segment(
                [r.left_bottom(), r.right_bottom()],
                Stroke::new(if on { 2.0 } else { 1.0 }, if on { acui::TEXT } else { Color32::from_rgb(0x55, 0x55, 0x55) }),
            );
            if resp.clicked() && !on {
                self.dset(d, "view", i);
                self.dset(d, "btn", none);
            }
        }
    }

    fn mouse_perf(&mut self, ui: &mut egui::Ui, d: Dev) {
        stripe_title(ui, "DPI");
        let stage = self.dsel(d, "dpi_stage", 1);
        ui.horizontal(|ui| {
            for (i, v) in ["400", "800", "1600", "3200"].iter().enumerate() {
                let (r, resp) = ui.allocate_exact_size(Vec2::new(150.0, 64.0), Sense::click());
                cut_rect(ui.painter(), r, 10.0, if stage == i { Color32::from_rgb(0x2A, 0x12, 0x14) } else { acui::CARD }, Stroke::new(1.0, if stage == i { acui::ROG_RED } else { acui::DIVIDER }));
                ui.painter().text(r.center() - Vec2::new(0.0, 10.0), Align2::CENTER_CENTER, format!("DPI {}", i + 1), f_reg(12.0), acui::TEXT2);
                ui.painter().text(r.center() + Vec2::new(0.0, 12.0), Align2::CENTER_CENTER, *v, f_semi(16.0), acui::TEXT);
                if resp.clicked() {
                    self.dset(d, "dpi_stage", i);
                }
                ui.add_space(10.0);
            }
        });
        ui.add_space(14.0);
        let mut poll = self.dsel(d, "poll", 3);
        card_row(ui, "Yoklama Hızı", Some("Farenin konumunu bilgisayara ne sıklıkta bildirdiği."), |ui| {
            if let Some(i) = ac_combo(ui, "poll", 200.0, &["125 Hz", "250 Hz", "500 Hz", "1000 Hz"], poll, true) {
                poll = i;
            }
        });
        self.dset(d, "poll", poll);
        let mut snap = self.dflag(d, "snap", false);
        card_row(ui, "Açı Ayarlama (Angle Snapping)", Some("Fare hareketini düz çizgilere sabitler."), |ui| {
            ac_toggle(ui, &mut snap, true);
        });
        self.dset_flag(d, "snap", snap);
        self.preview_note(ui);
    }

    fn hs_sound(&mut self, ui: &mut egui::Ui, d: Dev) {
        stripe_title(ui, "Ses Optimizasyonu");
        ui.horizontal_top(|ui| {
            let (r, _) = ui.allocate_exact_size(Vec2::new(280.0, 360.0), Sense::hover());
            let mut c = ui.new_child(egui::UiBuilder::new().max_rect(r));
            self.photo(&mut c, "hs_line|delta", r.size());
            ui.add_space(30.0);
            ui.vertical(|ui| {
                let mut pre = self.dsel(d, "preset", 3);
                ui.horizontal(|ui| {
                    if let Some(i) = ac_combo(ui, "hs_preset", 594.0, &["İletişim", "Düz", "FPS", "Oyun", "Film", "Müzik", "Yarış", "RPG", "Özelleştir"], pre, true) {
                        pre = i;
                    }
                    ui.add_space(20.0);
                    ac_button(ui, "Sıfırla", false);
                });
                self.dset(d, "preset", pre);
                ui.add_space(20.0);
                let mut st = self.dsel(d, "eq_sub", 0);
                underline_tabs(ui, &["Ekolayzer", "Optimize edildi", "Evrim Geliştir"], &mut st);
                self.dset(d, "eq_sub", st);
                egui::Frame::new().stroke(Stroke::new(1.0, acui::BORDER)).inner_margin(Margin::same(18)).show(ui, |ui| {
                    ui.set_width(724.0);
                    ui.horizontal(|ui| {
                        ac_combo(ui, "eq_def", 580.0, &["Varsayılan"], 0, false);
                        ui.add_space(20.0);
                        let mut on = false;
                        ac_toggle(ui, &mut on, false);
                    });
                    ui.add_space(14.0);
                    let (r, _) = ui.allocate_exact_size(Vec2::new(724.0, 230.0), Sense::hover());
                    let p = ui.painter();
                    for (i, g) in ["Düşük", "Orta", "Yüksek"].iter().enumerate() {
                        p.text(Pos2::new(r.left() + 120.0 + i as f32 * 240.0, r.top() + 8.0), Align2::CENTER_CENTER, *g, f_reg(13.0), acui::TEXT2);
                    }
                    for (i, f) in ["125", "250", "500", "1K", "2K", "4K", "8K", "16K"].iter().enumerate() {
                        let x = r.left() + 45.0 + i as f32 * 90.0;
                        let (y0, y1) = (r.top() + 34.0, r.top() + 204.0);
                        p.line_segment([Pos2::new(x, y0), Pos2::new(x, y1)], Stroke::new(2.0, acui::TRACK));
                        p.rect_filled(Rect::from_center_size(Pos2::new(x, (y0 + y1) / 2.0), Vec2::new(16.0, 10.0)), 0.0, acui::DISABLED);
                        p.text(Pos2::new(x, r.bottom() - 6.0), Align2::CENTER_CENTER, *f, f_reg(12.0), acui::TEXT2);
                    }
                });
            });
        });
        self.preview_note(ui);
    }

    fn hs_mic(&mut self, ui: &mut egui::Ui, d: Dev) {
        for (k, t, desc) in [("ng", "Gürültü Geçidi", "Net oyun içi iletişim için gürültüleri filtreleme"), ("pv", "Mükemmel Ses", "Net iletişim sağlamak için vokal sesi artırma")] {
            let kk: &'static str = if k == "ng" { "mic_ng" } else { "mic_pv" };
            let mut on = self.dflag(d, kk, false);
            card_row(ui, t, Some(desc), |ui| {
                ac_toggle(ui, &mut on, true);
            });
            self.dset_flag(d, kk, on);
        }
        let mut open = self.flag("hs_aec", false);
        expander_row(ui, "Yankı Engelleme ve Gürültü Azaltma", None, &mut open);
        self.flags.insert("hs_aec", open);
        self.preview_note(ui);
    }

    fn hs_settings(&mut self, ui: &mut egui::Ui, d: Dev) {
        let mut sub = self.dsel(d, "set_sub", 0);
        segmented(ui, &["Ses Düzeyi", "Gelişmiş", "Kısayol Tuşu Talimatı"], &mut sub);
        self.dset(d, "set_sub", sub);
        match sub {
            0 => {
                stripe_title(ui, "Oynat");
                card_row(ui, "Ses Düzeyi", Some("Bu aygıt yalnızca varsayılan aygıt olarak ayarlandığında sistem sesini kontrol edebilir."), |_| {});
                stripe_title(ui, "Kayıt");
                let mut l = false;
                card_row(ui, "Bu Cihazı Dinle", None, |ui| {
                    ac_toggle(ui, &mut l, false);
                });
            }
            1 => {
                card_row(ui, "Sesli Komut İstemi Dili", None, |ui| {
                    ac_combo(ui, "hs_lang", 200.0, &["Türkçe", "English"], 0, false);
                });
                let mut o = false;
                expander_row(ui, "Bağlantı Önceliği (sadece RF 2,4GHz modu)", None, &mut o);
                let mut st = false;
                card_row(ui, "Yan Ses", None, |ui| {
                    ac_toggle(ui, &mut st, false);
                });
            }
            _ => {
                ui.columns(2, |c| {
                    c[0].label(RichText::new("Düğmeler ve anahtarlar").font(f_semi(15.0)).color(acui::TEXT));
                    for t in ["① Ses kontrol tekerleği (2.4GHz)", "   Ses düzeyi arttır: Yukarı kaydır", "   Ses düzeyi azalt: Aşağı kaydır", "   Sesi Kapat/Sesi Aç: 1 kez basın", "② Fonksiyon düğmesi (2.4GHz)", "   Oynat/Duraklat: 1 kez basın", "   Sonraki parça: 2 kez basın", "   Önceki parça: 3 kez basın"] {
                        c[0].label(RichText::new(t).font(f_reg(13.0)).color(acui::TEXT2));
                    }
                    c[1].label(RichText::new("LED Göstergeleri").font(f_semi(15.0)).color(acui::TEXT));
                    for t in ["② Fonksiyon düğmesi LED'i (2.4GHz)", "   Kesintisiz (kırmızı): Kulaklık şarjı", "   Hızlı yanıp sönme (kırmızı): Pil az", "   Işık yok: Kulaklık kapalı / Tam şarjlı", "   Katı (mavi): Bir cihaza bağlanıyor", "   Hızlı yanıp sönme (mavi): Dongle aranıyor", "⑥ Mikrofon göstergesi LED'i", "   Kesintisiz (kırmızı): Mikrofon sesi kapalı"] {
                        c[1].label(RichText::new(t).font(f_reg(13.0)).color(acui::TEXT2));
                    }
                });
            }
        }
        if sub != 2 {
            self.preview_note(ui);
        }
    }

    fn mb_oled(&mut self, ui: &mut egui::Ui, d: Dev) {
        ui.horizontal(|ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ac_button(ui, "Sıfırla", false);
                ac_button(ui, "Uygula", false);
            });
        });
        let mode = self.dsel(d, "oled_mode", 0);
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(300.0);
                for (i, m) in ["Donanım izleyici", "Görüntü veya animasyon", "Özel bilgi başlığı"].iter().enumerate() {
                    let (r, resp) = ui.allocate_exact_size(Vec2::new(296.0, 46.0), Sense::click());
                    let sel = mode == i;
                    cut_rect(ui.painter(), r, 10.0, if sel { Color32::from_rgb(0x2A, 0x12, 0x14) } else { acui::CARD }, Stroke::new(1.0, if sel { acui::ROG_RED } else { Color32::TRANSPARENT }));
                    ui.painter().text(Pos2::new(r.left() + 18.0, r.center().y), Align2::LEFT_CENTER, *m, f_reg(14.0), acui::TEXT);
                    if resp.clicked() {
                        self.dset(d, "oled_mode", i);
                    }
                    ui.add_space(10.0);
                }
            });
            ui.add_space(40.0);
            ui.vertical(|ui| match mode {
                0 => {
                    acui::wrap_text(ui, "Sistem bilgilerini izlemek amacıyla aygıtınızda OLED paneli kullanmak için aşağıdaki seçenekler arasından seçim yapın. Liste öğeleri ana kartınızdaki konektörlere bağlı olarak farklılık gösterecektir.", 13.0, acui::TEXT2, 600.0);
                    ui.add_space(12.0);
                    let cats = ["Frequency", "Voltage", "Temperature", "Fan", "Water flow"];
                    let temps = ["CPU Temp.", "MB Temp.", "PCH Temp.", "T Sensor", "EXT_Sensor1", "EXT_Sensor2", "EXT_Sensor3", "W. In Temp.", "W. Out Temp.", "Node PSU"];
                    for row in 0..5 {
                        let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 76.0), Sense::hover());
                        cut_rect(ui.painter(), r, 12.0, acui::CARD, Stroke::NONE);
                        let enabled = row == 0;
                        let mut c = ui.new_child(egui::UiBuilder::new().max_rect(r.shrink2(Vec2::new(24.0, 21.0))).layout(Layout::left_to_right(Align::Center)));
                        ac_combo(&mut c, &format!("oled_cat{row}"), 218.0, if enabled { &cats } else { &["---"] }, 2, enabled);
                        c.add_space(18.0);
                        ac_combo(&mut c, &format!("oled_sen{row}"), (r.width() - 290.0).max(200.0), if enabled { &temps } else { &["---"] }, 0, enabled);
                        ui.add_space(13.0);
                    }
                }
                1 => {
                    acui::wrap_text(ui, "Özel bir animasyon yükleyin veya önceden ayarlanmış animasyonlardan birini seçin. Özel dosya 256 x 64 piksel çözünürlükte siyah ve beyaz olmalıdır. Dosya boyutu 100KB'yi aşamaz.", 13.0, acui::TEXT2, 600.0);
                    ui.add_space(12.0);
                    let _ = ui.radio(false, RichText::new("Özel Animasyon").font(f_reg(14.0)).color(acui::TEXT));
                    ui.horizontal(|ui| {
                        ac_button(ui, "Dosya Yükle", false);
                    });
                    let _ = ui.radio(true, RichText::new("Önayar animasyonu").font(f_reg(14.0)).color(acui::TEXT));
                }
                _ => {
                    label(ui, "Önceden ayarlanmış ROG logolarının yanında özel bir mesaj görüntüle", f_reg(13.0), acui::TEXT2);
                    ui.add_space(10.0);
                    label(ui, "ADIM 1. Bir görüntü seçin", f_semi(14.0), acui::TEXT);
                    ui.add_space(30.0);
                    label(ui, "ADIM 2. Metin girin (yalnızca İngilizce)", f_semi(14.0), acui::TEXT);
                    let mut t = self.texts.get("oled_text").cloned().unwrap_or_default();
                    ui.add(egui::TextEdit::multiline(&mut t).desired_width(252.0).desired_rows(4));
                    self.texts.insert("oled_text", t);
                }
            });
        });
        self.preview_note(ui);
    }

    fn mb_disk(&mut self, ui: &mut egui::Ui, s: &Snapshot) {
        card_row(ui, "Sürücü C:", Some("Doluluk oranı"), |ui| {
            label(ui, &format!("{} %", tr(s.sys.disk_c_pct, 0)), f_semi(16.0), acui::TEXT);
        });
        label(ui, "S.M.A.R.T ayrıntıları için yönetici izni gerekir; bu bölüm sonraki sürümde eklenecek.", f_reg(12.0), acui::DESC);
    }

    fn omni(&mut self, ui: &mut egui::Ui, s: &Snapshot) {
        label(ui, "Eşleştirilmiş Cihaz", f_bold(16.0), acui::TEXT);
        label(ui, "Bu alıcıya bağlı kablosuz cihazlar.", f_reg(13.0), acui::TEXT2);
        ui.add_space(14.0);
        ui.horizontal(|ui| {
            for (i, (kind, name)) in [("Klavye", Some("ROG AZOTH")), ("", None)].iter().enumerate() {
                let (r, _) = ui.allocate_exact_size(Vec2::new(248.0, 125.0), Sense::hover());
                let p = ui.painter();
                let st = Stroke::new(1.0, Color32::from_rgb(0x66, 0x66, 0x66));
                for (a, b) in [(r.left_top(), Vec2::new(14.0, 0.0)), (r.left_top(), Vec2::new(0.0, 14.0)), (r.right_bottom(), Vec2::new(-14.0, 0.0)), (r.right_bottom(), Vec2::new(0.0, -14.0))] {
                    p.line_segment([a, a + b], st);
                }
                match name {
                    Some(n) => {
                        if let Some(t) = self.assets.svg(ui.ctx(), "02_Device icon", "ac_device_keyboard", 40.0) {
                            paint_tex(ui.painter(), t, Rect::from_center_size(Pos2::new(r.left() + 44.0, r.center().y), Vec2::splat(40.0)), acui::TEXT);
                        }
                        let p = ui.painter();
                        p.text(Pos2::new(r.left() + 82.0, r.center().y - 12.0), Align2::LEFT_CENTER, *kind, f_reg(13.0), acui::TEXT2);
                        p.text(Pos2::new(r.left() + 82.0, r.center().y + 12.0), Align2::LEFT_CENTER, *n, f_semi(14.0), acui::TEXT);
                        let live = s.keyboard.map_or(false, |b| b.live);
                        p.circle_filled(Pos2::new(r.right() - 20.0, r.top() + 20.0), 4.0, if live { Color32::from_rgb(0x4C, 0xC8, 0x78) } else { acui::DISABLED });
                    }
                    None => {
                        ui.painter().text(r.center(), Align2::CENTER_CENTER, "Aygıt Yok", f_reg(14.0), acui::TEXT2);
                    }
                }
                let _ = i;
                ui.add_space(16.0);
            }
        });
        ui.add_space(14.0);
        ac_button(ui, "Sıfırlama ve Eşleştirme", false);
        ui.add_space(6.0);
        label(ui, "Eşleştirme işlemleri güvenlik nedeniyle GearHub'da kapalıdır.", f_reg(12.0), acui::DESC);
    }
}

fn gear_link(ui: &mut egui::Ui) {
    ui.add_space(80.0);
    ui.vertical_centered(|ui| {
        label(ui, "⬢", f_reg(80.0), acui::TEXT);
        ui.add_space(10.0);
        label(ui, "Bu cihaz artık Gear Link aracılığıyla cihaz yapılandırmasını desteklemektedir.", f_bold(16.0), acui::TEXT);
        label(ui, "Gear Link kurulum gerektirmeden sorunsuz bir aygıt yapılandırması sunar.", f_reg(14.0), acui::TEXT2);
        ui.add_space(16.0);
        if ac_button(ui, "Gear Link", true) {
            let _ = worker::hidden("cmd", &["/c", "start", "", "https://gearlink.asus.com/"]);
        }
    });
}

fn firmware_tab(ui: &mut egui::Ui) {
    ui.add_space(40.0);
    card_row(ui, "Aygıt Yazılımı Güncellemesi", Some("GearHub aygıt yazılımı (firmware) yüklemez; cihazı bozma riskine karşı bu işlem bilerek kapalıdır. ASUS'un bağımsız güncelleme aracını veya Gear Link'i kullanın."), |ui| {
        ac_button(ui, "Güncelle", false);
    });
}

/// AC's offline overlay: dims the page, red warning triangle + message.
fn offline_overlay(ui: &mut egui::Ui, top: Pos2, msg: &str) {
    let r = Rect::from_min_max(Pos2::new(ui.max_rect().left(), top.y + 100.0), Pos2::new(ui.max_rect().right(), ui.min_rect().bottom().max(top.y + 560.0)));
    let p = ui.painter();
    p.rect_filled(r, 0.0, Color32::from_black_alpha(215));
    let c = Pos2::new(r.center().x, r.top() + 130.0);
    let tri = vec![c + Vec2::new(0.0, -44.0), c + Vec2::new(48.0, 38.0), c + Vec2::new(-48.0, 38.0)];
    p.add(Shape::convex_polygon(tri, Color32::TRANSPARENT, Stroke::new(4.0, Color32::from_rgb(0xFF, 0x1F, 0x5A))));
    p.text(c + Vec2::new(0.0, 8.0), Align2::CENTER_CENTER, "!", f_bold(40.0), Color32::from_rgb(0xFF, 0x1F, 0x5A));
    let g = p.layout(msg.to_owned(), f_semi(15.0), Color32::WHITE, 640.0);
    p.galley(Pos2::new(c.x - g.size().x / 2.0, c.y + 70.0), g, Color32::WHITE);
    // swallow clicks on the dimmed area
    let _ = ui.interact(r, ui.scope_id().with("offline_block"), Sense::click());
}

/// Outlined 75% keyboard like AC's "Tuşlar" tab.
fn draw_keyboard_75(p: &egui::Painter, r: Rect) {
    let rows: [&[f32]; 6] = [
        &[1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0],
        &[1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 2.0, 1.0],
        &[1.5, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.5, 1.0],
        &[1.75, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 2.25, 1.0],
        &[2.25, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.75, 1.0, 1.0],
        &[1.25, 1.25, 1.25, 6.25, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0],
    ];
    let u = r.width() / 16.0;
    let kh = r.height() / 6.0;
    let st = Stroke::new(1.0, acui::BORDER);
    for (ri, row) in rows.iter().enumerate() {
        let mut x = r.left();
        for w in row.iter() {
            let kr = Rect::from_min_size(Pos2::new(x, r.top() + ri as f32 * kh), Vec2::new(u * w, kh)).shrink(2.5);
            p.rect_stroke(kr, 3.0, st, egui::StrokeKind::Inside);
            x += u * w;
        }
    }
}
