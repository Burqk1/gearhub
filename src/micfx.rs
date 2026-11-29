//! DELTA II microphone effects: Noise Gate and Perfect Voice.
//!
//! These are not in the headset. They run in Fortemedia's audio processing
//! object (APO) inside Windows' audio engine, installed with the headset's
//! driver and driven by the "Fortemedia USBAPO Control Service". Armoury
//! Crate sets them through Fortemedia's `FMAPOCTLAPI.dll` (x64, plain C
//! exports, UTF-16 endpoint IDs); GearHub loads the same library at runtime.
//! The library is not in this repository: it is read from the installed
//! Armoury Crate, or from the local copy `assets::sync` keeps.
//!
//! Verified on the owner's DELTA II (2026-11-30): noise gate off/on and level
//! 63 -> 40 -> 63 written, read back and restored through this API.

use anyhow::{anyhow, bail, Result};
use std::path::PathBuf;
use std::sync::OnceLock;

const AC_DLL: &str = r"C:\Program Files (x86)\ASUS\ArmouryDevice\dll\AudioSDK\AudioAgent\x64\FMAPOCTLAPI.dll";
/// Name of the copy kept under `%APPDATA%\GearHub\assets`.
pub const VENDOR_COPY: &str = "vendor/FMAPOCTLAPI.dll";
/// RPC table that connects to FMUSBAPOService (what Armoury Crate's client selects).
const RPC_TABLE: i32 = 1;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MicFx {
    pub noise_gate: bool,
    /// 0..=100
    pub noise_gate_level: u8,
    pub perfect_voice: bool,
    /// 0..=100
    pub perfect_voice_level: u8,
}

#[derive(Clone, Copy, Debug)]
pub enum MicOp {
    Read,
    NoiseGate(bool),
    NoiseGateLevel(u8),
    PerfectVoice(bool),
    PerfectVoiceLevel(u8),
}

type FnVoid = unsafe extern "C" fn() -> i32;
type FnSelect = unsafe extern "C" fn(i32) -> i32;
type FnEp = unsafe extern "C" fn(*const u16) -> i32;
type FnEpSet = unsafe extern "C" fn(*const u16, i32) -> i32;
type FnEpGet = unsafe extern "C" fn(*const u16, *mut i32) -> i32;

struct Api {
    init_endpoint: FnEp,
    update_support: FnEp,
    ng_get: FnEp,
    ng_set: FnEpSet,
    ng_level_get: FnEpGet,
    ng_level_set: FnEpSet,
    pv_get: FnEp,
    pv_set: FnEpSet,
    pv_level_get: FnEpGet,
    pv_level_set: FnEpSet,
}

pub fn dll_path() -> Option<PathBuf> {
    let ac = PathBuf::from(AC_DLL);
    if ac.exists() && !crate::assets::ac_hidden() {
        return Some(ac);
    }
    crate::assets::local(VENDOR_COPY).filter(|p| p.exists())
}

/// The original library inside Armoury Crate (for `assets::sync` to copy).
pub fn ac_dll() -> PathBuf {
    PathBuf::from(AC_DLL)
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Load the library and connect to the Fortemedia service once per process.
fn api() -> Result<&'static Api> {
    static API: OnceLock<Result<Api, String>> = OnceLock::new();
    API.get_or_init(|| load().map_err(|e| format!("{e:#}"))).as_ref().map_err(|e| anyhow!("{e}"))
}

