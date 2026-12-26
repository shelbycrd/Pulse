//! PDH wildcard and scalar counters. No locale-specific object names.
use std::{ffi::c_void, mem::size_of, ptr::null_mut};

type Handle = *mut c_void;
const FMT: u32 = 0x200 | 0x8000; // PDH_FMT_DOUBLE | PDH_FMT_NOCAP100
const MORE_DATA: u32 = 0x800007D2;
const MAX_ARRAY_BYTES: usize = 16 * 1024 * 1024;

#[repr(C)]
struct Value { status: u32, value: f64 }
#[repr(C)]
struct Item { name: *const u16, value: Value }

#[link(name="pdh")]
extern "system" {
    fn PdhOpenQueryW(source: *const u16, user: usize, query: *mut Handle) -> u32;
    fn PdhAddEnglishCounterW(query: Handle, path: *const u16, user: usize, counter: *mut Handle) -> u32;
    fn PdhCollectQueryData(query: Handle) -> u32;
    fn PdhGetFormattedCounterValue(counter: Handle, format: u32, kind: *mut u32, value: *mut Value) -> u32;
    fn PdhGetFormattedCounterArrayW(counter: Handle, format: u32, bytes: *mut u32, count: *mut u32, buffer: *mut Item) -> u32;
    fn PdhCloseQuery(query: Handle) -> u32;
}

pub struct Query(Handle);
#[derive(Clone,Copy)]
pub struct Counter(Handle);

fn wide(s:&str)->Vec<u16>{s.encode_utf16().chain(Some(0)).collect()}
fn valid(v:&Value)->Option<f64>{
    (v.status<=1 && v.value.is_finite() && v.value>=0.0).then_some(v.value)
}

impl Query {
    pub fn new()->Option<Self>{
        let mut h=null_mut();
        if unsafe{PdhOpenQueryW(std::ptr::null(),0,&mut h)}!=0 || h.is_null(){None}else{Some(Self(h))}
    }
    pub fn add(&self,path:&str)->Option<Counter>{
        let mut h=null_mut();
        if unsafe{PdhAddEnglishCounterW(self.0,wide(path).as_ptr(),0,&mut h)}!=0||h.is_null(){None}else{Some(Counter(h))}
    }
    pub fn collect(&self)->bool{(unsafe{PdhCollectQueryData(self.0)})==0}
}
impl Drop for Query {fn drop(&mut self){unsafe{PdhCloseQuery(self.0);}}}

impl Counter {
    pub fn scalar(self)->Option<f64>{
        let mut v=Value{status:u32::MAX,value:0.0};
        if unsafe{PdhGetFormattedCounterValue(self.0,FMT,null_mut(),&mut v)}!=0{return None;}
        valid(&v)
    }
    pub fn array(self)->Vec<(String,f64)>{
        let mut bytes=0u32;
        let mut count=0u32;
        if unsafe{PdhGetFormattedCounterArrayW(self.0,FMT,&mut bytes,&mut count,null_mut())}!=MORE_DATA {
            return Vec::new();
        }
        // The buffer must be aligned for an Item, including its f64.
        for _ in 0..3 {
            if bytes==0||bytes as usize>MAX_ARRAY_BYTES{return Vec::new();}
            let mut buf=vec![0u64;(bytes as usize+7)/8];
            let len=buf.len()*size_of::<u64>();
            let ptr=buf.as_mut_ptr().cast::<Item>();
            let status=unsafe{PdhGetFormattedCounterArrayW(self.0,FMT,&mut bytes,&mut count,ptr)};
            if status==MORE_DATA{continue;}
            if status!=0||count as usize>len/size_of::<Item>(){return Vec::new();}
            let base=buf.as_ptr() as usize;
            let mut out=Vec::new();
            for item in unsafe{std::slice::from_raw_parts(ptr,count as usize)} {
                let Some(value)=valid(&item.value) else {continue;};
                let addr=item.name as usize;
                if addr<base||addr>=base+len||(addr-base)%2!=0 {continue;}
                let max=(base+len-addr)/2;
                let chars=unsafe{std::slice::from_raw_parts(item.name,max)};
                let Some(end)=chars.iter().position(|c|*c==0) else {continue;};
                out.push((String::from_utf16_lossy(&chars[..end]),value));
            }
            return out;
        }
        Vec::new()
    }
}
