//! Tray lifecycle, background sampling and native floating window.
use super::{monitor::Monitor,render::{self,Grid},settings::Preferences,settings_ui,startup,winui::*};
use crate::telemetry::{self,History,Hotkey,Layout,Metric,OverlayConfig,Snapshot,Style,Widget};
use std::{cell::RefCell,ptr::null,sync::{Arc,Mutex,mpsc::{self,Sender,Receiver,RecvTimeoutError}},thread,time::Duration};

const TRAY:u32=WM_APP+1;
const SAMPLE:u32=WM_APP+2;
const TOGGLE:u32=1;
const RINGS:u32=10;
const BARS:u32=11;
const HORIZONTAL:u32=12;
const VERTICAL:u32=13;
const HISTORY:u32=14;
const REFRESH_BASE:u32=60;
const REFRESH:[u64;3]=[1,2,5];
const TOP:u32=20;
const CLICK:u32=21;
const FULLSCREEN:u32=22;
const OPACITY_BASE:u32=30;
const STARTUP:u32=40;
const MOVE_RESET:u32=41;
const DETAILS:u32=50;
const BATTERY:u32=51;
const ABOUT:u32=52;
const SETTINGS:u32=53;
const EXIT:u32=99;
const METRIC_BASE:u32=100;
const GPU_BASE:u32=200;
const OPACITIES:[u8;4]=[128,179,235,255];

enum WorkerCommand{Visible(bool),Refresh(u64),Reset,Stop}
type SharedSample=Arc<Mutex<(u64,Snapshot)>>;
struct Worker{tx:Sender<WorkerCommand>,join:Option<thread::JoinHandle<()>>}
impl Worker{
    fn start(hwnd:H,snapshot:SharedSample,visible:bool,refresh:u64)->Self{
        let(tx,rx)=mpsc::channel();
        let hwnd=hwnd as usize;
        let join=thread::spawn(move||worker_loop(hwnd,rx,snapshot,visible,refresh));
        Self{tx,join:Some(join)}
    }
    fn send(&self,cmd:WorkerCommand){let _=self.tx.send(cmd);}
}
impl Drop for Worker{
    fn drop(&mut self){
        self.send(WorkerCommand::Stop);
        if let Some(t)=self.join.take(){let _=t.join();}
    }
}
fn worker_loop(hwnd:usize,rx:Receiver<WorkerCommand>,shared:SharedSample,mut visible:bool,mut refresh:u64){
    let mut monitor=Monitor::new();
    loop{
        let data=monitor.sample();
        if let Ok(mut lock)=shared.lock(){lock.0=lock.0.wrapping_add(1);lock.1=data;}
        // No Win32 pointers cross threads except this opaque HWND.
        unsafe{PostMessageW(hwnd as H,SAMPLE,0,0);}
        let wait=Duration::from_secs(if visible{refresh}else{6});
        match rx.recv_timeout(wait){
            Ok(WorkerCommand::Stop)|Err(RecvTimeoutError::Disconnected)=>break,
            Ok(WorkerCommand::Visible(v))=>visible=v,
            Ok(WorkerCommand::Refresh(v))=>refresh=v,
            Ok(WorkerCommand::Reset)=>monitor=Monitor::new(),
            Err(RecvTimeoutError::Timeout)=>(),
        }
    }
}

struct App{
    hwnd:H,icon:H,owned_icon:bool,taskbar_created:u32,tray_ready:bool,hotkey:bool,
    preferences:Preferences,snapshot:SharedSample,worker:Option<Worker>,
    history:History,last_sample:u64,
    widgets:Vec<Widget>,grid:Grid,scale:f32,shown:bool,full_hidden:bool,
}

thread_local!{static APP:RefCell<Option<App>>=const{RefCell::new(None)};}