fn load() -> Result<Api> {
    use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
    let path = dll_path().ok_or_else(|| anyhow!("Fortemedia kutuphanesi bulunamadi (Armoury Crate yok, kopya da yok)"))?;
    let lib = unsafe { LoadLibraryW(wide(&path.to_string_lossy()).as_ptr()) };
    if lib.is_null() {
        bail!("Fortemedia kutuphanesi yuklenemedi: {}", path.display());
    }
    macro_rules! sym {
        ($name:literal, $ty:ty) => {{
            let p = unsafe { GetProcAddress(lib, concat!($name, "\0").as_ptr()) }.ok_or_else(|| anyhow!(concat!("eksik fonksiyon: ", $name)))?;
            unsafe { std::mem::transmute::<_, $ty>(p) }
        }};
    }
    let select: FnSelect = sym!("SelectRpcConnectedTable", FnSelect);
    let init: FnVoid = sym!("init", FnVoid);
    let rpc_ok: FnVoid = sym!("Is_now_Rpc_init_ok", FnVoid);
    unsafe {
        select(RPC_TABLE);
        init();
    }
    // the RPC connection comes up asynchronously
    let start = std::time::Instant::now();
    while unsafe { rpc_ok() } == 0 {
        if start.elapsed() > std::time::Duration::from_secs(3) {
            bail!("Fortemedia servisine baglanilamadi (FMUSBAPOService calisiyor mu?)");
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    Ok(Api {
        init_endpoint: sym!("native_initEndpoint", FnEp),
        update_support: sym!("UpdateSupportProperty", FnEp),
        ng_get: sym!("ForteMicAsusNoiseGateOnOff_get", FnEp),
        ng_set: sym!("ForteMicAsusNoiseGateOnOff_set", FnEpSet),
        ng_level_get: sym!("ForteMicAsusNoiseGateLevel_get_0_100", FnEpGet),
        ng_level_set: sym!("ForteMicAsusNoiseGateLevel_set_0_100", FnEpSet),
        pv_get: sym!("ForteMicAsusPerfectVoiceOnOff_get", FnEp),
        pv_set: sym!("ForteMicAsusPerfectVoiceOnOff_set", FnEpSet),
        pv_level_get: sym!("ForteMicAsusPerfectVoiceLevel_get_0_100", FnEpGet),
        pv_level_set: sym!("ForteMicAsusPerfectVoiceLevel_set_0_100", FnEpSet),
    })
}

/// Windows endpoint ID of the active DELTA II 2.4 GHz microphone, e.g.
/// `{0.0.1.00000000}.{8198da8b-...}`, found in the MMDevices registry.
pub fn mic_endpoint() -> Option<String> {
    const CAP: &str = r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\MMDevices\Audio\Capture";
    // PKEY_Device_DeviceDesc of each capture endpoint
    let out = crate::worker::hidden("reg", &["query", CAP, "/s", "/v", "{b3f8fa53-0004-438e-9003-51a46e139bfc},6"])?;
    let mut key = None;
    for line in out.lines() {
        let l = line.trim();
        if l.starts_with("HKEY_") {
            key = l.split('\\').rev().nth(1).map(str::to_string);
        } else if l.contains("ROG DELTA II") && !l.contains("(BT)") {
            let id = key.clone()?;
            let state = crate::worker::hidden("reg", &["query", &format!(r"{CAP}\{id}"), "/v", "DeviceState"])?;
            // DEVICE_STATE_ACTIVE = 1
            let active = state.lines().find(|l| l.contains("DeviceState")).and_then(|l| l.split_whitespace().last()).is_some_and(|v| v == "0x1");
            if active {
                return Some(format!("{{0.0.1.00000000}}.{id}"));
            }
        }
    }
    None
}

fn bool_rc(rc: i32, what: &str) -> Result<()> {
    if rc == 0 {
        bail!("{what} reddedildi");
    }
    Ok(())
}

fn read(a: &Api, ep: &[u16]) -> MicFx {
    let (mut ngl, mut pvl) = (0i32, 0i32);
    unsafe {
        (a.ng_level_get)(ep.as_ptr(), &mut ngl);
        (a.pv_level_get)(ep.as_ptr(), &mut pvl);
        MicFx {
            noise_gate: (a.ng_get)(ep.as_ptr()) == 1,
            noise_gate_level: ngl.clamp(0, 100) as u8,
            perfect_voice: (a.pv_get)(ep.as_ptr()) == 1,
            perfect_voice_level: pvl.clamp(0, 100) as u8,
        }
    }
}

/// Apply `op` (if it writes) and return the state read back from the APO.
pub fn apply(op: MicOp) -> Result<MicFx> {
    let a = api()?;
    let ep = wide(&mic_endpoint().ok_or_else(|| anyhow!("DELTA II mikrofonu bulunamadi (kulaklik acik mi?)"))?);
    unsafe {
        (a.init_endpoint)(ep.as_ptr());
        if (a.update_support)(ep.as_ptr()) == 0 {
            bail!("Fortemedia bu mikrofonu desteklemiyor");
        }
        match op {
            MicOp::Read => {}
            MicOp::NoiseGate(on) => bool_rc((a.ng_set)(ep.as_ptr(), on as i32), "Gurultu gecidi")?,
            MicOp::NoiseGateLevel(v) => bool_rc((a.ng_level_set)(ep.as_ptr(), v.min(100) as i32), "Gurultu gecidi seviyesi")?,
            MicOp::PerfectVoice(on) => bool_rc((a.pv_set)(ep.as_ptr(), on as i32), "Mukemmel ses")?,
            MicOp::PerfectVoiceLevel(v) => bool_rc((a.pv_level_set)(ep.as_ptr(), v.min(100) as i32), "Mukemmel ses seviyesi")?,
        }
    }
    Ok(read(a, &ep))
}
