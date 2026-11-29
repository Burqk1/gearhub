//! ROG Delta II (0B05:1AFA). Usage page FF00, report ID 0xCC, 64 bytes
//! including the ID. Every command is echoed (P0..P1); `FF AA` at P0..P1 or
//! at P4..P5 is a NAK.
//!
//! There is no save command for the headset (settings are kept by the
//! device). `50 40` is a FACTORY RESET on this device and is blocked by the
//! allow-list in `control::check_allowed`. EQ, sidetone and mic noise
//! reduction use a few exact `41 xx` / `61 11` commands (G-Helper `AsusHeadset`),
//! allowed for this device only through [`EXTRA`].

use super::{at, rgb_at, ver_at, Conn, FwVer, Rgb, ASUS};
use crate::hid::{Framing, Target};
use anyhow::{bail, Result};
use hidapi::HidApi;
use std::time::Duration;

pub const FRAMING: Framing = Framing { report_id: 0xCC, write_len: 64, read_has_id: true };
pub const PID: u16 = 0x1AFA;
const TIMEOUT: Duration = Duration::from_millis(2000);
const TRIES: u8 = 2;

/// Lighting modes for `51 28` (G-Helper `HeadsetLightingMode`).
pub const MODE_STATIC: u8 = 1;
pub const MODE_BREATHING: u8 = 2;
pub const MODE_STROBING: u8 = 3;
pub const MODE_COLOR_CYCLE: u8 = 4;
pub const MODE_RAINBOW: u8 = 5;

/// Extra Delta II commands (exact 2-byte prefixes): mic noise reduction
/// `41 02`/`41 10` (read `41 20`), EQ on `41 03`, EQ table `41 04`, EQ band
/// `41 06`, sidetone on `41 11`, sidetone level `61 11`.
pub const EXTRA: [[u8; 2]; 8] = [[0x41, 0x02], [0x41, 0x03], [0x41, 0x04], [0x41, 0x06], [0x41, 0x10], [0x41, 0x11], [0x41, 0x20], [0x61, 0x11]];

pub const EQ_BANDS: usize = 10;
pub const MAX_SIDETONE: u8 = 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HeadsetAudio {
    /// `12 21` P4 / gains P5..P14 (0..=100, 50 = flat)
    pub eq_on: bool,
    pub eq: [u8; EQ_BANDS],
    /// `12 24` P4 / `12 19` P4 (0..=20)
    pub sidetone_on: bool,
    pub sidetone: u8,
    /// `41 20` P4 / P5 (0..=2)
    pub nr_on: bool,
    pub nr: u8,
}