impl App{
    fn snapshot(&self)->Snapshot{self.snapshot.lock().map(|s|s.1.clone()).unwrap_or_default()}
    fn record_sample(&mut self){
        if let Ok(sample)=self.snapshot.lock(){
            if sample.0!=self.last_sample{
                self.last_sample=sample.0;
                if self.shown{self.history.push(&sample.1,&self.preferences.overlay);}
            }
        }
    }
    fn update_widgets(&mut self){
        self.widgets=telemetry::widgets(&self.snapshot(),&self.preferences.overlay);
    }
    fn tray(&mut self,add:bool){
        unsafe{
            let mut data:NotifyIcon=std::mem::zeroed();data.size=std::mem::size_of::<NotifyIcon>() as u32;
            data.hwnd=self.hwnd;data.id=1;data.flags=NIF_MESSAGE|NIF_ICON|NIF_TIP;
            data.callback=TRAY;data.icon=self.icon;
            let tip=wide("Pulse — click to show or hide");
            let n=tip.len().min(data.tip.len());data.tip[..n].copy_from_slice(&tip[..n]);
            let ok=Shell_NotifyIconW(if add{NIM_ADD}else{NIM_DELETE},&mut data)!=0;
            self.tray_ready=add&&ok;
        }
    }
    fn apply_style(&self){
        let cfg=&self.preferences.overlay;
        let mut ex=WS_EX_TOOLWINDOW|WS_EX_LAYERED|WS_EX_NOACTIVATE;
        if cfg.click_through{ex|=WS_EX_TRANSPARENT;}
        unsafe{
            SetWindowLongPtrW(self.hwnd,GWLP_EXSTYLE,ex as isize);
            SetLayeredWindowAttributes(self.hwnd,0,cfg.opacity,2);
            SetWindowPos(self.hwnd,if cfg.topmost{TOPMOST}else{NOTOPMOST},0,0,0,0,
                SWP_NOMOVE|SWP_NOSIZE|SWP_NOACTIVATE|SWP_FRAMECHANGED);
        }
    }
    fn apply_config(&mut self,mut cfg:OverlayConfig){
        let previous=&self.preferences.overlay;
        if cfg.hotkey!=previous.hotkey{
            if self.hotkey{unsafe{UnregisterHotKey(self.hwnd,1);}self.hotkey=false;}
            if cfg.hotkey!=Hotkey::Disabled{
                self.hotkey=register_hotkey(self.hwnd,cfg.hotkey);
                if !self.hotkey{
                    cfg.hotkey=previous.hotkey;self.hotkey=register_hotkey(self.hwnd,cfg.hotkey);
                    dialog(self.hwnd,"Pulse","Windows could not register that shortcut. It may be in use or unavailable. The previous shortcut preference was retained.");
                }
            }
        }
        if cfg.gpu_index!=previous.gpu_index{self.history.clear_gpu();}
        if cfg.refresh_seconds!=previous.refresh_seconds{
            self.history.clear();if let Some(w)=&self.worker{w.send(WorkerCommand::Refresh(cfg.refresh_seconds));}
        }
        if !self.hotkey&&!self.tray_ready{cfg.click_through=false;}
        self.preferences.overlay=cfg;
        self.apply_style();self.update_widgets();self.resize(None,false);self.tick();self.remember_position();self.redraw();
        settings_ui::sync(&self.preferences.overlay);
    }
    fn update_visibility(&mut self){
        let want=(!self.preferences.hidden&&!self.full_hidden)||(!self.tray_ready&&!self.hotkey);
        if self.shown!=want{
            self.history.clear();
            unsafe{ShowWindow(self.hwnd,if want{SW_SHOWNOACTIVATE}else{SW_HIDE});}
            self.shown=want;
            if let Some(w)=&self.worker{w.send(WorkerCommand::Visible(want));}
        }
    }
    fn toggle(&mut self){self.preferences.hidden=!self.preferences.hidden;self.update_visibility();self.preferences.save();}
    fn resize(&mut self,position:Option<Point>,snap:bool){
        unsafe{
            let mut rect=Rect::default();GetWindowRect(self.hwnd,&mut rect);
            let monitor=if let Some(p)=position{MonitorFromPoint(p,2)}else{MonitorFromWindow(self.hwnd,2)};
            let work=monitor_info(monitor).map(|m|m.work).unwrap_or(Rect{left:0,top:0,right:1280,bottom:720});
            let cfg=&self.preferences.overlay;
            self.scale=(GetDpiForWindow(self.hwnd).max(96) as f32/96.0)*(cfg.scale_percent as f32/100.0);
            self.grid=render::grid_config(&self.widgets,cfg,work.width() as f32/self.scale,work.height() as f32/self.scale);
            let width=(self.grid.width*self.scale).ceil() as i32;
            let height=(self.grid.height*self.scale).ceil() as i32;
            let mut x=position.map_or(rect.left,|p|p.x);
            let mut y=position.map_or(rect.top,|p|p.y);
            x=x.clamp(work.left,(work.right-width).max(work.left));
            y=y.clamp(work.top,(work.bottom-height).max(work.top));
            if snap{
                let threshold=(18.0*self.scale) as i32;
                if (x-work.left).abs()<=threshold{x=work.left;}
                if (work.right-x-width).abs()<=threshold{x=(work.right-width).max(work.left);}
                if (y-work.top).abs()<=threshold{y=work.top;}
                if (work.bottom-y-height).abs()<=threshold{y=(work.bottom-height).max(work.top);}
            }
            if rect.left!=x||rect.top!=y||rect.width()!=width||rect.height()!=height{
                SetWindowPos(self.hwnd,NULL,x,y,width,height,SWP_NOZORDER|SWP_NOACTIVATE);
            }
        }
    }
    fn reset_position(&mut self){
        unsafe{
            let monitor=MonitorFromWindow(self.hwnd,2);
            if let Some(m)=monitor_info(monitor){
                let width=(self.grid.width*self.scale).ceil() as i32;
                self.resize(Some(Point{x:m.work.right-width-16,y:m.work.top+16}),false);
            }
        }
    }
    fn remember_position(&mut self){
        let mut rect=Rect::default();
        if unsafe{GetWindowRect(self.hwnd,&mut rect)}!=0{
            self.preferences.position=Some(Point{x:rect.left,y:rect.top});
        }
        self.preferences.save();
    }
    fn redraw(&self){unsafe{InvalidateRect(self.hwnd,null(),0);}}
    fn fullscreen(&self)->bool{
        if !self.preferences.overlay.fullscreen_hide{return false;}
        unsafe{
            let f=GetForegroundWindow();
            if f.is_null()||f==self.hwnd||f==GetShellWindow()||f==GetDesktopWindow(){return false;}
            let monitor=MonitorFromWindow(self.hwnd,2);
            if MonitorFromWindow(f,2)!=monitor{return false;}
            let Some(m)=monitor_info(monitor)else{return false;};
            let mut r=Rect::default();
            GetWindowRect(f,&mut r)!=0&&r.left<=m.monitor.left&&r.top<=m.monitor.top&&r.right>=m.monitor.right&&r.bottom>=m.monitor.bottom
        }
    }
    fn tick(&mut self){
        if !self.tray_ready{self.tray(true);}
        if !self.tray_ready&&!self.hotkey&&self.preferences.overlay.click_through{self.preferences.overlay.click_through=false;self.apply_style();}
        self.full_hidden=self.fullscreen();
        self.update_visibility();
    }
    fn menu(&mut self){
        unsafe{
            let menu=CreatePopupMenu();if menu.is_null(){return;}
            let snapshot=self.snapshot();let cfg=&self.preferences.overlay;
            item(menu,TOGGLE,"Show overlay",!self.preferences.hidden,false);sep(menu);
            let style=CreatePopupMenu();
            if !style.is_null(){
                item(style,RINGS,"Circular gauges",cfg.style==Style::Rings,false);
                item(style,BARS,"Segmented bars",cfg.style==Style::Bars,false);
                item(style,HISTORY,"Live history",cfg.style==Style::History,false);
                sep(style);item(style,HORIZONTAL,"Horizontal layout",cfg.layout==Layout::Horizontal,false);
                item(style,VERTICAL,"Vertical layout",cfg.layout==Layout::Vertical,false);
                submenu(menu,style,"Display style");
            }
            let refresh=CreatePopupMenu();
            if !refresh.is_null(){
                for (i,seconds) in REFRESH.into_iter().enumerate(){
                    item(refresh,REFRESH_BASE+i as u32,&format!("Every {seconds} s"),cfg.refresh_seconds==seconds,false);
                }
                submenu(menu,refresh,"Sampling interval");
            }
            let metrics=CreatePopupMenu();
            if !metrics.is_null(){
                for metric in Metric::ALL {
                    let disabled=metric.is_battery()&&snapshot.battery_present==Some(false);
                    item(metrics,METRIC_BASE+metric as u32,metric.label(),cfg.visible[metric as usize]&&!disabled,disabled);
                }
                submenu(menu,metrics,"Visible metrics");
            }
            let gpus=CreatePopupMenu();
            if !gpus.is_null(){
                if snapshot.gpus.is_empty(){item(gpus,0,"No supported adapter readings",false,true);}
                for (i,gpu) in snapshot.gpus.iter().take(64).enumerate(){
                    item(gpus,GPU_BASE+i as u32,&gpu.name,i==cfg.gpu_index,false);
                }
                submenu(menu,gpus,"Graphics adapter");
            }
            item(menu,TOP,"Always on top",cfg.topmost,false);
            item(menu,CLICK,"Click-through",cfg.click_through,!self.tray_ready&&!self.hotkey);
            item(menu,FULLSCREEN,"Hide in fullscreen",cfg.fullscreen_hide,false);
            let alpha=CreatePopupMenu();
            if !alpha.is_null(){
                for(i,(label,value)) in ["50%","70%","92%","100%"].into_iter().zip(OPACITIES).enumerate(){
                    item(alpha,OPACITY_BASE+i as u32,label,cfg.opacity==value,false);
                }
                submenu(menu,alpha,"Overlay opacity");
            }
            item(menu,MOVE_RESET,"Reset position",false,false);
            sep(menu);
            item(menu,SETTINGS,"Settings...",false,false);
            item(menu,DETAILS,"Hardware information",false,false);
            item(menu,BATTERY,"Battery information",false,snapshot.battery_present==Some(false));
            item(menu,STARTUP,"Start with Windows",startup::enabled(),false);
            item(menu,ABOUT,"About Pulse",false,false);
            sep(menu);item(menu,EXIT,"Exit Pulse",false,false);
            let mut p=Point::default();GetCursorPos(&mut p);
            SetForegroundWindow(self.hwnd);
            let selected=TrackPopupMenu(menu,TPM_RETURNCMD|TPM_NONOTIFY|TPM_RIGHTBUTTON,p.x,p.y,0,self.hwnd,null());
            DestroyMenu(menu);
            PostMessageW(self.hwnd,WM_NULL,0,0);
            self.command(selected);
        }
    }
    fn command(&mut self,id:u32){
        if id==0{return;}
        let mut layout_changed=false;
        match id {
            TOGGLE=>{self.toggle();return;}
            EXIT=>{settings_ui::close();self.tray(false);unsafe{DestroyWindow(self.hwnd);}return;}
            SETTINGS=>{settings_ui::show(self.hwnd,&self.preferences.overlay,self.snapshot(),self.history.clone());return;}
            DETAILS=>{dialog(self.hwnd,"Hardware information",&hardware_details(&self.snapshot()));return;}
            BATTERY=>{dialog(self.hwnd,"Battery information",&battery_details(&self.snapshot()));return;}
            ABOUT=>{let shortcut=match self.preferences.overlay.hotkey{Hotkey::CtrlAltP=>"Ctrl + Alt + P",Hotkey::CtrlShiftP=>"Ctrl + Shift + P",Hotkey::AltShiftP=>"Alt + Shift + P",Hotkey::Disabled=>"Disabled"};
                dialog(self.hwnd,"Pulse",&format!("Pulse v{}\nNative Windows system monitor\n\nLeft-click the tray icon to toggle the overlay.\nShortcut: {shortcut} ({})\nDrag the overlay or choose Reset position.\nUnsupported readings show N/A.\n\nNo telemetry is sent outside your PC.",env!("CARGO_PKG_VERSION"),if self.hotkey{"registered"}else{"not registered"}));return;}
            STARTUP=>{if !startup::set(!startup::enabled()){dialog(self.hwnd,"Pulse","Could not update Windows startup settings.");}return;}
            MOVE_RESET=>{self.reset_position();self.remember_position();self.redraw();return;}
            RINGS=>{self.preferences.overlay.style=Style::Rings;layout_changed=true;}
            BARS=>{self.preferences.overlay.style=Style::Bars;layout_changed=true;}
            HISTORY=>{self.preferences.overlay.style=Style::History;layout_changed=true;}
            REFRESH_BASE..=62=>{
                let seconds=REFRESH[(id-REFRESH_BASE) as usize];
                if self.preferences.overlay.refresh_seconds!=seconds{
                    self.preferences.overlay.refresh_seconds=seconds;self.history.clear();
                    if let Some(worker)=&self.worker{worker.send(WorkerCommand::Refresh(seconds));}
                }
            }
            HORIZONTAL=>{self.preferences.overlay.layout=Layout::Horizontal;layout_changed=true;}
            VERTICAL=>{self.preferences.overlay.layout=Layout::Vertical;layout_changed=true;}
            TOP=>self.preferences.overlay.topmost=!self.preferences.overlay.topmost,
            CLICK=>self.preferences.overlay.click_through=!self.preferences.overlay.click_through,
            FULLSCREEN=>self.preferences.overlay.fullscreen_hide=!self.preferences.overlay.fullscreen_hide,
            OPACITY_BASE..=33=>self.preferences.overlay.opacity=OPACITIES[(id-OPACITY_BASE) as usize],
            METRIC_BASE..=108=>{let v=&mut self.preferences.overlay.visible[(id-METRIC_BASE) as usize];*v=!*v;layout_changed=true;}
            GPU_BASE..=263=>{self.preferences.overlay.gpu_index=(id-GPU_BASE) as usize;self.history.clear_gpu();layout_changed=true;}
            _=>return,
        }
        self.apply_style();
        self.update_widgets();
        if layout_changed{self.resize(None,false);}
        self.tick();self.remember_position();self.redraw();settings_ui::sync(&self.preferences.overlay);
    }
}

