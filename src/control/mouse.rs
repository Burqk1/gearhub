//! ROG Gladius III Wireless AimPoint (0B05:1A72 dongle, 1A70 wired).
//! if0, usage page FF01, unnumbered 65-byte reports. Reply echoes P0..P1
//! (P0..P2 for `12 04 xx`); `FF AA` = NAK (mouse asleep / not supported).
//!
//! Setters write, then read back with the matching `12 xx` query and return
//! what the mouse reports. They do NOT persist; call [`Mouse::save`] (`50 03`)
//! afterwards. (G-Helper sends `50 03` after every single write.)

use super::{at, rgb_at, ver_at, Conn, FwVer, Rgb, ASUS};
use crate::hid::{Framing, Target};
use anyhow::{bail, Result};
use hidapi::HidApi;
use std::time::Duration;

pub const FRAMING: Framing = Framing { report_id: 0x00, write_len: 65, read_has_id: false };
pub const PIDS: [u16; 2] = [0x1A72, 0x1A70];
const TIMEOUT: Duration = Duration::from_millis(300);
const TRIES: u8 = 3;

pub const DPI_MIN: u32 = 100;
pub const DPI_MAX: u32 = 36_000;
pub const DPI_STEP: u32 = 50;
pub const STAGES: usize = 4;
pub const PROFILES: u8 = 5;
pub const POLLING_HZ: [u16; 4] = [125, 250, 500, 1000];

/// Lighting zones as sent in `51 28 <zone>`. `ZONE_ALL` is write-only.
pub const ZONE_LOGO: u8 = 0;
pub const ZONE_SCROLL: u8 = 1;
pub const ZONE_UNDERGLOW: u8 = 2;
pub const ZONE_ALL: u8 = 3;

/// Lighting modes (G-Helper `LightingMode`).
pub const MODE_STATIC: u8 = 0;
pub const MODE_BREATHING: u8 = 1;
pub const MODE_COLOR_CYCLE: u8 = 2;
pub const MODE_RAINBOW: u8 = 3;
pub const MODE_REACT: u8 = 4;
pub const MODE_COMET: u8 = 5;
pub const MODE_BATTERY: u8 = 6;

/// Animation speed bytes (only used by rainbow).
pub const SPEED_FAST: u8 = 5;
pub const SPEED_MEDIUM: u8 = 7;
pub const SPEED_SLOW: u8 = 9;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lighting {
    pub mode: u8,
    /// 0..=100
    pub brightness: u8,
    pub rgb: Rgb,
    /// 0 clockwise, 1 counter-clockwise (rainbow/comet only)
    pub direction: u8,
    /// random colour (comet only)
    pub random: bool,
    /// 5/7/9 fast/medium/slow (rainbow only)
    pub speed: u8,
}

