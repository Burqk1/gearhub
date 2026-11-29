//! ROG Azoth through the OMNI receiver (0B05:1ACE).
//! Keyboard collection: usage page FF00, report ID 0x02, 64 bytes including
//! the ID (63 payload bytes max per packet).
//!
//! Only the active profile and effect id can be read back (`12 00`); speed,
//! brightness and colours of an effect are not reported by the keyboard.
//! Effects apply live; call [`Keyboard::save_lighting`] (`50 55`) to persist.

use super::{at, ver_at, Conn, FwVer, Rgb, ASUS};
use crate::hid::{Framing, Target};
use anyhow::{bail, Result};
use hidapi::HidApi;
use std::time::Duration;

pub const FRAMING: Framing = Framing { report_id: 0x02, write_len: 64, read_has_id: true };
pub const PID: u16 = 0x1ACE;
const TIMEOUT: Duration = Duration::from_millis(400);
const TRIES: u8 = 2;
pub const PROFILES: u8 = 6;

/// Effect ids (G-Helper `KeyboardLightingMode`). 15 (direct / per-key) is
/// not an effect for `51 2C`; per-key goes through `C0 81`.
pub const FX_STATIC: u8 = 0;
pub const FX_BREATHING: u8 = 1;
pub const FX_COLOR_CYCLE: u8 = 2;
pub const FX_REACTIVE: u8 = 3;
pub const FX_WAVE: u8 = 4;
pub const FX_RIPPLE: u8 = 5;
pub const FX_STARRY_NIGHT: u8 = 6;
pub const FX_QUICKSAND: u8 = 7;
pub const FX_CURRENT: u8 = 8;
pub const FX_RAIN_DROP: u8 = 9;
/// `12 00` P9 reports this while the host drives the LEDs directly.
pub const FX_DIRECT_REPORTED: u8 = 0xF1;

/// Extra AZOTH-only commands (G-Helper `Azoth`): OLED animation `61 00`,
/// brightness `68 00`, on/off `69 00`, clock `63 00`, animation read `21 00`.
/// Custom OLED images/banners (uploads) are deliberately not included.
pub const EXTRA: [[u8; 2]; 5] = [[0x61, 0x00], [0x63, 0x00], [0x68, 0x00], [0x69, 0x00], [0x21, 0x00]];

/// Built-in OLED animations selectable with `61 00 00 00 <i>`.
pub const OLED_ANIMATIONS: u8 = 6;

/// Sleep ids for `51 38`: 0..4 = 1/2/3/5/10 min, 0xFF = never.
pub const SLEEP_IDS: [u8; 6] = [0, 1, 2, 3, 4, 0xFF];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Speed {
    Slow,
    Normal,
    Fast,
}

