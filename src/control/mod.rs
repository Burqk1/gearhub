//! Write-side control for the ASUS peripherals (mouse, keyboard, headset).
//!
//! Every packet goes through [`Conn::send`], which refuses anything not on
//! the allow-list in docs/PROTOCOLS.md (`12 xx`, `50 02`, `50 03`, `50 55`,
//! `51 xx`, `C0 81`) plus a short per-device list of exact 2-byte commands
//! (see each device module), and refuses `50 40` (Delta II factory reset)
//! explicitly, even if a device list named it.
//! Packet builders are pure functions so they can be unit-tested without
//! touching hardware. Byte layouts were cross-checked against G-Helper
//! (GPL-3.0, pinned in PROTOCOLS.md); this is an independent implementation.
//!
//! Offsets in this module are payload offsets (P0 = first byte after the
//! report ID). G-Helper indexes its buffers with the report ID at [0], so a
//! G-Helper `packet[n]` is our `P(n-1)`.

#![allow(dead_code)]

pub mod headset;
pub mod keyboard;
pub mod mouse;

use crate::hid::{self, Framing, Target};
use anyhow::{anyhow, bail, Result};
use hidapi::{HidApi, HidDevice};
use std::time::Duration;

pub const ASUS: u16 = 0x0B05;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    pub const BLACK: Rgb = Rgb { r: 0, g: 0, b: 0 };

    pub const fn new(r: u8, g: u8, b: u8) -> Rgb {
        Rgb { r, g, b }
    }

    pub fn is_black(self) -> bool {
        self.r == 0 && self.g == 0 && self.b == 0
    }
}

/// Firmware version as numeric parts, e.g. `3.00.05` = [3, 0, 5].
/// Ordered part by part, so `3.00.10 > 3.00.05`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct FwVer(pub Vec<u16>);

impl FwVer {
    /// Version bytes as the device reports them, most significant first.
    /// The bytes are BCD (`0x11` = 11), matching what Armoury Crate shows.
    pub fn from_bcd(bytes: &[u8]) -> FwVer {
        FwVer(bytes.iter().map(|&b| (b >> 4) as u16 * 10 + (b & 0x0F) as u16).collect())
    }

    /// Parse `V03_00_10` / `3.00.10` style text.
    pub fn parse(s: &str) -> Option<FwVer> {
        let s = s.trim().trim_start_matches(['V', 'v']);
        let parts: Option<Vec<u16>> = s.split(['_', '.']).map(|p| p.parse().ok()).collect();
        parts.filter(|p| p.len() >= 2).map(FwVer)
    }
}

impl std::fmt::Display for FwVer {
    /// `3.00.05` (three parts, like AC) or `00.04.09.00` (four parts, headset).
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        for (i, p) in self.0.iter().enumerate() {
            if i > 0 {
                f.write_str(".")?;
            }
            if i == 0 && self.0.len() == 3 {
                write!(f, "{p}")?;
            } else {
                write!(f, "{p:02}")?;
            }
        }
        Ok(())
    }
}

/// Allow-list from docs/PROTOCOLS.md. Anything else is refused before it
/// reaches the device.
pub fn check_allowed(payload: &[u8]) -> Result<()> {
    match payload {
        [0x50, 0x40, ..] => bail!("50 40 (fabrika sifirlama) kesinlikle yasak"),
        [0x12, _, ..]
        | [0x50, 0x02, ..]
        | [0x50, 0x03, ..]
        | [0x50, 0x55, ..]
        | [0x51, _, ..]
        | [0xC0, 0x81, ..] => Ok(()),
        _ => bail!(
            "izin verilmeyen komut: {}",
            hid::hex(&payload[..payload.len().min(2)])
        ),
    }
}

/// Device-specific extra commands, matched on their exact first two bytes.
/// The common list above is always checked first, so `50 40` stays refused.
pub fn check_allowed_for(payload: &[u8], extra: &[[u8; 2]]) -> Result<()> {
    if matches!(payload, [0x50, 0x40, ..]) {
        bail!("50 40 (fabrika sifirlama) kesinlikle yasak");
    }
    if payload.len() >= 2 && extra.iter().any(|e| e[..] == payload[..2]) {
        return Ok(());
    }
    check_allowed(payload)
}

/// Byte at payload offset `i`, or an error if the reply was too short.
pub(crate) fn at(r: &[u8], i: usize) -> Result<u8> {
    r.get(i)
        .copied()
        .ok_or_else(|| anyhow!("cevap cok kisa ({} bayt, P{i} gerekli)", r.len()))
}

/// Version stored little-endian at payload `P(i)..P(i+n)`; None if all zero.
pub(crate) fn ver_at(r: &[u8], i: usize, n: usize) -> Result<Option<FwVer>> {
    let mut b = r.get(i..i + n).ok_or_else(|| anyhow!("cevap cok kisa ({} bayt, P{i}..P{} gerekli)", r.len(), i + n - 1))?.to_vec();
    b.reverse();
    Ok(if b.iter().all(|&x| x == 0) { None } else { Some(FwVer::from_bcd(&b)) })
}