impl Lighting {
    pub fn solid(mode: u8, brightness: u8, rgb: Rgb) -> Lighting {
        Lighting { mode, brightness, rgb, direction: 0, random: false, speed: SPEED_MEDIUM }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MouseSettings {
    /// active profile as reported in `12 00` P10 (0-based, 0..=4)
    pub profile: u8,
    /// active DPI stage, 1..=4
    pub dpi_stage: u8,
    pub dpi: [u32; STAGES],
    pub dpi_colors: [Rgb; STAGES],
    pub polling_hz: u16,
    /// raw debounce code 0..=7 (G-Helper: 1=8ms, 2=12ms ... 7=32ms)
    pub debounce: u8,
    pub angle_snap: bool,
    /// 0 low, 1 high
    pub lift_off: u8,
    /// power-off code (see POWER_OFF_CODES), low-battery warning %
    pub energy: Option<(u8, u8)>,
    /// action code per BUTTONS slot (`12 05`)
    pub bindings: Option<[u16; 8]>,
    /// logo, scroll wheel, underglow. `None` if that zone's read failed.
    pub lighting: [Option<Lighting>; 3],
}

// ---------------------------------------------------------------------------
// Pure encoders / packet builders (payload only, no report ID)
// ---------------------------------------------------------------------------

/// DPI -> wire value: `dpi/50 - 1` (G-Helper `(DPI - 50) / 50`). Must be a
/// multiple of 50 inside 100..=36000.
pub fn dpi_encode(dpi: u32) -> Result<u16> {
    if !(DPI_MIN..=DPI_MAX).contains(&dpi) || dpi % DPI_STEP != 0 {
        bail!("DPI {dpi} gecersiz ({DPI_MIN}..{DPI_MAX}, {DPI_STEP}'lik adim)");
    }
    Ok((dpi / DPI_STEP - 1) as u16)
}

/// Wire value -> DPI: `v*50 + 50` (verified on hardware).
pub fn dpi_decode(v: u16) -> u32 {
    v as u32 * DPI_STEP + DPI_STEP
}

fn check_stage(stage: u8) -> Result<()> {
    if !(1..=STAGES as u8).contains(&stage) {
        bail!("DPI kademesi {stage} gecersiz (1..4)");
    }
    Ok(())
}

/// `51 31 <stage-1> 00 <lo> <hi> R G B`. `rgb` is the stage colour, which the
/// same packet overwrites, so pass the value read back from `12 04 03`.
pub fn dpi_packet(stage: u8, dpi: u32, rgb: Rgb) -> Result<Vec<u8>> {
    check_stage(stage)?;
    let v = dpi_encode(dpi)?;
    let [lo, hi] = v.to_le_bytes();
    Ok(vec![0x51, 0x31, stage - 1, 0x00, lo, hi, rgb.r, rgb.g, rgb.b])
}

/// `51 31 09 00 <stage 1..4>`
pub fn dpi_stage_packet(stage: u8) -> Result<Vec<u8>> {
    check_stage(stage)?;
    Ok(vec![0x51, 0x31, 0x09, 0x00, stage])
}

pub fn polling_code(hz: u16) -> Result<u8> {
    match POLLING_HZ.iter().position(|&h| h == hz) {
        Some(i) => Ok(i as u8),
        None => bail!("polling {hz} Hz desteklenmiyor (125/250/500/1000)"),
    }
}

/// `51 31 04 00 <0..3>`
pub fn polling_packet(hz: u16) -> Result<Vec<u8>> {
    Ok(vec![0x51, 0x31, 0x04, 0x00, polling_code(hz)?])
}

/// `51 31 06 00 <0/1>`
pub fn angle_snap_packet(on: bool) -> Vec<u8> {
    vec![0x51, 0x31, 0x06, 0x00, on as u8]
}

/// `50 02 <0..4>`
pub fn profile_packet(profile: u8) -> Result<Vec<u8>> {
    if profile >= PROFILES {
        bail!("profil {profile} gecersiz (0..4)");
    }
    Ok(vec![0x50, 0x02, profile])
}

/// `51 35 FF 00 FF <0/1>` lift-off distance (0 low, 1 high).
pub fn lift_off_packet(v: u8) -> Result<Vec<u8>> {
    if v > 1 {
        bail!("kaldirma yuksekligi {v} gecersiz (0 dusuk, 1 yuksek)");
    }
    Ok(vec![0x51, 0x35, 0xFF, 0x00, 0xFF, v])
}

/// Power-off codes for `51 37` / `12 07` P5: 0..4 = 1/2/3/5/10 min, 0xFF = never.
pub const POWER_OFF_CODES: [u8; 6] = [0, 1, 2, 3, 4, 0xFF];

/// `51 37 00 00 <off> 00 <lowbat %>`; lowbat is 0 (off) or 10..50 in steps of 10.
pub fn energy_packet(off: u8, lowbat: u8) -> Result<Vec<u8>> {
    if !POWER_OFF_CODES.contains(&off) {
        bail!("kapanma kodu {off} gecersiz");
    }
    if lowbat > 50 || lowbat % 10 != 0 {
        bail!("dusuk pil esigi {lowbat} gecersiz (0,10..50)");
    }
    Ok(vec![0x51, 0x37, 0x00, 0x00, off, 0x00, lowbat])
}

/// Button slots (G-Helper `ButtonSlots`): (source code, AC label).
pub const BUTTONS: [(u16, &str); 8] = [
    (0x01F0, "Sol düğme"),
    (0x01F1, "Sağ düğme"),
    (0x01F2, "Kaydırma tıklama"),
    (0x01E4, "Geri"),
    (0x01E5, "İleri"),
    (0x01E6, "DPI anahtarı"),
    (0x01E8, "Yukarı kaydır"),
    (0x01E9, "Aşağı kaydır"),
];

/// Mouse-function action codes (G-Helper `MouseBindings`) with AC labels.
pub const ACTIONS: [(u16, &str); 11] = [
    (0x01F0, "Sol düğme"),
    (0x01F1, "Sağ düğme"),
    (0x01F2, "Kaydırma tıklama"),
    (0x01E3, "Çift tıklama"),
    (0x01E4, "Geri"),
    (0x01E5, "İleri"),
    (0x01E6, "DPI anahtarı"),
    (0x01E7, "Hedef odağı"),
    (0x01E8, "Yukarı kaydır"),
    (0x01E9, "Aşağı kaydır"),
    (0x0000, "Devre dışı"),
];

/// Multimedia action codes (G-Helper `MultimediaBindings`) with AC labels.
pub const MEDIA: [(u16, &str); 6] = [
    (0x00F0, "Oynat/Duraklat"),
    (0x00F2, "Sonraki parça"),
    (0x00F3, "Önceki parça"),
    (0x00F6, "Ses düzeyi arttır"),
    (0x00F5, "Ses düzeyi azalt"),
    (0x00F4, "Sesi Kapat"),
];

/// Keyboard-key action codes (HID usage ids, G-Helper `KeyboardBindings`).
pub const KEYS: [(u16, &str); 104] = [
    (0x0004, "A"),
    (0x0005, "B"),
    (0x0006, "C"),
    (0x0007, "D"),
    (0x0008, "E"),
    (0x0009, "F"),
    (0x000A, "G"),
    (0x000B, "H"),
    (0x000C, "I"),
    (0x000D, "J"),
    (0x000E, "K"),
    (0x000F, "L"),
    (0x0010, "M"),
    (0x0011, "N"),
    (0x0012, "O"),
    (0x0013, "P"),
    (0x0014, "Q"),
    (0x0015, "R"),
    (0x0016, "S"),
    (0x0017, "T"),
    (0x0018, "U"),
    (0x0019, "V"),
    (0x001A, "W"),
    (0x001B, "X"),
    (0x001C, "Y"),
    (0x001D, "Z"),
    (0x001E, "1"),
    (0x001F, "2"),
    (0x0020, "3"),
    (0x0021, "4"),
    (0x0022, "5"),
    (0x0023, "6"),
    (0x0024, "7"),
    (0x0025, "8"),
    (0x0026, "9"),
    (0x0027, "0"),
    (0x0028, "Enter"),
    (0x0029, "Esc"),
    (0x002A, "Geri al (Backspace)"),
    (0x002B, "Tab"),
    (0x002C, "Boşluk"),
    (0x002D, "-"),
    (0x002E, "="),
    (0x002F, "["),
    (0x0030, "]"),
    (0x0033, ";"),
    (0x0034, "'"),
    (0x0036, ","),
    (0x0037, "."),
    (0x0038, "/"),
    (0x003A, "F1"),
    (0x003B, "F2"),
    (0x003C, "F3"),
    (0x003D, "F4"),
    (0x003E, "F5"),
    (0x003F, "F6"),
    (0x0040, "F7"),
    (0x0041, "F8"),
    (0x0042, "F9"),
    (0x0043, "F10"),
    (0x0044, "F11"),
    (0x0045, "F12"),
    (0x0068, "F13"),
    (0x0069, "F14"),
    (0x006A, "F15"),
    (0x006B, "F16"),
    (0x006C, "F17"),
    (0x006D, "F18"),
    (0x006E, "F19"),
    (0x006F, "F20"),
    (0x0070, "F21"),
    (0x0071, "F22"),
    (0x0072, "F23"),
    (0x0073, "F24"),
    (0x0046, "Print Screen"),
    (0x0049, "Insert"),
    (0x004A, "Home"),
    (0x004B, "Page Up"),
    (0x004C, "Delete"),
    (0x004D, "End"),
    (0x004E, "Page Down"),
    (0x004F, "Sağ ok"),
    (0x0050, "Sol ok"),
    (0x0051, "Aşağı ok"),
    (0x0052, "Yukarı ok"),
    (0x0059, "Num 1"),
    (0x005A, "Num 2"),
    (0x005B, "Num 3"),
    (0x005C, "Num 4"),
    (0x005D, "Num 5"),
    (0x005E, "Num 6"),
    (0x005F, "Num 7"),
    (0x0060, "Num 8"),
    (0x0061, "Num 9"),
    (0x0062, "Num 0"),
    (0x0063, "Num ."),
    (0x00E0, "Sol Ctrl"),
    (0x00E1, "Sol Shift"),
    (0x00E2, "Sol Alt"),
    (0x00E3, "Sol Win"),
    (0x00E4, "Sağ Ctrl"),
    (0x00E5, "Sağ Shift"),
    (0x00E6, "Sağ Alt"),
    (0x00E7, "Sağ Win"),
];

/// `51 21 00 00 <src lo hi> <dst lo hi>`. The left button can never be
/// remapped (it would leave the user without a primary click).
pub fn binding_packet(src: u16, dst: u16) -> Result<Vec<u8>> {
    if src == 0x01F0 {
        bail!("sol dugme yeniden atanamaz");
    }
    if !BUTTONS.iter().any(|b| b.0 == src) {
        bail!("kaynak dugme 0x{src:04X} bilinmiyor");
    }
    if !ACTIONS.iter().chain(MEDIA.iter()).chain(KEYS.iter()).any(|a| a.0 == dst) {
        bail!("islev 0x{dst:04X} desteklenmiyor");
    }
    let [sl, sh] = src.to_le_bytes();
    let [dl, dh] = dst.to_le_bytes();
    Ok(vec![0x51, 0x21, 0x00, 0x00, sl, sh, dl, dh])
}

/// `12 05`: action code per slot (u16 LE at P4 + 2*slot).
pub fn parse_bindings(r: &[u8]) -> Result<[u16; 8]> {
    let mut out = [0u16; 8];
    for (i, o) in out.iter_mut().enumerate() {
        *o = u16::from_le_bytes([at(r, 4 + 2 * i)?, at(r, 5 + 2 * i)?]);
    }
    Ok(out)
}

/// `50 03` - persist current settings.
pub fn save_packet() -> Vec<u8> {
    vec![0x50, 0x03]
}

fn supports_direction(mode: u8) -> bool {
    mode == MODE_RAINBOW || mode == MODE_COMET
}
fn supports_random(mode: u8) -> bool {
    mode == MODE_COMET
}
fn supports_speed(mode: u8) -> bool {
    mode == MODE_RAINBOW
}

/// `51 28 <zone> 00 <mode> <bright> R G B <dir> <rand> <speed>`; dir/rand/speed
/// are zeroed for modes that don't use them, as G-Helper does.
pub fn lighting_packet(zone: u8, l: &Lighting) -> Result<Vec<u8>> {
    if zone > ZONE_ALL {
        bail!("bolge {zone} gecersiz (0 logo, 1 teker, 2 alt, 3 hepsi)");
    }
    if l.mode > MODE_BATTERY {
        bail!("isik modu {} gecersiz (0..6)", l.mode);
    }
    if l.brightness > 100 {
        bail!("parlaklik {} gecersiz (0..100)", l.brightness);
    }
    if supports_speed(l.mode) && ![SPEED_FAST, SPEED_MEDIUM, SPEED_SLOW].contains(&l.speed) {
        bail!("hiz {} gecersiz (5/7/9)", l.speed);
    }
    if supports_direction(l.mode) && l.direction > 1 {
        bail!("yon {} gecersiz (0/1)", l.direction);
    }
    Ok(vec![
        0x51,
        0x28,
        zone,
        0x00,
        l.mode,
        l.brightness,
        l.rgb.r,
        l.rgb.g,
        l.rgb.b,
        if supports_direction(l.mode) { l.direction } else { 0 },
        (l.random && supports_random(l.mode)) as u8,
        if supports_speed(l.mode) { l.speed } else { 0 },
    ])
}

// ---------------------------------------------------------------------------
// Pure reply parsers (payload offsets)
// ---------------------------------------------------------------------------

/// `12 00`: (profile P10, DPI stage P11)
pub fn parse_profile(r: &[u8]) -> Result<(u8, u8)> {
    Ok((at(r, 10)?, at(r, 11)?))
}

/// `12 00`: mouse firmware P4..P6, receiver firmware P14..P16 (LE, BCD).
/// Matches AC's `rf_version` 3.00.05 / `version` 2.00.11 on the owner's
/// mouse, and the `P711_MOUSE_V03_xx_xx.bin` naming in ASUS's updater.
pub fn parse_versions(r: &[u8]) -> Result<(Option<FwVer>, Option<FwVer>)> {
    Ok((ver_at(r, 4, 3)?, ver_at(r, 14, 3)?))
}

/// `12 04 02`: DPI u16 LE at P4+4i
pub fn parse_dpis(r: &[u8]) -> Result<[u32; STAGES]> {
    let mut out = [0; STAGES];
    for (i, o) in out.iter_mut().enumerate() {
        let p = 4 + 4 * i;
        *o = dpi_decode(u16::from_le_bytes([at(r, p)?, at(r, p + 1)?]));
    }
    Ok(out)
}

/// `12 04 03`: stage colours RGB at P4+3i
pub fn parse_dpi_colors(r: &[u8]) -> Result<[Rgb; STAGES]> {
    let mut out = [Rgb::BLACK; STAGES];
    for (i, o) in out.iter_mut().enumerate() {
        *o = rgb_at(r, 4 + 3 * i)?;
    }
    Ok(out)
}

/// `12 04 00`: (polling Hz from P12&7, debounce P14, angle snap P16)
pub fn parse_general(r: &[u8]) -> Result<(u16, u8, bool)> {
    let code = (at(r, 12)? & 7) as usize;
    let hz = POLLING_HZ.get(code).copied().unwrap_or(0);
    Ok((hz, at(r, 14)?, at(r, 16)? == 1))
}

/// `12 06`: lift-off P7
/// `12 07`: (power-off code P5, low-battery % P6).
pub fn parse_energy(r: &[u8]) -> Result<(u8, u8)> {
    Ok((at(r, 5)?, at(r, 6)?))
}

pub fn parse_lift_off(r: &[u8]) -> Result<u8> {
    at(r, 7)
}

/// `12 03 <zone>`: mode P4, bright P5, RGB P6..8, dir P10, rand P11, speed P12
/// (the read layout has one extra byte at P9 compared with the write).
pub fn parse_lighting(r: &[u8]) -> Result<Lighting> {
    Ok(Lighting {
        mode: at(r, 4)?,
        brightness: at(r, 5)?,
        rgb: rgb_at(r, 6)?,
        direction: at(r, 10)?,
        random: at(r, 11)? == 1,
        speed: at(r, 12)?,
    })
}

// ---------------------------------------------------------------------------
// Device
// ---------------------------------------------------------------------------

pub struct Mouse {
    conn: Conn,
}

impl Mouse {
    pub fn open(api: &HidApi) -> Result<Mouse> {
        let targets: Vec<Target> = PIDS
            .iter()
            .map(|&pid| Target { vid: ASUS, pid, usage_page: Some(0xFF01), interface: Some(0), label: "" })
            .collect();
        Ok(Mouse { conn: Conn::open(api, &targets, FRAMING, TIMEOUT, TRIES)? })
    }

    fn query(&self, cmd: &[u8]) -> Result<Vec<u8>> {
        self.conn.send(cmd, cmd.len().min(3))
    }

    fn write(&self, pkt: &[u8]) -> Result<()> {
        self.conn.send(pkt, 2).map(|_| ())
    }

    /// (mouse firmware, its 2.4 GHz receiver firmware) from `12 00`.
    pub fn read_versions(&self) -> Result<(Option<FwVer>, Option<FwVer>)> {
        parse_versions(&self.query(&[0x12, 0x00])?)
    }

    pub fn read_profile(&self) -> Result<(u8, u8)> {
        parse_profile(&self.query(&[0x12, 0x00])?)
    }
    pub fn read_dpis(&self) -> Result<[u32; STAGES]> {
        parse_dpis(&self.query(&[0x12, 0x04, 0x02])?)
    }
    pub fn read_dpi_colors(&self) -> Result<[Rgb; STAGES]> {
        parse_dpi_colors(&self.query(&[0x12, 0x04, 0x03])?)
    }
    pub fn read_general(&self) -> Result<(u16, u8, bool)> {
        parse_general(&self.query(&[0x12, 0x04, 0x00])?)
    }
    pub fn read_bindings(&self) -> Result<[u16; 8]> {
        parse_bindings(&self.query(&[0x12, 0x05, 0x00, 0x00, 0x00])?)
    }

    /// Remap button `src` to action `dst`; returns all bindings read back.
    pub fn set_binding(&self, src: u16, dst: u16) -> Result<[u16; 8]> {
        self.write(&binding_packet(src, dst)?)?;
        self.read_bindings()
    }

    /// (power-off code, low-battery %)
    pub fn read_energy(&self) -> Result<(u8, u8)> {
        parse_energy(&self.query(&[0x12, 0x07])?)
    }

    pub fn set_energy(&self, off: u8, lowbat: u8) -> Result<(u8, u8)> {
        self.write(&energy_packet(off, lowbat)?)?;
        self.read_energy()
    }

    pub fn set_lift_off(&self, v: u8) -> Result<u8> {
        self.write(&lift_off_packet(v)?)?;
        self.read_lift_off()
    }

    pub fn read_lift_off(&self) -> Result<u8> {
        parse_lift_off(&self.query(&[0x12, 0x06])?)
    }
    /// zone 0..=2 (ZONE_ALL reads zone 0, as G-Helper does)
    pub fn read_lighting(&self, zone: u8) -> Result<Lighting> {
        let z = if zone == ZONE_ALL { 0 } else { zone };
        if z > ZONE_UNDERGLOW {
            bail!("bolge {zone} gecersiz");
        }
        // Echo only `12 03`: G-Helper matches two command bytes for this read.
        parse_lighting(&self.conn.send(&[0x12, 0x03, z], 2)?)
    }

    pub fn read_settings(&self) -> Result<MouseSettings> {
        let (profile, dpi_stage) = self.read_profile()?;
        let dpi = self.read_dpis()?;
        let dpi_colors = self.read_dpi_colors()?;
        let (polling_hz, debounce, angle_snap) = self.read_general()?;
        let lift_off = self.read_lift_off()?;
        let mut lighting = [None; 3];
        for (z, slot) in lighting.iter_mut().enumerate() {
            *slot = self.read_lighting(z as u8).ok();
        }
        let energy = self.read_energy().ok();
        let bindings = self.read_bindings().ok();
        Ok(MouseSettings { profile, dpi_stage, dpi, dpi_colors, polling_hz, debounce, angle_snap, lift_off, energy, bindings, lighting })
    }

    /// Set the DPI of `stage` (1..=4), keeping its colour. Returns the DPI read back.
    pub fn set_dpi(&self, stage: u8, dpi: u32) -> Result<u32> {
        check_stage(stage)?;
        dpi_encode(dpi)?;
        let colors = self.read_dpi_colors()?;
        self.write(&dpi_packet(stage, dpi, colors[stage as usize - 1])?)?;
        Ok(self.read_dpis()?[stage as usize - 1])
    }

    /// Returns the active stage read back (1..=4).
    pub fn set_dpi_stage(&self, stage: u8) -> Result<u8> {
        self.write(&dpi_stage_packet(stage)?)?;
        Ok(self.read_profile()?.1)
    }

    /// Returns the polling rate read back in Hz.
    pub fn set_polling(&self, hz: u16) -> Result<u16> {
        self.write(&polling_packet(hz)?)?;
        Ok(self.read_general()?.0)
    }

    pub fn set_angle_snap(&self, on: bool) -> Result<bool> {
        self.write(&angle_snap_packet(on))?;
        Ok(self.read_general()?.2)
    }

    /// Returns the profile read back.
    pub fn set_profile(&self, profile: u8) -> Result<u8> {
        self.write(&profile_packet(profile)?)?;
        Ok(self.read_profile()?.0)
    }

    /// Returns the zone's lighting read back (zone 0 for ZONE_ALL).
    pub fn set_lighting(&self, zone: u8, l: &Lighting) -> Result<Lighting> {
        self.write(&lighting_packet(zone, l)?)?;
        self.read_lighting(zone)
    }

    /// `50 03` - persist to the mouse's flash.
    pub fn save(&self) -> Result<()> {
        self.write(&save_packet())
    }
}

#[cfg(test)]
mod tests {
    use super::super::check_allowed;
    use super::*;

    #[test]
    fn versions_from_real_reply() {
        // `12 00` reply captured from the owner's GLADIUS III (2026-11-29)
        let r = [0x12, 0x00, 0x00, 0x00, 0x05, 0x00, 0x03, 0x00, 0x05, 0x07, 0x02, 0x03, 0xFF, 0xFF, 0x11, 0x00, 0x02, 0x00];
        let (m, d) = parse_versions(&r).unwrap();
        assert_eq!(m.unwrap().to_string(), "3.00.05");
        assert_eq!(d.unwrap().to_string(), "2.00.11");
        assert!(parse_versions(&r[..10]).is_err());
    }

    #[test]
    fn dpi_encoding_matches_ghelper_and_decode() {
        // G-Helper: (DPI - 50) / 50
        for dpi in (DPI_MIN..=DPI_MAX).step_by(DPI_STEP as usize) {
            let v = dpi_encode(dpi).unwrap();
            assert_eq!(v as u32, (dpi - 50) / 50);
            assert_eq!(dpi_decode(v), dpi);
        }
        assert_eq!(dpi_encode(100).unwrap(), 1);
        assert_eq!(dpi_encode(800).unwrap(), 15);
        assert_eq!(dpi_encode(36_000).unwrap(), 719);
        for bad in [0, 50, 99, 125, 36_050, 40_000] {
            assert!(dpi_encode(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn dpi_packet_bytes() {
        // stage 2, 1600 dpi -> v=31=0x1F, colour kept
        assert_eq!(
            dpi_packet(2, 1600, Rgb::new(0xFF, 0x80, 0x00)).unwrap(),
            [0x51, 0x31, 0x01, 0x00, 0x1F, 0x00, 0xFF, 0x80, 0x00]
        );
        // 26000 -> 519 = 0x0207
        assert_eq!(dpi_packet(4, 26_000, Rgb::BLACK).unwrap(), [0x51, 0x31, 0x03, 0x00, 0x07, 0x02, 0, 0, 0]);
        assert!(dpi_packet(0, 800, Rgb::BLACK).is_err());
        assert!(dpi_packet(5, 800, Rgb::BLACK).is_err());
    }

    #[test]
    fn stage_polling_snap_profile_save() {
        assert_eq!(dpi_stage_packet(3).unwrap(), [0x51, 0x31, 0x09, 0x00, 0x03]);
        assert!(dpi_stage_packet(0).is_err());
        assert_eq!(polling_packet(125).unwrap(), [0x51, 0x31, 0x04, 0x00, 0]);
        assert_eq!(polling_packet(1000).unwrap(), [0x51, 0x31, 0x04, 0x00, 3]);
        assert!(polling_packet(2000).is_err());
        assert_eq!(angle_snap_packet(true), [0x51, 0x31, 0x06, 0x00, 1]);
        assert_eq!(angle_snap_packet(false), [0x51, 0x31, 0x06, 0x00, 0]);
        assert_eq!(profile_packet(4).unwrap(), [0x50, 0x02, 4]);
        assert!(profile_packet(5).is_err());
        assert_eq!(save_packet(), [0x50, 0x03]);
    }

    #[test]
    fn lighting_packet_bytes() {
        let red = Rgb::new(0xFF, 0, 0);
        // static: dir/rand/speed zeroed even if set
        let l = Lighting { mode: MODE_STATIC, brightness: 50, rgb: red, direction: 1, random: true, speed: 9 };
        assert_eq!(lighting_packet(ZONE_LOGO, &l).unwrap(), [0x51, 0x28, 0, 0, 0, 50, 0xFF, 0, 0, 0, 0, 0]);
        // rainbow: direction + speed kept, random dropped
        let l = Lighting { mode: MODE_RAINBOW, brightness: 100, rgb: Rgb::BLACK, direction: 1, random: true, speed: SPEED_SLOW };
        assert_eq!(lighting_packet(ZONE_ALL, &l).unwrap(), [0x51, 0x28, 3, 0, 3, 100, 0, 0, 0, 1, 0, 9]);
        // comet: direction + random kept, speed dropped
        let l = Lighting { mode: MODE_COMET, brightness: 25, rgb: red, direction: 0, random: true, speed: SPEED_FAST };
        assert_eq!(lighting_packet(ZONE_UNDERGLOW, &l).unwrap(), [0x51, 0x28, 2, 0, 5, 25, 0xFF, 0, 0, 0, 1, 0]);
        assert!(lighting_packet(4, &Lighting::solid(0, 10, red)).is_err());
        assert!(lighting_packet(0, &Lighting::solid(7, 10, red)).is_err());
        assert!(lighting_packet(0, &Lighting::solid(0, 101, red)).is_err());
    }

    #[test]
    fn all_builders_are_allowed() {
        let pk = [
            dpi_packet(1, 800, Rgb::BLACK).unwrap(),
            dpi_stage_packet(1).unwrap(),
            polling_packet(500).unwrap(),
            angle_snap_packet(true),
            profile_packet(0).unwrap(),
            save_packet(),
            lighting_packet(0, &Lighting::solid(0, 10, Rgb::BLACK)).unwrap(),
        ];
        for p in pk {
            check_allowed(&p).unwrap();
            assert!(p.len() <= FRAMING.write_len - 1);
        }
    }

    #[test]
    fn parsers() {
        let mut r = vec![0u8; 64];
        r[..3].copy_from_slice(&[0x12, 0x04, 0x02]);
        // stages 400 / 800 / 1600 / 26000
        for (i, v) in [7u16, 15, 31, 519].iter().enumerate() {
            r[4 + 4 * i..6 + 4 * i].copy_from_slice(&v.to_le_bytes());
        }
        assert_eq!(parse_dpis(&r).unwrap(), [400, 800, 1600, 26_000]);

        let mut r = vec![0u8; 64];
        r[4..7].copy_from_slice(&[1, 2, 3]);
        r[13..16].copy_from_slice(&[7, 8, 9]);
        let c = parse_dpi_colors(&r).unwrap();
        assert_eq!(c[0], Rgb::new(1, 2, 3));
        assert_eq!(c[3], Rgb::new(7, 8, 9));

        let mut r = vec![0u8; 64];
        r[12] = 0xF3; // high nibble ignored
        r[14] = 2;
        r[16] = 1;
        assert_eq!(parse_general(&r).unwrap(), (1000, 2, true));

        let mut r = vec![0u8; 64];
        r[10] = 2;
        r[11] = 3;
        assert_eq!(parse_profile(&r).unwrap(), (2, 3));

        let mut r = vec![0u8; 64];
        r[4..13].copy_from_slice(&[3, 80, 1, 2, 3, 0xEE, 1, 0, 9]);
        assert_eq!(
            parse_lighting(&r).unwrap(),
            Lighting { mode: 3, brightness: 80, rgb: Rgb::new(1, 2, 3), direction: 1, random: false, speed: 9 }
        );

        assert!(parse_dpis(&[0x12, 0x04, 0x02, 0, 1]).is_err());
    }
}
