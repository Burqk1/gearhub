//! READ-ONLY probe. Only query commands are sent ("12 xx" status reads,
//! "EC 82"/"EC B0" info reads, H100i status read). Nothing is written to any
//! device's settings or flash. See docs/PROTOCOLS.md for sources.

use crate::hid::{self, Framing, Target};
use anyhow::Result;
use hidapi::HidApi;
use std::time::Duration;

const ASUS: u16 = 0x0B05;
const T: Duration = Duration::from_millis(400);

fn u16le(b: &[u8], i: usize) -> u16 {
    u16::from_le_bytes([b[i], b[i + 1]])
}

fn section(t: &Target, api: &HidApi) -> Vec<hidapi::DeviceInfo> {
    let found: Vec<_> = hid::find(api, t).into_iter().cloned().collect();
    println!("\n== {} ({:04X}:{:04X}) ==", t.label, t.vid, t.pid);
    if found.is_empty() {
        println!("  bulunamadi");
    }
    found
}

pub fn run(verbose: bool) -> Result<()> {
    let api = HidApi::new()?;

    if verbose {
        println!("== Tum ilgili HID koleksiyonlari ==");
        for d in api.device_list().filter(|d| d.vendor_id() == ASUS || d.vendor_id() == 0x1B1C) {
            println!(
                "  {:04X}:{:04X} if={} usage_page={:04X} usage={:04X} {}",
                d.vendor_id(), d.product_id(), d.interface_number(), d.usage_page(), d.usage(),
                d.product_string().unwrap_or("?")
            );
        }
    }

    // --- Gladius III Wireless AimPoint (2.4G dongle 1A72, wired 1A70) ---
    for pid in [0x1A72u16, 0x1A70] {
        let t = Target { vid: ASUS, pid, usage_page: Some(0xFF01), interface: Some(0), label: "ROG Gladius III Wireless AimPoint (fare)" };
        for info in section(&t, &api) {
            let dev = match hid::open(&api, &info) { Ok(d) => d, Err(e) => { println!("  {e}"); continue; } };
            let f = Framing { report_id: 0x00, write_len: 65, read_has_id: false };
            match hid::xfer(&dev, f, &[0x12, 0x07], &[0x12, 0x07], T) {
                Ok(r) => println!("  Pil: %{}  sarj: {}  dusuk pil esigi: %{}", r[4], if r[9] != 0 { "evet" } else { "hayir" }, r[6]),
                Err(e) => println!("  Pil okunamadi: {e}"),
            }
            match hid::xfer(&dev, f, &[0x12, 0x00], &[0x12, 0x00], T) {
                Ok(r) => println!("  Profil: {}  DPI kademesi: {}  surum(dongle): {:X}.{:X}.{:X}", r[10], r[11], r[16], r[15], r[14]),
                Err(e) => println!("  Profil okunamadi: {e}"),
            }
            match hid::xfer(&dev, f, &[0x12, 0x04, 0x02], &[0x12, 0x04], T) {
                Ok(r) => {
                    let dpis: Vec<String> = (0..4).map(|i| format!("{}", u16le(&r, 4 + 4 * i) as u32 * 50 + 50)).collect();
                    println!("  DPI kademeleri: {}   (ham: {})", dpis.join(" / "), hid::hex(&r[..20]));
                }
                Err(e) => println!("  DPI okunamadi: {e}"),
            }
            match hid::xfer(&dev, f, &[0x12, 0x04, 0x00], &[0x12, 0x04], T) {
                Ok(r) => {
                    let hz = [125, 250, 500, 1000].get((r[12] & 7) as usize).copied().unwrap_or(0);
                    println!("  Polling: {hz} Hz  tepki suresi kodu: {}  aci duzeltme: {}", r[14], r[16]);
                }
                Err(e) => println!("  Ayarlar okunamadi: {e}"),
            }
        }
    }

    // --- OMNI receiver: Azoth keyboard collection (usage page FF00, report 0x02) ---
    let t = Target { vid: ASUS, pid: 0x1ACE, usage_page: Some(0xFF00), interface: None, label: "ROG Azoth (klavye, OMNI alicisi uzerinden)" };
    for info in section(&t, &api) {
        let dev = match hid::open(&api, &info) { Ok(d) => d, Err(e) => { println!("  {e}"); continue; } };
        let f = Framing { report_id: 0x02, write_len: 64, read_has_id: true };
        match hid::xfer(&dev, f, &[0x12, 0x01], &[0x12, 0x01], T) {
            Ok(r) => println!("  Pil: %{}  sarj: {}", r[5], if r[8] != 0 { "evet" } else { "hayir" }),
            Err(e) => println!("  Pil okunamadi: {e}"),
        }
        match hid::xfer(&dev, f, &[0x12, 0x00], &[0x12, 0x00], T) {
            Ok(r) => println!("  Profil: {}  aktif efekt kodu: {:02X}", if r[10] == 6 { 0 } else { r[10] }, r[9]),
            Err(e) => println!("  Profil okunamadi: {e}"),
        }
    }

    // --- Delta II headset dongle (usage page FF00, report 0xCC) ---
    let t = Target { vid: ASUS, pid: 0x1AFA, usage_page: Some(0xFF00), interface: None, label: "ROG Delta II (kulaklik)" };
    for info in section(&t, &api) {
        let dev = match hid::open(&api, &info) { Ok(d) => d, Err(e) => { println!("  {e}"); continue; } };
        let f = Framing { report_id: 0xCC, write_len: 64, read_has_id: true };
        match hid::xfer(&dev, f, &[0x12, 0x07], &[0x12, 0x07], T) {
            Ok(r) => println!("  Pil: %{}  uyku zamanlayici kodu: {}  dusuk pil esigi: %{}", r[5], r[4], r[6]),
            Err(e) => println!("  Pil okunamadi: {e}"),
        }
        match hid::xfer(&dev, f, &[0x12, 0x08], &[0x12, 0x08], T) {
            Ok(r) => println!("  Sarj: {}", if r[4] != 0 { "evet" } else { "hayir" }),
            Err(e) => println!("  Sarj okunamadi: {e}"),
        }
    }

    // --- Aura addressable ARGB controller (report 0xEC, 65-byte buffer) ---
    let t = Target { vid: ASUS, pid: 0x18A5, usage_page: None, interface: None, label: "Anakart ARGB kontrolcusu (Aura)" };
    for info in section(&t, &api).into_iter().take(1) {
        let dev = match hid::open(&api, &info) { Ok(d) => d, Err(e) => { println!("  {e}"); continue; } };
        let f = Framing { report_id: 0xEC, write_len: 65, read_has_id: true };
        match hid::xfer(&dev, f, &[0x82], &[0x02], T) {
            Ok(r) => {
                let s: String = r[1..17].iter().take_while(|&&b| b != 0).map(|&b| b as char).collect();
                println!("  Surum: {s}");
            }
            Err(e) => println!("  Surum okunamadi: {e}"),
        }
        match hid::xfer(&dev, f, &[0xB0], &[0x30], T) {
            Ok(r) => println!("  ARGB baslik sayisi: {}  (tablo: {})", r[3 + 0x02], hid::hex(&r[3..19])),
            Err(e) => println!("  Ayar tablosu okunamadi: {e}"),
        }
    }

    // --- Corsair H100i Platinum: listed only; status read needs Corsair.Service stopped ---
    let t = Target { vid: 0x1B1C, pid: 0x0C18, usage_page: None, interface: None, label: "Corsair H100i Platinum (sivi sogutucu)" };
    if !section(&t, &api).is_empty() {
        println!("  Bulundu. Durum okuma bir sonraki adimda (Corsair servisi ile cakismamasi icin).");
    }

    println!("\nNot: Bu arac yalnizca OKUMA komutlari gonderir, hicbir ayari degistirmez.");
    Ok(())
}
