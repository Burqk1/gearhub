//! Corsair Hydro Platinum (H100i Platinum, 1B1C:0C18) — status read only for now.
//! Framing per docs/PROTOCOLS.md (from liquidctl hydro_platinum.py).

use crate::hid::{self, Framing, Target};
use anyhow::{anyhow, Result};
use hidapi::HidApi;
use std::time::Duration;

pub const TARGET: Target = Target { vid: 0x1B1C, pid: 0x0C18, usage_page: None, interface: Some(0), label: "Corsair H100i Platinum" };

/// CRC-8, poly 0x07, init 0x00, no reflection, xorout 0.
pub fn crc8(data: &[u8]) -> u8 {
    let mut crc = 0u8;
    for &b in data {
        crc ^= b;
        for _ in 0..8 {
            crc = if crc & 0x80 != 0 { (crc << 1) ^ 0x07 } else { crc << 1 };
        }
    }
    crc
}

#[derive(Clone, Copy, Debug)]
pub struct Status {
    pub liquid_c: f32,
    pub fan1_duty: u8,
    pub fan1_rpm: u16,
    pub fan2_duty: u8,
    pub fan2_rpm: u16,
    pub pump_duty: u8,
    pub pump_rpm: u16,
}

fn build(seq: u8, low3: u8, cmd: u8) -> [u8; 64] {
    let mut p = [0u8; 64];
    p[0] = 0x3F;
    p[1] = ((seq & 0x1F) << 3) | (low3 & 7);
    p[2] = cmd;
    p[63] = crc8(&p[1..63]);
    p
}

