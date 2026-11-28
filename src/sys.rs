//! Cheap Windows system counters for the dashboard (no drivers needed).

use windows_sys::Win32::Foundation::FILETIME;
use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows_sys::Win32::System::Threading::GetSystemTimes;

#[derive(Clone, Copy, Debug, Default)]
pub struct SysStats {
    pub cpu_pct: f32,
    pub ram_pct: f32,
    pub ram_total_gb: f32,
    pub disk_c_pct: f32,
}

fn ft(f: FILETIME) -> u64 {
    ((f.dwHighDateTime as u64) << 32) | f.dwLowDateTime as u64
}

#[derive(Default)]
pub struct Sampler {
    last: Option<(u64, u64)>, // (idle, kernel+user)
}

impl Sampler {
    pub fn read(&mut self) -> SysStats {
        let mut s = SysStats::default();
        unsafe {
            let (mut i, mut k, mut u) = (std::mem::zeroed(), std::mem::zeroed(), std::mem::zeroed());
            if GetSystemTimes(&mut i, &mut k, &mut u) != 0 {
                let (idle, total) = (ft(i), ft(k) + ft(u));
                if let Some((li, lt)) = self.last {
                    let dt = total.saturating_sub(lt);
                    if dt > 0 {
                        s.cpu_pct = 100.0 * (1.0 - idle.saturating_sub(li) as f32 / dt as f32);
                    }
                }
                self.last = Some((idle, total));
            }
            let mut m: MEMORYSTATUSEX = std::mem::zeroed();
            m.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
            if GlobalMemoryStatusEx(&mut m) != 0 {
                s.ram_pct = m.dwMemoryLoad as f32;
                s.ram_total_gb = m.ullTotalPhys as f32 / 1_073_741_824.0;
            }
            let root: Vec<u16> = "C:\\\0".encode_utf16().collect();
            let (mut free, mut total, mut tfree) = (0u64, 0u64, 0u64);
            if GetDiskFreeSpaceExW(root.as_ptr(), &mut free, &mut total, &mut tfree) != 0 && total > 0 {
                s.disk_c_pct = 100.0 * (1.0 - tfree as f32 / total as f32);
            }
        }
        s.cpu_pct = s.cpu_pct.clamp(0.0, 100.0);
        s
    }
}

/// e.g. "Intel(R) Core(TM) i7-9700K CPU @ 3.60GHz"
pub fn cpu_name() -> String {
    crate::worker::hidden("reg", &["query", r"HKLM\HARDWARE\DESCRIPTION\System\CentralProcessor\0", "/v", "ProcessorNameString"])
        .and_then(|o| o.lines().find(|l| l.contains("ProcessorNameString")).map(|l| l.split("REG_SZ").nth(1).unwrap_or("").trim().to_string()))
        .unwrap_or_default()
}