/// Sleep timer values in minutes (0 = never), as G-Helper offers them.
pub const SLEEP_MINUTES: [u8; 6] = [2, 3, 5, 10, 15, 0];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HeadsetLighting {
    /// `12 13` P4 != 0
    pub on: bool,
    /// `12 03` P4 (1..=5)
    pub mode: u8,
    /// `12 03` P5, 0..=100
    pub brightness: u8,
    /// `12 03` P6..8
    pub rgb: Rgb,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HeadsetPower {
    /// minutes, 0 = never (P4)
    pub sleep: u8,
    pub battery: u8,
    pub low_battery: u8,
    /// low-battery voice prompt (P7 == 1)
    pub prompt: bool,
}

// ---------------------------------------------------------------------------
// Pure packet builders (payload only)
// ---------------------------------------------------------------------------

/// `51 10 00 00 <01/00>`
pub fn light_on_packet(on: bool) -> Vec<u8> {
    vec![0x51, 0x10, 0x00, 0x00, on as u8]
}

/// `51 28 00 00 <mode 1..5> <bright> R G B`
pub fn lighting_packet(mode: u8, brightness: u8, rgb: Rgb) -> Result<Vec<u8>> {
    if !(MODE_STATIC..=MODE_RAINBOW).contains(&mode) {
        bail!("isik modu {mode} gecersiz (1..5)");
    }
    if brightness > 100 {
        bail!("parlaklik {brightness} gecersiz (0..100)");
    }
    Ok(vec![0x51, 0x28, 0x00, 0x00, mode, brightness, rgb.r, rgb.g, rgb.b])
}

/// `51 37 00 00 <sleep> <lowbat> <prompt>`
pub fn energy_packet(sleep_min: u8, low_battery: u8, prompt: bool) -> Result<Vec<u8>> {
    if !SLEEP_MINUTES.contains(&sleep_min) {
        bail!("uyku suresi {sleep_min} dk gecersiz (2/3/5/10/15/0)");
    }
    if low_battery > 100 {
        bail!("dusuk pil esigi {low_battery} gecersiz");
    }
    Ok(vec![0x51, 0x37, 0x00, 0x00, sleep_min, low_battery, prompt as u8])
}

// ---------------------------------------------------------------------------
// Pure reply parsers
// ---------------------------------------------------------------------------

fn check_inner_nak(r: &[u8]) -> Result<()> {
    if r.get(4) == Some(&0xFF) && r.get(5) == Some(&0xAA) {
        bail!("kulaklik reddetti (FF AA) - kapali veya bagli degil olabilir");
    }
    Ok(())
}

/// `12 13`: on/off at P4
pub fn parse_light_status(r: &[u8]) -> Result<bool> {
    check_inner_nak(r)?;
    Ok(at(r, 4)? != 0)
}

/// `12 03`: (mode P4, brightness P5, RGB P6..8)
pub fn parse_light_config(r: &[u8]) -> Result<(u8, u8, Rgb)> {
    check_inner_nak(r)?;
    Ok((at(r, 4)?, at(r, 5)?, rgb_at(r, 6)?))
}

/// `12 00`: receiver firmware P4..P7, "USB FW" P8..P11 (LE, BCD).
/// Matches AC's `dongleVersion` / `USB FW` 00.04.09.00 on the owner's DELTA II.
pub fn parse_versions(r: &[u8]) -> Result<(Option<FwVer>, Option<FwVer>)> {
    Ok((ver_at(r, 4, 4)?, ver_at(r, 8, 4)?))
}

/// `12 07`: sleep P4, battery P5, low-battery P6, prompt P7
pub fn parse_power(r: &[u8]) -> Result<HeadsetPower> {
    check_inner_nak(r)?;
    Ok(HeadsetPower { sleep: at(r, 4)?, battery: at(r, 5)?, low_battery: at(r, 6)?, prompt: at(r, 7)? == 1 })
}

// ---------------------------------------------------------------------------
// Device
// ---------------------------------------------------------------------------

pub struct Headset {
    conn: Conn,
}

impl Headset {
    pub fn open(api: &HidApi) -> Result<Headset> {
        let t = [Target { vid: ASUS, pid: PID, usage_page: Some(0xFF00), interface: None, label: "" }];
        Ok(Headset { conn: Conn::open(api, &t, FRAMING, TIMEOUT, TRIES)?.with_extra(&EXTRA) })
    }

    fn send(&self, p: &[u8]) -> Result<Vec<u8>> {
        let r = self.conn.send(p, 2)?;
        check_inner_nak(&r)?;
        Ok(r)
    }

    /// (receiver firmware, USB firmware) from `12 00`.
    pub fn read_versions(&self) -> Result<(Option<FwVer>, Option<FwVer>)> {
        parse_versions(&self.send(&[0x12, 0x00])?)
    }

    pub fn read_lighting(&self) -> Result<HeadsetLighting> {
        let on = parse_light_status(&self.send(&[0x12, 0x13])?)?;
        let (mode, brightness, rgb) = parse_light_config(&self.send(&[0x12, 0x03])?)?;
        Ok(HeadsetLighting { on, mode, brightness, rgb })
    }

    pub fn read_power(&self) -> Result<HeadsetPower> {
        parse_power(&self.send(&[0x12, 0x07])?)
    }

    /// Returns the on/off state read back.
    pub fn set_light_on(&self, on: bool) -> Result<bool> {
        self.send(&light_on_packet(on))?;
        parse_light_status(&self.send(&[0x12, 0x13])?)
    }

    /// Set mode/brightness/colour. Like G-Helper, turns the light on first if
    /// it is off. Returns the lighting read back.
    pub fn set_lighting(&self, mode: u8, brightness: u8, rgb: Rgb) -> Result<HeadsetLighting> {
        let pkt = lighting_packet(mode, brightness, rgb)?;
        if !parse_light_status(&self.send(&[0x12, 0x13])?)? {
            self.send(&light_on_packet(true))?;
        }
        self.send(&pkt)?;
        self.read_lighting()
    }

    /// Set the sleep timer (minutes, 0 = never), preserving the low-battery
    /// threshold and voice-prompt flag. Returns the power state read back.
    /// Low-battery lighting warning % (sleep timer and voice prompt kept).
    pub fn set_low_battery(&self, pct: u8) -> Result<HeadsetPower> {
        let cur = self.read_power()?;
        self.send(&energy_packet(cur.sleep, pct, cur.prompt)?)?;
        self.read_power()
    }

    pub fn read_audio(&self) -> Result<HeadsetAudio> {
        let e = self.send(&[0x12, 0x21])?;
        let mut eq = [0u8; EQ_BANDS];
        for (i, g) in eq.iter_mut().enumerate() {
            *g = at(&e, 5 + i)?.min(100);
        }
        let st = self.send(&[0x12, 0x24])?;
        let lv = self.send(&[0x12, 0x19])?;
        let nr = self.send(&[0x41, 0x20])?;
        Ok(HeadsetAudio {
            eq_on: at(&e, 4)? == 1,
            eq,
            sidetone_on: at(&st, 4)? == 1,
            sidetone: at(&lv, 4)?.min(MAX_SIDETONE),
            nr_on: at(&nr, 4)? == 1,
            nr: at(&nr, 5)?.min(2),
        })
    }

    pub fn set_eq_on(&self, on: bool) -> Result<HeadsetAudio> {
        self.send(&[0x41, 0x03, 0x00, 0x00, on as u8])?;
        self.read_audio()
    }

    /// Full 10-band table (0..=100 each). Like G-Helper: enable, pause, send
    /// the table, then every band again (the first table is ignored).
    pub fn set_eq(&self, gains: [u8; EQ_BANDS]) -> Result<HeadsetAudio> {
        if gains.iter().any(|g| *g > 100) {
            bail!("EQ kazanci 0..100 olmali");
        }
        self.send(&[0x41, 0x03, 0x00, 0x00, 0x01])?;
        std::thread::sleep(Duration::from_millis(100));
        let mut t = vec![0x41, 0x04, 0x00, 0x00];
        t.extend_from_slice(&gains);
        self.send(&t)?;
        for (b, g) in gains.iter().enumerate() {
            self.send(&[0x41, 0x06, 0x00, 0x00, b as u8, *g])?;
        }
        self.read_audio()
    }

    pub fn set_sidetone(&self, on: bool, level: u8) -> Result<HeadsetAudio> {
        if level > MAX_SIDETONE {
            bail!("sidetone {level} gecersiz (0..20)");
        }
        self.send(&[0x41, 0x11, 0x00, 0x00, on as u8])?;
        self.send(&[0x61, 0x11, 0x00, 0x00, level])?;
        self.read_audio()
    }

    /// Mic noise reduction, level 0..=2.
    pub fn set_noise_reduction(&self, on: bool, level: u8) -> Result<HeadsetAudio> {
        if level > 2 {
            bail!("gurultu azaltma seviyesi {level} gecersiz (0..2)");
        }
        self.send(&[0x41, 0x02, 0x00, 0x00, on as u8])?;
        self.send(&[0x41, 0x10, 0x00, 0x00, level])?;
        self.read_audio()
    }

    pub fn set_sleep(&self, minutes: u8) -> Result<HeadsetPower> {
        let cur = self.read_power()?;
        self.send(&energy_packet(minutes, cur.low_battery, cur.prompt)?)?;
        self.read_power()
    }
}

#[cfg(test)]
mod tests {
    use super::super::check_allowed;
    use super::*;

    #[test]
    fn versions_from_real_reply() {
        // `12 00` reply captured from the owner's DELTA II (2026-11-29)
        let r = [0x12, 0x00, 0x00, 0x00, 0x00, 0x09, 0x04, 0x00, 0x00, 0x09, 0x04, 0x00, 0x00];
        let (d, u) = parse_versions(&r).unwrap();
        assert_eq!(d.unwrap().to_string(), "00.04.09.00");
        assert_eq!(u.unwrap().to_string(), "00.04.09.00");
    }

    #[test]
    fn packets_match_ghelper() {
        assert_eq!(light_on_packet(true), [0x51, 0x10, 0, 0, 1]);
        assert_eq!(light_on_packet(false), [0x51, 0x10, 0, 0, 0]);
        assert_eq!(
            lighting_packet(MODE_BREATHING, 75, Rgb::new(0x10, 0x20, 0x30)).unwrap(),
            [0x51, 0x28, 0, 0, 2, 75, 0x10, 0x20, 0x30]
        );
        assert!(lighting_packet(0, 50, Rgb::BLACK).is_err());
        assert!(lighting_packet(6, 50, Rgb::BLACK).is_err());
        assert!(lighting_packet(1, 101, Rgb::BLACK).is_err());
        assert_eq!(energy_packet(10, 20, true).unwrap(), [0x51, 0x37, 0, 0, 10, 20, 1]);
        assert_eq!(energy_packet(0, 0, false).unwrap(), [0x51, 0x37, 0, 0, 0, 0, 0]);
        assert!(energy_packet(4, 20, true).is_err());
    }

    #[test]
    fn builders_allowed_and_reset_blocked() {
        for p in [light_on_packet(true), lighting_packet(1, 100, Rgb::BLACK).unwrap(), energy_packet(5, 10, true).unwrap()] {
            check_allowed(&p).unwrap();
            assert!(p.len() <= 63);
        }
        assert!(check_allowed(&[0x50, 0x40]).is_err());
        // EQ is only allowed through this device's extra list
        assert!(check_allowed(&[0x41, 0x03, 0, 0, 1]).is_err());
        assert!(super::super::check_allowed_for(&[0x41, 0x03, 0, 0, 1], &EXTRA).is_ok());
        assert!(super::super::check_allowed_for(&[0x41, 0x05, 0, 0, 1], &EXTRA).is_err());
        assert!(super::super::check_allowed_for(&[0x50, 0x40], &EXTRA).is_err());
    }

    #[test]
    fn parsers() {
        let mut r = vec![0u8; 63];
        r[..2].copy_from_slice(&[0x12, 0x03]);
        r[4..9].copy_from_slice(&[3, 60, 1, 2, 3]);
        assert_eq!(parse_light_config(&r).unwrap(), (3, 60, Rgb::new(1, 2, 3)));

        let mut r = vec![0u8; 63];
        r[4] = 1;
        assert!(parse_light_status(&r).unwrap());

        let mut r = vec![0u8; 63];
        r[4..8].copy_from_slice(&[5, 77, 20, 1]);
        assert_eq!(parse_power(&r).unwrap(), HeadsetPower { sleep: 5, battery: 77, low_battery: 20, prompt: true });

        let mut r = vec![0u8; 63];
        r[4] = 0xFF;
        r[5] = 0xAA;
        assert!(parse_power(&r).is_err());
    }
}