pub fn read_status(api: &HidApi, seq: u8) -> Result<Status> {
    let info = hid::find(api, &TARGET).into_iter().next().ok_or_else(|| anyhow!("H100i bulunamadi"))?.clone();
    let dev = hid::open(api, &info)?;
    let f = Framing { report_id: 0x00, write_len: 65, read_has_id: false };
    let pkt = build(seq, 0b000, 0xFF);
    // The reply does not echo a fixed prefix; accept the first report and verify its CRC.
    let r = hid::xfer(&dev, f, &pkt, &[], Duration::from_millis(500))?;
    if r.len() < 64 {
        return Err(anyhow!("kisa cevap ({} bayt): {}", r.len(), hid::hex(&r)));
    }
    if crc8(&r[1..64]) != 0 {
        return Err(anyhow!("CRC hatali cevap: {}", hid::hex(&r[..16])));
    }
    let u16le = |i: usize| u16::from_le_bytes([r[i], r[i + 1]]);
    Ok(Status {
        liquid_c: r[8] as f32 + r[7] as f32 / 255.0,
        fan1_duty: r[14],
        fan1_rpm: u16le(15),
        fan2_duty: r[21],
        fan2_rpm: u16le(22),
        pump_duty: r[28],
        pump_rpm: u16le(29),
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PumpMode {
    Quiet = 0,
    Balanced = 1,
    Extreme = 2,
}

const CRITICAL_C: u8 = 60;
const CURVE_POINTS: usize = 7;

/// Same rules as liquidctl's normalize_profile: sorted, monotonic, (60 °C,100%)
/// failsafe, only the first 100% point kept, padded to 7 points with (60,100).
pub fn prepare_curve(points: &[(u8, u8)]) -> Result<Vec<(u8, u8)>> {
    let mut p: Vec<(u8, u8)> = points.iter().map(|&(t, d)| (t, d.min(100))).collect();
    p.push((CRITICAL_C, 100));
    p.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.cmp(&a.1)));
    let mut out: Vec<(u8, u8)> = Vec::new();
    for (t, d) in p {
        if let Some(&(lt, ld)) = out.last() {
            if t == lt || ld >= 100 {
                continue;
            }
            out.push((t, d.max(ld)));
        } else {
            out.push((t, d));
        }
    }
    if out.len() > CURVE_POINTS {
        return Err(anyhow!("egride en fazla {} nokta olabilir", CURVE_POINTS));
    }
    while out.len() < CURVE_POINTS {
        out.push((CRITICAL_C, 100));
    }
    Ok(out)
}

fn duty_byte(pct: u8) -> u8 {
    ((pct.min(100) as f32) * 2.55).round() as u8
}

/// Build the full "set cooling" packet (both fans follow `curve`, liquid temp based).
pub fn build_set_cooling(seq: u8, pump: PumpMode, curve: &[(u8, u8)]) -> Result<[u8; 64]> {
    let c = prepare_curve(curve)?;
    let mut p = [0u8; 64];
    p[0] = 0x3F;
    p[1] = (seq & 0x1F) << 3; // feature: cooling (low3 = 0)
    p[2] = 0x14;
    p[3..11].copy_from_slice(&[0x00, 0xFF, 0x05, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF]);
    for (mode_at, curve_at) in [(0x0B, 0x1E), (0x11, 0x2C)] {
        p[mode_at] = 0x00; // custom curve
        for (i, &(t, d)) in c.iter().enumerate() {
            p[curve_at + 2 * i] = t;
            p[curve_at + 2 * i + 1] = duty_byte(d);
        }
    }
    p[0x17] = pump as u8;
    p[0x1D] = CURVE_POINTS as u8;
    p[63] = crc8(&p[1..63]);
    Ok(p)
}

/// Apply pump mode + fan curve. Returns the firmware version reported by the device.
pub fn set_cooling(api: &HidApi, seq: u8, pump: PumpMode, curve: &[(u8, u8)]) -> Result<String> {
    let info = hid::find(api, &TARGET).into_iter().next().ok_or_else(|| anyhow!("H100i bulunamadi"))?.clone();
    let dev = hid::open(api, &info)?;
    let f = Framing { report_id: 0x00, write_len: 65, read_has_id: false };
    let pkt = build_set_cooling(seq, pump, curve)?;
    let r = hid::xfer(&dev, f, &pkt, &[], Duration::from_millis(500))?;
    if r.len() < 64 || crc8(&r[1..64]) != 0 {
        return Err(anyhow!("gecersiz cevap: {}", hid::hex(&r[..r.len().min(16)])));
    }
    Ok(format!("{}.{}.{}", r[2] >> 4, r[2] & 0xF, r[3]))
}

/// The quiet default curve agreed with the owner (liquid temperature °C → fan %).
pub const QUIET_CURVE: [(u8, u8); 6] = [(30, 25), (35, 30), (40, 45), (45, 65), (50, 85), (55, 100)];

pub fn print_status(api: &HidApi) -> Result<()> {
    let s = read_status(api, 1)?;
    let pct = |d: u8| (d as f32 / 2.55).round() as u32;
    println!("  Sivi sicakligi: {:.1} °C", s.liquid_c);
    println!("  Fan 1: {} rpm (%{})", s.fan1_rpm, pct(s.fan1_duty));
    println!("  Fan 2: {} rpm (%{})", s.fan2_rpm, pct(s.fan2_duty));
    println!("  Pompa: {} rpm (%{})", s.pump_rpm, pct(s.pump_duty));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn quiet_curve_layout() {
        let c = prepare_curve(&QUIET_CURVE).unwrap();
        assert_eq!(c, vec![(30, 25), (35, 30), (40, 45), (45, 65), (50, 85), (55, 100), (60, 100)]);
        let p = build_set_cooling(2, PumpMode::Balanced, &QUIET_CURVE).unwrap();
        assert_eq!(p[0], 0x3F);
        assert_eq!(p[1], 2 << 3);
        assert_eq!(p[2], 0x14);
        assert_eq!(&p[3..11], &[0x00, 0xFF, 0x05, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF]);
        assert_eq!(p[0x17], 1);
        assert_eq!(p[0x1D], 7);
        assert_eq!(&p[0x1E..0x22], &[30, 64, 35, 77]); // 25% -> 64, 30% -> 77
        assert_eq!(&p[0x2C..0x30], &[30, 64, 35, 77]);
        assert_eq!(crc8(&p[1..64]), 0);
    }

    #[test]
    fn crc_check_value() {
        // CRC-8 (poly 0x07) check value for "123456789" is 0xF4.
        assert_eq!(crc8(b"123456789"), 0xF4);
    }
}
