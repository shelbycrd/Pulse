//! Sample hardware independently of the UI. Rate counters warm up before display.
use super::{battery, cpu_times, dxgi, gpu_perf, memory, pdh::{Counter,Query}};
use crate::{CpuTimes, cpu_usage, telemetry::{adapter_id,gpu_utilization,Gpu,Snapshot}};
use std::{collections::BTreeMap, time::{Duration,Instant}};

#[link(name="kernel32")]
extern "system" {
    fn GetTickCount64()->u64;
    fn GetWindowsDirectoryW(buffer:*mut u16,size:u32)->u32;
    fn GetDiskFreeSpaceExW(path:*const u16,available:*mut u64,total:*mut u64,free:*mut u64)->i32;
    fn GetActiveProcessorCount(group:u16)->u32;
}
#[repr(C)]#[derive(Clone,Copy,Default)]
struct ProcessorPowerInformation{number:u32,max_mhz:u32,current_mhz:u32,mhz_limit:u32,max_idle_state:u32,current_idle_state:u32}
#[link(name="powrprof")]
extern "system"{fn CallNtPowerInformation(level:u32,input:*const std::ffi::c_void,input_len:u32,output:*mut std::ffi::c_void,output_len:u32)->i32;}
fn native_frequency()->Option<f64>{
    let count=unsafe{GetActiveProcessorCount(0xffff)} as usize;if count==0||count>4096{return None;}
    let mut values=vec![ProcessorPowerInformation::default();count];
    let size=(count*std::mem::size_of::<ProcessorPowerInformation>()) as u32;
    if unsafe{CallNtPowerInformation(11,std::ptr::null(),0,values.as_mut_ptr().cast(),size)}!=0{return None;}
    let mut sum=0u64;let mut valid=0u32;
    for p in values{if (1..=20_000).contains(&p.current_mhz){sum+=u64::from(p.current_mhz);valid+=1;}}
    (valid!=0).then(||sum as f64/f64::from(valid))
}

#[derive(Default)]
struct Counters {
    total_cpu:Option<Counter>, cores:Option<Counter>, frequency:Option<Counter>, gpu:Option<Counter>, vram:Option<Counter>,
    disk_read:Option<Counter>,disk_write:Option<Counter>,net_down:Option<Counter>,net_up:Option<Counter>,
}
impl Counters {
    fn new(q:&Query)->Self {
        Self {
            total_cpu:q.add(r"\Processor Information(_Total)\% Processor Time"),
            cores:q.add(r"\Processor Information(*)\% Processor Time"),
            frequency:q.add(r"\Processor Information(_Total)\Processor Frequency"),
            gpu:q.add(r"\GPU Engine(*)\Utilization Percentage"),
            vram:q.add(r"\GPU Adapter Memory(*)\Dedicated Usage"),
            disk_read:q.add(r"\PhysicalDisk(_Total)\Disk Read Bytes/sec"),
            disk_write:q.add(r"\PhysicalDisk(_Total)\Disk Write Bytes/sec"),
            net_down:q.add(r"\Network Interface(*)\Bytes Received/sec"),
            net_up:q.add(r"\Network Interface(*)\Bytes Sent/sec"),
        }
    }
}

fn sum_network(rows:Vec<(String,f64)>)->Option<f64> {
    let values:Vec<f64>=rows.into_iter().filter(|(n,_)|n!="_Total").map(|(_,v)|v).collect();
    (!values.is_empty()).then(||values.into_iter().sum())
}

fn disk_space()->Option<(u64,u64)>{
    let mut path=[0u16;260];
    let n=unsafe{GetWindowsDirectoryW(path.as_mut_ptr(),path.len() as u32)};
    if n<3||n>=path.len() as u32{return None;}
    // Use the volume containing Windows, rather than summing duplicate mounts.
    if path[1]!=b':' as u16{return None;}
    path[2]=b'\\' as u16;path[3]=0;
    let(mut total,mut free)=(0,0);
    if unsafe{GetDiskFreeSpaceExW(path.as_ptr(),std::ptr::null_mut(),&mut total,&mut free)}==0{return None;}
    Some((total.checked_sub(free)?,total))
}