unsafe fn item(menu:H,id:u32,label:&str,checked:bool,disabled:bool){
    let flags=MF_STRING|(if checked{MF_CHECKED}else{0})|(if disabled{MF_GRAYED}else{0});
    AppendMenuW(menu,flags,id as usize,wide(label).as_ptr());
}
unsafe fn sep(menu:H){AppendMenuW(menu,MF_SEPARATOR,0,null());}
unsafe fn submenu(parent:H,child:H,label:&str){
    if AppendMenuW(parent,MF_POPUP,child as usize,wide(label).as_ptr())==0{DestroyMenu(child);}
}
fn dialog(hwnd:H,title:&str,body:&str){unsafe{MessageBoxW(hwnd,wide(body).as_ptr(),wide(title).as_ptr(),0x40);}}
fn val(v:Option<f64>,suffix:&str)->String{v.map_or_else(||"N/A".into(),|v|format!("{v:.1}{suffix}"))}
fn hardware_details(s:&Snapshot)->String{
    let mut text=format!("CPU: {}\nFrequency: {}\nCPU package temperature: N/A\nLogical CPUs reported: {}\n",val(s.cpu,"%"),val(s.cpu_mhz," MHz"),s.cores.len());
    if !s.cores.is_empty(){
        for chunk in s.cores.chunks(4).take(12){
            for(n,v)in chunk{text.push_str(&format!("{n}: {v:.0}%   "));}text.push('\n');
        }
        if s.cores.len()>48{text.push_str("Additional logical CPUs omitted from this dialog.\n");}
    }
    for gpu in &s.gpus{
        text.push_str(&format!("\n{}\nGPU usage: {}\nDedicated memory: {} / {} MiB\nTemperature: {}\nEngine 0 clock: {}\nMemory clock: {}\nDriver-reported power: {}\n",gpu.name,val(gpu.usage,"%"),
            val(gpu.dedicated_used.map(|b|b as f64/1_048_576.0),""),val(gpu.dedicated_total.map(|b|b as f64/1_048_576.0),""),val(gpu.temperature_c," °C"),val(gpu.engine_mhz," MHz"),val(gpu.memory_mhz," MHz"),val(gpu.power_percent,"%")));
    }
    text.push_str(&format!("\nDisk read: {}\nDisk write: {}\nNetwork download: {}\nNetwork upload: {}",
        telemetry::byte_rate(s.disk_read),telemetry::byte_rate(s.disk_write),telemetry::byte_rate(s.net_down),telemetry::byte_rate(s.net_up)));
    text
}
fn battery_details(s:&Snapshot)->String{
    let(d,f)=s.capacities();
    let mut text=format!("Charge: {}\nHealth: {}\nDesign capacity: {}\nFull-charge capacity: {}\nBattery wear: {}\n",
        val(s.battery_charge.map(f64::from),"%"),val(s.health(),"%"),val(d.map(|v|v as f64/1000.0)," Wh"),
        val(f.map(|v|v as f64/1000.0)," Wh"),val(s.health().map(|v|(100.0-v).max(0.0)),"%"));
    for (i,p) in s.batteries.iter().enumerate(){
        text.push_str(&format!("\nBattery {}\nRemaining capacity: {}\nVoltage: {}\nPower flow (+ charge / - discharge): {}\nCycles: {}\n",
            i+1,val(p.remaining_mwh.map(|v|v as f64/1000.0)," Wh"),val(p.voltage_mv.map(|v|v as f64/1000.0)," V"),
            val(p.rate_mw.map(|v|v as f64/1000.0)," W"),p.cycles.map_or_else(||"N/A".into(),|v|v.to_string())));
    }
    text
}

