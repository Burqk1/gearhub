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
    fn crc_check_value() {
        // CRC-8 (poly 0x07) check value for "123456789" is 0xF4.
        assert_eq!(crc8(b"123456789"), 0xF4);
    }
}
