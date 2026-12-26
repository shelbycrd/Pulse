//! Measurements and view models shared by the Windows backend and UI.
//! Missing measurements are always represented by None, never fabricated zeros.

use std::collections::BTreeMap;
use crate::battery_health;

#[derive(Debug, Clone, Default)]
pub struct Gpu {
    pub name: String,
    pub id: (u32, u32),
    pub usage: Option<f64>,
    pub dedicated_used: Option<u64>,
    pub dedicated_total: Option<u64>,
}

#[derive(Debug, Clone, Default)]
pub struct BatteryPack {
    pub design_mwh: Option<u32>,
    pub full_mwh: Option<u32>,
    pub remaining_mwh: Option<u32>,
    pub voltage_mv: Option<u32>,
    pub rate_mw: Option<i32>,
    pub cycles: Option<u32>,
}

#[derive(Debug, Clone, Default)]
pub struct Snapshot {
    pub cpu: Option<f64>,
    pub cpu_mhz: Option<f64>,
    pub cores: Vec<(String, f64)>,
    pub memory: Option<(u64, u64)>, // used, total
    pub gpus: Vec<Gpu>,
    pub disk_read: Option<f64>,
    pub disk_write: Option<f64>,
    pub disk_space: Option<(u64, u64)>, // used, total; Windows volume
    pub net_down: Option<f64>,
    pub net_up: Option<f64>,
    pub battery_present: Option<bool>,
    pub battery_charge: Option<u8>,
    pub charging: Option<bool>,
    pub on_ac: Option<bool>,
    pub remaining_seconds: Option<u32>,
    pub batteries: Vec<BatteryPack>,
    pub uptime_seconds: u64,
}

impl Snapshot {
    pub fn capacities(&self) -> (Option<u64>, Option<u64>) {
        let sum = |get: fn(&BatteryPack) -> Option<u32>| {
            if self.batteries.is_empty() {
                return None;
            }
            self.batteries.iter().try_fold(0u64, |a, b| {
                a.checked_add(u64::from(get(b)?))
            })
        };
        (sum(|p| p.design_mwh), sum(|p| p.full_mwh))
    }