pub(crate) fn rgb_at(r: &[u8], i: usize) -> Result<Rgb> {
    Ok(Rgb::new(at(r, i)?, at(r, i + 1)?, at(r, i + 2)?))
}

/// True if the error (anywhere in its context chain) is the device's
/// `FF AA` NAK, e.g. the mouse is asleep. Callers can use this to show
/// "wake the device" instead of a generic failure.
pub fn is_nak(e: &anyhow::Error) -> bool {
    format!("{e:#}").contains("FF AA")
}

/// An opened vendor collection plus how to talk to it.
pub struct Conn {
    dev: HidDevice,
    framing: Framing,
    timeout: Duration,
    tries: u8,
    extra: &'static [[u8; 2]],
}

impl Conn {
    /// Open the first collection matching any of `targets`.
    pub fn open(api: &HidApi, targets: &[Target], framing: Framing, timeout: Duration, tries: u8) -> Result<Conn> {
        let mut last = anyhow!("cihaz bulunamadi");
        for t in targets {
            for info in hid::find(api, t) {
                match hid::open(api, info) {
                    Ok(dev) => return Ok(Conn { dev, framing, timeout, tries: tries.max(1), extra: &[] }),
                    Err(e) => last = e,
                }
            }
        }
        Err(last)
    }

    /// Allow these extra 2-byte command prefixes on this connection only.
    pub fn with_extra(mut self, extra: &'static [[u8; 2]]) -> Conn {
        self.extra = extra;
        self
    }

    /// Max payload bytes per packet (write length minus the report-ID byte).
    pub fn max_payload(&self) -> usize {
        self.framing.write_len - 1
    }

    /// Send one payload (without report ID) and return the reply payload whose
    /// first `echo_len` bytes match the command. A NAK (`FF AA`) is returned as
    /// an error immediately; timeouts are retried up to `tries` times (all our
    /// writes carry absolute values, so a repeat is harmless).
    pub fn send(&self, payload: &[u8], echo_len: usize) -> Result<Vec<u8>> {
        check_allowed_for(payload, self.extra)?;
        if payload.len() > self.max_payload() {
            bail!("paket cok uzun: {} > {}", payload.len(), self.max_payload());
        }
        let echo = &payload[..echo_len.min(payload.len())];
        let mut last = anyhow!("gonderilmedi");
        for _ in 0..self.tries {
            match hid::xfer(&self.dev, self.framing, payload, echo, self.timeout) {
                Ok(r) => return Ok(r),
                Err(e) if is_nak(&e) => return Err(e.context(format!("komut {}", hid::hex(echo)))),
                Err(e) => last = e,
            }
        }
        Err(last.context(format!("komut {}", hid::hex(echo))))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allow_list() {
        for ok in [&[0x12u8, 0x07][..], &[0x50, 0x02, 1], &[0x50, 0x03], &[0x50, 0x55], &[0x51, 0x28], &[0xC0, 0x81, 1]] {
            assert!(check_allowed(ok).is_ok(), "{ok:02X?}");
        }
        for bad in [&[0x50u8, 0x40][..], &[0x41, 0x03], &[0x61, 0x11], &[0x50, 0x01], &[0xC0, 0x80], &[], &[0x12]] {
            assert!(check_allowed(bad).is_err(), "{bad:02X?}");
        }
    }

    #[test]
    fn extra_list_is_exact_and_cannot_unblock_reset() {
        const X: [[u8; 2]; 2] = [[0x41, 0x03], [0x50, 0x40]];
        assert!(check_allowed_for(&[0x41, 0x03, 0, 0, 1], &X).is_ok());
        assert!(check_allowed_for(&[0x41, 0x04], &X).is_err());
        assert!(check_allowed_for(&[0x50, 0x40], &X).is_err());
        assert!(check_allowed_for(&[0x12, 0x00], &X).is_ok());
        assert!(check_allowed_for(&[0x41], &X).is_err());
    }

    #[test]
    fn fw_version_format_and_order() {
        let dev = FwVer::from_bcd(&[0x03, 0x00, 0x05]);
        assert_eq!(dev.to_string(), "3.00.05");
        assert_eq!(FwVer::from_bcd(&[0x00, 0x04, 0x09, 0x00]).to_string(), "00.04.09.00");
        assert_eq!(FwVer::from_bcd(&[0x02, 0x00, 0x11]).to_string(), "2.00.11");
        let pkg = FwVer::parse("V03_00_10").unwrap();
        assert_eq!(pkg.to_string(), "3.00.10");
        assert!(pkg > dev);
        assert!(FwVer::parse("4.00.13").unwrap() < FwVer::from_bcd(&[0x04, 0x00, 0x18]));
        assert!(FwVer::parse("V0102x").is_none());
    }

    #[test]
    fn short_reply_is_error_not_panic() {
        assert!(at(&[1, 2], 2).is_err());
        assert_eq!(at(&[1, 2], 1).unwrap(), 2);
    }
}