impl Speed {
    /// G-Helper `AuraSpeedByte`: slow 255, normal 30, fast 10.
    pub fn byte(self) -> u8 {
        match self {
            Speed::Slow => 255,
            Speed::Normal => 30,
            Speed::Fast => 10,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Effect {
    pub mode: u8,
    pub speed: Speed,
    /// 0..=100 %
    pub brightness: u8,
    /// main colour; black = random colours
    pub color: Rgb,
    /// second colour (breathing/reactive/starry/current/rain drop); black = none
    pub color2: Rgb,
    /// background colour (starry/current/rain drop)
    pub color3: Rgb,
}

impl Effect {
    pub fn simple(mode: u8, speed: Speed, brightness: u8, color: Rgb) -> Effect {
        Effect { mode, speed, brightness, color, color2: Rgb::BLACK, color3: Rgb::BLACK }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KbState {
    /// 0..=5 (keyboard reports 1..6 with internal 0 as 6)
    pub profile: u8,
    /// effect id from `12 00` P9 (0xF1 = direct)
    pub effect: u8,
}

fn supports_color2(mode: u8) -> bool {
    matches!(mode, FX_BREATHING | FX_REACTIVE | FX_STARRY_NIGHT | FX_CURRENT | FX_RAIN_DROP)
}
fn supports_color3(mode: u8) -> bool {
    matches!(mode, FX_STARRY_NIGHT | FX_CURRENT | FX_RAIN_DROP)
}

// ---------------------------------------------------------------------------
// Pure packet builders (payload only, no report ID)
// ---------------------------------------------------------------------------

/// One `51 2C` packet:
/// `51 2C <mode> 00 <speed> <bright%> <colormode> <dir=00> 02 RGB1 RGB2 RGB3`.
/// colormode: 1 = random (colour black), 16 = dual (colour2 set and used),
/// 0 = single colour.
fn single_effect_packet(e: &Effect) -> Vec<u8> {
    let mut p = vec![0u8; 18];
    p[0] = 0x51;
    p[1] = 0x2C;
    p[2] = e.mode;
    p[4] = e.speed.byte();
    p[5] = e.brightness;
    p[8] = 0x02;
    if e.color.is_black() {
        p[6] = 1;
    } else if supports_color2(e.mode) && !e.color2.is_black() {
        p[6] = 16;
    }
    p[9..12].copy_from_slice(&[e.color.r, e.color.g, e.color.b]);
    p[12..15].copy_from_slice(&[e.color2.r, e.color2.g, e.color2.b]);
    if supports_color3(e.mode) {
        p[15..18].copy_from_slice(&[e.color3.r, e.color3.g, e.color3.b]);
    }
    p
}

/// Wave/ripple (tags 2,1,0) and quicksand (tags 1,0) are sent as a short
/// chunk sequence on the Azoth; the first chunk carries speed/brightness and
/// random colour mode.
fn chunked_effect_packets(e: &Effect, first_tag: u8) -> Vec<Vec<u8>> {
    (0..=first_tag)
        .rev()
        .map(|tag| {
            let mut p = vec![0u8; 15];
            p[0] = 0x51;
            p[1] = 0x2C;
            p[2] = e.mode;
            p[3] = tag;
            if tag == first_tag {
                p[4] = e.speed.byte();
                p[5] = e.brightness;
                p[6] = 1;
                p[8] = 0x02;
            }
            p
        })
        .collect()
}

/// All packets needed to apply `e`, in order.
pub fn effect_packets(e: &Effect) -> Result<Vec<Vec<u8>>> {
    if e.mode > FX_RAIN_DROP {
        bail!("efekt {} gecersiz (0..9)", e.mode);
    }
    if e.brightness > 100 {
        bail!("parlaklik {} gecersiz (0..100)", e.brightness);
    }
    Ok(match e.mode {
        FX_WAVE | FX_RIPPLE => chunked_effect_packets(e, 2),
        FX_QUICKSAND => chunked_effect_packets(e, 1),
        _ => vec![single_effect_packet(e)],
    })
}

/// `50 55` - persist lighting.
pub fn save_lighting_packet() -> Vec<u8> {
    vec![0x50, 0x55]
}

/// `51 38 00 00 <id>` - sleep timer.
pub fn sleep_packet(id: u8) -> Result<Vec<u8>> {
    if !SLEEP_IDS.contains(&id) {
        bail!("uyku kodu {id} gecersiz (0..4 veya 255)");
    }
    Ok(vec![0x51, 0x38, 0x00, 0x00, id])
}

/// `51 3A 00 00 <pct>` - low-battery warning 0 (off) or 10..50 %.
pub fn low_battery_packet(pct: u8) -> Result<Vec<u8>> {
    if pct > 50 || pct % 10 != 0 {
        bail!("dusuk pil esigi {pct} gecersiz (0,10..50)");
    }
    Ok(vec![0x51, 0x3A, 0x00, 0x00, pct])
}

/// `51 20 <src> 00 <dst lo> <dst hi>`.
pub fn key_binding_packet(src: u8, dst: u16) -> Result<Vec<u8>> {
    if src == 0 || dst == 0 {
        bail!("tus kodu 0 gecersiz");
    }
    let [dl, dh] = dst.to_le_bytes();
    Ok(vec![0x51, 0x20, src, 0x00, dl, dh])
}

/// `51 00 00 00 <p>` - profile 0..=5.
pub fn profile_packet(p: u8) -> Result<Vec<u8>> {
    if p >= PROFILES {
        bail!("profil {p} gecersiz (0..5)");
    }
    Ok(vec![0x51, 0x00, 0x00, 0x00, p])
}

// ---------------------------------------------------------------------------
// Pure reply parsers
// ---------------------------------------------------------------------------

/// `12 00`: profile P10 (1..6, 6 = internal 0), effect P9.
pub fn parse_state(r: &[u8]) -> Result<KbState> {
    let rep = at(r, 10)?;
    if !(1..=PROFILES).contains(&rep) {
        bail!("profil degeri beklenmedik: {rep}");
    }
    Ok(KbState { profile: if rep == PROFILES { 0 } else { rep }, effect: at(r, 9)? })
}

/// `12 00`: keyboard firmware P11..P13, OMNI receiver firmware P4..P6 (LE, BCD).
/// Matches AC's `version` 4.00.18 / `dongle_version` 7.00.08 on the owner's AZOTH.
pub fn parse_versions(r: &[u8]) -> Result<(Option<FwVer>, Option<FwVer>)> {
    Ok((ver_at(r, 11, 3)?, ver_at(r, 4, 3)?))
}

/// `12 01`: (battery % P5, sleep id P6, charging P8). P6 is per G-Helper's
/// comment only (not hardware-verified yet).
pub fn parse_power(r: &[u8]) -> Result<(u8, u8, bool)> {
    Ok((at(r, 5)?, at(r, 6)?, at(r, 8)? != 0))
}

// ---------------------------------------------------------------------------
// Device
// ---------------------------------------------------------------------------

pub struct Keyboard {
    conn: Conn,
}

impl Keyboard {
    pub fn open(api: &HidApi) -> Result<Keyboard> {
        let t = [Target { vid: ASUS, pid: PID, usage_page: Some(0xFF00), interface: None, label: "" }];
        Ok(Keyboard { conn: Conn::open(api, &t, FRAMING, TIMEOUT, TRIES)?.with_extra(&EXTRA) })
    }

    fn send(&self, p: &[u8]) -> Result<Vec<u8>> {
        self.conn.send(p, 2)
    }

    /// Raw read for diagnostics (allow-listed `12 xx` only).
    pub fn raw(&self, p: &[u8]) -> Result<Vec<u8>> {
        self.send(p)
    }

    /// (keyboard firmware, OMNI receiver firmware) from `12 00`.
    pub fn read_versions(&self) -> Result<(Option<FwVer>, Option<FwVer>)> {
        parse_versions(&self.send(&[0x12, 0x00])?)
    }

    pub fn read_state(&self) -> Result<KbState> {
        parse_state(&self.send(&[0x12, 0x00])?)
    }

    /// (battery %, sleep id, charging)
    pub fn read_power(&self) -> Result<(u8, u8, bool)> {
        parse_power(&self.send(&[0x12, 0x01])?)
    }

    /// Simple form: one colour, no second/background colour.
    pub fn set_effect(&self, mode: u8, speed: Speed, brightness: u8, rgb: Rgb) -> Result<KbState> {
        self.set_effect_ex(&Effect::simple(mode, speed, brightness, rgb))
    }

    /// Apply an effect; returns profile + effect id read back.
    pub fn set_effect_ex(&self, e: &Effect) -> Result<KbState> {
        for p in effect_packets(e)? {
            self.send(&p)?;
        }
        self.read_state()
    }

    pub fn save_lighting(&self) -> Result<()> {
        self.send(&save_lighting_packet()).map(|_| ())
    }

    /// Low-battery lighting warning % from `12 01` P9.
    pub fn read_low_battery(&self) -> Result<u8> {
        at(&self.send(&[0x12, 0x01])?, 9)
    }

    /// `51 3A 00 00 <pct>` (AC `low_power_mode`); returns P9 read back.
    /// Verified 20 -> 30 -> 20. (`51 37` = `blinking_lights` is refused here.)
    pub fn set_low_battery(&self, pct: u8) -> Result<u8> {
        self.send(&low_battery_packet(pct)?)?;
        self.read_low_battery()
    }

    /// Power-saving mode from `12 01` P7.
    pub fn read_power_saving(&self) -> Result<bool> {
        Ok(at(&self.send(&[0x12, 0x01])?, 7)? != 0)
    }

    /// `51 39 00 00 <0/1>` (AC `power_saving`); verified 0 -> 1 -> 0 at P7.
    pub fn set_power_saving(&self, on: bool) -> Result<bool> {
        self.send(&[0x51, 0x39, 0x00, 0x00, on as u8])?;
        self.read_power_saving()
    }

    /// Remap one key (`51 20 <src> 00 <dst lo> <dst hi>`, keyboard key codes,
    /// `dst == src` restores it). The keyboard cannot report bindings back.
    pub fn set_key_binding(&self, src: u8, dst: u16) -> Result<()> {
        self.send(&key_binding_packet(src, dst)?).map(|_| ())
    }

    pub fn set_oled_on(&self, on: bool) -> Result<()> {
        self.send(&[0x69, 0x00, 0x00, 0x00, on as u8]).map(|_| ())
    }

    /// 0..=100 (firmware rounds up to 25 steps).
    pub fn set_oled_brightness(&self, pct: u8) -> Result<()> {
        self.send(&[0x68, 0x00, 0x00, 0x00, pct.min(100)]).map(|_| ())
    }

    /// Built-in animation 0..=5.
    pub fn set_oled_animation(&self, i: u8) -> Result<u8> {
        if i >= OLED_ANIMATIONS {
            bail!("OLED animasyonu {i} gecersiz (0..5)");
        }
        self.send(&[0x61, 0x00, 0x00, 0x00, i])?;
        self.read_oled_animation()
    }

    /// `21 00` P4 = current built-in animation.
    pub fn read_oled_animation(&self) -> Result<u8> {
        at(&self.send(&[0x21, 0x00])?, 4)
    }

    /// `63 00 00 00 <fmt> <year lo hi> <mon> <day> <h> <m>` (fmt 0 = 24 h).
    pub fn set_oled_time(&self, year: u16, mon: u8, day: u8, h: u8, m: u8) -> Result<()> {
        let [yl, yh] = year.to_le_bytes();
        self.send(&[0x63, 0x00, 0x00, 0x00, 0, yl, yh, mon, day, h, m]).map(|_| ())
    }

    /// Returns the sleep id read back from `12 01` P6.
    pub fn set_sleep(&self, id: u8) -> Result<u8> {
        self.send(&sleep_packet(id)?)?;
        Ok(self.read_power()?.1)
    }

    /// Returns the profile read back.
    pub fn set_profile(&self, p: u8) -> Result<u8> {
        self.send(&profile_packet(p)?)?;
        Ok(self.read_state()?.profile)
    }
}

#[cfg(test)]
mod tests {
    use super::super::check_allowed;
    use super::*;

    #[test]
    fn versions_from_real_reply() {
        // `12 00` reply captured from the owner's AZOTH via OMNI (2026-11-29)
        let r = [0x12, 0x00, 0x00, 0x00, 0x08, 0x00, 0x07, 0x00, 0x06, 0x04, 0x06, 0x18, 0x00, 0x04, 0x00];
        let (k, d) = parse_versions(&r).unwrap();
        assert_eq!(k.unwrap().to_string(), "4.00.18");
        assert_eq!(d.unwrap().to_string(), "7.00.08");
    }

    const RED: Rgb = Rgb::new(0xFF, 0, 0);
    const BLUE: Rgb = Rgb::new(0, 0, 0xFF);
    const GREEN: Rgb = Rgb::new(0, 0xFF, 0);

    #[test]
    fn static_effect_bytes() {
        let p = effect_packets(&Effect::simple(FX_STATIC, Speed::Normal, 80, RED)).unwrap();
        assert_eq!(p, vec![vec![0x51, 0x2C, 0, 0, 30, 80, 0, 0, 2, 0xFF, 0, 0, 0, 0, 0, 0, 0, 0]]);
    }

    #[test]
    fn random_and_dual_colour_modes() {
        // black main colour -> colour mode 1 (random)
        let p = effect_packets(&Effect::simple(FX_BREATHING, Speed::Slow, 100, Rgb::BLACK)).unwrap();
        assert_eq!(p[0][..9], [0x51, 0x2C, 1, 0, 255, 100, 1, 0, 2]);
        // breathing with colour2 -> 16
        let e = Effect { mode: FX_BREATHING, speed: Speed::Fast, brightness: 50, color: RED, color2: BLUE, color3: GREEN };
        let p = effect_packets(&e).unwrap();
        assert_eq!(p[0], vec![0x51, 0x2C, 1, 0, 10, 50, 16, 0, 2, 0xFF, 0, 0, 0, 0, 0xFF, 0, 0, 0]);
        // colour cycle ignores colour2 for mode byte; colour3 not sent
        let e = Effect { mode: FX_COLOR_CYCLE, ..e };
        assert_eq!(p.len(), 1);
        let p = effect_packets(&e).unwrap();
        assert_eq!(p[0][6], 0);
        assert_eq!(p[0][15..18], [0, 0, 0]);
        // starry night sends background colour
        let e = Effect { mode: FX_STARRY_NIGHT, ..e };
        let p = effect_packets(&e).unwrap();
        assert_eq!(p[0][6], 16);
        assert_eq!(p[0][15..18], [0, 0xFF, 0]);
    }

    #[test]
    fn chunked_wave_and_quicksand() {
        let p = effect_packets(&Effect::simple(FX_WAVE, Speed::Normal, 70, RED)).unwrap();
        assert_eq!(
            p,
            vec![
                vec![0x51, 0x2C, 4, 2, 30, 70, 1, 0, 2, 0, 0, 0, 0, 0, 0],
                vec![0x51, 0x2C, 4, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
                vec![0x51, 0x2C, 4, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
            ]
        );
        let p = effect_packets(&Effect::simple(FX_QUICKSAND, Speed::Fast, 100, RED)).unwrap();
        assert_eq!(p.len(), 2);
        assert_eq!(p[0][..9], [0x51, 0x2C, 7, 1, 10, 100, 1, 0, 2]);
        assert_eq!(p[1][..4], [0x51, 0x2C, 7, 0]);
    }

    #[test]
    fn invalid_effects() {
        assert!(effect_packets(&Effect::simple(10, Speed::Normal, 50, RED)).is_err());
        assert!(effect_packets(&Effect::simple(15, Speed::Normal, 50, RED)).is_err());
        assert!(effect_packets(&Effect::simple(0, Speed::Normal, 101, RED)).is_err());
    }

    #[test]
    fn save_sleep_profile() {
        assert_eq!(save_lighting_packet(), [0x50, 0x55]);
        assert_eq!(sleep_packet(3).unwrap(), [0x51, 0x38, 0, 0, 3]);
        assert_eq!(sleep_packet(0xFF).unwrap(), [0x51, 0x38, 0, 0, 0xFF]);
        assert!(sleep_packet(5).is_err());
        assert_eq!(profile_packet(5).unwrap(), [0x51, 0x00, 0, 0, 5]);
        assert!(profile_packet(6).is_err());
    }

    #[test]
    fn all_builders_allowed_and_fit() {
        let mut all = vec![save_lighting_packet(), sleep_packet(0).unwrap(), profile_packet(0).unwrap(), low_battery_packet(30).unwrap(), key_binding_packet(0x1F, 0x20).unwrap()];
        for m in 0..=FX_RAIN_DROP {
            all.extend(effect_packets(&Effect::simple(m, Speed::Normal, 100, RED)).unwrap());
        }
        for p in all {
            check_allowed(&p).unwrap();
            assert!(p.len() <= 63);
        }
    }

    #[test]
    fn parsers() {
        let mut r = vec![0u8; 63];
        r[9] = FX_WAVE;
        r[10] = 6;
        assert_eq!(parse_state(&r).unwrap(), KbState { profile: 0, effect: FX_WAVE });
        r[10] = 3;
        assert_eq!(parse_state(&r).unwrap().profile, 3);
        r[10] = 0;
        assert!(parse_state(&r).is_err());

        let mut r = vec![0u8; 63];
        r[5] = 77;
        r[6] = 2;
        r[8] = 1;
        assert_eq!(parse_power(&r).unwrap(), (77, 2, true));
    }
}