pub struct Monitor {
    query:Option<Query>,counters:Counters,cpu:Option<CpuTimes>,
    adapters:Vec<Gpu>,snapshot:Snapshot,last_slow:Option<Instant>,last_battery:Option<Instant>,
    pdh_warm:bool,last_adapters:Option<Instant>,last_gpu_perf:Option<Instant>,last_frequency:Option<Instant>,fallback_mhz:Option<f64>,
}
impl Monitor {
    pub fn new()->Self{
        let query=Query::new();
        let counters=query.as_ref().map(Counters::new).unwrap_or_default();
        Self{query,counters,cpu:None,adapters:dxgi::adapters(),snapshot:Snapshot::default(),
            last_slow:None,last_battery:None,pdh_warm:false,last_adapters:None,last_gpu_perf:None,last_frequency:None,fallback_mhz:None}
    }
    pub fn sample(&mut self)->Snapshot{
        let now=Instant::now();
        let slow=self.last_slow.map_or(true,|t|now.duration_since(t)>=Duration::from_secs(60));
        let battery_due=self.last_battery.map_or(true,|t|now.duration_since(t)>=Duration::from_secs(5));
        if self.last_adapters.is_none_or(|t|now.duration_since(t)>=Duration::from_secs(300)){
            if self.last_adapters.is_some(){
                self.adapters=dxgi::adapters();
                // Retry counter discovery after hardware changes and missing providers.
                self.query=Query::new();
                self.counters=self.query.as_ref().map(Counters::new).unwrap_or_default();
                self.pdh_warm=false;
                self.last_gpu_perf=None;
            }
            self.last_adapters=Some(now);
        }
        if self.last_gpu_perf.is_none_or(|t|now.duration_since(t)>=Duration::from_secs(10)){
            for gpu in &mut self.adapters{gpu_perf::sample(gpu);} self.last_gpu_perf=Some(now);
        }
        if slow{
            self.snapshot.batteries=battery::packs();
            self.snapshot.disk_space=disk_space();
            self.last_slow=Some(now);
        }
        if battery_due{
            match super::battery(){
                Ok(Some(b))=>{
                    self.snapshot.battery_present=b.present.or_else(||(!self.snapshot.batteries.is_empty()).then_some(true));
                    self.snapshot.battery_charge=b.charge_percent;
                    self.snapshot.on_ac=b.on_ac;self.snapshot.charging=b.charging;
                    self.snapshot.remaining_seconds=b.remaining_seconds;
                    // Read detailed power flow on its slower cadence.
                    if !slow{self.snapshot.batteries=battery::packs();}
                }
                Ok(None)=>{
                    self.snapshot.battery_present=Some(false);self.snapshot.battery_charge=None;
                    self.snapshot.on_ac=None;self.snapshot.charging=None;self.snapshot.remaining_seconds=None;
                    self.snapshot.batteries.clear();
                }
                Err(_)=>{
                    self.snapshot.battery_present=None;self.snapshot.battery_charge=None;
                    self.snapshot.on_ac=None;self.snapshot.charging=None;self.snapshot.remaining_seconds=None;
                }
            }
            self.last_battery=Some(now);
        }
        let next=cpu_times().ok();
        self.snapshot.cpu=self.cpu.zip(next).and_then(|(a,b)|cpu_usage(a,b));self.cpu=next;
        self.snapshot.memory=memory().ok().and_then(|m|Some((m.total_bytes.checked_sub(m.available_bytes)?,m.total_bytes)));
        self.snapshot.uptime_seconds=unsafe{GetTickCount64()}/1000;
        let collected=self.query.as_ref().map_or(false,Query::collect);
        let ready=collected&&self.pdh_warm;
        self.pdh_warm=collected;
        self.snapshot.gpus=self.adapters.clone();
        self.snapshot.cores.clear();self.snapshot.cpu_mhz=None;
        self.snapshot.disk_read=None;self.snapshot.disk_write=None;self.snapshot.net_down=None;self.snapshot.net_up=None;
        if ready{
            let c=&self.counters;
            if let Some(total)=c.total_cpu.and_then(Counter::scalar){self.snapshot.cpu=Some(total.clamp(0.0,100.0));}
            self.snapshot.cores=c.cores.map(Counter::array).unwrap_or_default().into_iter()
                .filter(|(n,_)|!n.contains("_Total")).map(|(n,v)|(n,v.clamp(0.0,100.0))).collect();
            self.snapshot.cpu_mhz=c.frequency.and_then(Counter::scalar);
            self.snapshot.disk_read=c.disk_read.and_then(Counter::scalar);
            self.snapshot.disk_write=c.disk_write.and_then(Counter::scalar);
            self.snapshot.net_down=c.net_down.and_then(|c|sum_network(c.array()));
            self.snapshot.net_up=c.net_up.and_then(|c|sum_network(c.array()));
            let utilization=gpu_utilization(&c.gpu.map(Counter::array).unwrap_or_default());
            let mut memory:BTreeMap<(u32,u32),u64>=BTreeMap::new();
            for(n,v) in c.vram.map(Counter::array).unwrap_or_default(){
                if let Some(id)=adapter_id(&n) {
                    let val=memory.entry(id).or_default();*val=val.saturating_add(v as u64);
                }
            }
            for id in utilization.keys().chain(memory.keys()){
                if !self.snapshot.gpus.iter().any(|g|g.id==*id){
                    self.snapshot.gpus.push(Gpu{id:*id,name:format!("Adapter {:08x}:{:08x}",id.0,id.1),..Default::default()});
                }
            }
            for g in &mut self.snapshot.gpus{
                g.usage=utilization.get(&g.id).copied();g.dedicated_used=memory.get(&g.id).copied();
            }
        }
        if self.snapshot.cpu_mhz.is_none(){
            if self.last_frequency.is_none_or(|t|now.duration_since(t)>=Duration::from_secs(5)){
                self.fallback_mhz=native_frequency();self.last_frequency=Some(now);
            }
            self.snapshot.cpu_mhz=self.fallback_mhz;
        }
        self.snapshot.clone()
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn native_monitor_smoke(){
        let mut monitor=Monitor::new();
        monitor.sample();
        std::thread::sleep(Duration::from_millis(1100));
        let s=monitor.sample();
        assert!(s.memory.is_some(),"GlobalMemoryStatusEx failed");
        // Independent Win32 total-memory reading (usage can change between calls).
        if let Some((_,total))=s.memory{assert_eq!(total,super::memory().unwrap().total_bytes);}
        if let Some(cpu)=s.cpu{assert!((0.0..=100.0).contains(&cpu));}
        if let Some((used,total))=s.memory{assert!(used<=total&&total>0);}
        for gpu in s.gpus{if let Some(v)=gpu.usage{assert!((0.0..=100.0).contains(&v));}if let Some(v)=gpu.temperature_c{assert!((0.1..=150.0).contains(&v));}}
    }

    #[test]#[ignore="Manual local-only hardware diagnostics; no files or network"]
    fn hardware_diagnostics(){let mut m=Monitor::new();m.sample();std::thread::sleep(Duration::from_secs(2));let s=m.sample();
        println!("CPU={:?}% clock={:?} MHz cores={} memory={:?} disk={:?} read={:?} write={:?} down={:?} up={:?} uptime={}s",s.cpu,s.cpu_mhz,s.cores.len(),s.memory,s.disk_space,s.disk_read,s.disk_write,s.net_down,s.net_up,s.uptime_seconds);
        println!("Battery presence={:?}, charge={:?}, health={:?}, packs={:?}",s.battery_present,s.battery_charge,s.health(),s.batteries);
        for (i,g) in s.gpus.iter().enumerate(){println!("Adapter {i}: utilization={:?}% dedicated={:?}/{:?} temp={:?}C engine0={:?}MHz power={:?}%",g.usage,g.dedicated_used,g.dedicated_total,g.temperature_c,g.engine_mhz,g.power_percent);}
    }
}
