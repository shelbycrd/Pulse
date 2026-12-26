//! Generate the original Pulse icon and embed native Windows version/manifest resources.
use std::{env,fs,io,path::{Path,PathBuf},process::Command};
fn u16le(v:&mut Vec<u8>,x:u16){v.extend(x.to_le_bytes());}
fn u32le(v:&mut Vec<u8>,x:u32){v.extend(x.to_le_bytes());}
fn icon()->Vec<u8>{
    let sizes=[16u32,32,48,64,128];let mut images=Vec::new();
    for n in sizes{let mask_stride=n.div_ceil(32)*4;let mut data=Vec::new();
        for v in [40,n,n*2]{u32le(&mut data,v);}u16le(&mut data,1);u16le(&mut data,32);
        for v in [0,n*n*4,0,0,0,0]{u32le(&mut data,v);}
        let trace=[(3.0f32,17.0f32),(10.0,17.0),(13.0,9.0),(17.0,23.0),(21.0,13.0),(24.0,17.0),(29.0,17.0)];
        for y in (0..n).rev(){for x in 0..n{let px=(x as f32+0.5)*32.0/n as f32;let py=(y as f32+0.5)*32.0/n as f32;
            let mut nearest=f32::MAX;for p in trace.windows(2){let(a,b)=(p[0],p[1]);let(dx,dy)=(b.0-a.0,b.1-a.1);let t=(((px-a.0)*dx+(py-a.1)*dy)/(dx*dx+dy*dy)).clamp(0.0,1.0);nearest=nearest.min(((px-a.0-t*dx).powi(2)+(py-a.1-t*dy).powi(2)).sqrt());}
            let t=(2.0-nearest).clamp(0.0,1.0);let blend=|a:f32,b:f32|(a+(b-a)*t).round() as u8;
            data.extend([blend(34.0,223.0),blend(23.0,229.0),blend(6.0,84.0),255]);
        }}data.resize(data.len()+(mask_stride*n) as usize,0);images.push(data);
    }
    let mut ico=Vec::new();u16le(&mut ico,0);u16le(&mut ico,1);u16le(&mut ico,sizes.len() as u16);let mut offset=6+16*sizes.len() as u32;
    for(n,data)in sizes.into_iter().zip(&images){ico.extend([n as u8,n as u8,0,0]);u16le(&mut ico,1);u16le(&mut ico,32);u32le(&mut ico,data.len() as u32);u32le(&mut ico,offset);offset+=data.len() as u32;}
    for data in images{ico.extend(data);}ico
}
fn resource_compiler()->PathBuf{
    if let Some(path)=env::var_os("RC"){return PathBuf::from(path);}
    if Command::new("rc.exe").arg("/?").output().is_ok(){return PathBuf::from("rc.exe");}
    let base=PathBuf::from(env::var_os("ProgramFiles(x86)").unwrap_or_else(||r"C:\Program Files (x86)".into())).join(r"Windows Kits\10\bin");
    let mut versions=fs::read_dir(base).into_iter().flatten().flatten().map(|e|e.path()).collect::<Vec<_>>();versions.sort();
    versions.into_iter().rev().map(|v|v.join(r"x64\rc.exe")).find(|p|p.is_file()).expect("Windows SDK resource compiler rc.exe not found. Install Windows SDK with MSVC build tools.")
}
fn copy_resource(from:&str,to:&Path)->io::Result<()>{fs::copy(from,to).map(|_|())}
fn main(){
    println!("cargo:rerun-if-changed=resources/pulse.rc");println!("cargo:rerun-if-changed=resources/pulse.manifest");println!("cargo:rerun-if-env-changed=RC");
    if env::var("CARGO_CFG_TARGET_OS").as_deref()!=Ok("windows")||env::var("CARGO_CFG_TARGET_ENV").as_deref()!=Ok("msvc"){return;}
    let dir=PathBuf::from(env::var_os("OUT_DIR").unwrap());fs::write(dir.join("pulse.ico"),icon()).unwrap();copy_resource("resources/pulse.rc",&dir.join("pulse.rc")).unwrap();copy_resource("resources/pulse.manifest",&dir.join("pulse.manifest")).unwrap();
    let status=Command::new(resource_compiler()).current_dir(&dir).args(["/nologo","/fo","pulse.res","pulse.rc"]).status().expect("Unable to run rc.exe");assert!(status.success(),"Windows resource compilation failed");
    println!("cargo:rustc-link-arg-bin=pulse={}",dir.join("pulse.res").display());
}
