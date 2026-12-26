//! Local-only session preferences; no network or credentials.
use crate::telemetry::{Layout,OverlayConfig,Style};
use super::winui::Point;
use std::{fs,path::PathBuf};

#[derive(Default)]
pub struct Preferences{pub overlay:OverlayConfig,pub position:Option<Point>,pub hidden:bool}
fn file()->Option<PathBuf>{
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Pulse").join("overlay.conf"))
}
impl Preferences{
    pub fn load()->Self{
        let mut p=Self::default();
        let Some(data)=file().and_then(|path|fs::read_to_string(path).ok()) else{return p;};
        let(mut x,mut y)=(None,None);
        for line in data.lines(){
            let Some((key,value))=line.split_once('=') else{continue;};
            match key{
                "style"=>p.overlay.style=if value=="bars"{Style::Bars}else{Style::Rings},
                "layout"=>p.overlay.layout=if value=="vertical"{Layout::Vertical}else{Layout::Horizontal},
                "metrics"=>if value.len()==9&&value.bytes().all(|c|c==b'0'||c==b'1'){
                    for(i,c)in value.bytes().enumerate(){p.overlay.visible[i]=c==b'1';}
                },
                "topmost"=>p.overlay.topmost=value=="1",
                "click_through"=>p.overlay.click_through=value=="1",
                "fullscreen_hide"=>p.overlay.fullscreen_hide=value=="1",
                "opacity"=>if let Ok(v)=value.parse::<u8>(){p.overlay.opacity=v.clamp(96,255);},
                "gpu"=>if let Ok(v)=value.parse::<usize>(){p.overlay.gpu_index=v.min(63);},
                "hidden"=>p.hidden=value=="1",
                "x"=>x=value.parse::<i32>().ok(),
                "y"=>y=value.parse::<i32>().ok(),
                _=>(),
            }
        }
        p.position=x.zip(y).map(|(x,y)|Point{x,y});
        p
    }

    pub fn save(&self){
        let Some(path)=file() else{return;};let Some(dir)=path.parent() else{return;};
        if fs::create_dir_all(dir).is_err(){return;}
        let cfg=&self.overlay;
        let metrics:String=cfg.visible.iter().map(|v|if *v{'1'}else{'0'}).collect();
        let mut data=format!("style={}\nlayout={}\nmetrics={}\ntopmost={}\nclick_through={}\nfullscreen_hide={}\nopacity={}\ngpu={}\nhidden={}\n",
            if cfg.style==Style::Bars{"bars"}else{"rings"},
            if cfg.layout==Layout::Vertical{"vertical"}else{"horizontal"},metrics,
            u8::from(cfg.topmost),u8::from(cfg.click_through),u8::from(cfg.fullscreen_hide),cfg.opacity,cfg.gpu_index,u8::from(self.hidden));
        if let Some(p)=self.position{data.push_str(&format!("x={}\ny={}\n",p.x,p.y));}
        let _=fs::write(path,data);
    }
}
