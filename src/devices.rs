//! Battery reads for the ASUS peripherals (query commands only).

use crate::hid::{self, Framing, Target};
use hidapi::HidApi;
use std::time::Duration;

const ASUS: u16 = 0x0B05;
const T: Duration = Duration::from_millis(400);

fn query(api: &HidApi, t: &Target, f: Framing, cmd: &[u8]) -> Option<Vec<u8>> {
    for info in hid::find(api, t) {
        if let Ok(dev) = hid::open(api, info) {
            if let Ok(r) = hid::xfer(&dev, f, cmd, &cmd[..2], T) {
                return Some(r);
            }
        }
    }
    None
}

/// (battery %, charging)
pub fn mouse_battery(api: &HidApi) -> Option<(u8, bool)> {
    let f = Framing { report_id: 0x00, write_len: 65, read_has_id: false };
    for pid in [0x1A72u16, 0x1A70] {
        let t = Target { vid: ASUS, pid, usage_page: Some(0xFF01), interface: Some(0), label: "" };
        if let Some(r) = query(api, &t, f, &[0x12, 0x07]) {
            if r[4] > 0 {
                return Some((r[4], r[9] != 0));
            }
        }
    }
    None
}

pub fn keyboard_battery(api: &HidApi) -> Option<(u8, bool)> {
    let t = Target { vid: ASUS, pid: 0x1ACE, usage_page: Some(0xFF00), interface: None, label: "" };
    let f = Framing { report_id: 0x02, write_len: 64, read_has_id: true };
    query(api, &t, f, &[0x12, 0x01]).filter(|r| r[5] > 0).map(|r| (r[5], r[8] != 0))
}

pub fn headset_battery(api: &HidApi) -> Option<(u8, bool)> {
    let t = Target { vid: ASUS, pid: 0x1AFA, usage_page: Some(0xFF00), interface: None, label: "" };
    let f = Framing { report_id: 0xCC, write_len: 64, read_has_id: true };
    let bat = query(api, &t, f, &[0x12, 0x07]).filter(|r| r[5] > 0)?;
    let chg = query(api, &t, f, &[0x12, 0x08]).map(|r| r[4] != 0).unwrap_or(false);
    Some((bat[5], chg))
}
