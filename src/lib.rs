//! Shared, platform-independent monitoring calculations.

/// Cumulative processor times, in a consistent time unit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CpuTimes {
    pub idle: u64,
    /// Kernel time includes idle time on Windows.
    pub kernel: u64,
    pub user: u64,
}

/// Returns utilization over the interval between two samples.
/// A missing or invalid interval is represented by `None`, not zero.
pub fn cpu_usage(previous: CpuTimes, current: CpuTimes) -> Option<f64> {
    let idle = current.idle.checked_sub(previous.idle)?;
    let kernel = current.kernel.checked_sub(previous.kernel)?;
    let user = current.user.checked_sub(previous.user)?;
    let total = kernel.checked_add(user)?;
    let busy = total.checked_sub(idle)?;
    if total == 0 {
        return None;
    }
    Some(busy as f64 / total as f64 * 100.0)
}

/// Returns physical memory utilization from bytes.
pub fn memory_usage(total: u64, available: u64) -> Option<f64> {
    if total == 0 {
        return None;
    }
    let used = total.checked_sub(available)?;
    Some(used as f64 / total as f64 * 100.0)
}

/// Full-charge capacity relative to design capacity, in matching units.
/// Values above 100% are retained if reported by the hardware.
pub fn battery_health(design: u64, full_charge: u64) -> Option<f64> {
    if design == 0 || full_charge == 0 {
        return None;
    }
    Some(full_charge as f64 / design as f64 * 100.0)
}

pub mod telemetry;

#[cfg(windows)]
pub mod windows;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cpu_excludes_idle_time() {
        let previous = CpuTimes {
            idle: 10,
            kernel: 20,
            user: 10,
        };
        let current = CpuTimes {
            idle: 60,
            kernel: 85,
            user: 45,
        };
        assert_eq!(cpu_usage(previous, current), Some(50.0));
        assert_eq!(cpu_usage(previous, previous), None);
        assert_eq!(cpu_usage(current, previous), None);
    }

    #[test]
    fn memory_handles_unavailable_or_invalid_data() {
        assert_eq!(memory_usage(16, 8), Some(50.0));
        assert_eq!(memory_usage(0, 0), None);
        assert_eq!(memory_usage(16, 17), None);
    }

    #[test]
    fn battery_health_uses_capacity_not_current_charge() {
        assert_eq!(battery_health(60_000, 52_800), Some(88.0));
        assert_eq!(battery_health(0, 52_800), None);
        assert_eq!(battery_health(60_000, 0), None);
        assert_eq!(battery_health(60_000, 63_000), Some(105.0));
    }
}
