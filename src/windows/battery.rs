//! Battery-class device queries. Read only: never send battery control operations.
use crate::telemetry::BatteryPack;
use super::dxgi::Guid;
use std::{ffi::c_void, mem::size_of, ptr::{null,null_mut}};

type Handle=*mut c_void;
const INVALID:Handle=(-1isize) as Handle;
const GUID_BATTERY:Guid=Guid{a:0x72631e54,b:0x78a4,c:0x11d0,d:[0xbc,0xf7,0x00,0xaa,0x00,0xb7,0xb3,0x2a]};
const IO_TAG:u32=0x00294040;
const IO_INFO:u32=0x00294044;
const IO_STATUS:u32=0x0029404c;

#[repr(C)]
struct DeviceInterface {size:u32,class:Guid,flags:u32,reserved:usize}
#[repr(C)]
struct Query {tag:u32,level:u32,at_rate:i32}
#[repr(C)]
struct Info {
    capabilities:u32,technology:u8,reserved:[u8;3],chemistry:[u8;4],
    designed:u32,full:u32,default_alert1:u32,default_alert2:u32,
    critical_bias:u32,cycles:u32,
}
#[repr(C)]
struct WaitStatus{tag:u32,timeout:u32,power_state:u32,low:u32,high:u32}
#[repr(C)]
struct Status{power_state:u32,capacity:u32,voltage:u32,rate:i32}
#[link(name="setupapi")]
extern "system" {
    fn SetupDiGetClassDevsW(guid:*const Guid,enumerator:*const u16,parent:Handle,flags:u32)->Handle;
    fn SetupDiEnumDeviceInterfaces(set:Handle,device:Handle,guid:*const Guid,index:u32,data:*mut DeviceInterface)->i32;
    fn SetupDiGetDeviceInterfaceDetailW(set:Handle,data:*mut DeviceInterface,detail:*mut c_void,size:u32,required:*mut u32,device:Handle)->i32;
    fn SetupDiDestroyDeviceInfoList(set:Handle)->i32;
}
#[link(name="kernel32")]
extern "system" {
    fn CreateFileW(path:*const u16,access:u32,share:u32,security:Handle,disposition:u32,flags:u32,template:Handle)->Handle;
    fn DeviceIoControl(device:Handle,code:u32,input:*const c_void,input_len:u32,output:*mut c_void,output_len:u32,returned:*mut u32,overlapped:Handle)->i32;
    fn CloseHandle(handle:Handle)->i32;
}

fn ioctl<I,O>(h:Handle,code:u32,input:&I,output:&mut O)->bool{
    let mut returned=0;
    (unsafe{DeviceIoControl(h,code,(input as *const I).cast(),size_of::<I>() as u32,(output as *mut O).cast(),size_of::<O>() as u32,&mut returned,null_mut())})!=0 && returned as usize>=size_of::<O>()
}
struct Device(Handle);
impl Drop for Device{fn drop(&mut self){unsafe{CloseHandle(self.0);}}}
struct Set(Handle);
impl Drop for Set{fn drop(&mut self){unsafe{SetupDiDestroyDeviceInfoList(self.0);}}}

fn capacity(v:u32)->Option<u32>{(v!=u32::MAX&&v!=0).then_some(v)}

pub fn packs()->Vec<BatteryPack>{
    unsafe {
        let set=SetupDiGetClassDevsW(&GUID_BATTERY,null(),null_mut(),0x12);
        if set==INVALID{return Vec::new();}
        let set=Set(set);
        let mut packs=Vec::new();
        for index in 0..32 {
            let mut data:DeviceInterface=std::mem::zeroed();
            data.size=size_of::<DeviceInterface>() as u32;
            if SetupDiEnumDeviceInterfaces(set.0,null_mut(),&GUID_BATTERY,index,&mut data)==0{break;}
            let mut size=0;
            SetupDiGetDeviceInterfaceDetailW(set.0,&mut data,null_mut(),0,&mut size,null_mut());
            if size<8||size>65536{continue;}
            let mut detail=vec![0u64;(size as usize+7)/8];
            let raw=detail.as_mut_ptr().cast::<u8>();
            // On Windows x64, cbSize is 8; DevicePath begins at offset 4.
            *raw.cast::<u32>()=if cfg!(target_pointer_width="64"){8}else{6};
            if SetupDiGetDeviceInterfaceDetailW(set.0,&mut data,raw.cast(),size,&mut size,null_mut())==0{continue;}
            let h=CreateFileW(raw.add(4).cast(),0x80000000,3,null_mut(),3,0,null_mut());
            if h==INVALID{continue;}
            let device=Device(h);
            let mut tag=0u32;
            if !ioctl(device.0,IO_TAG,&0u32,&mut tag)||tag==0{continue;}
            let mut info:Info=std::mem::zeroed();
            if !ioctl(device.0,IO_INFO,&Query{tag,level:0,at_rate:0},&mut info){continue;}
            if info.capabilities&0x80000000==0{continue;} // system battery only
            let absolute=info.capabilities&0x40000000==0;
            let mut pack=BatteryPack{
                design_mwh:if absolute{capacity(info.designed)}else{None},
                full_mwh:if absolute{capacity(info.full)}else{None},
                cycles:capacity(info.cycles),..Default::default()
            };
            let mut status:Status=std::mem::zeroed();
            if ioctl(device.0,IO_STATUS,&WaitStatus{tag,timeout:0,power_state:0,low:0,high:u32::MAX},&mut status){
                pack.remaining_mwh=(absolute&&status.capacity!=u32::MAX).then_some(status.capacity);
                pack.voltage_mv=capacity(status.voltage);
                pack.rate_mw=(absolute&&status.rate!=i32::MIN).then_some(status.rate);
            }
            packs.push(pack);
        }
        packs
    }
}
