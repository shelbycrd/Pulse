//! Enumerate actual hardware adapters and their dedicated memory via DXGI 1.1.
use crate::telemetry::Gpu;
use std::{ffi::c_void, ptr::null_mut};

#[repr(C)]
pub(crate) struct Guid {pub a:u32,pub b:u16,pub c:u16,pub d:[u8;8]}
const IID_FACTORY1:Guid=Guid{a:0x770aae78,b:0xf26f,c:0x4dba,d:[0xa8,0x29,0x25,0x3c,0x83,0xd1,0xb3,0x87]};

#[repr(C)]
struct AdapterDesc {
    description:[u16;128],vendor:u32,device:u32,subsys:u32,revision:u32,
    dedicated_video:usize,dedicated_system:usize,shared_system:usize,
    luid_low:u32,luid_high:i32,flags:u32,
}
#[link(name="dxgi")]
extern "system" {fn CreateDXGIFactory1(id:*const Guid,out:*mut *mut c_void)->i32;}

struct Com(*mut c_void);
impl Com {
    unsafe fn method(&self,index:usize)->*const c_void {
        let vtable=*(self.0 as *const *const *const c_void);
        *vtable.add(index)
    }
}
impl Drop for Com {
    fn drop(&mut self){
        unsafe {
            let release:unsafe extern "system" fn(*mut c_void)->u32=std::mem::transmute(self.method(2));
            release(self.0);
        }
    }
}

pub fn adapters()->Vec<Gpu>{
    unsafe {
        let mut factory=null_mut();
        if CreateDXGIFactory1(&IID_FACTORY1,&mut factory)<0||factory.is_null(){return Vec::new();}
        let factory=Com(factory);
        // IDXGIFactory1::EnumAdapters1, slot 12; IDXGIAdapter1::GetDesc1, slot 10.
        let enumerate:unsafe extern "system" fn(*mut c_void,u32,*mut *mut c_void)->i32=std::mem::transmute(factory.method(12));
        let mut result=Vec::new();
        for i in 0..64 {
            let mut adapter=null_mut();
            if enumerate(factory.0,i,&mut adapter)<0||adapter.is_null(){break;}
            let adapter=Com(adapter);
            let get_desc:unsafe extern "system" fn(*mut c_void,*mut AdapterDesc)->i32=std::mem::transmute(adapter.method(10));
            let mut desc:AdapterDesc=std::mem::zeroed();
            if get_desc(adapter.0,&mut desc)<0 || desc.flags&2!=0{continue;}
            let end=desc.description.iter().position(|v|*v==0).unwrap_or(128);
            result.push(Gpu{name:String::from_utf16_lossy(&desc.description[..end]),
                id:(desc.luid_high as u32,desc.luid_low),
                dedicated_total:(desc.dedicated_video>0).then_some(desc.dedicated_video as u64),
                ..Default::default()});
        }
        result
    }
}
