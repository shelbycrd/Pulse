//! Non-modal native settings window with standard keyboard-accessible controls
//! and a live preview using the same GDI+ renderer as the overlay.
use super::{render,settings::Preferences,winui::*};
use crate::telemetry::{self,Font,History,Hotkey,Layout,Metric,OverlayConfig,Snapshot,Style,Theme};
use std::{cell::RefCell,path::PathBuf,ptr::null};

pub const APPLY:u32=WM_APP+3;
pub const BATTERY:u32=WM_APP+4;
const WS_CHILD:u32=0x40000000;const WS_VISIBLE:u32=0x10000000;const WS_TABSTOP:u32=0x10000;
const WM_COMMAND:u32=0x111;const WM_NCDESTROY:u32=0x82;const WM_SETFONT:u32=0x30;
const CB_ADD:u32=0x143;const CB_RESET:u32=0x14b;const CB_GET:u32=0x147;const CB_SET:u32=0x14e;
const STYLE:i32=1000;const LAYOUT:i32=1001;const THEME:i32=1002;const FONT:i32=1003;const SCALE:i32=1004;const SPACING:i32=1005;
const OPACITY:i32=1006;const REFRESH:i32=1007;const HOTKEY:i32=1008;const TOP:i32=1009;const CLICK:i32=1010;const FULL:i32=1011;
const METRIC:i32=1020;const VISIBLE:i32=1021;const COLOR:i32=1022;const INDICATOR:i32=1023;const UP:i32=1024;const DOWN:i32=1025;
const RESET:i32=1030;const IMPORT:i32=1031;const EXPORT:i32=1032;const DETAILS:i32=1033;const CLOSE:i32=1034;
const GPU:i32=1035;
const BG:u32=0x221706;const TEXT:u32=0xfaf5e0;
struct State{hwnd:H,owner:H,preview:H,brush:H,font:H,cfg:OverlayConfig,selected:Metric,snapshot:Snapshot,history:History}
thread_local!{static STATE:RefCell<Option<State>>=const{RefCell::new(None)};}