    pub fn health(&self) -> Option<f64> {
        let (design, full) = self.capacities();
        battery_health(design?, full?)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
pub enum Metric {
    Cpu, Gpu, Ram, Vram, Battery, Health, Disk, Network, Uptime,
}

impl Metric {
    pub const ALL: [Self; 9] = [
        Self::Cpu, Self::Gpu, Self::Ram, Self::Vram, Self::Battery,
        Self::Health, Self::Disk, Self::Network, Self::Uptime,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Cpu => "CPU", Self::Gpu => "GPU", Self::Ram => "RAM",
            Self::Vram => "VRAM", Self::Battery => "Battery charge",
            Self::Health => "Battery health", Self::Disk => "Disk",
            Self::Network => "Network", Self::Uptime => "Uptime",
        }
    }
    pub fn is_battery(self) -> bool {
        matches!(self, Self::Battery | Self::Health)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Style { Rings, Bars }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layout { Horizontal, Vertical }

#[derive(Debug, Clone)]
pub struct OverlayConfig {
    pub style: Style,
    pub layout: Layout,
    pub visible: [bool; 9],
    pub topmost: bool,
    pub click_through: bool,
    pub opacity: u8,
    pub gpu_index: usize,
    pub fullscreen_hide: bool,
}

impl Default for OverlayConfig {
    fn default() -> Self {
        Self {
            style: Style::Rings, layout: Layout::Horizontal,
            visible: [true, true, true, true, true, true, false, false, false],
            topmost: true, click_through: false, opacity: 235, gpu_index: 0,
            fullscreen_hide: false,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Widget {
    pub metric: Metric,
    pub value: String,
    pub sub: String,
    pub progress: Option<f64>,
}

fn percent(value: Option<f64>) -> String {
    value.filter(|v| v.is_finite()).map_or_else(|| "N/A".into(), |v| format!("{v:.0}%"))
}
fn gib(v: u64) -> f64 { v as f64 / 1_073_741_824.0 }
fn pair(value: Option<(u64, u64)>) -> String {
    value.map_or_else(|| "Unavailable".into(), |(used, total)| format!("{:.1} / {:.1} GiB", gib(used), gib(total)))
}
fn ratio(value: Option<(u64, u64)>) -> Option<f64> {
    let (used, total) = value?;
    (total > 0 && used <= total).then(|| used as f64 / total as f64 * 100.0)
}
pub fn byte_rate(v: Option<f64>) -> String {
    match v.filter(|v| v.is_finite() && *v >= 0.0) {
        Some(v) if v >= 1_048_576.0 => format!("{:.1} MiB/s", v / 1_048_576.0),
        Some(v) if v >= 1024.0 => format!("{:.0} KiB/s", v / 1024.0),
        Some(v) => format!("{v:.0} B/s"),
        None => "N/A".into(),
    }
}
fn elapsed(v: u64) -> String {
    if v >= 86_400 { format!("{}d {}h", v / 86_400, v % 86_400 / 3600) }
    else { format!("{}h {:02}m", v / 3600, v % 3600 / 60) }
}
pub fn widgets(s: &Snapshot, cfg: &OverlayConfig) -> Vec<Widget> {
    let gpu = s.gpus.get(cfg.gpu_index).or_else(|| s.gpus.first());
    Metric::ALL.into_iter().filter(|m| {
        cfg.visible[*m as usize] && !(m.is_battery() && s.battery_present == Some(false))
    }).map(|metric| {
        let (p, value, sub) = match metric {
            Metric::Cpu => (s.cpu, percent(s.cpu), s.cpu_mhz.map_or_else(
                || if s.cores.is_empty() { "Processor".into() } else { format!("{} logical CPUs", s.cores.len()) },
                |mhz| format!("{:.2} GHz", mhz / 1000.0))),
            Metric::Gpu => {
                let p = gpu.and_then(|g| g.usage);
                (p, percent(p), gpu.map_or_else(|| "Unavailable".into(), |g| g.name.clone()))
            }
            Metric::Ram => { let p=ratio(s.memory); (p, percent(p), pair(s.memory)) }
            Metric::Vram => {
                let v = gpu.and_then(|g| Some((g.dedicated_used?, g.dedicated_total?)));
                let p=ratio(v);
                let sub=if let Some(v)=v { pair(Some(v)) } else {
                    gpu.and_then(|g| g.dedicated_used).map_or_else(|| "Dedicated memory".into(), |used| format!("{:.1} GiB used", gib(used)))
                };
                (p, percent(p), sub)
            }
            Metric::Battery => {
                let p=s.battery_charge.map(f64::from);
                let sub=match (s.charging,s.on_ac,s.remaining_seconds) {
                    (Some(true),_,_) => "Charging".into(), (_,Some(true),_) => "Plugged in".into(),
                    (_,_,Some(t)) => format!("{} left", elapsed(u64::from(t))),
                    (_,Some(false),_) => "On battery".into(), _ => "Power status unknown".into()
                };
                (p,percent(p),sub)
            }
            Metric::Health => {
                let p=s.health(); let (d,f)=s.capacities();
                let sub=match (f,d) {
                    (Some(f),Some(d)) => format!("{:.1} / {:.1} Wh", f as f64/1000.0, d as f64/1000.0),
                    _ => "Capacity unavailable".into()
                };
                (p,percent(p),sub)
            }
            Metric::Disk => {
                let p=ratio(s.disk_space);
                (p,percent(p),format!("R {} | W {}",byte_rate(s.disk_read),byte_rate(s.disk_write)))
            }
            Metric::Network => (None,byte_rate(s.net_down),format!("Up {}",byte_rate(s.net_up))),
            Metric::Uptime => (None,elapsed(s.uptime_seconds),"System uptime".into()),
        };
        Widget { metric, value, sub, progress: p.filter(|v| v.is_finite()).map(|v| v.clamp(0.0,100.0)) }
    }).collect()
}

/// Parse the adapter LUID from the standard Windows GPU counter instance name.
pub fn adapter_id(instance: &str) -> Option<(u32,u32)> {
    let suf=instance.split_once("luid_")?.1;
    let mut parts=suf.split('_');
    let hi=u32::from_str_radix(parts.next()?.strip_prefix("0x")?,16).ok()?;
    let lo=u32::from_str_radix(parts.next()?.strip_prefix("0x")?,16).ok()?;
    Some((hi,lo))
}

/// Windows exposes engine utilization per process; add instances of the same
/// engine, then take the busiest physical engine on each adapter.
pub fn gpu_utilization(instances: &[(String,f64)]) -> BTreeMap<(u32,u32),f64> {
    let mut engines: BTreeMap<((u32,u32),String),f64>=BTreeMap::new();
    for (name,value) in instances {
        if !value.is_finite() || *value < 0.0 { continue; }
        if let (Some(id),Some((_,engine)))=(adapter_id(name),name.split_once("_phys_")) {
            // Preserve the physical and engine indices, ignoring PDH duplicate suffixes.
            let engine=engine.split('#').next().unwrap_or(engine);
            *engines.entry((id,engine.into())).or_default()+=value;
        }
    }
    let mut adapters: BTreeMap<(u32,u32),f64>=BTreeMap::new();
    for ((id,_),load) in engines {
        let load=load.clamp(0.0,100.0);
        adapters.entry(id).and_modify(|old| *old=old.max(load)).or_insert(load);
    }
    adapters
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gpu_groups_processes_without_adding_distinct_engines() {
        let rows=vec![
            ("pid_1_luid_0x00000000_0x00000001_phys_0_eng_0_engtype_3D".into(),30.0),
            ("pid_2_luid_0x00000000_0x00000001_phys_0_eng_0_engtype_3D".into(),25.0),
            ("pid_3_luid_0x00000000_0x00000001_phys_0_eng_1_engtype_Copy".into(),40.0),
            ("pid_1_luid_0x00000000_0x00000002_phys_0_eng_0_engtype_3D".into(),12.0),
        ];
        let values=gpu_utilization(&rows);
        assert_eq!(values[&(0,1)],55.0);
        assert_eq!(values[&(0,2)],12.0);
    }

    #[test]
    fn no_battery_and_missing_values_are_distinct() {
        let mut s=Snapshot::default();
        let cfg=OverlayConfig::default();
        assert!(widgets(&s,&cfg).iter().all(|w| w.value=="N/A"));
        s.battery_present=Some(false);
        assert!(!widgets(&s,&cfg).iter().any(|w| w.metric.is_battery()));
    }

    #[test]
    fn battery_health_weighted_by_design_capacity() {
        let mut s=Snapshot::default();
        s.batteries=vec![BatteryPack{design_mwh:Some(60_000),full_mwh:Some(48_000),..Default::default()},
            BatteryPack{design_mwh:Some(20_000),full_mwh:Some(20_000),..Default::default()}];
        assert!((s.health().unwrap()-85.0).abs()<0.00001);
        s.batteries[1].design_mwh=None;
        assert_eq!(s.health(),None);
    }
}
