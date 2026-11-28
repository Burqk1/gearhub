//! Thin helpers over hidapi: find a device collection and do request/response
//! transfers. Every transfer is "drain stale input, write, read until the reply
//! echoes the command bytes".

use anyhow::{anyhow, Result};
use hidapi::{DeviceInfo, HidApi, HidDevice};
use std::time::{Duration, Instant};

pub struct Target<'a> {
    pub vid: u16,
    pub pid: u16,
    pub usage_page: Option<u16>,
    pub interface: Option<i32>,
    pub label: &'a str,
}

pub fn find<'a>(api: &'a HidApi, t: &Target) -> Vec<&'a DeviceInfo> {
    api.device_list()
        .filter(|d| d.vendor_id() == t.vid && d.product_id() == t.pid)
        .filter(|d| t.usage_page.map_or(true, |u| d.usage_page() == u))
        .filter(|d| t.interface.map_or(true, |i| d.interface_number() == i))
        .collect()
}

pub fn open(api: &HidApi, info: &DeviceInfo) -> Result<HidDevice> {
    info.open_device(api)
        .map_err(|e| anyhow!("acilamadi ({}): {e}", info.path().to_string_lossy()))
}

/// How a device frames its reports.
#[derive(Clone, Copy)]
pub struct Framing {
    /// Report ID written as the first byte (0x00 = unnumbered reports).
    pub report_id: u8,
    /// Total bytes passed to write(), including the report-ID byte.
    pub write_len: usize,
    /// Whether read() returns the report ID as byte 0 (numbered reports do).
    pub read_has_id: bool,
}

fn drain(dev: &HidDevice) {
    let mut buf = [0u8; 128];
    for _ in 0..16 {
        match dev.read_timeout(&mut buf, 0) {
            Ok(n) if n > 0 => continue,
            _ => break,
        }
    }
}

/// Send `cmd` (payload, without report ID) and wait for a reply whose payload
/// starts with `echo` (usually the first one or two command bytes).
pub fn xfer(dev: &HidDevice, f: Framing, cmd: &[u8], echo: &[u8], timeout: Duration) -> Result<Vec<u8>> {
    drain(dev);
    let mut out = vec![0u8; f.write_len];
    out[0] = f.report_id;
    let room = f.write_len - 1;
    out[1..1 + cmd.len().min(room)].copy_from_slice(&cmd[..cmd.len().min(room)]);
    dev.write(&out).map_err(|e| anyhow!("yazma hatasi: {e}"))?;

    let deadline = Instant::now() + timeout;
    let mut buf = [0u8; 128];
    while Instant::now() < deadline {
        let left = deadline.saturating_duration_since(Instant::now()).as_millis() as i32;
        let n = dev.read_timeout(&mut buf, left.max(1)).map_err(|e| anyhow!("okuma hatasi: {e}"))?;
        if n == 0 {
            continue;
        }
        let payload = if f.read_has_id { &buf[1..n] } else { &buf[..n] };
        if payload.len() >= 2 && payload[0] == 0xFF && payload[1] == 0xAA {
            return Err(anyhow!("cihaz reddetti (FF AA) - uyku modunda olabilir"));
        }
        if payload.starts_with(echo) {
            return Ok(payload.to_vec());
        }
    }
    Err(anyhow!("cevap gelmedi (zaman asimi)"))
}

pub fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02X}")).collect::<Vec<_>>().join(" ")
}