unsafe extern "system" fn window_proc(hwnd:H,msg:u32,w:usize,l:isize)->LResult{
    if msg==WM_DESTROY{PostQuitMessage(0);return 0;}
    if msg==WM_ERASEBKGND{return 1;}
    if msg==WM_MOUSEACTIVATE{return MA_NOACTIVATE;}
    // Native menus, dialogs and SetWindowPos can dispatch messages reentrantly.
    // try_borrow_mut prevents aliasing the UI state; default handling still validates paint.
    let result=APP.with(|slot|{
        let Ok(mut slot)=slot.try_borrow_mut()else{return None;};
        let Some(app)=slot.as_mut()else{return None;};
        if app.hwnd!=hwnd{return None;}
        if msg==app.taskbar_created&&msg!=0{app.tray(false);app.tray(true);app.update_visibility();return Some(0);}
        match msg {
            WM_PAINT=>{render::paint(hwnd,&app.widgets,&app.preferences.overlay,app.grid,app.scale,&app.history);Some(0)}
            settings_ui::APPLY=>{if let Some(cfg)=settings_ui::draft(){app.apply_config(cfg);}Some(0)}
            settings_ui::BATTERY=>{dialog(settings_ui::window().unwrap_or(hwnd),"Battery information",&battery_details(&app.snapshot()));Some(0)}
            SAMPLE=>{
                let before=app.widgets.len();app.record_sample();app.update_widgets();
                if before!=app.widgets.len(){app.resize(None,false);}
                if app.shown{app.redraw();}if settings_ui::window().is_some(){settings_ui::sample(app.snapshot(),&app.history);}Some(0)
            }
            TRAY=>{match l as u32{
                WM_LBUTTONUP=>app.toggle(),
                WM_RBUTTONUP|WM_CONTEXTMENU=>app.menu(),
                _=>(),
            }app.redraw();Some(0)}
            WM_CONTEXTMENU|WM_RBUTTONUP|WM_NCRBUTTONUP=>{app.menu();app.redraw();Some(0)}
            // Standard command dispatch (menu IDs are validated by command()).
            0x111=>{app.command((w&0xffff) as u32);Some(0)}
            WM_HOTKEY=>{app.toggle();Some(0)}
            WM_NCHITTEST=>Some(if app.preferences.overlay.click_through{HTTRANSPARENT}else{HTCAPTION}),
            WM_CLOSE=>{app.preferences.hidden=true;app.update_visibility();app.preferences.save();Some(0)}
            WM_TIMER=>{app.tick();Some(0)}
            WM_EXITSIZEMOVE=>{app.resize(None,true);app.remember_position();Some(0)}
            WM_DISPLAYCHANGE=>{app.resize(None,false);app.redraw();Some(0)}
            WM_DPICHANGED=>{
                if l!=0{let advised=*(l as *const Rect);app.resize(Some(Point{x:advised.left,y:advised.top}),false);}
                app.redraw();Some(0)
            }
            WM_POWERBROADCAST=>{
                if w==7||w==18{app.history.clear();if let Some(worker)=&app.worker{worker.send(WorkerCommand::Reset);}}
                Some(1)
            }
            _=>None,
        }
    });
    result.unwrap_or_else(||DefWindowProcW(hwnd,msg,w,l))
}