unsafe fn control(parent:H,class:&str,title:&str,id:i32,x:i32,y:i32,w:i32,h:i32,style:u32,scale:f32,font:H)->H{
    let px=|v:i32|(v as f32*scale).round() as i32;
    let h=CreateWindowExW(0,wide(class).as_ptr(),wide(title).as_ptr(),WS_CHILD|WS_VISIBLE|style,px(x),px(y),px(w),px(h),parent,id as usize as H,GetModuleHandleW(null()),NULL);
    if !h.is_null(){SendMessageW(h,WM_SETFONT,font as usize,1);}h
}
unsafe fn label(hwnd:H,text:&str,x:i32,y:i32,w:i32,scale:f32,font:H){control(hwnd,"STATIC",text,0,x,y,w,22,0x80,scale,font);}
unsafe fn combo(hwnd:H,id:i32,text:&str,x:i32,y:i32,width:i32,items:&[&str],scale:f32,font:H){
    label(hwnd,text,x,y+3,116,scale,font);
    let h=control(hwnd,"COMBOBOX","",id,x+118,y,width-118,220,WS_TABSTOP|3|0x200000,scale,font);
    for item in items{SendMessageW(h,CB_ADD,0,wide(item).as_ptr() as isize);}
}
unsafe fn button(hwnd:H,id:i32,text:&str,x:i32,y:i32,w:i32,scale:f32,font:H){control(hwnd,"BUTTON",text,id,x,y,w,29,WS_TABSTOP,scale,font);}
unsafe fn sel(hwnd:H,id:i32,n:usize){SendMessageW(GetDlgItem(hwnd,id),CB_SET,n,0);}
unsafe fn get(hwnd:H,id:i32)->usize{SendMessageW(GetDlgItem(hwnd,id),CB_GET,0,0).max(0) as usize}
fn style_index(s:Style)->usize{match s{Style::Rings=>0,Style::Bars=>1,Style::History=>2}}
impl State{
    unsafe fn sync(&self){
        let h=self.hwnd;let c=&self.cfg;
        sel(h,STYLE,style_index(c.style));sel(h,LAYOUT,usize::from(c.layout==Layout::Vertical));
        sel(h,THEME,c.theme as usize);sel(h,FONT,c.font as usize);sel(h,HOTKEY,c.hotkey as usize);
        sel(h,SCALE,[75,100,125,150].iter().position(|v|*v==c.scale_percent).unwrap_or(1));
        sel(h,SPACING,[0,4,8,12].iter().position(|v|*v==c.spacing).unwrap_or(1));
        let opacity=[96u8,128,179,204,235,255];sel(h,OPACITY,opacity.iter().enumerate().min_by_key(|(_,v)|v.abs_diff(c.opacity)).map_or(4,|(i,_)|i));
        sel(h,REFRESH,[1,2,5].iter().position(|v|*v==c.refresh_seconds).unwrap_or(0));
        sel(h,TOP,usize::from(c.topmost));sel(h,CLICK,usize::from(c.click_through));sel(h,FULL,usize::from(c.fullscreen_hide));
        let list=GetDlgItem(h,METRIC);SendMessageW(list,CB_RESET,0,0);
        for (i,m) in c.order.iter().enumerate(){SendMessageW(list,CB_ADD,0,wide(&format!("{}. {}",i+1,m.label())).as_ptr() as isize);}
        sel(h,METRIC,c.order.iter().position(|v|*v==self.selected).unwrap_or(0));self.sync_metric();self.sync_gpu();
    }
    unsafe fn sync_gpu(&self){let list=GetDlgItem(self.hwnd,GPU);SendMessageW(list,CB_RESET,0,0);if self.snapshot.gpus.is_empty(){SendMessageW(list,CB_ADD,0,wide("No adapter readings").as_ptr() as isize);}else{for gpu in self.snapshot.gpus.iter().take(64){SendMessageW(list,CB_ADD,0,wide(&gpu.name).as_ptr() as isize);}}sel(self.hwnd,GPU,self.cfg.gpu_index.min(self.snapshot.gpus.len().saturating_sub(1)).min(63));}
    unsafe fn sync_metric(&self){let n=self.selected as usize;sel(self.hwnd,VISIBLE,usize::from(self.cfg.visible[n]));sel(self.hwnd,COLOR,self.cfg.colors[n] as usize);sel(self.hwnd,INDICATOR,self.cfg.indicators[n].map_or(0,|s|style_index(s)+1));InvalidateRect(self.preview,null(),0);}
    unsafe fn notify(&self){PostMessageW(self.owner,APPLY,0,0);InvalidateRect(self.preview,null(),0);}
    unsafe fn change(&mut self,id:i32){let h=self.hwnd;let v=get(h,id);let n=self.selected as usize;let c=&mut self.cfg;
        match id{
            STYLE=>c.style=Style::ALL[v.min(2)],LAYOUT=>c.layout=if v==1{Layout::Vertical}else{Layout::Horizontal},
            THEME=>c.theme=[Theme::Cyan,Theme::Violet,Theme::Emerald,Theme::Amber][v.min(3)],FONT=>c.font=[Font::Segoe,Font::Cascadia,Font::Consolas][v.min(2)],
            SCALE=>c.scale_percent=[75,100,125,150][v.min(3)],SPACING=>c.spacing=[0,4,8,12][v.min(3)],OPACITY=>c.opacity=[96,128,179,204,235,255][v.min(5)],
            REFRESH=>c.refresh_seconds=[1,2,5][v.min(2)],HOTKEY=>c.hotkey=[Hotkey::CtrlAltP,Hotkey::CtrlShiftP,Hotkey::AltShiftP,Hotkey::Disabled][v.min(3)],
            TOP=>c.topmost=v!=0,CLICK=>c.click_through=v!=0,FULL=>c.fullscreen_hide=v!=0,
            METRIC=>{self.selected=c.order[v.min(8)];self.sync_metric();return;},VISIBLE=>c.visible[n]=v!=0,COLOR=>c.colors[n]=v.min(4) as u8,
            INDICATOR=>c.indicators[n]=if v==0{None}else{Some(Style::ALL[(v-1).min(2)])},
            GPU=>c.gpu_index=v.min(63),
            UP|DOWN=>{let i=c.order.iter().position(|m|*m==self.selected).unwrap_or(0);let j=if id==UP{i.saturating_sub(1)}else{(i+1).min(8)};c.order.swap(i,j);self.sync();},
            RESET=>{self.cfg=OverlayConfig::default();self.sync();},_=>return,
        }self.notify();
    }
}
impl Drop for State{fn drop(&mut self){unsafe{if !self.font.is_null(){DeleteObject(self.font);}if !self.brush.is_null(){DeleteObject(self.brush);}}}}

