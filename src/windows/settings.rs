//! Local-only preferences. Import/export never executes content or includes window position.
use crate::telemetry::{Font,Hotkey,Layout,Metric,OverlayConfig,Style,Theme};
use super::winui::Point;
use std::{fs,io::{self,Read},path::{Path,PathBuf}};

#[derive(Default)]
pub struct Preferences { pub overlay:OverlayConfig,pub position:Option<Point>,pub hidden:bool }
fn file()->Option<PathBuf>{ Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Pulse").join("overlay.conf")) }
fn read(path:&Path)->io::Result<String>{
    let mut text=String::new();fs::File::open(path)?.take(65537).read_to_string(&mut text)?;
    if text.len()>65536{return Err(io::Error::new(io::ErrorKind::InvalidData,"Settings file exceeds 64 KiB"));}
    Ok(text)
}
fn atomic_write(path:&Path,text:&str)->io::Result<()> {
    let temp=path.with_extension("pulse-tmp");
    // A PID-specific temporary file avoids collision with another unrelated file.
    let stamp=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos();
    let temp=temp.with_extension(format!("{}-{stamp}.tmp",std::process::id()));
    let mut f=fs::OpenOptions::new().write(true).create_new(true).open(&temp)?;
    let result=(||{use std::io::Write;f.write_all(text.as_bytes())?;f.sync_all()?;drop(f);fs::rename(&temp,path)})();
    if result.is_err(){let _=fs::remove_file(&temp);}result
}
fn style(value:&str)->Option<Style>{match value{"rings"=>Some(Style::Rings),"bars"=>Some(Style::Bars),"history"=>Some(Style::History),_=>None}}
fn style_name(style:Style)->&'static str{match style{Style::Rings=>"rings",Style::Bars=>"bars",Style::History=>"history"}}
fn bool_value(value:&str)->Option<bool>{match value{"0"=>Some(false),"1"=>Some(true),_=>None}}
fn digits(value:&str,max:u8)->Option<[u8;9]>{
    let mut arr=[0;9];if value.len()!=9{return None;}
    for (i,b) in value.bytes().enumerate(){let n=b.checked_sub(b'0')?;if n>max{return None;}arr[i]=n;}
    Some(arr)
}
fn encode(arr:impl IntoIterator<Item=u8>)->String{arr.into_iter().map(|v|char::from(b'0'+v)).collect()}
impl Preferences {
    pub fn load()->Self{file().and_then(|p|read(&p).ok()).map_or_else(Self::default,|data|Self::parse(&data))}
    fn parse(data:&str)->Self {
        let mut p=Self::default();let(mut x,mut y)=(None,None);
        for line in data.lines(){
            let Some((key,value))=line.split_once('=') else{continue;}; let cfg=&mut p.overlay;
            match key {
                "style"=>if let Some(v)=style(value){cfg.style=v;},
                "layout"=>if value=="vertical"{cfg.layout=Layout::Vertical;},
                "metrics"=>if let Some(v)=digits(value,1){cfg.visible=v.map(|v|v==1);},
                "order"=>if let Some(v)=digits(value,8){let mut seen=[false;9];for i in v{seen[i as usize]=true;}if seen.iter().all(|v|*v){cfg.order=v.map(|i|Metric::ALL[i as usize]);}},
                "colors"=>if let Some(v)=digits(value,4){cfg.colors=v;},
                "indicators"=>if let Some(v)=digits(value,3){cfg.indicators=v.map(|i|if i==0{None}else{Some(Style::ALL[(i-1) as usize])});},
                "theme"=>cfg.theme=match value{"violet"=>Theme::Violet,"emerald"=>Theme::Emerald,"amber"=>Theme::Amber,_=>Theme::Cyan},
                "font"=>cfg.font=match value{"cascadia"=>Font::Cascadia,"consolas"=>Font::Consolas,_=>Font::Segoe},
                "hotkey"=>cfg.hotkey=match value{"ctrl_shift_p"=>Hotkey::CtrlShiftP,"alt_shift_p"=>Hotkey::AltShiftP,"disabled"=>Hotkey::Disabled,_=>Hotkey::CtrlAltP},
                "scale"=>if let Ok(v)=value.parse::<u16>(){if [75,100,125,150].contains(&v){cfg.scale_percent=v;}},
                "spacing"=>if let Ok(v)=value.parse::<u16>(){if [0,4,8,12].contains(&v){cfg.spacing=v;}},
                "refresh_seconds"=>if let Ok(v)=value.parse::<u64>(){if [1,2,5].contains(&v){cfg.refresh_seconds=v;}},
                "topmost"=>if let Some(v)=bool_value(value){cfg.topmost=v;},
                "click_through"=>if let Some(v)=bool_value(value){cfg.click_through=v;},
                "fullscreen_hide"=>if let Some(v)=bool_value(value){cfg.fullscreen_hide=v;},
                "opacity"=>if let Ok(v)=value.parse::<u8>(){cfg.opacity=v.clamp(96,255);},
                "gpu"=>if let Ok(v)=value.parse::<usize>(){cfg.gpu_index=v.min(63);},
                "hidden"=>if let Some(v)=bool_value(value){p.hidden=v;},
                "x"=>x=value.parse::<i32>().ok(),"y"=>y=value.parse::<i32>().ok(),_=>(),
            }
        }
        p.position=x.zip(y).map(|(x,y)|Point{x,y});p
    }
    fn encode_overlay(cfg:&OverlayConfig)->String{
        format!("version=1\nstyle={}\nlayout={}\nmetrics={}\norder={}\ncolors={}\nindicators={}\ntheme={}\nfont={}\nhotkey={}\nscale={}\nspacing={}\ntopmost={}\nclick_through={}\nfullscreen_hide={}\nopacity={}\ngpu={}\nrefresh_seconds={}\n",style_name(cfg.style),if cfg.layout==Layout::Vertical{"vertical"}else{"horizontal"},
            encode(cfg.visible.map(u8::from)),encode(cfg.order.map(|m|m as u8)),encode(cfg.colors),encode(cfg.indicators.map(|s|s.map_or(0,|s|s as u8+1))),
            match cfg.theme{Theme::Cyan=>"cyan",Theme::Violet=>"violet",Theme::Emerald=>"emerald",Theme::Amber=>"amber"},match cfg.font{Font::Segoe=>"segoe",Font::Cascadia=>"cascadia",Font::Consolas=>"consolas"},
            match cfg.hotkey{Hotkey::CtrlAltP=>"ctrl_alt_p",Hotkey::CtrlShiftP=>"ctrl_shift_p",Hotkey::AltShiftP=>"alt_shift_p",Hotkey::Disabled=>"disabled"},cfg.scale_percent,cfg.spacing,u8::from(cfg.topmost),u8::from(cfg.click_through),u8::from(cfg.fullscreen_hide),cfg.opacity,cfg.gpu_index,cfg.refresh_seconds)
    }
    pub fn save(&self){
        let Some(path)=file() else{return;};let Some(dir)=path.parent() else{return;}; if fs::create_dir_all(dir).is_err(){return;}
        let mut data=Self::encode_overlay(&self.overlay);data.push_str(&format!("hidden={}\n",u8::from(self.hidden)));
        if let Some(p)=self.position{data.push_str(&format!("x={}\ny={}\n",p.x,p.y));}let _=atomic_write(&path,&data);
    }
    pub fn import(path:&Path)->io::Result<OverlayConfig>{
        let data=read(path)?;if !data.lines().any(|l|l=="version=1"){return Err(io::Error::new(io::ErrorKind::InvalidData,"Not a Pulse settings version 1 file"));}
        Ok(Self::parse(&data).overlay)
    }
    pub fn export(cfg:&OverlayConfig,path:&Path)->io::Result<()>{atomic_write(path,&Self::encode_overlay(cfg))}
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn roundtrip_and_invalid_input(){let mut c=OverlayConfig::default();c.theme=Theme::Violet;c.font=Font::Consolas;c.hotkey=Hotkey::Disabled;c.scale_percent=125;c.spacing=12;c.order.swap(0,8);c.colors[0]=4;c.indicators[1]=Some(Style::History);c.refresh_seconds=5;
        let text=Preferences::encode_overlay(&c);let p=Preferences::parse(&text);assert_eq!(Preferences::encode_overlay(&p.overlay),text);assert!(!text.contains("hidden="));
        let p=Preferences::parse("order=000000000\ncolors=999999999\nscale=999\nopacity=0\nrefresh_seconds=0\n");assert_eq!(p.overlay.order,Metric::ALL);assert_eq!(p.overlay.scale_percent,100);assert_eq!(p.overlay.opacity,96);assert_eq!(p.overlay.refresh_seconds,1);}
    #[test]fn import_export_replaces_atomically_and_rejects_unknown_format(){
        let stamp=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let file=std::env::temp_dir().join(format!("pulse-settings-{}-{stamp}.conf",std::process::id()));
        let mut cfg=OverlayConfig::default();Preferences::export(&cfg,&file).unwrap();cfg.theme=Theme::Amber;Preferences::export(&cfg,&file).unwrap();assert_eq!(Preferences::import(&file).unwrap().theme,Theme::Amber);
        fs::write(&file,"version=99\n").unwrap();assert!(Preferences::import(&file).is_err());fs::write(&file,"x".repeat(65537)).unwrap();assert!(Preferences::import(&file).is_err());fs::remove_file(file).unwrap();
    }
}