fn make_icon(instance:H)->(H,bool){
    let embedded=unsafe{LoadIconW(instance,101usize as *const u16)};
    if !embedded.is_null(){return (embedded,false);}
    // Original 32px Pulse motif: navy field with an angular cyan heartbeat trace.
    let mut pixels=[0u8;32*32*4];let and=[0u8;32*4];
    let points=[(3,17),(10,17),(13,9),(17,23),(21,13),(24,17),(29,17)];
    for y in 0..32{for x in 0..32{
        let mut lit=false;
        for pair in points.windows(2){
            let (a,b)=((pair[0].0 as f32,pair[0].1 as f32),(pair[1].0 as f32,pair[1].1 as f32));
            let(dx,dy)=(b.0-a.0,b.1-a.1);
            let t=(((x as f32-a.0)*dx+(y as f32-a.1)*dy)/(dx*dx+dy*dy)).clamp(0.0,1.0);
            if (x as f32-a.0-t*dx).powi(2)+(y as f32-a.1-t*dy).powi(2)<1.8{lit=true;break;}
        }
        let i=((31-y)*32+x)*4;
        pixels[i..i+4].copy_from_slice(if lit{&[0xdf,0xe5,0x54,255]}else{&[0x22,0x17,0x06,255]});
    }}
    unsafe{
        let icon=CreateIcon(instance,32,32,1,32,and.as_ptr(),pixels.as_ptr());
        if icon.is_null(){(LoadIconW(NULL,32512usize as *const u16),false)}else{(icon,true)}
    }
}