#[repr(C)]struct OpenFileName{size:u32,owner:H,instance:H,filter:*const u16,custom:*mut u16,max_custom:u32,filter_index:u32,file:*mut u16,max_file:u32,file_title:*mut u16,max_title:u32,initial:*const u16,title:*const u16,flags:u32,offset:u16,extension:u16,default_ext:*const u16,custom_data:isize,hook:H,template:*const u16,reserved:H,reserved_count:u32,flags_ex:u32}
#[link(name="comdlg32")]extern "system"{fn GetOpenFileNameW(value:*mut OpenFileName)->i32;fn GetSaveFileNameW(value:*mut OpenFileName)->i32;}
fn choose_file(hwnd:H,save:bool)->Option<PathBuf>{unsafe{
    use std::os::windows::ffi::OsStringExt;
    let mut buffer=[0u16;32768];if save{let name=wide("pulse-settings.conf");buffer[..name.len()].copy_from_slice(&name);}
    let filter=wide("Pulse settings (*.conf)\0*.conf\0All files\0*.*\0");let ext=wide("conf");let mut ofn:OpenFileName=std::mem::zeroed();
    ofn.size=std::mem::size_of::<OpenFileName>() as u32;ofn.owner=hwnd;ofn.filter=filter.as_ptr();ofn.filter_index=1;ofn.file=buffer.as_mut_ptr();ofn.max_file=buffer.len() as u32;ofn.default_ext=ext.as_ptr();
    ofn.flags=0x80000|0x800|8|if save{2}else{0x1000};let ok=if save{GetSaveFileNameW(&mut ofn)}else{GetOpenFileNameW(&mut ofn)};
    if ok==0{return None;}let end=buffer.iter().position(|v|*v==0)?;Some(PathBuf::from(std::ffi::OsString::from_wide(&buffer[..end])))
}}
fn message(hwnd:H,text:&str){unsafe{MessageBoxW(hwnd,wide(text).as_ptr(),wide("Pulse settings").as_ptr(),0x40);}}
fn file_action(hwnd:H,save:bool){
    let Some(path)=choose_file(hwnd,save)else{return;};
    if save{if let Some(cfg)=draft(){if let Err(e)=Preferences::export(&cfg,&path){message(hwnd,&format!("Could not export settings: {e}"));}else{message(hwnd,"Settings exported.");}}}
    else{match Preferences::import(&path){Ok(cfg)=>STATE.with(|s|{if let Some(s)=s.borrow_mut().as_mut(){s.cfg=cfg;unsafe{s.sync();s.notify();}}}),Err(e)=>message(hwnd,&format!("Could not import settings: {e}"))}}
}
unsafe extern "system" fn preview_proc(hwnd:H,msg:u32,w:usize,l:isize)->isize{
    if msg==WM_ERASEBKGND{return 1;}if msg==WM_PAINT{let done=STATE.with(|slot|{let Ok(slot)=slot.try_borrow()else{return false;};let Some(s)=slot.as_ref()else{return false;};
        let mut c=s.cfg.clone();c.visible.fill(false);c.visible[s.selected as usize]=true;
        let widgets=telemetry::widgets(&s.snapshot,&c);let mut r=Rect::default();GetClientRect(hwnd,&mut r);
        let scale=(r.width() as f32/260.0).min(r.height() as f32/185.0).min(1.5).max(0.3);
        let g=render::grid_config(&widgets,&c,r.width() as f32/scale,r.height() as f32/scale);render::paint(hwnd,&widgets,&c,g,scale,&s.history);true});if done{return 0;}}
    DefWindowProcW(hwnd,msg,w,l)
}
unsafe extern "system" fn proc(hwnd:H,msg:u32,w:usize,l:isize)->isize{
    match msg{
        WM_CLOSE=>{DestroyWindow(hwnd);return 0;},WM_NCDESTROY=>{STATE.with(|s|{if let Ok(mut s)=s.try_borrow_mut(){s.take();}});},
        WM_PAINT=>{let brush=STATE.with(|s|s.try_borrow().ok().and_then(|s|s.as_ref().map(|v|v.brush))).unwrap_or(NULL);if !brush.is_null(){let mut ps:Paint=std::mem::zeroed();let dc=BeginPaint(hwnd,&mut ps);if !dc.is_null(){FillRect(dc,&ps.rect,brush);EndPaint(hwnd,&ps);}return 0;}},
        0x138=>{let brush=STATE.with(|s|s.try_borrow().ok().and_then(|s|s.as_ref().map(|v|v.brush))).unwrap_or(NULL);if !brush.is_null(){SetTextColor(w as H,TEXT);SetBkColor(w as H,BG);SetBkMode(w as H,1);return brush as isize;}},
        WM_COMMAND=>{let id=(w&0xffff) as i32;let event=(w>>16)&0xffff;
            if event==0{match id{CLOSE=>{DestroyWindow(hwnd);return 0;},IMPORT|EXPORT=>{file_action(hwnd,id==EXPORT);return 0;},DETAILS=>{STATE.with(|s|{if let Some(s)=s.borrow().as_ref(){PostMessageW(s.owner,BATTERY,0,0);}});return 0;},_=>()}}
            if event==1||(event==0&&matches!(id,UP|DOWN|RESET)){STATE.with(|s|{if let Ok(mut s)=s.try_borrow_mut(){if let Some(s)=s.as_mut(){s.change(id);}}});return 0;}
        },_=>()
    }DefWindowProcW(hwnd,msg,w,l)
}
pub fn show(owner:H,cfg:&OverlayConfig,snapshot:Snapshot,history:History){unsafe{
    if let Some(hwnd)=window(){SetForegroundWindow(hwnd);return;}
    let instance=GetModuleHandleW(null());let class=wide("PulseSettingsWindow");let preview_class=wide("PulseSettingsPreview");
    for (name,p) in [(&class,proc as unsafe extern "system" fn(H,u32,usize,isize)->isize),(&preview_class,preview_proc)]{
        let icon=LoadIconW(instance,101usize as *const u16);let icon=if icon.is_null(){LoadIconW(NULL,32512usize as *const u16)}else{icon};
        let wc=WndClass{style:0,proc:Some(p),cls_extra:0,wnd_extra:0,instance,icon,cursor:LoadCursorW(NULL,32512usize as *const u16),background:NULL,menu_name:null(),class_name:name.as_ptr()};RegisterClassW(&wc);
    }
    let work=monitor_info(MonitorFromWindow(owner,2)).map(|m|m.work).unwrap_or(Rect{left:0,top:0,right:1280,bottom:720});
    let dpi=GetDpiForWindow(owner).max(96) as f32/96.0;let scale=dpi.min(work.width() as f32/735.0).min(work.height() as f32/590.0).max(0.65);
    let px=|v:i32|(v as f32*scale).round() as i32;let width=px(724)+16;let height=px(536)+40;
    let hwnd=CreateWindowExW(0x10000,class.as_ptr(),wide("Pulse Settings").as_ptr(),0x02ca0000,work.left+(work.width()-width)/2,work.top+(work.height()-height)/2,width,height,NULL,NULL,instance,NULL);
    if hwnd.is_null(){return;}
    let font=CreateFontW(-px(15),0,0,0,400,0,0,0,1,0,0,5,0,wide("Segoe UI").as_ptr());let font_ref=if font.is_null(){GetStockObject(17)}else{font};let brush=CreateSolidBrush(BG);
    label(hwnd,"DISPLAY & BEHAVIOR",18,12,330,scale,font_ref);label(hwnd,"METRIC CUSTOMIZATION",370,12,330,scale,font_ref);
    let globals:[(i32,&str,&[&str]);12]=[(STYLE,"Display",&["Circular gauges","Segmented bars","Live history"]),(LAYOUT,"Arrangement",&["Horizontal","Vertical"]),(THEME,"Theme",&["Cyan / navy","Violet","Emerald","Amber"]),(FONT,"Typeface",&["Segoe UI","Cascadia Mono","Consolas"]),(SCALE,"HUD scale",&["75%","100%","125%","150%"]),(SPACING,"Tile spacing",&["None","Compact","Comfortable","Wide"]),(OPACITY,"Opacity",&["38%","50%","70%","80%","92%","100%"]),(REFRESH,"Sampling",&["Every 1 s","Every 2 s","Every 5 s"]),(HOTKEY,"Toggle shortcut",&["Ctrl + Alt + P","Ctrl + Shift + P","Alt + Shift + P","Disabled"]),(TOP,"Always on top",&["Off","On"]),(CLICK,"Click-through",&["Off","On"]),(FULL,"Fullscreen hide",&["Off","On"])];
    for (i,(id,name,items)) in globals.iter().enumerate(){combo(hwnd,*id,name,18,40+i as i32*34,330,items,scale,font_ref);}
    combo(hwnd,METRIC,"Metric",370,40,330,&[],scale,font_ref);combo(hwnd,VISIBLE,"Visibility",370,74,330,&["Hidden","Visible"],scale,font_ref);combo(hwnd,COLOR,"Accent",370,108,330,&["Automatic","Cyan","Emerald","Violet","Amber"],scale,font_ref);combo(hwnd,INDICATOR,"Indicator",370,142,330,&["Use global style","Circular gauge","Segmented bar","Live history"],scale,font_ref);
    button(hwnd,UP,"Move up",370,180,157,scale,font_ref);button(hwnd,DOWN,"Move down",543,180,157,scale,font_ref);
    combo(hwnd,GPU,"GPU adapter",370,218,330,&[],scale,font_ref);
    label(hwnd,"LIVE METRIC PREVIEW",370,258,330,scale,font_ref);
    let preview=control(hwnd,"PulseSettingsPreview","",0,370,282,330,158,0,scale,font_ref);
    label(hwnd,"Changes apply immediately and save locally.",18,458,450,scale,font_ref);
    for(id,name,x,w)in [(RESET,"Reset",18,118),(IMPORT,"Import",145,118),(EXPORT,"Export",272,118),(DETAILS,"Battery details",399,150),(CLOSE,"Done",558,142)]{button(hwnd,id,name,x,488,w,scale,font_ref);}
    STATE.with(|slot|{let mut s=slot.borrow_mut();*s=Some(State{hwnd,owner,preview,brush,font,cfg:cfg.clone(),selected:cfg.order[0],snapshot,history});s.as_ref().unwrap().sync();});
    ShowWindow(hwnd,5);SetForegroundWindow(hwnd);InvalidateRect(hwnd,null(),1);
}}
pub fn window()->Option<H>{STATE.with(|s|s.try_borrow().ok().and_then(|s|s.as_ref().map(|s|s.hwnd)))}
pub fn draft()->Option<OverlayConfig>{STATE.with(|s|s.try_borrow().ok().and_then(|s|s.as_ref().map(|s|s.cfg.clone())))}
pub fn sync(cfg:&OverlayConfig){STATE.with(|s|{if let Ok(mut s)=s.try_borrow_mut(){if let Some(s)=s.as_mut(){s.cfg=cfg.clone();unsafe{s.sync();}}}});}
pub fn sample(snapshot:Snapshot,history:&History){STATE.with(|s|{if let Ok(mut s)=s.try_borrow_mut(){if let Some(s)=s.as_mut(){let changed=s.snapshot.gpus.iter().map(|g|g.id).ne(snapshot.gpus.iter().map(|g|g.id));s.snapshot=snapshot;s.history=history.clone();unsafe{if changed{s.sync_gpu();}InvalidateRect(s.preview,null(),0);}}}});}
pub fn close(){if let Some(hwnd)=window(){unsafe{DestroyWindow(hwnd);}}}
