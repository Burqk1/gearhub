//! NVIDIA GPU monitoring through NVML (read-only; nothing is written to the card).

use nvml_wrapper::enum_wrappers::device::{Clock, TemperatureSensor};
use nvml_wrapper::Nvml;

#[derive(Clone, Debug, Default)]
pub struct GpuStats {
    pub name: String,
    pub temp_c: u32,
    pub util_pct: u32,
    pub mem_used_mb: u64,
    pub mem_total_mb: u64,
    pub fan_pct: Option<u32>,
    pub power_w: Option<f32>,
    pub clock_mhz: Option<u32>,
    pub mem_clock_mhz: Option<u32>,
}

pub struct Gpu {
    nvml: Nvml,
}

impl Gpu {
    pub fn init() -> Option<Gpu> {
        Nvml::init().ok().map(|nvml| Gpu { nvml })
    }

    pub fn read(&self) -> Option<GpuStats> {
        let d = self.nvml.device_by_index(0).ok()?;
        let mem = d.memory_info().ok();
        Some(GpuStats {
            name: d.name().unwrap_or_default(),
            temp_c: d.temperature(TemperatureSensor::Gpu).ok()?,
            util_pct: d.utilization_rates().map(|u| u.gpu).unwrap_or(0),
            mem_used_mb: mem.as_ref().map_or(0, |m| m.used / 1_048_576),
            mem_total_mb: mem.as_ref().map_or(0, |m| m.total / 1_048_576),
            fan_pct: d.fan_speed(0).ok(),
            power_w: d.power_usage().ok().map(|mw| mw as f32 / 1000.0),
            clock_mhz: d.clock_info(Clock::Graphics).ok(),
            mem_clock_mhz: d.clock_info(Clock::Memory).ok(),
        })
    }
}