fn register_hotkey(hwnd:H,hotkey:Hotkey)->bool{
    hotkey.modifiers().is_some_and(|mods|unsafe{RegisterHotKey(hwnd,1,0x4000|mods,0x50)!=0})
}

pub fn run(){
    unsafe{
        SetProcessDpiAwarenessContext(-4);
        let mutex=CreateMutexW(NULL,0,wide("Local\\Pulse_Desktop_Monitor_6a02").as_ptr());
        if mutex.is_null(){dialog(NULL,"Pulse","Could not initialize the single-instance guard.");return;}
        if GetLastError()==183{CloseHandle(mutex);return;}
        let Some(_graphics)=render::GdiPlus::new()else{dialog(NULL,"Pulse","Could not initialize the native renderer.");CloseHandle(mutex);return;};
        let instance=GetModuleHandleW(null());let (icon,owned_icon)=make_icon(instance);
        let class=wide("PulseOverlayWindow");
        let wc=WndClass{style:0,proc:Some(window_proc),cls_extra:0,wnd_extra:0,instance,icon,
            cursor:LoadCursorW(NULL,32512usize as *const u16),background:NULL,menu_name:null(),class_name:class.as_ptr()};
        if RegisterClassW(&wc)==0{
            if owned_icon{DestroyIcon(icon);}CloseHandle(mutex);dialog(NULL,"Pulse","Could not register the overlay window.");return;
        }
        let preferences=Preferences::load();
        let mut cursor=Point::default();GetCursorPos(&mut cursor);
        let pos=preferences.position.unwrap_or(cursor);
        let hwnd=CreateWindowExW(WS_EX_LAYERED|WS_EX_TOOLWINDOW|WS_EX_NOACTIVATE,class.as_ptr(),wide("Pulse").as_ptr(),WS_POPUP,
            pos.x,pos.y,360,172,NULL,NULL,instance,NULL);
        if hwnd.is_null(){if owned_icon{DestroyIcon(icon);}CloseHandle(mutex);dialog(NULL,"Pulse","Could not open the overlay window.");return;}
        let snapshot=Arc::new(Mutex::new((0,Snapshot::default())));
        let hotkey=register_hotkey(hwnd,preferences.overlay.hotkey);
        let mut app=App{hwnd,icon,owned_icon,taskbar_created:RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()),
            tray_ready:false,hotkey,
            preferences,snapshot,worker:None,widgets:Vec::new(),history:History::default(),last_sample:0,
            grid:render::grid(1,Style::Rings,Layout::Horizontal,900.0,700.0),scale:1.0,shown:false,full_hidden:false};
        app.update_widgets();app.resize(Some(pos),false);
        if app.preferences.position.is_none(){app.reset_position();}
        app.tray(true);
        if !app.tray_ready&&!app.hotkey{app.preferences.overlay.click_through=false;}
        app.apply_style();app.update_visibility();
        app.worker=Some(Worker::start(hwnd,Arc::clone(&app.snapshot),app.shown,app.preferences.overlay.refresh_seconds));
        APP.with(|s|*s.borrow_mut()=Some(app));
        InvalidateRect(hwnd,null(),0);
        SetTimer(hwnd,1,1000,NULL);
        let mut msg:Msg=std::mem::zeroed();
        while GetMessageW(&mut msg,NULL,0,0)>0{if settings_ui::window().is_some_and(|settings|IsDialogMessageW(settings,&mut msg)!=0){continue;}TranslateMessage(&msg);DispatchMessageW(&msg);}
        APP.with(|s|{
            if let Some(mut app)=s.borrow_mut().take(){
                app.worker.take();
                app.tray(false);
                if app.hotkey{UnregisterHotKey(hwnd,1);}
                KillTimer(hwnd,1);
                if app.owned_icon{DestroyIcon(app.icon);}
            }
        });
        CloseHandle(mutex);
    }
}
