//! Optional WDDM 2.4+ adapter performance readings. No vendor DLL, WMI, or driver installation.
//! Struct layouts and units follow the Windows SDK d3dkmthk.h definitions.
use crate::telemetry::Gpu;
use std::{ffi::c_void,mem::size_of};
#[repr(C)]struct Open{low:u32,high:i32,adapter:u32}
#[repr(C)]struct Close{adapter:u32}
#[repr(C)]struct Query{adapter:u32,kind:u32,data:*mut c_void,size:u32}
#[repr(C)]#[derive(Default)]struct Node{node:u32,physical:u32,frequency:u64,max_frequency:u64,max_oc:u64,voltage:u32,max_voltage:u32,max_voltage_oc:u32,max_latency:u64}
#[repr(C)]#[derive(Default)]struct Perf{physical:u32,memory_frequency:u64,max_memory_frequency:u64,max_memory_oc:u64,memory_bandwidth:u64,pcie_bandwidth:u64,fan_rpm:u32,power:u32,temperature:u32,power_override:u8}
#[link(name="gdi32")]extern "system"{
    fn D3DKMTOpenAdapterFromLuid(value:*mut Open)->i32;
    fn D3DKMTCloseAdapter(value:*const Close)->i32;
    fn D3DKMTQueryAdapterInfo(value:*const Query)->i32;
}
struct Adapter(u32);
impl Drop for Adapter{fn drop(&mut self){unsafe{D3DKMTCloseAdapter(&Close{adapter:self.0});}}}
impl Adapter{
    fn open(id:(u32,u32))->Option<Self>{let mut value=Open{low:id.1,high:id.0 as i32,adapter:0};(unsafe{D3DKMTOpenAdapterFromLuid(&mut value)}==0&&value.adapter!=0).then(||Self(value.adapter))}
    fn query<T>(&self,kind:u32,value:&mut T)->bool{unsafe{D3DKMTQueryAdapterInfo(&Query{adapter:self.0,kind,data:(value as *mut T).cast(),size:size_of::<T>() as u32})==0}}
}
fn positive(v:u64)->Option<f64>{(v>0&&v!=u64::MAX).then_some(v as f64)}
pub fn sample(gpu:&mut Gpu){
    gpu.temperature_c=None;gpu.engine_mhz=None;gpu.power_percent=None;gpu.memory_mhz=None;
    let Some(adapter)=Adapter::open(gpu.id)else{return;};
    let mut perf=Perf::default();if adapter.query(62,&mut perf){
        // Zero fields can indicate a provider that does not implement this measurement.
        gpu.temperature_c=(1..=1500).contains(&perf.temperature).then_some(perf.temperature as f64/10.0);
        gpu.power_percent=(1..=1000).contains(&perf.power).then_some(perf.power as f64/10.0);
        gpu.memory_mhz=positive(perf.memory_frequency).map(|v|v/1_000_000.0);
    }
    let mut node=Node::default();if adapter.query(61,&mut node){gpu.engine_mhz=positive(node.frequency).map(|v|v/1_000_000.0);}
}
#[cfg(test)]mod tests{use super::*;#[test]fn sdk_abi_x64(){assert_eq!(size_of::<Open>(),12);assert_eq!(size_of::<Query>(),24);assert_eq!(size_of::<Node>(),56);assert_eq!(size_of::<Perf>(),64);}}
