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
                if let Some((t, size)) = acui::device_view_file("6770", "logo_btn_p").and_then(|p| self.assets.svg_file_mask(ui.ctx(), &p, 48.0)) {
                    let k = 48.0 / size.x.max(size.y);
                    let (r, _) = ui.allocate_exact_size(size * k, Sense::hover());
                    paint_tex(ui.painter(), t, r, Color32::WHITE);
                    ui.add_space(14.0);
                }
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
                if !self.kb_req {
                    self.kb_req = true;
                    let _ = self.cmd.send(Cmd::Keyboard(crate::worker::KbOp::Read));
                }
                self.dev_header(ui, "ROG AZOTH", true, Some("Default Profile"));
                tab_strip(ui, &["Tuşlar", "Aydınlatma", "Kontrol Düğmesi", "OLED", "Güç", "Gear Link", "Performans", "Aygıt Yazılımı Güncellemesi"], &mut tab, false);
                match tab {
                    0 => self.kb_keys(ui, s),
                    1 => self.kb_lighting(ui, s),
                    2 => self.kb_knob(ui),
                    3 => self.kb_oled(ui, s),
                    4 => self.kb_power(ui, s),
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
                    _ => self.firmware_tab(ui, &[("ROG AZOTH", fwcheck::Part::Keyboard), ("ROG OMNI RECEIVER", fwcheck::Part::Omni)], &fwcheck::KEYBOARD),
                }
                if !s.keyboard.map_or(false, |b| b.live) && !(s.kb_cfg.is_some() && s.kb_err.is_empty()) && tab != 5 && tab != 7 {
                    offline_overlay(ui, top, "Cihaz ayarlarını değiştirmeden önce, cihazınızın aktif olduğundan ve RF 2,4 GHz moduna ayarlandığından emin olun.\n\n1. Klavyeyi uyandırmak için bir tuşa basın.\n2. ROG Omni Alıcı'nın takılı olduğundan emin olun.");
                }
            }
            Dev::Mouse => {
                if !self.mouse_req {
                    self.mouse_req = true;
                    let _ = self.cmd.send(Cmd::Mouse(crate::worker::MouseOp::Read));
                }
                self.mouse_header(ui);
                tab_strip_accent(ui, &["Düğmeler", "Performans", "Aydınlatma", "Ölçümleme", "Güç", "Aygıt Yazılımı Güncellemesi"], &mut tab, false, acui::DEVICE_TEAL);
                match tab {
                    0 => self.mouse_buttons(ui),
                    1 => self.mouse_perf(ui, d, s),
                    2 => self.mouse_lighting(ui, s),
                    3 => self.mouse_calib(ui, d),
                    4 => self.mouse_power(ui, d, s.mouse.as_ref()),
                    _ => self.firmware_tab(ui, &[("ROG GLADIUS III WIRELESS AIMPOINT", fwcheck::Part::Mouse), ("2,4 GHz alıcısı", fwcheck::Part::MouseReceiver)], &fwcheck::MOUSE),
                }
                if !s.mouse.map_or(false, |b| b.live) && !(s.mouse_cfg.is_some() && s.mouse_err.is_empty()) && tab != 5 {
                    offline_overlay(ui, top, "Aygıt ayarlarınızı değiştirmeden önce farenizin açıldığından ve RF 2.4GHz moduna getirildiğinden emin olun.");
                }
            }
            Dev::Headset => {
                if !self.hs_req {
                    self.hs_req = true;
                    let _ = self.cmd.send(Cmd::Headset(crate::worker::HeadsetOp::Read));
                }
                self.dev_header(ui, "ROG DELTA II", true, Some("Default Profile"));
                tab_strip(ui, &["Ses", "Mikrofon", "Ayarlar", "Aydınlatma", "Güç", "Gear Link", "Aygıt Yazılımı Güncellemesi"], &mut tab, false);
                match tab {
                    0 => self.hs_sound(ui, d),
                    1 => self.hs_mic(ui, d),
                    2 => self.hs_settings(ui, d),
                    3 => self.hs_lighting(ui, s),
                    4 => self.hs_power(ui, s),
                    5 => gear_link(ui),
                    _ => self.firmware_tab(ui, &[("ROG DELTA II", fwcheck::Part::Headset)], &fwcheck::HEADSET),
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
                    if let Some((t, size)) = acui::device_view_file("6770", "logo_btn_p").and_then(|p| self.assets.svg_file_mask(ui.ctx(), &p, 48.0)) {
                        let k = 48.0 / size.x.max(size.y);
                        let (r, _) = ui.allocate_exact_size(size * k, Sense::hover());
                        paint_tex(ui.painter(), t, r, Color32::WHITE);
                        ui.add_space(14.0);
                    }
                    ui.label(RichText::new("ROG OMNI RECEIVER").font(f_rog(24.0)).color(acui::TEXT));
                });
                ui.add_space(10.0);
                tab_strip_accent(ui, &["Alıcı", "Aygıt Yazılımı Güncellemesi"], &mut tab, false, acui::DEVICE_TEAL);
                if tab == 0 {
                    self.omni(ui, s);
                } else {
                    self.firmware_tab(ui, &[("ROG OMNI RECEIVER", fwcheck::Part::Omni)], &fwcheck::KEYBOARD);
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
            // ROG eye (AC header), drawn white from the AC logo button shape
            if let Some((t, size)) = acui::device_view_file("6770", "logo_btn_p").and_then(|p| self.assets.svg_file_mask(ui.ctx(), &p, 48.0)) {
                let k = 48.0 / size.x.max(size.y);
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
                let live = self.shared.snap.lock().unwrap().mouse_cfg.as_ref().map(|m| m.profile as usize);
                let pf = live.unwrap_or(0);
                if let Some(i) = ac_combo(ui, "mouse_profile", 300.0, &["Profile 1", "Profile 2", "Profile 3", "Profile 4", "Profile 5"], pf, live.is_some()) {
                    if i != pf {
                        let _ = self.cmd.send(Cmd::Mouse(crate::worker::MouseOp::Profile(i as u8)));
                    }
                }
            });
        });
        ui.add_space(10.0);
    }

    // ================================================================ round 2: AC-exact tabs

    /// Right-aligned page buttons. "Sıfırla" resets this device's page state.
    fn top_buttons(&mut self, ui: &mut egui::Ui, d: Dev, labels: &[&str]) {
        let w = ui.available_width();
        let (r, _) = ui.allocate_exact_size(Vec2::new(w, 40.0), Sense::hover());
        let mut c = ui.new_child(egui::UiBuilder::new().max_rect(r).layout(Layout::right_to_left(Align::Center)));
        let mut reset = false;
        for l in labels.iter().rev() {
            let enabled = *l == "Sıfırla";
            if ac_button(&mut c, l, enabled) && enabled {
                reset = true;
            }
            c.add_space(10.0);
        }
        if reset {
            self.reset_device(d);
        }
        ui.add_space(14.0);
    }

    fn reset_device(&mut self, d: Dev) {
        let prefix = format!("{d:?}:");
        let tab = self.tabs.get(&d).copied();
        self.sel.retain(|k, _| !k.starts_with(&prefix) || k.ends_with(":view"));
        self.flags.retain(|k, _| !k.starts_with(&prefix));
        if let Some(t) = tab {
            self.tabs.insert(d, t);
        }
    }

    fn view_svg(&mut self, ui: &egui::Ui, key: &str, prefix: &str, px: f32) -> Option<(egui::TextureId, Vec2)> {
        let ctx = ui.ctx().clone();
        acui::device_view_file(key, prefix).and_then(|p| self.assets.svg_file(&ctx, &p, px))
    }

    fn view_bmp(&mut self, ui: &egui::Ui, key: &str, prefix: &str, max_w: u32, gray: bool) -> Option<(egui::TextureId, Vec2)> {
        let ctx = ui.ctx().clone();
        acui::device_view_file(key, prefix).and_then(|p| self.assets.bitmap_file(&ctx, &p, max_w, gray))
    }

    // ---------------------------------------------------------------- keyboard

    fn kb_keys(&mut self, ui: &mut egui::Ui, s: &Snapshot) {
        use crate::worker::KbOp;
        self.top_buttons(ui, Dev::Keyboard, &["Sıfırla"]);
        let w = ui.available_width();
        let (area, _) = ui.allocate_exact_size(Vec2::new(w, 450.0), Sense::hover());
        let kb_w = (w - 470.0).clamp(420.0, 600.0);
        red_badge(ui.painter(), area.min + Vec2::new(10.0, 10.0), "?");
        let kb_rect = Rect::from_min_size(area.min + Vec2::new(0.0, 26.0), Vec2::new(kb_w, kb_w * 0.383));
        match self.view_svg(ui, "6789", "layout81_oled_english_uk", kb_w) {
            Some((t, s)) => paint_fit(ui.painter(), t, s, kb_rect, Color32::WHITE),
            None => draw_keyboard_75(ui.painter(), kb_rect),
        }
        let panel = Rect::from_min_size(Pos2::new(area.right() - 422.0, area.top()), Vec2::new(422.0, 417.0));
        message_panel(ui.painter(), panel, "");
        let mut c = ui.new_child(egui::UiBuilder::new().max_rect(panel.shrink2(Vec2::new(24.0, 22.0))));
        c.spacing_mut().item_spacing.y = 8.0;
        label(&mut c, "Tuş ataması", f_semi(16.0), acui::TEXT);
        let names: Vec<String> = KB_KEYS.iter().map(|k| k.1.to_string()).collect();
        let refs: Vec<&str> = names.iter().map(String::as_str).collect();
        let src_i = self.dsel(Dev::Keyboard, "key_src", 0).min(KB_KEYS.len() - 1);
        label(&mut c, "Tuş", f_reg(13.0), acui::TEXT2);
        if let Some(i) = ac_combo(&mut c, "kb_src", 360.0, &refs, src_i, true) {
            self.dset(Dev::Keyboard, "key_src", i);
        }
        let src = KB_KEYS[src_i].0;
        let state = crate::config::devstate();
        let cur: u16 = state.get(&format!("kb_bind_{src:02X}")).and_then(|v| u16::from_str_radix(v, 16).ok()).unwrap_or(src as u16);
        let targets: Vec<(u16, String)> = KB_KEYS.iter().map(|k| (k.0 as u16, k.1.to_string())).chain(KB_MEDIA.iter().map(|m| (m.0, m.1.to_string()))).collect();
        let tnames: Vec<&str> = targets.iter().map(|t| t.1.as_str()).collect();
        let cur_i = targets.iter().position(|t| t.0 == cur).unwrap_or(0);
        label(&mut c, "Atanacak işlev", f_reg(13.0), acui::TEXT2);
        let live = s.kb_cfg.is_some() && s.kb_err.is_empty();
        if let Some(i) = ac_combo(&mut c, "kb_dst", 360.0, &tnames, cur_i, live) {
            if i != cur_i {
                let _ = self.cmd.send(Cmd::Keyboard(KbOp::KeyBind(src, targets[i].0)));
            }
        }
        c.add_space(4.0);
        if c.add_enabled(live && cur != src as u16, egui::Button::new(RichText::new("Varsayılana döndür").font(f_reg(13.0)))).clicked() {
            let _ = self.cmd.send(Cmd::Keyboard(KbOp::KeyBind(src, src as u16)));
        }
        // list of keys remapped by GearHub (the keyboard cannot report them)
        let remapped: Vec<(u8, u16)> = state
            .iter()
            .filter_map(|(k, v)| Some((u8::from_str_radix(k.strip_prefix("kb_bind_")?, 16).ok()?, u16::from_str_radix(v, 16).ok()?)))
            .collect();
        c.add_space(6.0);
        if remapped.is_empty() {
            label(&mut c, "Yeniden atanmış tuş yok.", f_reg(12.0), acui::DESC);
        } else {
            label(&mut c, "Yeniden atanmış tuşlar:", f_reg(12.0), acui::DESC);
            for (k, v) in remapped.iter().take(6) {
                let kn = KB_KEYS.iter().find(|x| x.0 == *k).map_or(format!("0x{k:02X}"), |x| x.1.to_string());
                let vn = targets.iter().find(|x| x.0 == *v).map_or(format!("0x{v:04X}"), |x| x.1.clone());
                label(&mut c, &format!("  {kn}  →  {vn}"), f_reg(12.5), acui::TEXT2);
            }
        }
        if !s.kb_err.is_empty() {
            label(&mut c, &s.kb_err, f_semi(12.0), Color32::from_rgb(0xFF, 0x1F, 0x5A));
        }
        let y = kb_rect.bottom() + 70.0;
        stripes_at(ui.painter(), Pos2::new(area.left(), y - 5.0), acui::ROG_RED);
        ui.painter().text(Pos2::new(area.left() + 38.0, y + 1.0), Align2::LEFT_CENTER, "Oyun modu tercihi:", f_semi(15.0), acui::TEXT);
        let mut c = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(Pos2::new(area.left() + 30.0, y + 26.0), Vec2::new(400.0, 110.0))));
        c.spacing_mut().item_spacing.y = 22.0;
        let mut a = self.flag("kb_alttab", false);
        ac_check(&mut c, "Alt + Tab devre dışı bırak", &mut a, false);
        self.flags.insert("kb_alttab", a);
        let mut f4 = self.flag("kb_altf4", false);
        ac_check(&mut c, "Alt + F4 devre dışı bırak", &mut f4, false);
        self.flags.insert("kb_altf4", f4);
        ui.label(RichText::new("Tuş atamaları klavyeye anında uygulanır ve kaydedilir. Oyun modu tercihleri henüz önizleme.").font(f_reg(12.0)).color(acui::DESC));
    }

    fn kb_knob(&mut self, ui: &mut egui::Ui) {
        let d = Dev::Keyboard;
        self.top_buttons(ui, d, &["Sıfırla"]);
        let w = ui.available_width();
        let (area, _) = ui.allocate_exact_size(Vec2::new(w, 460.0), Sense::hover());
        let x0 = area.left() + 72.0;
        stripes_at(ui.painter(), Pos2::new(x0, area.top() + 2.0), acui::ROG_RED);
        let t = ui.painter().text(Pos2::new(x0 + 44.0, area.top() + 8.0), Align2::LEFT_CENTER, "Kontrol Düğmesi İşlev Döner Listesi", f_semi(15.0), acui::TEXT);
        red_badge(ui.painter(), Pos2::new(t.right() + 22.0, t.center().y), "?");
        let items = ["Sistem Birimi", "Medya Parçası", "Klavye Parlaklık Ayarı", "OLED Parlaklık Ayarı", "Anahtar Aydınlatma Etkisi", "Özelleştir"];
        let none = usize::MAX;
        let sel = self.dsel(d, "knob", none);
        for (i, it) in items.iter().enumerate() {
            let r = Rect::from_min_size(Pos2::new(x0, area.top() + 30.0 + i as f32 * 52.0), Vec2::new(420.0, 36.0));
            if list_card(ui, r, it, sel == i, i == 3).clicked() {
                self.dset(d, "knob", i);
            }
            if i == 5 {
                let c = Pos2::new(r.right() - 30.0, r.center().y);
                ui.painter().circle_stroke(c, 7.0, Stroke::new(1.4, acui::TEXT));
                ui.painter().line_segment([c + Vec2::new(-5.0, -5.0), c + Vec2::new(5.0, 5.0)], Stroke::new(1.4, acui::TEXT));
            }
        }
        let panel = Rect::from_min_size(Pos2::new(x0 + 590.0, area.top() + 28.0), Vec2::new((area.right() - x0 - 590.0).min(492.0), 418.0));
        if sel == none {
            message_panel(ui.painter(), panel, "Ayarlamak veya ayrıntılı bilgileri görmek için bir işlev seçin.");
        } else {
            message_panel(ui.painter(), panel, "");
            ui.painter().text(panel.left_top() + Vec2::new(28.0, 34.0), Align2::LEFT_CENTER, items[sel.min(5)], f_semi(17.0), acui::TEXT);
            let g = ui.painter().layout("Bu işlev, kontrol düğmesi döner listesinde yer alır. Atama klavyeye henüz gönderilmiyor (önizleme).".into(), f_reg(13.0), acui::DESC, panel.width() - 56.0);
            ui.painter().galley(panel.left_top() + Vec2::new(28.0, 64.0), g, acui::DESC);
        }
    }

    fn kb_oled(&mut self, ui: &mut egui::Ui, s: &Snapshot) {
        use crate::worker::KbOp;
        let d = Dev::Keyboard;
        let live = s.kb_cfg.is_some() && s.kb_err.is_empty();
        let st = crate::config::devstate();
        // mirror the keyboard: animation from `21 00`, on/brightness from what GearHub last sent
        if let Some(a) = s.kb_cfg.as_ref().and_then(|c| c.oled_animation) {
            self.dset(d, "oled_preset", a as usize);
        }
        if let Some(v) = st.get("kb_oled_on") {
            self.dset_flag(d, "oled_on", v == "1");
        }
        self.top_buttons(ui, d, &["Sıfırla"]);
        let w = ui.available_width();
        let (area, _) = ui.allocate_exact_size(Vec2::new(w, 440.0), Sense::hover());
        let lx = area.left() + 50.0;
        // ON toggle + info + sliders icon
        let mut on = self.dflag(d, "oled_on", true);
        let mut c = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(Pos2::new(lx, area.top()), Vec2::new(60.0, 26.0))));
        if ac_toggle(&mut c, &mut on, live) {
            let _ = self.cmd.send(Cmd::Keyboard(KbOp::OledOn(on)));
        }
        self.dset_flag(d, "oled_on", on);
        // OLED brightness (firmware steps of 25 %)
        let bv: usize = st.get("kb_oled_bright").and_then(|v| v.parse::<usize>().ok()).map_or(4, |v| (v / 25).min(4));
        let mut c = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(Pos2::new(lx, area.top() + 222.0), Vec2::new(290.0, 70.0))));
        label(&mut c, "OLED parlaklığı", f_reg(13.0), acui::TEXT2);
        if let Some(i) = dot_slider(&mut c, "oled_bright", &["0", "25", "50", "75", "100"], bv, 290.0, None, true) {
            if live {
                let _ = self.cmd.send(Cmd::Keyboard(KbOp::OledBrightness((i * 25) as u8)));
            }
        }
        red_badge(ui.painter(), Pos2::new(lx + 76.0, area.top() + 11.0), "i");
        let sc = Pos2::new(lx + 278.0, area.top() + 11.0);
        for (k, kx) in [(-6.0f32, 3.0f32), (0.0, -3.0), (6.0, 2.0)] {
            ui.painter().line_segment([sc + Vec2::new(-9.0, k), sc + Vec2::new(9.0, k)], Stroke::new(1.2, acui::TEXT));
            ui.painter().circle_filled(sc + Vec2::new(kx, k), 2.2, acui::TEXT);
        }
        let modes = ["Görüntü veya animasyon", "Özel bilgi başlığı", "Müzik Modu", "Sistem Bilgisi"];
        let mode = self.dsel(d, "oled_mode", 0);
        for (i, m) in modes.iter().enumerate() {
            let r = Rect::from_min_size(Pos2::new(lx, area.top() + 40.0 + i as f32 * 42.0), Vec2::new(290.0, 36.0));
            if list_card(ui, r, m, mode == i, false).clicked() {
                self.dset(d, "oled_mode", i);
            }
        }
        let rx = lx + 340.0;
        let right = Rect::from_min_max(Pos2::new(rx, area.top()), area.max);
        let mut c = ui.new_child(egui::UiBuilder::new().max_rect(right));
        match mode {
            0 => {
                let custom = self.dflag(d, "oled_custom", false);
                if ac_radio(&mut c, "Önayar animasyonu", !custom, false, true) {
                    self.dset_flag(d, "oled_custom", false);
                }
                c.add_space(12.0);
                let presets = ["rog_ani_6", "rog_ani_1", "firework", "rog_ani_4", "heartbeat", "rog_ani_8"];
                let ps = self.dsel(d, "oled_preset", 0);
                let (grid, _) = c.allocate_exact_size(Vec2::new(3.0 * 192.0, 2.0 * 74.0), Sense::hover());
                for (i, pre) in presets.iter().enumerate() {
                    let r = Rect::from_min_size(grid.min + Vec2::new(20.0 + (i % 3) as f32 * 192.0, (i / 3) as f32 * 74.0), Vec2::new(168.0, 52.0));
                    let resp = c.interact(r, c.scope_id().with(("oledp", i)), Sense::click());
                    c.painter().rect_filled(r, 3.0, Color32::BLACK);
                    if let Some((t, s)) = self.view_bmp(&c, "6789", pre, 256, true) {
                        paint_fit(c.painter(), t, s, r.shrink(3.0), Color32::WHITE);
                    }
                    let sel = ps == i && !custom;
                    c.painter().rect_stroke(r, 3.0, Stroke::new(if sel { 2.0 } else { 1.0 }, if sel { Color32::from_rgb(0xE0, 0x1E, 0x4A) } else { Color32::from_rgb(0x88, 0x88, 0x88) }), egui::StrokeKind::Inside);
                    if resp.clicked() {
                        self.dset(d, "oled_preset", i);
                        self.dset_flag(d, "oled_custom", false);
                        if live {
                            let _ = self.cmd.send(Cmd::Keyboard(KbOp::OledAnimation(i as u8)));
                        }
                    }
                }
                c.add_space(30.0);
                // custom images are an upload into the keyboard's flash: deliberately not supported
                let _ = ac_radio(&mut c, "Özel görüntü/animasyon (Bu resim/animasyon, tüm profillerle otomatik olarak eşitlenecektir.)", custom, false, false);
                c.add_space(10.0);
                c.horizontal(|ui| {
                    ui.add_space(30.0);
                    ui.vertical(|ui| {
                        label(ui, "Yükleme Animasyonu", f_semi(13.0), acui::DISABLED);
                        label(ui, "Desteklenen biçimler: JPEG, PNG, GIF, BMP", f_reg(11.5), acui::DISABLED);
                        ui.add_space(10.0);
                        ac_button(ui, "Dosya Yükle", false);
                    });
                });
            }
            1 => {
                label(&mut c, "Özel bilgi başlığı", f_semi(15.0), acui::TEXT);
                c.add_space(8.0);
                let mut t = self.texts.get("kb_oled_text").cloned().unwrap_or_default();
                c.add(egui::TextEdit::multiline(&mut t).desired_width(320.0).desired_rows(3).hint_text("Metin girin (yalnızca İngilizce)"));
                self.texts.insert("kb_oled_text", t);
            }
            2 => label(&mut c, "Müzik Modu", f_semi(15.0), acui::TEXT),
            _ => {
                label(&mut c, "Sistem Bilgisi", f_semi(15.0), acui::TEXT);
                c.add_space(10.0);
                if c.add_enabled(live, egui::Button::new(RichText::new("Klavye saatini şimdi eşitle").font(f_reg(13.0)))).clicked() {
                    let _ = self.cmd.send(Cmd::Keyboard(KbOp::OledTime));
                }
            }
        }
        let note = if live {
            "OLED açma/kapama, parlaklık, önayar animasyonları ve saat klavyeye anında uygulanır. Özel görüntü, bilgi başlığı ve müzik modu klavye belleğine dosya yüklediği için kapalı."
        } else {
            "Klavye ayarları okunuyor..."
        };
        ui.label(RichText::new(note).font(f_reg(12.0)).color(acui::DESC));
    }

    // ---------------------------------------------------------------- mouse (teal web-view style)

    /// Performans tab. Values come from the mouse (`12 xx` reads) and every
    /// control writes through the worker (setters verified on hardware).
    fn mouse_perf(&mut self, ui: &mut egui::Ui, d: Dev, s: &Snapshot) {
        use crate::worker::MouseOp;
        self.top_buttons(ui, d, &["Sıfırla"]);
        if !s.mouse_err.is_empty() {
            ui.label(RichText::new(&s.mouse_err).font(f_semi(13.0)).color(Color32::from_rgb(0xFF, 0x1F, 0x5A)));
        }
        let live = s.mouse_cfg.clone();
        let w = ui.available_width();
        let (area, _) = ui.allocate_exact_size(Vec2::new(w, 330.0), Sense::hover());
        let p = ui.painter().clone();
        p.text(area.min + Vec2::new(0.0, 10.0), Align2::LEFT_CENTER, "Hassaslık", f_semi(15.0), acui::TEXT);
        let defaults = [400u32, 800, 1600, 3200];
        let dpis = live.as_ref().map_or(defaults, |m| m.dpi);
        let stage = live.as_ref().map_or(2, |m| (m.dpi_stage.clamp(1, 4) - 1) as usize);
        let dots = live.as_ref().map_or(
            [Color32::RED, Color32::from_rgb(0xB0, 0x20, 0xE0), Color32::from_rgb(0x30, 0x60, 0xFF), Color32::from_rgb(0x30, 0xE0, 0x30)],
            |m| m.dpi_colors.map(|c| Color32::from_rgb(c.r, c.g, c.b)),
        );
        let mut send: Option<MouseOp> = None;
        for i in 0..4 {
            let x = area.left() + 12.0 + i as f32 * 93.0;
            let sel = stage == i;
            let red = Color32::from_rgb(0xE0, 0x1E, 0x4A);
            p.text(Pos2::new(x + 32.0, area.top() + 40.0), Align2::CENTER_CENTER, format!("DPI {}", i + 1), f_semi(12.0), if sel { red } else { acui::TEXT });
            let r = Rect::from_min_size(Pos2::new(x, area.top() + 52.0), Vec2::new(64.0, 78.0));
            let resp = ui.interact(r, ui.scope_id().with(("dpicard", i)), Sense::click());
            p.rect_filled(r, 0.0, Color32::from_rgb(0x0C, 0x0C, 0x0C));
            p.rect_stroke(r, 0.0, Stroke::new(1.0, if sel { red } else if resp.hovered() { Color32::WHITE } else { Color32::from_rgb(0x99, 0x99, 0x99) }), egui::StrokeKind::Inside);
            if sel {
                p.circle_stroke(Pos2::new(r.center().x, r.top() + 17.0), 7.5, Stroke::new(1.3, Color32::WHITE));
            }
            p.circle_filled(Pos2::new(r.center().x, r.top() + 17.0), 6.0, dots[i]);
            p.text(Pos2::new(r.center().x, r.top() + 44.0), Align2::CENTER_CENTER, dpis[i].to_string(), f_reg(15.0), acui::TEXT);
            if resp.clicked() && !sel {
                send = Some(MouseOp::Stage(i as u8 + 1));
            }
        }
        // DPI value + slider (writes when released)
        let drag_key = "Mouse:dpi_drag";
        let cur = self.sel.get(drag_key).map_or(dpis[stage], |v| *v as u32);
        let sx = area.left() + 410.0;
        p.text(Pos2::new(sx, area.top() + 72.0), Align2::LEFT_CENTER, "DPI", f_semi(15.0), acui::TEXT);
        let vb = Rect::from_min_size(Pos2::new(sx + 34.0, area.top() + 60.0), Vec2::new(76.0, 24.0));
        p.rect_stroke(vb, 0.0, Stroke::new(1.0, Color32::from_rgb(0x66, 0x66, 0x66)), egui::StrokeKind::Inside);
        p.text(vb.center(), Align2::CENTER_CENTER, cur.to_string(), f_reg(14.0), acui::TEXT2);
        let s0 = vb.right() + 12.0;
        let s1 = area.right() - 4.0;
        let ty = area.top() + 76.0;
        p.text(Pos2::new(s0, area.top() + 54.0), Align2::LEFT_CENTER, "100", f_reg(14.0), acui::TEXT2);
        p.text(Pos2::new(s1, area.top() + 54.0), Align2::RIGHT_CENTER, "36000", f_reg(14.0), acui::TEXT2);
        p.line_segment([Pos2::new(s0, ty), Pos2::new(s1, ty)], Stroke::new(4.0, Color32::from_rgb(0x55, 0x55, 0x55)));
        let frac = (cur as f32 - 100.0) / 35900.0;
        let tx = s0 + (s1 - s0) * frac;
        p.line_segment([Pos2::new(s0, ty), Pos2::new(tx, ty)], Stroke::new(4.0, Color32::from_rgb(0x2E, 0x8B, 0xFF)));
        p.add(Shape::convex_polygon(vec![Pos2::new(tx - 5.0, ty - 2.0), Pos2::new(tx, ty - 7.0), Pos2::new(tx + 5.0, ty - 2.0), Pos2::new(tx + 5.0, ty + 8.0), Pos2::new(tx - 5.0, ty + 8.0)], Color32::from_rgb(0xDD, 0xDD, 0xDD), Stroke::NONE));
        let sr = Rect::from_min_max(Pos2::new(s0, ty - 12.0), Pos2::new(s1, ty + 12.0));
        let sresp = ui.interact(sr, ui.scope_id().with("dpislider"), Sense::click_and_drag());
        if sresp.dragged() || sresp.clicked() || sresp.drag_stopped() {
            if let Some(pos) = sresp.interact_pointer_pos() {
                let f = ((pos.x - s0) / (s1 - s0)).clamp(0.0, 1.0);
                let v = (((100.0 + f * 35900.0) / 50.0).round() as u32 * 50).clamp(100, 36000);
                self.sel.insert(drag_key, v as usize);
            }
        }
        if sresp.drag_stopped() || sresp.clicked() {
            if let Some(v) = self.sel.remove(drag_key) {
                if v as u32 != dpis[stage] {
                    send = Some(MouseOp::Dpi(stage as u8 + 1, v as u32));
                }
            }
        }
        let mut notif = self.dflag(d, "dpi_notif", true);
        let mut c = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(area.min + Vec2::new(12.0, 142.0), Vec2::new(400.0, 28.0))));
        ac_check(&mut c, "DPI değişiklik bildirimini göster", &mut notif, true);
        self.dset_flag(d, "dpi_notif", notif);
        // polling / angle snapping / angle tuning
        let cw = w / 3.0;
        let y2 = area.top() + 196.0;
        p.text(Pos2::new(area.left(), y2), Align2::LEFT_CENTER, "Sorgulama hızı", f_semi(15.0), acui::TEXT);
        let mut c = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(Pos2::new(area.left(), y2 + 20.0), Vec2::new(cw - 60.0, 90.0))));
        let hz_list = [125u16, 250, 500, 1000];
        let poll = live.as_ref().and_then(|m| hz_list.iter().position(|h| *h == m.polling_hz)).unwrap_or(3);
        if let Some(i) = dot_slider(&mut c, "poll", &["125", "250", "500", "1000"], poll, cw - 60.0, Some("Hz"), false) {
            send = Some(MouseOp::Polling(hz_list[i]));
        }
        let ax = area.left() + cw;
        p.text(Pos2::new(ax, y2), Align2::LEFT_CENTER, "Açı Kapama", f_semi(15.0), acui::TEXT);
        let mut snap = live.as_ref().is_some_and(|m| m.angle_snap);
        let mut c = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(Pos2::new(ax + 126.0, y2 - 11.0), Vec2::new(60.0, 24.0))));
        if ac_toggle(&mut c, &mut snap, live.is_some()) {
            send = Some(MouseOp::AngleSnap(snap));
        }
        let zy = y2 + 72.0;
        let z0 = ax + 90.0;
        let pts: Vec<Pos2> = [(0.0, 0.0), (40.0, -4.0), (70.0, 4.0), (100.0, -12.0), (130.0, 10.0), (170.0, -8.0)].iter().map(|(x, y)| Pos2::new(z0 + x, zy + if snap { 0.0 } else { *y })).collect();
        gradient_line(&p, Pos2::new(z0 - 20.0, zy), Pos2::new(z0 + 190.0, zy), 18.0, Color32::from_rgba_unmultiplied(90, 20, 40, 0), Color32::from_rgba_unmultiplied(120, 20, 50, 120));
        p.add(Shape::line(pts, Stroke::new(2.0, Color32::from_rgb(0xDD, 0xDD, 0xDD))));
        p.text(Pos2::new(z0 - 4.0, zy - 2.0), Align2::RIGHT_CENTER, "➤", f_reg(14.0), Color32::WHITE);
        p.text(Pos2::new(z0 + 186.0, zy - 2.0), Align2::LEFT_CENTER, "➤", f_reg(14.0), Color32::from_rgb(0xFF, 0x2A, 0x5A));
        let bx = area.left() + 2.0 * cw;
        p.text(Pos2::new(bx, y2), Align2::LEFT_CENTER, "Açı ayarlama", f_semi(15.0), acui::TEXT);
        if let Some((t, sz)) = self.view_svg(ui, "6770", "angle", 18.0) {
            paint_fit(ui.painter(), t, sz, Rect::from_center_size(Pos2::new(area.right() - 24.0, y2 + 34.0), Vec2::splat(18.0)), Color32::WHITE);
        }
        let mut c = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(Pos2::new(bx, y2 + 20.0), Vec2::new(cw - 10.0, 90.0))));
        let ang = self.dsel(d, "angle", 3);
        if let Some(i) = dot_slider(&mut c, "angle", &["-20", "-10", "-5", "0", "5", "10", "20"], ang, cw - 10.0, Some(" "), false) {
            self.dset(d, "angle", i);
        }
        if let Some(op) = send {
            let _ = self.cmd.send(Cmd::Mouse(op));
        }
        ui.add_space(6.0);
        let note = if live.is_some() {
            "DPI, kademe, sorgulama hızı ve açı kapama fareye anında uygulanır. Açı ayarlama henüz önizleme."
        } else {
            "Fare ayarları okunuyor..."
        };
        ui.label(RichText::new(note).font(f_reg(12.0)).color(acui::DESC));
    }

    fn mouse_calib(&mut self, ui: &mut egui::Ui, d: Dev) {
        let w = ui.available_width();
        let (area, _) = ui.allocate_exact_size(Vec2::new(w, 600.0), Sense::hover());
        let p = ui.painter().clone();
        let t = p.text(area.min + Vec2::new(0.0, 16.0), Align2::LEFT_CENTER, "Yüzey Kalibrasyonu", f_bold(19.0), acui::TEXT);
        red_badge(&p, Pos2::new(t.right() + 32.0, t.center().y), "i");
        let manual = self.dflag(d, "calib_manual", false);
        let mut c = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(area.min + Vec2::new(0.0, 46.0), Vec2::new(400.0, 30.0))));
        if ac_radio(&mut c, "Önceden belirlenmiş yüzeyler", !manual, true, true) {
            self.dset_flag(d, "calib_manual", false);
        }
        p.text(area.min + Vec2::new(32.0, 92.0), Align2::LEFT_CENTER, "Fare pedi", f_reg(14.0), acui::TEXT2);
        let pads = [
            "general_surface_n", "rog_strix_edge_n", "rog_sheath_gundam_LTD_n", "balteus_n", "balteus_qi_n", "rog_sheath_n",
            "rog_strix_edge_COD_n", "rog_sheath_BLK_LTD_n", "rog_scabbard_n", "rog_scabbard_II_n", "rog_whetstone_n", "rog_sheath_PNK_LTD_n",
            "rog_scabbard_II_EVA_n", "rog_sheath_electro_punk_n", "rog_hone_ace_aimlab_n", "moonstone_ace_L_b", "moonstone_ace_L_w", "fabric_n",
            "glass_n", "metal_n", "plastic_n", "wood_n",
        ];
        let grid = Rect::from_min_size(area.min + Vec2::new(32.0, 108.0), Vec2::new(640.0, 250.0));
        let ps = self.dsel(d, "pad", 0);
        let mut gc = ui.new_child(egui::UiBuilder::new().max_rect(grid));
        egui::ScrollArea::vertical().id_salt("pads").max_height(250.0).show(&mut gc, |ui| {
            let (g, _) = ui.allocate_exact_size(Vec2::new(630.0, (pads.len().div_ceil(6)) as f32 * 122.0), Sense::hover());
            for (i, pad) in pads.iter().enumerate() {
                let r = Rect::from_min_size(g.min + Vec2::new((i % 6) as f32 * 105.0, (i / 6) as f32 * 122.0), Vec2::new(96.0, 110.0));
                let resp = ui.interact(r, ui.scope_id().with(("pad", i)), Sense::click());
                if let Some((t, s)) = self.view_bmp(ui, "6770", pad, 200, false) {
                    paint_fit(ui.painter(), t, s, r.shrink(4.0), if manual { Color32::from_gray(90) } else { Color32::WHITE });
                }
                if ps == i && !manual {
                    ui.painter().rect_stroke(r, 0.0, Stroke::new(2.0, acui::DEVICE_TEAL), egui::StrokeKind::Inside);
                }
                if resp.clicked() && !manual {
                    self.dset(d, "pad", i);
                }
            }
        });
        // divider + lift-off distance
        let dx = area.left() + 700.0;
        p.line_segment([Pos2::new(dx, area.top() + 100.0), Pos2::new(dx, area.top() + 380.0)], Stroke::new(3.0, Color32::from_rgb(0x88, 0x88, 0x88)));
        let rx = dx + 85.0;
        p.text(Pos2::new(rx, area.top() + 112.0), Align2::LEFT_CENTER, "Kaldırma Yüksekliği", f_semi(15.0), acui::TEXT);
        let base_y = area.top() + 222.0;
        p.line_segment([Pos2::new(rx + 76.0, base_y), Pos2::new(rx + 276.0, base_y)], Stroke::new(3.0, Color32::from_rgb(0x88, 0x88, 0x88)));
        let live_lod = self.shared.snap.lock().unwrap().mouse_cfg.as_ref().map(|m| m.lift_off.min(1) as usize);
        let lod = live_lod.unwrap_or_else(|| self.dsel(d, "lod", 0));
        let lift = if lod == 0 { 4.0 } else { 14.0 };
        let mouse = Rect::from_min_size(Pos2::new(rx + 108.0, base_y - 52.0 - lift), Vec2::new(170.0, 48.0));
        p.rect_filled(mouse, egui::CornerRadius { nw: 30, ne: 22, sw: 4, se: 8 }, Color32::from_rgb(0x5A, 0x5A, 0x5A));
        p.line_segment([Pos2::new(mouse.left() + 8.0, mouse.bottom()), Pos2::new(mouse.right() - 8.0, mouse.bottom())], Stroke::new(3.0, Color32::from_rgb(0xA0, 0x10, 0x30)));
        let mut c = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(Pos2::new(rx, area.top() + 250.0), Vec2::new(340.0, 70.0))));
        if let Some(i) = dot_slider(&mut c, "lod", &["Düşük", "Yüksek"], lod, 340.0, None, true) {
            if live_lod.is_some() {
                let _ = self.cmd.send(Cmd::Mouse(crate::worker::MouseOp::LiftOff(i as u8)));
            } else {
                self.dset(d, "lod", i);
            }
        }
        // manual calibration
        let my = area.top() + 400.0;
        let mut c = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(Pos2::new(area.left(), my), Vec2::new(400.0, 30.0))));
        if ac_radio(&mut c, "Manuel Kalibrasyon", manual, true, true) {
            self.dset_flag(d, "calib_manual", true);
        }
        let tc = if manual { acui::TEXT2 } else { Color32::from_rgb(0x66, 0x66, 0x66) };
        p.text(Pos2::new(area.left() + 32.0, my + 52.0), Align2::LEFT_CENTER, "Farenizi kalibre etmek için \"Başlat\" düğmesine tıklayın ve imleç hareket etmeye başlayana kadar farenizi gösterildiği şekilde hareket ettirin.", f_reg(13.5), tc);
        // AC `.manual .schematic`: 10up.svg, 251x130
        let ir = Rect::from_min_size(Pos2::new(area.left() + 32.0, my + 74.0), Vec2::new(200.0, 104.0));
        if let Some((t, s)) = self.view_svg(ui, "6770", "10up", 251.0) {
            paint_fit(ui.painter(), t, s, ir, if manual { Color32::WHITE } else { Color32::from_gray(110) });
        }
        let mut c = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(Pos2::new(area.left() + 250.0, my + 112.0), Vec2::new(140.0, 34.0))));
        ac_button(&mut c, "Başlat", false);
    }

    fn mouse_power(&mut self, ui: &mut egui::Ui, d: Dev, b: Option<&Battery>) {
        let w = ui.available_width();
        let (area, _) = ui.allocate_exact_size(Vec2::new(w, 640.0), Sense::hover());
        let p = ui.painter().clone();
        if let Some((t, s)) = self.view_svg(ui, "6770", "power_illus", 620.0) {
            let r = Rect::from_min_max(Pos2::new(area.left() + 520.0, area.top() + 60.0), Pos2::new(area.right(), area.top() + 520.0));
            paint_fit(&p, t, s, r, Color32::from_rgb(0x70, 0x80, 0x86));
        }
        p.text(area.min + Vec2::new(0.0, 10.0), Align2::LEFT_CENTER, "Kablosuz Güç Tasarrufu Seçenekleri:", f_bold(19.0), acui::TEXT);
        let lx = area.left() + 24.0;
        p.text(Pos2::new(lx, area.top() + 60.0), Align2::LEFT_CENTER, "Pil yüzdesi", f_semi(14.0), acui::TEXT);
        let mut c = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(Pos2::new(lx, area.top() + 88.0), Vec2::new(300.0, 44.0))));
        ac_battery(&mut c, b.map(|b| b.pct), b.is_some_and(|b| b.charging), 5);
        p.text(Pos2::new(lx, area.top() + 160.0), Align2::LEFT_CENTER, "Pil bildirimi", f_semi(14.0), acui::TEXT);
        let ib = Rect::from_min_size(Pos2::new(lx, area.top() + 192.0), Vec2::new(50.0, 50.0));
        p.rect_stroke(ib, 0.0, Stroke::new(1.0, Color32::from_rgb(0x99, 0x99, 0x99)), egui::StrokeKind::Inside);
        if let Some((t, s)) = self.view_svg(ui, "6770", "battery_notif_n", 40.0) {
            paint_fit(ui.painter(), t, s, ib.shrink(6.0), Color32::WHITE);
        }
        let g = p.layout("Düşük pil bildirim başlıklarını etkinleştirmek ve görev çubuğu bildirim alanında pil bilgilerini göstermek için soldaki simgeye tıklayın.".into(), f_reg(14.0), acui::TEXT2, 300.0);
        p.galley(Pos2::new(lx + 70.0, area.top() + 186.0), g, acui::TEXT2);
        p.text(Pos2::new(lx, area.top() + 296.0), Align2::LEFT_CENTER, "Pil Yüzdesine Ulaşıldığında Aydınlatma Uyarısı:", f_semi(14.0), acui::TEXT);
        let live_energy = self.shared.snap.lock().unwrap().mouse_cfg.as_ref().and_then(|m| m.energy);
        const LOWBAT: [u8; 6] = [0, 10, 20, 30, 40, 50];
        const OFF: [u8; 6] = [0, 1, 2, 3, 4, 0xFF];
        let mut c = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(Pos2::new(lx, area.top() + 316.0), Vec2::new(370.0, 70.0))));
        let wv = live_energy.and_then(|e| LOWBAT.iter().position(|x| *x == e.1)).unwrap_or(2);
        if let Some(i) = dot_slider(&mut c, "warn", &["Asla", "10%", "20%", "30%", "40%", "50%"], wv, 370.0, None, true) {
            if let Some((off, _)) = live_energy {
                let _ = self.cmd.send(Cmd::Mouse(crate::worker::MouseOp::Energy(off, LOWBAT[i])));
            }
        }
        p.text(Pos2::new(lx, area.top() + 446.0), Align2::LEFT_CENTER, "Uyku Modundan Önce Boşta Kalma Süresi:", f_semi(14.0), acui::TEXT);
        let mut c = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(Pos2::new(lx, area.top() + 466.0), Vec2::new(370.0, 90.0))));
        let sv = live_energy.and_then(|e| OFF.iter().position(|x| *x == e.0)).unwrap_or(2);
        if let Some(i) = dot_slider(&mut c, "sleep", &["1", "2", "3", "5", "10", "Asla"], sv, 370.0, Some("Dakika"), true) {
            if let Some((_, low)) = live_energy {
                let _ = self.cmd.send(Cmd::Mouse(crate::worker::MouseOp::Energy(OFF[i], low)));
            }
        }
        let _ = d;
        ui.label(RichText::new(if live_energy.is_some() { "Uyku süresi ve pil uyarısı fareye anında uygulanır." } else { "Fare ayarları okunuyor..." }).font(f_reg(12.0)).color(acui::DESC));
    }

    // ---------------------------------------------------------------- keyboard / headset power (red AC style)

    fn power(&mut self, ui: &mut egui::Ui, d: Dev, b: Option<&Battery>, sleep: &[&str], sleep_def: usize) {
        stripe_title(ui, "Kablosuz Güç Tasarrufu Seçenekleri:");
        ui.add_space(14.0);
        ui.horizontal(|ui| {
            ui.add_space(34.0);
            let bars = if d == Dev::Headset { 8 } else { 5 };
            let (r, _) = ui.allocate_exact_size(Vec2::new(44.0, 30.0), Sense::hover());
            let body = Rect::from_min_size(r.min + Vec2::new(0.0, 4.0), Vec2::new(38.0, 22.0));
            let p = ui.painter();
            p.rect_stroke(body, 2.0, Stroke::new(2.0, acui::TEXT), egui::StrokeKind::Inside);
            p.rect_filled(Rect::from_min_size(Pos2::new(body.right(), body.center().y - 4.0), Vec2::new(3.0, 8.0)), 0.0, acui::TEXT);
            let lit = b.map_or(0, |b| ((b.pct as f32 / 100.0) * bars as f32).ceil() as usize).min(bars);
            let inner = body.shrink(4.0);
            let bw = inner.width() / bars as f32;
            for i in 0..lit {
                p.rect_filled(Rect::from_min_size(Pos2::new(inner.left() + i as f32 * bw, inner.top()), Vec2::new(bw - 1.5, inner.height())), 0.0, acui::TEXT);
            }
            ui.add_space(8.0);
            ui.label(RichText::new(b.map_or("—".into(), |b| format!("{}%", b.pct))).font(f_bold(20.0)).color(acui::TEXT));
        });
        ui.add_space(26.0);
        let mut open_notif = false;
        card_row(ui, "Pil bildirimi", Some("Düşük pil bildirim afişlerini etkinleştirmek ve görev çubuğu bildirim alanında pil bilgilerini göstermek için düğmeye tıklayın."), |ui| {
            open_notif = ac_button(ui, "Şimdi Aç", true);
        });
        if open_notif {
            let name = match d { Dev::Keyboard => "ROG AZOTH", Dev::Headset => "ROG DELTA II", _ => "ROG GLADIUS III" };
            let pct = b.map_or("—".to_string(), |b| format!("%{}", b.pct));
            worker::notify(&format!("{name}: {pct}"), "Pil bildirimleri açık: %20 ve %10'da uyarı gösterilir.");
        }
        let mut w = self.dsel(d, "warn", 1);
        let chevron = d == Dev::Headset;
        card_row(ui, "Pil Yüzdesine Ulaşıldığında Aydınlatma Uyarısı:", None, |ui| {
            if chevron {
                chevron_down(ui);
                ui.add_space(20.0);
            }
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
                chevron_down(ui);
                ui.add_space(30.0);
                ac_toggle(ui, &mut ps, true);
            });
            self.dset_flag(d, "powersave", ps);
        }
        match d {
            Dev::Headset => {
                ui.label(RichText::new("Uyku süresi ve pil uyarısı kulaklığa anında uygulanır.").font(f_reg(12.0)).color(acui::DESC));
            }
            Dev::Keyboard => {
                ui.label(RichText::new("Uyku süresi, pil uyarısı ve güç tasarrufu modu klavyeye anında uygulanır.").font(f_reg(12.0)).color(acui::DESC));
            }
            _ => self.preview_note(ui),
        }
    }

    // ---------------------------------------------------------------- headset

    fn hs_sound(&mut self, ui: &mut egui::Ui, d: Dev) {
        use crate::worker::HeadsetOp;
        let audio = self.shared.snap.lock().unwrap().hs_cfg.as_ref().and_then(|c| c.audio);
        let live = audio.is_some();
        stripe_title(ui, "Ses Optimizasyonu");
        let w = ui.available_width();
        let (area, _) = ui.allocate_exact_size(Vec2::new(w, 500.0), Sense::hover());
        let img = Rect::from_min_size(area.min + Vec2::new(0.0, 80.0), Vec2::new(300.0, 380.0));
        let mut c = ui.new_child(egui::UiBuilder::new().max_rect(img));
        self.photo(&mut c, "hs_line|delta", img.size());
        let x = area.left() + 360.0;
        // working copy of the 8 visible bands (headset bands 2..9)
        let mut g: [u8; 8] = match self.texts.get("hs_eq_edit").map(|t| t.split(',').filter_map(|v| v.parse().ok()).collect::<Vec<u8>>()) {
            Some(v) if v.len() == 8 => [v[0], v[1], v[2], v[3], v[4], v[5], v[6], v[7]],
            _ => audio.map_or([50; 8], |a| [a.eq[2], a.eq[3], a.eq[4], a.eq[5], a.eq[6], a.eq[7], a.eq[8], a.eq[9]]),
        };
        let send_eq = |me: &mut Self, g: [u8; 8]| {
            let mut full = [50u8; 10];
            if let Some(a) = audio {
                full[0] = a.eq[0];
                full[1] = a.eq[1];
            }
            full[2..].copy_from_slice(&g);
            let _ = me.cmd.send(Cmd::Headset(HeadsetOp::Eq(full)));
        };
        let mut c = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(Pos2::new(x, area.top()), Vec2::new(760.0, 40.0))).layout(Layout::left_to_right(Align::Center)));
        let pre = self.dsel(d, "preset", 3);
        if let Some(i) = ac_combo(&mut c, "hs_preset", 595.0, &["İletişim", "Düz", "FPS", "Oyun", "Film", "Müzik", "Yarış", "RPG", "Özelleştir"], pre, live) {
            self.dset(d, "preset", i);
            let (on, pg) = HS_PROFILES[i.min(HS_PROFILES.len() - 1)];
            g = pg;
            if on {
                send_eq(self, g);
            } else {
                let _ = self.cmd.send(Cmd::Headset(HeadsetOp::EqOn(false)));
            }
        }
        c.add_space(20.0);
        if ac_button(&mut c, "Sıfırla", live) {
            self.dset(d, "preset", 1);
            g = [50; 8];
            send_eq(self, g);
            let _ = self.cmd.send(Cmd::Headset(HeadsetOp::EqOn(false)));
        }
        let mut c = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(Pos2::new(x, area.top() + 62.0), Vec2::new(420.0, 40.0))));
        let mut st = self.dsel(d, "eq_sub", 0);
        underline_tabs(&mut c, &["Ekolayzer", "Optimize edildi", "Evrim Geliştir"], &mut st);
        self.dset(d, "eq_sub", st);
        let p = ui.painter().clone();
        p.line_segment([Pos2::new(x, area.top() + 100.0), Pos2::new(x + 408.0, area.top() + 100.0)], Stroke::new(1.0, Color32::from_rgb(0x55, 0x55, 0x55)));
        let bx = Rect::from_min_size(Pos2::new(x, area.top() + 124.0), Vec2::new(760.0, 358.0));
        p.rect_stroke(bx, 4.0, Stroke::new(1.0, Color32::from_rgb(0xE0, 0xE0, 0xE0)), egui::StrokeKind::Inside);
        let mut c = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(bx.min + Vec2::new(50.0, 32.0), Vec2::new(660.0, 34.0))).layout(Layout::left_to_right(Align::Center)));
        let eq_names = ["Klasik", "Varsayılan", "Hip hop", "Caz", "Metal", "Rock", "Tekno", "Vokal", "Özelleştir"];
        let cur_eq = HS_EQ_PRESETS.iter().position(|q| *q == g).unwrap_or(8);
        if let Some(i) = ac_combo(&mut c, "eq_def", 580.0, &eq_names, cur_eq, live) {
            if i < HS_EQ_PRESETS.len() {
                g = HS_EQ_PRESETS[i];
                send_eq(self, g);
            }
        }
        c.add_space(26.0);
        let mut on = audio.map_or(false, |a| a.eq_on);
        if ac_toggle(&mut c, &mut on, live) {
            let _ = self.cmd.send(Cmd::Headset(HeadsetOp::EqOn(on)));
        }
        let bands = ["125", "250", "500", "1K", "2K", "4K", "8K", "16K"];
        let bx0 = bx.left() + 65.0;
        let pitch = 90.0;
        for (gi, (gname, from, to)) in [("Düşük", 0usize, 1usize), ("Orta", 2, 4), ("Yüksek", 5, 7)].iter().enumerate() {
            let cx = (bx0 + *from as f32 * pitch + bx0 + *to as f32 * pitch) / 2.0;
            p.text(Pos2::new(cx, bx.top() + 100.0), Align2::CENTER_CENTER, *gname, f_semi(13.0), acui::TEXT);
            if gi < 2 {
                let sx = bx0 + (*to as f32 + 0.5) * pitch;
                let mut yy = bx.top() + 88.0;
                while yy < bx.top() + 112.0 {
                    p.line_segment([Pos2::new(sx, yy), Pos2::new(sx, yy + 2.0)], Stroke::new(1.0, acui::TEXT2));
                    yy += 4.0;
                }
            }
        }
        let (y0, y1) = (bx.top() + 130.0, bx.top() + 300.0);
        p.line_segment([Pos2::new(bx0, (y0 + y1) / 2.0), Pos2::new(bx0 + 7.0 * pitch, (y0 + y1) / 2.0)], Stroke::new(1.0, Color32::from_rgb(0x66, 0x66, 0x66)));
        let mut released = false;
        let mut editing = false;
        for (i, f) in bands.iter().enumerate() {
            let cx = bx0 + i as f32 * pitch;
            let track = Rect::from_min_max(Pos2::new(cx - 16.0, y0 - 8.0), Pos2::new(cx + 16.0, y1 + 8.0));
            let resp = ui.interact(track, ui.scope_id().with(("hs_eq", i)), if live { Sense::click_and_drag() } else { Sense::hover() });
            if let Some(pos) = resp.interact_pointer_pos() {
                if resp.dragged() || resp.clicked() {
                    let t = ((y1 - pos.y) / (y1 - y0)).clamp(0.0, 1.0);
                    g[i] = ((t * 100.0 / 2.0).round() * 2.0) as u8;
                    editing = true;
                }
            }
            if resp.drag_stopped() || resp.clicked() {
                released = true;
            }
            let on_col = if on && live { acui::ROG_RED } else { Color32::from_rgb(0x44, 0x44, 0x44) };
            p.line_segment([Pos2::new(cx, y0), Pos2::new(cx, y1)], Stroke::new(4.0, Color32::from_rgb(0x44, 0x44, 0x44)));
            let ty = y1 - (g[i] as f32 / 100.0) * (y1 - y0);
            p.line_segment([Pos2::new(cx, (y0 + y1) / 2.0), Pos2::new(cx, ty)], Stroke::new(4.0, on_col));
            let th = Rect::from_center_size(Pos2::new(cx, ty), Vec2::new(18.0, 12.0));
            p.rect_filled(th, 1.0, if resp.hovered() || resp.dragged() { Color32::from_rgb(0x8A, 0x8A, 0x8A) } else { Color32::from_rgb(0x5A, 0x5A, 0x5A) });
            for k in [-2.0, 0.0, 2.0] {
                p.line_segment([Pos2::new(th.left() + 4.0, th.center().y + k), Pos2::new(th.right() - 4.0, th.center().y + k)], Stroke::new(0.8, Color32::from_rgb(0x99, 0x99, 0x99)));
            }
            if resp.hovered() || resp.dragged() {
                p.text(Pos2::new(cx, ty - 16.0), Align2::CENTER_CENTER, format!("{}", g[i] as i32 / 2 - 25), f_reg(11.0), acui::TEXT);
            }
            p.text(Pos2::new(cx, bx.bottom() - 38.0), Align2::CENTER_CENTER, *f, f_semi(13.0), acui::TEXT);
        }
        if released {
            self.dset(d, "preset", 8);
            send_eq(self, g);
        }
        // keep the edited curve on screen until the headset reports it back
        let matches = audio.map_or(true, |a| a.eq[2..] == g[..]);
        if editing || released || !matches {
            self.texts.insert("hs_eq_edit", g.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(","));
        } else {
            self.texts.remove("hs_eq_edit");
        }
        let note = if live {
            "Ekolayzer kulaklığın kendi donanımında çalışır ve anında uygulanır. Bas güçlendirme, kompresör ve sanal surround AC ses sürücüsü efektleridir; GearHub'da yoktur."
        } else {
            "Kulaklık ayarları okunuyor... (kulaklığın açık olduğundan emin olun)"
        };
        ui.label(RichText::new(note).font(f_reg(12.0)).color(acui::DESC));
    }

    fn hs_mic(&mut self, ui: &mut egui::Ui, d: Dev) {
        use crate::worker::HeadsetOp;
        let audio = self.shared.snap.lock().unwrap().hs_cfg.as_ref().and_then(|c| c.audio);
        let live = audio.is_some();
        use crate::micfx::MicOp;
        self.top_buttons(ui, d, &["Sıfırla"]);
        // Noise Gate / Perfect Voice live in the Fortemedia APO (micfx.rs), not the headset
        if !self.mic_req {
            self.mic_req = true;
            let _ = self.cmd.send(Cmd::MicFx(MicOp::Read));
        }
        let (mic, mic_err) = {
            let s = self.shared.snap.lock().unwrap();
            (s.mic, s.mic_err.clone())
        };
        let released = !ui.input(|i| i.pointer.primary_down());
        for (key, t, desc) in [("mic_ng", "Gürültü Geçidi", "Net oyun içi iletişim için gürültüleri filtreleme"), ("mic_pv", "Mükemmel Ses", "Net iletişim sağlamak için vokal sesi artırma")] {
            let ng = key == "mic_ng";
            let (mut on, level) = mic.map_or((false, 0), |m| if ng { (m.noise_gate, m.noise_gate_level) } else { (m.perfect_voice, m.perfect_voice_level) });
            // while dragging, show the local value; write it to the APO on release
            let mut v = self.texts.get(key).and_then(|s| s.parse::<f32>().ok()).unwrap_or(level as f32 / 100.0);
            let (mut toggled, mut moved) = (false, false);
            card_row(ui, t, Some(desc), |ui| {
                toggled = ac_toggle(ui, &mut on, mic.is_some());
                ui.add_space(18.0);
                moved = red_slider(ui, key, &mut v, 200.0, mic.is_some() && on);
                label(ui, &format!("{}", (v * 100.0).round() as u8), f_reg(13.0), acui::TEXT2);
            });
            if toggled {
                let _ = self.cmd.send(Cmd::MicFx(if ng { MicOp::NoiseGate(on) } else { MicOp::PerfectVoice(on) }));
            }
            if moved {
                self.texts.insert(key, v.to_string());
            }
            if released && self.texts.contains_key(key) {
                self.texts.remove(key);
                let lv = (v * 100.0).round() as u8;
                if lv != level {
                    let _ = self.cmd.send(Cmd::MicFx(if ng { MicOp::NoiseGateLevel(lv) } else { MicOp::PerfectVoiceLevel(lv) }));
                }
            }
        }
        if !mic_err.is_empty() {
            ui.label(RichText::new(&mic_err).font(f_reg(12.0)).color(Color32::from_rgb(0xFF, 0x5A, 0x5A)));
        }
        let mut nr = audio.map_or(false, |a| a.nr_on);
        let lvl = audio.map_or(1, |a| a.nr as usize).min(2);
        let mut toggled = false;
        let mut new_lvl = None;
        card_row(ui, "Yankı Engelleme ve Gürültü Azaltma", Some("Kulaklığın kendi mikrofon gürültü azaltması"), |ui| {
            if let Some(i) = ac_combo(ui, "hs_nr_lvl", 160.0, &["Düşük", "Orta", "Yüksek"], lvl, live && nr) {
                new_lvl = Some(i);
            }
            ui.add_space(30.0);
            toggled = ac_toggle(ui, &mut nr, live);
        });
        if toggled || new_lvl.is_some() {
            let _ = self.cmd.send(Cmd::Headset(HeadsetOp::NoiseReduction(nr, new_lvl.unwrap_or(lvl) as u8)));
        }
        let note = if live {
            "Gürültü azaltma kulaklığa anında uygulanır. Gürültü Geçidi ve Mükemmel Ses, Windows ses motorundaki Fortemedia işlemcisinde çalışır; GearHub onları Fortemedia servisi üzerinden ayarlar."
        } else {
            "Kulaklık ayarları okunuyor... (kulaklığın açık olduğundan emin olun)"
        };
        ui.label(RichText::new(note).font(f_reg(12.0)).color(acui::DESC));
    }

    fn hs_settings(&mut self, ui: &mut egui::Ui, d: Dev) {
        let mut sub = self.dsel(d, "set_sub", 0);
        segmented(ui, &["Ses Düzeyi", "Gelişmiş", "Kısayol Tuşu Talimatı"], &mut sub);
        self.dset(d, "set_sub", sub);
        if sub != 0 {
            return self.hs_settings_other(ui, d, sub);
        }
        let w = ui.available_width();
        let (r, _) = ui.allocate_exact_size(Vec2::new(w, 30.0), Sense::hover());
        stripes_at(ui.painter(), Pos2::new(r.left(), r.center().y - 5.75), acui::ROG_RED);
        ui.painter().text(Pos2::new(r.left() + 38.0, r.center().y), Align2::LEFT_CENTER, "Oynat", f_reg(15.0), acui::TEXT);
        ui.painter().text(Pos2::new(r.right(), r.center().y), Align2::RIGHT_CENTER, "Varsayılan Oynatma Aygıtı", f_reg(15.0), acui::TEXT);
        ui.add_space(10.0);
        let mut vol = self.texts.get("hs_vol").and_then(|v| v.parse().ok()).unwrap_or(0.32f32);
        card_row(ui, "Ses Düzeyi", Some("Bu aygıt yalnızca varsayılan aygıt olarak ayarlandığında sistem sesini kontrol edebilir."), |ui| {
            red_slider(ui, "hs_vol", &mut vol, 238.0, true);
            ui.add_space(14.0);
            label(ui, "\u{E995}", f_icon(18.0), acui::TEXT);
        });
        self.texts.insert("hs_vol", vol.to_string());
        for (k, t, desc) in [("e1", "Kanal karıştırıcı gösterge tablosu", None), ("e2", "Kanal Ses Düzeyi", Some("Sistemdeki her kanalın ses seviyesini gösterir.")), ("e3", "Biçimlendir", None)] {
            let kk: &'static str = match k { "e1" => "hs_e1", "e2" => "hs_e2", _ => "hs_e3" };
            let mut o = self.flag(kk, false);
            expander_row(ui, t, desc, &mut o);
            self.flags.insert(kk, o);
        }
        ui.add_space(24.0);
        let (r, _) = ui.allocate_exact_size(Vec2::new(w, 30.0), Sense::hover());
        stripes_at(ui.painter(), Pos2::new(r.left(), r.center().y - 5.75), acui::ROG_RED);
        ui.painter().text(Pos2::new(r.left() + 38.0, r.center().y), Align2::LEFT_CENTER, "Kayıt", f_reg(15.0), acui::TEXT);
        let mut c = ui.new_child(egui::UiBuilder::new().max_rect(r).layout(Layout::right_to_left(Align::Center)));
        ac_button(&mut c, "Varsayılan olarak ayarla", false);
        ui.add_space(10.0);
        let mut mic = self.texts.get("hs_mic").and_then(|v| v.parse().ok()).unwrap_or(1.0f32);
        card_row(ui, "Ses Düzeyi", Some("Bu aygıt yalnızca varsayılan aygıt olarak ayarlandığında sistem sesini kontrol edebilir."), |ui| {
            red_slider(ui, "hs_mic", &mut mic, 238.0, true);
            ui.add_space(14.0);
            label(ui, "\u{E720}", f_icon(18.0), acui::TEXT);
        });
        self.texts.insert("hs_mic", mic.to_string());
        let mut listen = self.dflag(d, "listen", false);
        card_row(ui, "Bu Cihazı Dinle", None, |ui| {
            ac_toggle(ui, &mut listen, true);
        });
        self.dset_flag(d, "listen", listen);
        self.preview_note(ui);
    }

    /// Effect grid on the left, effect options panel on the right.
    fn fx_with_panel(&mut self, ui: &mut egui::Ui, d: Dev, fx: &[(&str, &str)], enabled: bool, color_opts: bool) {
        stripe_title(ui, "Temel Efektler");
        let sel = self.dsel(d, "fx", 0).min(fx.len() - 1);
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width((ui.available_width() - 410.0).clamp(600.0, 640.0));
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
        if d != Dev::Mouse && d != Dev::Headset && d != Dev::Keyboard {
            self.preview_note(ui);
        }
    }

    /// Keyboard lighting (AZOTH): the 10 AC effects map 1:1 to firmware ids 0..9.
    fn kb_lighting(&mut self, ui: &mut egui::Ui, s: &Snapshot) {
        use crate::control::{keyboard::Speed, Rgb};
        let d = Dev::Keyboard;
        const COLS: [(u8, u8, u8); 7] = [(255, 0, 255), (0, 0, 255), (0, 255, 255), (0, 255, 0), (255, 255, 0), (255, 128, 0), (255, 0, 0)];
        if !s.kb_err.is_empty() {
            ui.label(RichText::new(&s.kb_err).font(f_semi(13.0)).color(Color32::from_rgb(0xFF, 0x1F, 0x5A)));
        }
        if let Some(c) = &s.kb_cfg {
            let k = self.dkey(d, "fx");
            if !self.sel.contains_key(k) && (c.state.effect as usize) < KB_FX.len() {
                self.dset(d, "fx", c.state.effect as usize);
            }
        }
        let state = |me: &mut Self| (me.dsel(d, "fx", 4), me.dsel(d, "color", 6), me.dsel(d, "bright", 2), me.dsel(d, "speed", 1), me.dflag(d, "light_on", true));
        let before = state(self);
        self.lighting(ui, d, KB_FX, true);
        let after = state(self);
        if before != after && s.kb_cfg.is_some() {
            let (fx, ci, br, sp, on) = after;
            let uses_color = matches!(KB_FX[fx.min(KB_FX.len() - 1)].1, "static" | "breathing" | "recative" | "ripple" | "starrynight" | "rain");
            let (r, g, b) = if uses_color { COLS[ci.min(6)] } else { (0, 0, 0) };
            let speed = [Speed::Slow, Speed::Normal, Speed::Fast][sp.min(2)];
            let bright = if on { (br.min(4) * 25) as u8 } else { 0 };
            let _ = self.cmd.send(Cmd::Keyboard(crate::worker::KbOp::Effect(fx.min(9) as u8, speed, bright, Rgb::new(r, g, b))));
        }
        ui.label(RichText::new(if s.kb_cfg.is_some() { "Aydınlatma değişiklikleri klavyeye anında uygulanır ve kaydedilir." } else { "Klavye ayarları okunuyor..." }).font(f_reg(12.0)).color(acui::DESC));
    }

    /// Keyboard Güç tab with the live sleep timer (`51 38`, verified).
    fn kb_power(&mut self, ui: &mut egui::Ui, s: &Snapshot) {
        let d = Dev::Keyboard;
        const IDS: [u8; 6] = [0, 1, 2, 3, 4, 0xFF];
        if !s.kb_err.is_empty() {
            ui.label(RichText::new(&s.kb_err).font(f_semi(13.0)).color(Color32::from_rgb(0xFF, 0x1F, 0x5A)));
        }
        if let Some(c) = &s.kb_cfg {
            if let Some(i) = IDS.iter().position(|x| *x == c.power.1) {
                self.dset(d, "sleep", i);
            }
        }
        const WARN: [u8; 5] = [10, 20, 30, 40, 50];
        if let Some(c) = &s.kb_cfg {
            if let Some(i) = WARN.iter().position(|x| *x == c.low_battery) {
                self.dset(d, "warn", i);
            }
            self.dset_flag(d, "powersave", c.power_saving);
        }
        let before = (self.dsel(d, "sleep", 2), self.dsel(d, "warn", 1), self.dflag(d, "powersave", false));
        self.power(ui, d, s.keyboard.as_ref(), &["1 Dakika", "2 Dakika", "3 Dakika", "5 Dakika", "10 Dakika", "Asla"], 2);
        let after = (self.dsel(d, "sleep", 2), self.dsel(d, "warn", 1), self.dflag(d, "powersave", false));
        if s.kb_cfg.is_some() {
            use crate::worker::KbOp;
            if before.0 != after.0 {
                let _ = self.cmd.send(Cmd::Keyboard(KbOp::Sleep(IDS[after.0.min(5)])));
            }
            if before.1 != after.1 {
                let _ = self.cmd.send(Cmd::Keyboard(KbOp::LowBattery(WARN[after.1.min(4)])));
            }
            if before.2 != after.2 {
                let _ = self.cmd.send(Cmd::Keyboard(KbOp::PowerSaving(after.2)));
            }
        }
    }

    /// Headset lighting (DELTA II): on/off + effect/colour/brightness written live.
    fn hs_lighting(&mut self, ui: &mut egui::Ui, s: &Snapshot) {
        use crate::control::Rgb;
        use crate::worker::HeadsetOp;
        let d = Dev::Headset;
        // HS_FX order -> firmware mode (255 = Aura Sync, not sent)
        const MODES: [u8; 6] = [1, 2, 3, 4, 5, 255];
        const COLS: [(u8, u8, u8); 7] = [(255, 0, 255), (0, 0, 255), (0, 255, 255), (0, 255, 0), (255, 255, 0), (255, 128, 0), (255, 0, 0)];
        if !s.hs_err.is_empty() {
            ui.label(RichText::new(&s.hs_err).font(f_semi(13.0)).color(Color32::from_rgb(0xFF, 0x1F, 0x5A)));
        }
        if let Some(c) = &s.hs_cfg {
            let l = c.lighting;
            let k = self.dkey(d, "fx");
            if !self.sel.contains_key(k) {
                if let Some(i) = MODES.iter().position(|m| *m == l.mode) {
                    self.dset(d, "fx", i);
                } else {
                    self.dset(d, "fx", 4);
                }
                self.dset(d, "bright", ((l.brightness as usize + 12) / 25).min(4));
                if let Some(ci) = COLS.iter().position(|c| *c == (l.rgb.r, l.rgb.g, l.rgb.b)) {
                    self.dset(d, "color", ci);
                }
            }
            // the on/off switch always mirrors the headset
            self.dset_flag(d, "light_on", l.on);
        }
        let state = |me: &mut Self| (me.dsel(d, "fx", 4), me.dsel(d, "color", 6), me.dsel(d, "bright", 2), me.dflag(d, "light_on", false));
        let before = state(self);
        self.lighting(ui, d, HS_FX, true);
        let after = state(self);
        if before != after && s.hs_cfg.is_some() {
            if before.3 != after.3 {
                let _ = self.cmd.send(Cmd::Headset(HeadsetOp::LightOn(after.3)));
            } else if after.3 {
                let mode = MODES[after.0.min(MODES.len() - 1)];
                if mode != 255 {
                    let (r, g, b) = COLS[after.1.min(6)];
                    let _ = self.cmd.send(Cmd::Headset(HeadsetOp::Lighting(mode, (after.2.min(4) * 25) as u8, Rgb::new(r, g, b))));
                }
            }
        }
        ui.label(RichText::new(if s.hs_cfg.is_some() { "Aydınlatma değişiklikleri kulaklığa anında uygulanır." } else { "Kulaklık ayarları okunuyor..." }).font(f_reg(12.0)).color(acui::DESC));
    }

    /// Headset Güç tab with the live sleep timer (`energy` packet verified).
    fn hs_power(&mut self, ui: &mut egui::Ui, s: &Snapshot) {
        let d = Dev::Headset;
        const MIN: [u8; 6] = [2, 3, 5, 10, 15, 0];
        if !s.hs_err.is_empty() {
            ui.label(RichText::new(&s.hs_err).font(f_semi(13.0)).color(Color32::from_rgb(0xFF, 0x1F, 0x5A)));
        }
        const WARN: [u8; 5] = [10, 20, 30, 40, 50];
        if let Some(c) = &s.hs_cfg {
            if let Some(i) = MIN.iter().position(|m| *m == c.power.sleep) {
                self.dset(d, "sleep", i);
            }
            if let Some(i) = WARN.iter().position(|m| *m == c.power.low_battery) {
                self.dset(d, "warn", i);
            }
        }
        let warn_before = self.dsel(d, "warn", 1);
        let before = self.dsel(d, "sleep", 2);
        self.power(ui, d, s.headset.as_ref(), &["2 Dakika", "3 Dakika", "5 Dakika", "10 Dakika", "15 Dakika", "Asla"], 2);
        let after = self.dsel(d, "sleep", 2);
        if before != after && s.hs_cfg.is_some() {
            let _ = self.cmd.send(Cmd::Headset(crate::worker::HeadsetOp::Sleep(MIN[after.min(5)])));
        }
        let warn_after = self.dsel(d, "warn", 1);
        if warn_before != warn_after && s.hs_cfg.is_some() {
            let _ = self.cmd.send(Cmd::Headset(crate::worker::HeadsetOp::LowBattery(WARN[warn_after.min(4)])));
        }
    }

    /// Mouse lighting: same AC layout, but changes are written to all three
    /// zones (logo, wheel, underglow) - `51 28 <zone>` verified on hardware.
    fn mouse_lighting(&mut self, ui: &mut egui::Ui, s: &Snapshot) {
        use crate::control::{mouse::Lighting, Rgb};
        let d = Dev::Mouse;
        // MOUSE_FX order -> firmware mode (255 = Aura Sync, not sent)
        const MODES: [u8; 7] = [0, 1, 2, 3, 4, 6, 255];
        const COLS: [(u8, u8, u8); 7] = [(255, 0, 255), (0, 0, 255), (0, 255, 255), (0, 255, 0), (255, 255, 0), (255, 128, 0), (255, 0, 0)];
        if !s.mouse_err.is_empty() {
            ui.label(RichText::new(&s.mouse_err).font(f_semi(13.0)).color(Color32::from_rgb(0xFF, 0x1F, 0x5A)));
        }
        // first visit: show what the mouse actually uses
        if let Some(l) = s.mouse_cfg.as_ref().and_then(|m| m.lighting[0]) {
            let k = self.dkey(d, "fx");
            if !self.sel.contains_key(k) {
                self.dset(d, "fx", MODES.iter().position(|m| *m == l.mode).unwrap_or(0));
                self.dset(d, "bright", ((l.brightness as usize + 12) / 25).min(4));
                let col = COLS.iter().position(|c| *c == (l.rgb.r, l.rgb.g, l.rgb.b));
                if let Some(ci) = col {
                    self.dset(d, "color", ci);
                }
                self.dset_flag(d, "light_on", l.brightness > 0);
            }
        }
        let snap_state = |me: &mut Self| (me.dsel(d, "fx", 0), me.dsel(d, "color", 6), me.dsel(d, "bright", 2), me.dsel(d, "speed", 1), me.dflag(d, "light_on", true));
        let before = snap_state(self);
        self.lighting(ui, d, MOUSE_FX, true);
        let after = snap_state(self);
        if before != after && s.mouse_cfg.is_some() {
            let (fx, ci, br, sp, on) = after;
            let mode = MODES[fx.min(MODES.len() - 1)];
            if mode != 255 {
                let (r, g, b) = COLS[ci.min(6)];
                let speed = [9u8, 7, 5][sp.min(2)];
                let l = Lighting { mode, brightness: if on { (br.min(4) * 25) as u8 } else { 0 }, rgb: Rgb::new(r, g, b), direction: 0, random: false, speed };
                for zone in 0..3u8 {
                    let _ = self.cmd.send(Cmd::Mouse(crate::worker::MouseOp::Lighting(zone, l)));
                }
            }
        }
        ui.label(RichText::new(if s.mouse_cfg.is_some() { "Aydınlatma değişiklikleri fareye anında uygulanır (logo, teker ve alt ışık)." } else { "Fare ayarları okunuyor..." }).font(f_reg(12.0)).color(acui::DESC));
    }

    /// "Düğmeler" tab, laid out like AC's GLADIUS III page (device key 6770).
    /// Hovering a slot (or the part on the drawing) lights that part using AC's
    /// own `_h` overlay; the selected button shows the `_p` overlay. Part boxes
    /// come from AC's CSS (mouse view is a 250x450 box).
    fn mouse_buttons(&mut self, ui: &mut egui::Ui) {
        let d = Dev::Mouse;
        let teal = acui::DEVICE_TEAL;
        let view = self.dsel(d, "view", 1); // 0 = Sol (side), 1 = Üst (top)
        let none = usize::MAX;
        let sel = self.dsel(d, "btn", none);
        let w = ui.available_width();
        let (area, _) = ui.allocate_exact_size(Vec2::new(w, 570.0), Sense::hover());
        let base = area.min;
        let help_c = base + Vec2::new(273.0, 78.0);
        match self.view_svg(ui, "6770", "help_n", 18.0) {
            Some((t, _)) => paint_tex(ui.painter(), t, Rect::from_center_size(help_c, Vec2::splat(18.0)), Color32::WHITE),
            None => red_badge(ui.painter(), help_c, "?"),
        }
        // (slot label, reassignable, column 0=left/1=right, row, overlay prefix, css box x,y,w,h)
        type Part = (&'static str, bool, usize, usize, &'static str, [f32; 4]);
        let parts: Vec<Part> = if view == 1 {
            vec![
                ("Sol düğme", false, 0, 0, "leftbutton", [5.0, 0.0, 102.0, 239.0]),
                ("Yukarı kaydır", true, 0, 1, "scrollup", [105.0, 48.0, 35.0, 26.0]),
                ("Kaydırma tıklama", true, 0, 2, "scrollclick", [105.0, 70.0, 35.0, 28.0]),
                ("Aşağı kaydır", true, 1, 0, "scrolldown", [105.0, 95.0, 35.0, 26.0]),
                ("DPI anahtarı", true, 1, 1, "dpiswitch", [102.0, 136.0, 24.0, 55.0]),
                ("Sağ düğme", true, 1, 2, "rightbutton", [135.0, 0.0, 103.0, 205.0]),
            ]
        } else {
            vec![("İleri", true, 0, 0, "forward", [132.0, 137.0, 29.0, 79.0]), ("Geri", true, 0, 1, "backward", [134.0, 205.0, 26.0, 84.0])]
        };
        // mouse box (250x450 in AC's CSS) scaled into our image area
        let k = 400.0 / 450.0;
        let mbox = Rect::from_center_size(base + Vec2::new(374.0, 295.0), Vec2::new(250.0, 450.0) * k);
        let prefix = if view == 1 { "p711_pic" } else { "p711_left_pic" };
        match self.view_svg(ui, "6770", prefix, 450.0) {
            Some((t, size)) => paint_fit(ui.painter(), t, size, mbox, Color32::WHITE),
            None => {
                let mut c = ui.new_child(egui::UiBuilder::new().max_rect(mbox));
                self.photo(&mut c, "mouse_line|gladius", mbox.size());
            }
        }
        use crate::control::mouse::{ACTIONS, BUTTONS};
        let live_bind = self.shared.snap.lock().unwrap().mouse_cfg.as_ref().and_then(|m| m.bindings);
        // button name -> (source code, current action code)
        let bind_of = |name: &str| -> Option<(u16, u16)> {
            let i = BUTTONS.iter().position(|b| b.1 == name)?;
            Some((BUTTONS[i].0, live_bind?[i]))
        };
        let live_label = |name: &str| -> String {
            bind_of(name)
                .and_then(|(_, a)| ACTIONS.iter().chain(crate::control::mouse::MEDIA.iter()).chain(crate::control::mouse::KEYS.iter()).find(|x| x.0 == a).map(|x| x.1.to_string()))
                .unwrap_or_else(|| name.to_string())
        };
        let part_rect = |b: [f32; 4]| Rect::from_min_size(mbox.min + Vec2::new(b[0], b[1]) * k, Vec2::new(b[2], b[3]) * k);
        let ys = [203.0, 295.0, 387.0];
        let mut hovered: Option<usize> = None;
        let mut clicked: Option<usize> = None;
        for (i, (lbl, enabled, col, row, _, bx)) in parts.iter().enumerate() {
            let idx = view * 10 + col * 3 + row;
            let x = if *col == 0 { 22.0 } else { 512.0 };
            let r = Rect::from_center_size(base + Vec2::new(x + 120.0, ys[*row]), Vec2::new(240.0, 32.0));
            let shown = live_label(lbl);
            let resp = button_slot(ui, r, &shown, sel == idx, *enabled, teal);
            // the part on the drawing is clickable too
            let presp = ui.interact(part_rect(*bx), ui.scope_id().with(("part", view, i)), if *enabled { Sense::click() } else { Sense::hover() });
            if *enabled && (resp.hovered() || presp.hovered()) {
                hovered = Some(i);
            }
            if *enabled && (resp.clicked() || presp.clicked()) {
                clicked = Some(idx);
            }
            if resp.hovered() {
                resp.on_hover_text(*lbl);
            }
        }
        // overlays: selected = _p, hovered = _h
        for (i, (_, _, col, row, ov, bx)) in parts.iter().enumerate() {
            let idx = view * 10 + col * 3 + row;
            // AC shows the teal "_h" art both on hover and for the selected button.
            if sel == idx || hovered == Some(i) {
                let pr = part_rect(*bx);
                let name = format!("{ov}_h");
                if let Some(path) = acui::device_view_file("6770", &name) {
                    // CSS: background-size auto -> natural size, anchored at the box's top-left
                    let nat = crate::icons::svg_size(&path).map_or(pr.size() / k, |(w, h)| Vec2::new(w, h));
                    let ctx = ui.ctx().clone();
                    if let Some((t, _)) = self.assets.svg_file(&ctx, &path, nat.x.max(nat.y)) {
                        paint_tex(ui.painter(), t, Rect::from_min_size(pr.min, nat * k), Color32::WHITE);
                    }
                }
            }
        }
        if let Some(c) = clicked {
            self.dset(d, "btn", c);
        }
        // right panel
        let panel = Rect::from_min_max(base + Vec2::new(792.0, 65.0), Pos2::new(area.right(), base.y + 483.0));
        hatched_panel(ui.painter(), panel);
        let selected_name: Option<&str> = parts.iter().find(|p| view * 10 + p.2 * 3 + p.3 == sel).map(|p| p.0);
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
                match (cat, bind_of(name)) {
                    (0, Some((src, cur_act))) => {
                        let names: Vec<&str> = ACTIONS.iter().map(|a| a.1).collect();
                        let cur = ACTIONS.iter().position(|a| a.0 == cur_act).unwrap_or(0);
                        if let Some(i) = ac_combo(&mut child, "btn_fn", panel.width() - 48.0, &names, cur, true) {
                            if i != cur {
                                let _ = self.cmd.send(Cmd::Mouse(crate::worker::MouseOp::Bind(src, ACTIONS[i].0)));
                            }
                        }
                        child.add_space(10.0);
                        if child.add(egui::Button::new(RichText::new("Varsayılana döndür").font(f_reg(13.0)))).clicked() && cur_act != src {
                            let _ = self.cmd.send(Cmd::Mouse(crate::worker::MouseOp::Bind(src, src)));
                        }
                        child.add_space(6.0);
                        child.label(RichText::new("Atama fareye anında uygulanır ve kaydedilir.").font(f_reg(12.0)).color(acui::DESC));
                    }
                    (1, Some((src, cur_act))) => {
                        use crate::control::mouse::KEYS;
                        let mut names: Vec<&str> = vec!["Bir klavye tuşu seçin"];
                        names.extend(KEYS.iter().map(|m| m.1));
                        let cur = KEYS.iter().position(|m| m.0 == cur_act).map_or(0, |i| i + 1);
                        if let Some(i) = ac_combo(&mut child, "btn_key", panel.width() - 48.0, &names, cur, true) {
                            if i > 0 && i != cur {
                                let _ = self.cmd.send(Cmd::Mouse(crate::worker::MouseOp::Bind(src, KEYS[i - 1].0)));
                            }
                        }
                        child.add_space(10.0);
                        if child.add(egui::Button::new(RichText::new("Varsayılana döndür").font(f_reg(13.0)))).clicked() && cur_act != src {
                            let _ = self.cmd.send(Cmd::Mouse(crate::worker::MouseOp::Bind(src, src)));
                        }
                        child.add_space(6.0);
                        child.label(RichText::new("Atama fareye anında uygulanır ve kaydedilir.").font(f_reg(12.0)).color(acui::DESC));
                    }
                    (3, Some((src, cur_act))) => {
                        use crate::control::mouse::MEDIA;
                        let mut names: Vec<&str> = vec!["Bir multimedya işlevi seçin"];
                        names.extend(MEDIA.iter().map(|m| m.1));
                        let cur = MEDIA.iter().position(|m| m.0 == cur_act).map_or(0, |i| i + 1);
                        if let Some(i) = ac_combo(&mut child, "btn_media", panel.width() - 48.0, &names, cur, true) {
                            if i > 0 && i != cur {
                                let _ = self.cmd.send(Cmd::Mouse(crate::worker::MouseOp::Bind(src, MEDIA[i - 1].0)));
                            }
                        }
                        child.add_space(10.0);
                        if child.add(egui::Button::new(RichText::new("Varsayılana döndür").font(f_reg(13.0)))).clicked() && cur_act != src {
                            let _ = self.cmd.send(Cmd::Mouse(crate::worker::MouseOp::Bind(src, src)));
                        }
                        child.add_space(6.0);
                        child.label(RichText::new("Atama fareye anında uygulanır ve kaydedilir.").font(f_reg(12.0)).color(acui::DESC));
                    }
                    _ => {
                        let cur = opts.iter().position(|o| *o == name).unwrap_or(0);
                        ac_combo(&mut child, "btn_fn", panel.width() - 48.0, opts, cur, false);
                        child.add_space(10.0);
                        let msg = if live_bind.is_none() { "Fare ayarları okunuyor..." } else { "Makro atama fare belleğine kayıt yazdığı için kapalı; fare, klavye ve multimedya işlevleri atanabiliyor." };
                        child.label(RichText::new(msg).font(f_reg(12.0)).color(acui::DESC));
                    }
                }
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



    fn hs_settings_other(&mut self, ui: &mut egui::Ui, d: Dev, sub: usize) {
        let _ = d;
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
                let audio = self.shared.snap.lock().unwrap().hs_cfg.as_ref().and_then(|c| c.audio);
                let live = audio.is_some();
                let mut st = audio.map_or(false, |a| a.sidetone_on);
                let cur = audio.map_or(0, |a| a.sidetone);
                let key = "hs_sidetone_edit";
                let mut v = self.texts.get(key).and_then(|t| t.parse::<f32>().ok()).unwrap_or(cur as f32 / crate::control::headset::MAX_SIDETONE as f32);
                let mut toggled = false;
                let mut changed = false;
                card_row(ui, "Yan Ses", Some("Kendi sesinizi kulaklıkta duyma (sidetone)"), |ui| {
                    changed = red_slider(ui, key, &mut v, 200.0, live && st);
                    ui.add_space(18.0);
                    toggled = ac_toggle(ui, &mut st, live);
                });
                let lv = (v * crate::control::headset::MAX_SIDETONE as f32).round() as u8;
                let down = ui.input(|i| i.pointer.any_down());
                if changed {
                    self.texts.insert(key, v.to_string());
                }
                let released = !changed && !down && self.texts.contains_key(key);
                if toggled || released {
                    self.texts.remove(key);
                    let _ = self.cmd.send(Cmd::Headset(crate::worker::HeadsetOp::Sidetone(st, lv)));
                }
                let _ = cur;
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
        if sub == 0 {
            self.preview_note(ui);
        } else if sub == 1 {
            ui.label(RichText::new("Yan ses kulaklığa anında uygulanır. Sesli komut dili ve bağlantı önceliği henüz önizleme.").font(f_reg(12.0)).color(acui::DESC));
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

    /// "Alıcı" tab of the ROG OMNI RECEIVER, laid out like AC (teal device style).
    /// Pairing actions stay disabled in GearHub (they can drop a device off the receiver).
    fn omni(&mut self, ui: &mut egui::Ui, s: &Snapshot) {
        let w = ui.available_width();
        let (area, _) = ui.allocate_exact_size(Vec2::new(w, 640.0), Sense::hover());
        let p = ui.painter().clone();
        let x0 = area.left() + 143.0;
        p.text(Pos2::new(x0, area.top() + 14.0), Align2::LEFT_CENTER, "Eşleştirilmiş Cihaz", f_semi(15.0), acui::TEXT);
        // white + red paragraph (AC strings)
        let red = Color32::from_rgb(0xFF, 0x1F, 0x5A);
        let mut job = egui::text::LayoutJob::default();
        job.wrap.max_width = (area.right() - x0 - 40.0).min(940.0);
        job.append("Cihaz eşleştirildiğini gösteriyor ancak kullanılamıyorsa, lütfen etkinleştirildiğinden ve RF 2.4GHz moduna geçirildiğinden emin olun. ", 0.0, egui::TextFormat { font_id: f_reg(15.0), color: acui::TEXT, line_height: Some(22.0), ..Default::default() });
        job.append("Cihaz hala kullanılamıyorsa, \"Sıfırlama ve Eşleştirme\" seçeneğine tıklamanızı ve ROG Omni Alıcı ile yeniden eşleştirmek için talimatları izlemenizi öneririz.", 0.0, egui::TextFormat { font_id: f_reg(15.0), color: red, line_height: Some(22.0), ..Default::default() });
        let g = ui.fonts_mut(|f| f.layout_job(job));
        p.galley(Pos2::new(x0, area.top() + 34.0), g, acui::TEXT);

        // paired slots
        let corner = |p: &egui::Painter, r: Rect| {
            let st = Stroke::new(1.0, Color32::from_rgb(0x8A, 0x8A, 0x8A));
            p.rect_stroke(r, 0.0, Stroke::new(1.0, Color32::from_rgb(0x55, 0x55, 0x55)), egui::StrokeKind::Inside);
            for (a, dx) in [(r.left_bottom(), 1.0f32), (r.right_bottom(), -1.0)] {
                p.line_segment([a, a + Vec2::new(6.0 * dx, 0.0)], Stroke::new(2.0, Color32::WHITE));
                p.line_segment([a, a + Vec2::new(0.0, -6.0)], Stroke::new(2.0, Color32::WHITE));
            }
            let _ = st;
        };
        let s1 = Rect::from_min_size(Pos2::new(area.left() + 315.0, area.top() + 146.0), Vec2::new(248.0, 125.0));
        let s2 = Rect::from_min_size(Pos2::new(area.left() + 643.0, area.top() + 146.0), Vec2::new(248.0, 125.0));
        p.rect_filled(s1, 0.0, Color32::from_black_alpha(160));
        p.rect_filled(s2, 0.0, Color32::from_black_alpha(160));
        corner(&p, s1);
        corner(&p, s2);
        // keyboard icon sitting on the top edge
        let ic = Rect::from_center_size(Pos2::new(s1.center().x, s1.top()), Vec2::new(46.0, 30.0));
        p.rect_filled(ic, 0.0, Color32::BLACK);
        match self.view_svg(ui, "6770", "btn_virtual kb_n", 40.0) {
            Some((t, sz)) => paint_fit(&p, t, sz, ic.shrink(2.0), Color32::WHITE),
            None => {
                if let Some(t) = self.assets.svg(ui.ctx(), "02_Device icon", "ac_device_keyboard", 36.0) {
                    paint_tex(&p, t, ic.shrink(2.0), Color32::WHITE);
                }
            }
        }
        // delete (x)
        let dc = Pos2::new(s1.right() - 16.0, s1.top() + 17.0);
        let dresp = ui.interact(Rect::from_center_size(dc, Vec2::splat(22.0)), ui.scope_id().with("omni_del"), Sense::click());
        match self.view_svg(ui, "6770", if dresp.hovered() { "delete_h" } else { "delete_n" }, 22.0) {
            Some((t, sz)) => paint_fit(&p, t, sz, Rect::from_center_size(dc, Vec2::splat(22.0)), Color32::WHITE),
            None => {
                p.circle_stroke(dc, 9.0, Stroke::new(1.2, acui::TEXT));
                p.text(dc, Align2::CENTER_CENTER, "×", f_reg(14.0), acui::TEXT);
            }
        }
        dresp.on_hover_text("Eşleştirmeyi kaldırma GearHub'da güvenlik nedeniyle kapalı.");
        let live = s.keyboard.is_some_and(|b| b.live);
        p.text(Pos2::new(s1.center().x, s1.center().y - 2.0), Align2::CENTER_CENTER, "Klavye", f_reg(16.0), acui::TEXT);
        p.text(Pos2::new(s1.center().x, s1.center().y + 22.0), Align2::CENTER_CENTER, "ROG AZOTH", f_reg(12.0), if live { acui::TEXT2 } else { Color32::from_rgb(0x77, 0x77, 0x77) });
        p.text(s2.center(), Align2::CENTER_CENTER, "Aygıt Yok", f_reg(16.0), acui::TEXT);
        // upgrade note with link
        let mut job = egui::text::LayoutJob::default();
        job.wrap.max_width = 262.0;
        let small = |c: Color32, u: bool| egui::TextFormat { font_id: f_reg(12.0), color: c, underline: if u { Stroke::new(1.0, c) } else { Stroke::NONE }, ..Default::default() };
        job.append("Alıcınız bir ROG Omni alıcı değilse, yükseltmek için ", 0.0, small(acui::TEXT, false));
        job.append("buraya tıklayın", 0.0, small(Color32::from_rgb(0x3D, 0x8B, 0xFF), true));
        job.append(" tuşunu kullanın.", 0.0, small(acui::TEXT, false));
        let g = ui.fonts_mut(|f| f.layout_job(job));
        p.galley(Pos2::new(s1.left(), s1.bottom() + 8.0), g, acui::TEXT);
        // Sıfırlama ve Eşleştirme (dark AC button with notch)
        let br = Rect::from_min_size(Pos2::new(s1.left() + 38.0, s1.bottom() + 62.0), Vec2::new(172.0, 32.0));
        let bresp = ui.interact(br, ui.scope_id().with("omni_reset"), Sense::click());
        let mut mesh = Mesh::default();
        let (top, bot) = (Color32::from_rgb(0x4A, 0x4A, 0x4A), Color32::from_rgb(0x14, 0x14, 0x14));
        mesh.colored_vertex(br.left_top(), top);
        mesh.colored_vertex(br.right_top(), top);
        mesh.colored_vertex(br.right_bottom(), bot);
        mesh.colored_vertex(br.left_bottom(), bot);
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(0, 2, 3);
        p.add(Shape::mesh(mesh));
        p.rect_stroke(br, 0.0, Stroke::new(1.0, if bresp.hovered() { Color32::WHITE } else { Color32::from_rgb(0x99, 0x99, 0x99) }), egui::StrokeKind::Inside);
        p.add(Shape::convex_polygon(vec![br.right_top() + Vec2::new(-8.0, 0.0), br.right_top(), br.right_top() + Vec2::new(0.0, 8.0)], Color32::WHITE, Stroke::NONE));
        p.text(br.center(), Align2::CENTER_CENTER, "Sıfırlama ve Eşleştirme", f_reg(14.0), acui::TEXT);
        bresp.on_hover_text("Eşleştirme işlemleri GearHub'da güvenlik nedeniyle kapalı.");
        // divider
        let dy = area.top() + 398.0;
        acui::gradient_line(&p, Pos2::new(x0, dy), Pos2::new(area.center().x, dy), 2.0, Color32::from_rgb(0x20, 0x20, 0x20), Color32::from_rgb(0x9A, 0x9A, 0x9A));
        acui::gradient_line(&p, Pos2::new(area.center().x, dy), Pos2::new(area.right() - 100.0, dy), 2.0, Color32::from_rgb(0x9A, 0x9A, 0x9A), Color32::from_rgb(0x20, 0x20, 0x20));
        p.text(Pos2::new(x0, dy + 44.0), Align2::LEFT_CENTER, "Eşleştirme Cihazı Ekle", f_semi(15.0), acui::TEXT);
        // add tiles
        for (i, (name, icon, enabled)) in [("fare", "mouse_w", true), ("Klavye", "btn_virtual kb_n", false)].iter().enumerate() {
            let r = Rect::from_min_size(Pos2::new(area.left() + 480.0 + i as f32 * 148.0, dy + 88.0), Vec2::splat(100.0));
            let resp = ui.interact(r, ui.scope_id().with(("omni_add", i)), Sense::click());
            let col = if *enabled { Color32::WHITE } else { Color32::from_rgb(0x6A, 0x6A, 0x6A) };
            p.rect_filled(r, 0.0, Color32::from_black_alpha(170));
            p.rect_stroke(r, 0.0, Stroke::new(1.0, if *enabled && resp.hovered() { acui::DEVICE_TEAL } else { col }), egui::StrokeKind::Inside);
            let ir = Rect::from_center_size(Pos2::new(r.center().x, r.top() + 38.0), Vec2::new(44.0, 44.0));
            if let Some((t, sz)) = self.view_svg(ui, "6770", icon, 44.0) {
                paint_fit(&p, t, sz, ir, col);
            }
            p.text(Pos2::new(r.center().x, r.bottom() - 18.0), Align2::CENTER_CENTER, *name, f_semi(12.0), col);
            let pc = Pos2::new(r.center().x, r.bottom());
            p.circle_filled(pc, 9.0, col);
            p.line_segment([pc + Vec2::new(-5.0, 0.0), pc + Vec2::new(5.0, 0.0)], Stroke::new(2.0, Color32::BLACK));
            p.line_segment([pc + Vec2::new(0.0, -5.0), pc + Vec2::new(0.0, 5.0)], Stroke::new(2.0, Color32::BLACK));
            resp.on_hover_text("Eşleştirme işlemleri GearHub'da güvenlik nedeniyle kapalı.");
        }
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

pub(super) fn verdict_color(v: &fwcheck::Verdict) -> Color32 {
    match v {
        fwcheck::Verdict::Available(_) => acui::GOLD,
        fwcheck::Verdict::UpToDate => acui::TEXT,
        fwcheck::Verdict::Error(_) => Color32::from_rgb(0xFF, 0x1F, 0x5A),
        _ => acui::TEXT2,
    }
}

pub(super) fn open_url(url: &str) {
    let _ = std::process::Command::new("explorer").arg(url).spawn();
}

impl GearHubApp {
    /// Ask the worker for firmware versions + an ASUS check (once per visit, or forced).
    pub(super) fn fw_request(&mut self, force: bool) {
        if force || !self.fw_req {
            self.fw_req = true;
            let _ = self.cmd.send(Cmd::Firmware);
        }
    }

    /// Installed vs. published firmware. Read-only: nothing is downloaded or written.
    fn firmware_tab(&mut self, ui: &mut egui::Ui, parts: &[(&str, fwcheck::Part)], product: &fwcheck::Product) {
        self.fw_request(false);
        let fw = self.shared.fw.lock().unwrap().clone();
        ui.add_space(30.0);
        for (name, p) in parts {
            let inst = match fw.installed(*p) {
                Some(Ok(Some(v))) => v.to_string(),
                Some(Ok(None)) => "—".into(),
                Some(Err(e)) => e,
                None => "okunuyor…".into(),
            };
            let latest = match fw.published(*p) {
                Some(Ok(Some((v, pkg)))) => format!("ASUS'taki en son sürüm: {v}  ·  {} {}  ·  {}", pkg.title, pkg.version, pkg.date),
                Some(Ok(None)) => "ASUS bunun için ayrı bir aygıt yazılımı yayınlamıyor.".into(),
                Some(Err(e)) => e,
                None => "ASUS denetleniyor…".into(),
            };
            let v = fw.verdict(*p);
            card_row(ui, name, Some(&format!("Yüklü sürüm: {inst}\n{latest}")), |ui| label(ui, &v.text(), f_semi(14.0), verdict_color(&v)));
        }
        card_row(ui, "Aygıt Yazılımı Güncellemesi", Some("GearHub aygıt yazılımını indirmez ve yüklemez; yalnızca ASUS'ta yeni sürüm olup olmadığını denetler. Güncellemek için ASUS'un \"FW update\" aracını kullanın ve bu sırada GearHub'ı tepsiden kapatın."), |ui| {
            if ac_button(ui, if fw.checking { "Denetleniyor…" } else { "Yeniden Denetle" }, !fw.checking) {
                self.fw_request(true);
            }
            ui.add_space(10.0);
            if ac_button(ui, "ASUS Sayfasını Aç", true) {
                open_url(product.page);
            }
        });
    }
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

fn chevron_down(ui: &mut egui::Ui) {
    let (r, _) = ui.allocate_exact_size(Vec2::new(20.0, 20.0), Sense::hover());
    let c = r.center();
    ui.painter().add(Shape::line(vec![c + Vec2::new(-8.0, -4.0), c + Vec2::new(0.0, 4.0), c + Vec2::new(8.0, -4.0)], Stroke::new(1.3, acui::TEXT)));
}


/// AC DELTA II sound profiles (View\6906 defaults): (EQ on, bands 125 Hz..16 kHz).
const HS_PROFILES: [(bool, [u8; 8]); 9] = [
    (false, [50, 50, 50, 50, 50, 50, 50, 50]),
    (false, [50, 50, 50, 50, 50, 50, 50, 50]),
    (true, [50, 36, 36, 56, 70, 86, 70, 58]),
    (false, [50, 50, 50, 50, 50, 50, 50, 50]),
    (false, [50, 50, 50, 50, 50, 50, 50, 50]),
    (false, [50, 50, 50, 50, 50, 50, 50, 50]),
    (true, [76, 50, 64, 64, 50, 50, 26, 6]),
    (true, [50, 50, 50, 50, 50, 50, 50, 50]),
    (false, [50, 50, 50, 50, 50, 50, 50, 50]),
];

/// AC equalizer presets (Klasik, Varsayılan, Hip hop, Caz, Metal, Rock, Tekno, Vokal).
const HS_EQ_PRESETS: [[u8; 8]; 8] = [
    [100, 100, 50, 50, 50, 50, 66, 66],
    [50, 50, 50, 50, 50, 50, 50, 50],
    [90, 58, 40, 40, 50, 50, 82, 82],
    [50, 74, 74, 74, 50, 66, 82, 82],
    [50, 50, 50, 50, 74, 50, 74, 58],
    [66, 74, 40, 40, 50, 50, 82, 82],
    [82, 40, 40, 32, 50, 50, 90, 90],
    [66, 58, 50, 50, 50, 50, 32, 8],
];

/// AZOTH key codes (G-Helper `AuraKeyboardLayouts.Keys`) with Turkish-Q legends.
const KB_KEYS: &[(u8, &str)] = &[
    (0x6E, "Esc"), (0x70, "F1"), (0x71, "F2"), (0x72, "F3"), (0x73, "F4"), (0x74, "F5"), (0x75, "F6"),
    (0x76, "F7"), (0x77, "F8"), (0x78, "F9"), (0x79, "F10"), (0x7A, "F11"), (0x7B, "F12"),
    (0x01, "\""), (0x02, "1"), (0x03, "2"), (0x04, "3"), (0x05, "4"), (0x06, "5"), (0x07, "6"), (0x08, "7"),
    (0x09, "8"), (0x0A, "9"), (0x0B, "0"), (0x0C, "*"), (0x0D, "-"), (0x0F, "Geri al (Backspace)"),
    (0x10, "Tab"), (0x11, "Q"), (0x12, "W"), (0x13, "E"), (0x14, "R"), (0x15, "T"), (0x16, "Y"), (0x17, "U"),
    (0x18, "I"), (0x19, "O"), (0x1A, "P"), (0x1B, "Ğ"), (0x1C, "Ü"), (0x2B, "Enter"),
    (0x1E, "Caps Lock"), (0x1F, "A"), (0x20, "S"), (0x21, "D"), (0x22, "F"), (0x23, "G"), (0x24, "H"),
    (0x25, "J"), (0x26, "K"), (0x27, "L"), (0x28, "Ş"), (0x29, "İ"), (0x2A, ","),
    (0x2C, "Sol Shift"), (0x2D, "<"), (0x2E, "Z"), (0x2F, "X"), (0x30, "C"), (0x31, "V"), (0x32, "B"),
    (0x33, "N"), (0x34, "M"), (0x35, "Ö"), (0x36, "Ç"), (0x37, "."), (0x39, "Sağ Shift"),
    (0x3A, "Sol Ctrl"), (0x3B, "Sol Win"), (0x3C, "Sol Alt"), (0x3D, "Boşluk"), (0x3E, "Alt Gr"),
    (0x41, "Menü"), (0x40, "Sağ Ctrl"),
    (0x7C, "Print Screen"), (0x7D, "Scroll Lock"), (0x7E, "Pause"),
    (0x4B, "Insert"), (0x50, "Home"), (0x55, "Page Up"), (0x4C, "Delete"), (0x51, "End"), (0x56, "Page Down"),
    (0x53, "Yukarı ok"), (0x4F, "Sol ok"), (0x54, "Aşağı ok"), (0x59, "Sağ ok"),
];

/// Multimedia targets for keyboard keys (G-Helper `MultimediaTargets`).
const KB_MEDIA: &[(u16, &str)] = &[
    (0xB7, "Oynat/Duraklat"), (0xB6, "Durdur"), (0xB5, "Sonraki parça"), (0xB4, "Önceki parça"),
    (0xB8, "Sesi Kapat"), (0xBB, "Ses düzeyi arttır"), (0xBC, "Ses düzeyi azalt"),
];
