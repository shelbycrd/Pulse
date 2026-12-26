//! Opt-in, per-user startup. No elevation or Windows service.
use super::winui::{wide,H};
use std::ptr::null_mut;

const HKCU:H=(0x80000001u32 as i32 as isize) as H;
const RUN:&str="Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const NAME:&str="Pulse";
#[link(name="advapi32")]
extern "system"{
    fn RegGetValueW(key:H,subkey:*const u16,value:*const u16,flags:u32,kind:*mut u32,data:H,bytes:*mut u32)->i32;
    fn RegSetKeyValueW(key:H,subkey:*const u16,value:*const u16,kind:u32,data:*const std::ffi::c_void,bytes:u32)->i32;
    fn RegDeleteKeyValueW(key:H,subkey:*const u16,value:*const u16)->i32;
}
pub fn enabled()->bool{
    let mut buffer=[0u16;32768];let mut bytes=(buffer.len()*2) as u32;
    (unsafe{RegGetValueW(HKCU,wide(RUN).as_ptr(),wide(NAME).as_ptr(),2,null_mut(),buffer.as_mut_ptr().cast(),&mut bytes)})==0
}
pub fn set(enabled:bool)->bool{
    let key=wide(RUN);let name=wide(NAME);
    if enabled{
        let Ok(path)=std::env::current_exe() else{return false;};
        let value=wide(&format!("\"{}\"",path.to_string_lossy()));
        (unsafe{RegSetKeyValueW(HKCU,key.as_ptr(),name.as_ptr(),1,value.as_ptr().cast(),(value.len()*2) as u32)})==0
    }else{
        let code=unsafe{RegDeleteKeyValueW(HKCU,key.as_ptr(),name.as_ptr())};
        code==0||code==2
    }
}
