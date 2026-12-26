//! Minimal native Windows monitoring backend. No external dependencies.

use crate::CpuTimes;
use std::{io, mem::size_of};

#[repr(C)]
#[derive(Default)]
struct FileTime {
    low: u32,
    high: u32,
}

impl FileTime {
    fn ticks(&self) -> u64 {
        (u64::from(self.high) << 32) | u64::from(self.low)
    }
}

#[repr(C)]
#[derive(Default)]
struct MemoryStatusEx {
    length: u32,
    memory_load: u32,
    total_phys: u64,
    avail_phys: u64,
    total_page_file: u64,
    avail_page_file: u64,
    total_virtual: u64,
    avail_virtual: u64,
    avail_extended_virtual: u64,
}

#[repr(C)]
#[derive(Default)]
struct SystemPowerStatus {
    ac_line_status: u8,
    battery_flag: u8,
    battery_life_percent: u8,
    system_status_flag: u8,
    battery_life_time: u32,
    battery_full_life_time: u32,
}

#[link(name = "kernel32")]
extern "system" {
    fn GetSystemTimes(idle: *mut FileTime, kernel: *mut FileTime, user: *mut FileTime) -> i32;
    fn GlobalMemoryStatusEx(status: *mut MemoryStatusEx) -> i32;
    fn GetSystemPowerStatus(status: *mut SystemPowerStatus) -> i32;
}

#[derive(Debug, Clone, Copy)]
pub struct MemoryReading {
    pub total_bytes: u64,
    pub available_bytes: u64,
}

#[derive(Debug, Clone, Copy)]
pub struct BatteryReading {
    pub present: Option<bool>,
    pub charge_percent: Option<u8>,
    pub on_ac: Option<bool>,
    pub charging: Option<bool>,
    pub remaining_seconds: Option<u32>,
}

pub fn cpu_times() -> io::Result<CpuTimes> {
    let (mut idle, mut kernel, mut user) = (
        FileTime::default(),
        FileTime::default(),
        FileTime::default(),
    );
    // SAFETY: All three pointers reference valid, writable FILETIME values.
    if unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(CpuTimes {
        idle: idle.ticks(),
        kernel: kernel.ticks(),
        user: user.ticks(),
    })
}

pub fn memory() -> io::Result<MemoryReading> {
    let mut status = MemoryStatusEx {
        length: size_of::<MemoryStatusEx>() as u32,
        ..Default::default()
    };
    // SAFETY: status has the native layout and its length is initialized.
    if unsafe { GlobalMemoryStatusEx(&mut status) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(MemoryReading {
        total_bytes: status.total_phys,
        available_bytes: status.avail_phys,
    })
}

/// `Ok(None)` means Windows explicitly reports no system battery.
pub fn battery() -> io::Result<Option<BatteryReading>> {
    let mut status = SystemPowerStatus::default();
    // SAFETY: status is a valid writable SYSTEM_POWER_STATUS structure.
    if unsafe { GetSystemPowerStatus(&mut status) } == 0 {
        return Err(io::Error::last_os_error());
    }
    if status.battery_flag != 255 && status.battery_flag & 128 != 0 {
        return Ok(None);
    }
    Ok(Some(BatteryReading {
        present:(status.battery_flag!=255).then_some(true),
        charge_percent: (status.battery_life_percent <= 100).then_some(status.battery_life_percent),
        on_ac: match status.ac_line_status {
            0 => Some(false),
            1 => Some(true),
            _ => None,
        },
        charging: (status.battery_flag != 255).then_some(status.battery_flag & 8 != 0),
        remaining_seconds: (status.battery_life_time != u32::MAX).then_some(status.battery_life_time),
    }))
}

pub mod monitor;
mod battery;
mod dxgi;
mod gpu_perf;
mod pdh;
mod winui;
mod render;
mod settings;
mod settings_ui;
mod startup;
mod app;

pub use app::run;
