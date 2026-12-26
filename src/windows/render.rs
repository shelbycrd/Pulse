//! Native antialiased GDI+ HUD, drawn into a double buffer with no web runtime.
use super::winui::*;
use crate::telemetry::{Font,History, Layout, Metric, OverlayConfig, Style, Theme, Widget, HISTORY_CAPACITY};
use std::ffi::c_void;

const BG:u32=0xff061722;
const PANEL:u32=0xff0b2531;
const LINE:u32=0xff204552;
const MUTED:u32=0xff93b7c5;
const WHITE:u32=0xffe0f5fa;
const CYAN:u32=0xff54e5df;
const GOLD:u32=0xffe3cb83;
const RED:u32=0xffff7777;

#[repr(C)]
struct StartupInput{version:u32,debug:*mut c_void,suppress_thread:i32,suppress_codecs:i32}
#[repr(C)]
struct RectF{x:f32,y:f32,w:f32,h:f32}

#[link(name="gdiplus")]
extern "system"{
    fn GdiplusStartup(token:*mut usize,input:*const StartupInput,output:H)->i32;
    fn GdiplusShutdown(token:usize);
    fn GdipCreateFromHDC(dc:H,g:*mut H)->i32;
    fn GdipDeleteGraphics(g:H)->i32;
    fn GdipSetSmoothingMode(g:H,mode:i32)->i32;
    fn GdipSetTextRenderingHint(g:H,hint:i32)->i32;
    fn GdipSetPageUnit(g:H,unit:i32)->i32;
    fn GdipScaleWorldTransform(g:H,sx:f32,sy:f32,order:i32)->i32;
    fn GdipGraphicsClear(g:H,color:u32)->i32;
    fn GdipCreatePen1(color:u32,width:f32,unit:i32,pen:*mut H)->i32;
    fn GdipDeletePen(pen:H)->i32;
    fn GdipDrawLine(g:H,pen:H,x1:f32,y1:f32,x2:f32,y2:f32)->i32;
    fn GdipDrawArc(g:H,pen:H,x:f32,y:f32,w:f32,h:f32,start:f32,sweep:f32)->i32;
    fn GdipDrawRectangle(g:H,pen:H,x:f32,y:f32,w:f32,h:f32)->i32;
    fn GdipCreateSolidFill(color:u32,brush:*mut H)->i32;
    fn GdipDeleteBrush(brush:H)->i32;
    fn GdipFillRectangle(g:H,brush:H,x:f32,y:f32,w:f32,h:f32)->i32;
    fn GdipCreateFontFamilyFromName(name:*const u16,collection:H,family:*mut H)->i32;
    fn GdipGetGenericFontFamilySansSerif(family:*mut H)->i32;
    fn GdipDeleteFontFamily(family:H)->i32;
    fn GdipCreateFont(family:H,size:f32,style:i32,unit:i32,font:*mut H)->i32;
    fn GdipDeleteFont(font:H)->i32;
    fn GdipCreateStringFormat(attributes:i32,language:u16,format:*mut H)->i32;
    fn GdipSetStringFormatAlign(format:H,align:i32)->i32;
    fn GdipSetStringFormatLineAlign(format:H,align:i32)->i32;
    fn GdipSetStringFormatTrimming(format:H,trimming:i32)->i32;
    fn GdipDeleteStringFormat(format:H)->i32;
    fn GdipDrawString(g:H,text:*const u16,len:i32,font:H,layout:*const RectF,format:H,brush:H)->i32;
}

pub struct GdiPlus(usize);
impl GdiPlus{
    pub fn new()->Option<Self>{let mut t=0;let input=StartupInput{version:1,debug:NULL,suppress_thread:0,suppress_codecs:1};
        ((unsafe{GdiplusStartup(&mut t,&input,NULL)})==0).then(||Self(t))}
}
impl Drop for GdiPlus{fn drop(&mut self){unsafe{GdiplusShutdown(self.0);}}}

struct Resource{h:H,drop_fn:unsafe extern "system" fn(H)->i32}
impl Resource {
    fn new(drop_fn:unsafe extern "system" fn(H)->i32,create:impl FnOnce(*mut H)->i32)->Option<Self>{
        let mut h=NULL; (create(&mut h)==0&&!h.is_null()).then(||Self{h,drop_fn})
    }
}
impl Drop for Resource{fn drop(&mut self){unsafe{(self.drop_fn)(self.h);}}}

#[derive(Clone,Copy)]
struct Palette{bg:u32,panel:u32,line:u32,muted:u32,white:u32,accent:u32}
fn palette(theme:Theme)->Palette{match theme{
    Theme::Cyan=>Palette{bg:BG,panel:PANEL,line:LINE,muted:MUTED,white:WHITE,accent:CYAN},
    Theme::Violet=>Palette{bg:0xff171225,panel:0xff251d39,line:0xff4a3865,muted:0xffc1b2da,white:0xfff3eafe,accent:0xffb99bff},
    Theme::Emerald=>Palette{bg:0xff09201b,panel:0xff103128,line:0xff275b49,muted:0xffa0cbb5,white:0xffe6f9ee,accent:0xff69e5a7},
    Theme::Amber=>Palette{bg:0xff211a10,panel:0xff352918,line:0xff625036,muted:0xffd2ba95,white:0xfff8efd9,accent:0xffffca74},
}}
struct Canvas{g:Resource,family:Resource,palette:Palette}
impl Canvas{
    fn new(dc:H,scale:f32,cfg:&OverlayConfig)->Option<Self>{
        let g=Resource::new(GdipDeleteGraphics,|o|unsafe{GdipCreateFromHDC(dc,o)})?;
        unsafe{GdipSetPageUnit(g.h,2);GdipScaleWorldTransform(g.h,scale,scale,0);
            GdipSetSmoothingMode(g.h,4);GdipSetTextRenderingHint(g.h,4);}
        let family=Resource::new(GdipDeleteFontFamily,|o|unsafe{GdipCreateFontFamilyFromName(wide(match cfg.font{Font::Segoe=>"Segoe UI",Font::Cascadia=>"Cascadia Mono",Font::Consolas=>"Consolas"}).as_ptr(),NULL,o)})
            .or_else(||Resource::new(GdipDeleteFontFamily,|o|unsafe{GdipGetGenericFontFamilySansSerif(o)}))?;
        Some(Self{g,family,palette:palette(cfg.theme)})
    }
    fn pen(&self,color:u32,width:f32)->Option<Resource>{Resource::new(GdipDeletePen,|o|unsafe{GdipCreatePen1(color,width,2,o)})}
    fn brush(&self,color:u32)->Option<Resource>{Resource::new(GdipDeleteBrush,|o|unsafe{GdipCreateSolidFill(color,o)})}
    fn fill(&self,x:f32,y:f32,w:f32,h:f32,color:u32){if let Some(b)=self.brush(color){unsafe{GdipFillRectangle(self.g.h,b.h,x,y,w,h);}}}
    fn outline(&self,x:f32,y:f32,w:f32,h:f32,color:u32){if let Some(p)=self.pen(color,1.0){unsafe{GdipDrawRectangle(self.g.h,p.h,x,y,w,h);}}}
    fn line(&self,p:&Resource,x:f32,y:f32,xx:f32,yy:f32){unsafe{GdipDrawLine(self.g.h,p.h,x,y,xx,yy);}}
    fn arc(&self,x:f32,y:f32,d:f32,color:u32,width:f32,sweep:f32){if let Some(p)=self.pen(color,width){unsafe{GdipDrawArc(self.g.h,p.h,x,y,d,d,-90.0,sweep);}}}
    fn text(&self,t:&str,x:f32,y:f32,w:f32,h:f32,size:f32,color:u32,center:bool,bold:bool){
        let Some(font)=Resource::new(GdipDeleteFont,|o|unsafe{GdipCreateFont(self.family.h,size,if bold{1}else{0},2,o)}) else {return;};
        let Some(brush)=self.brush(color) else{return;};
        let Some(format)=Resource::new(GdipDeleteStringFormat,|o|unsafe{GdipCreateStringFormat(0x1000,0,o)}) else{return;};
        let chars:Vec<u16>=t.encode_utf16().collect();
        unsafe{
            GdipSetStringFormatAlign(format.h,if center{1}else{0});GdipSetStringFormatLineAlign(format.h,1);
            GdipSetStringFormatTrimming(format.h,3);
            GdipDrawString(self.g.h,chars.as_ptr(),chars.len() as i32,font.h,&RectF{x,y,w,h},format.h,brush.h);
        }
    }
}

#[derive(Debug,Clone,Copy)]
pub struct Grid{pub columns:usize,pub tile_w:f32,pub tile_h:f32,pub width:f32,pub height:f32,pub gap:f32}
fn tile_size(style:Style)->(f32,f32){match style{Style::Rings=>(132.0,132.0),Style::Bars=>(228.0,68.0),Style::History=>(228.0,108.0)}}
pub fn grid(count:usize,style:Style,layout:Layout,max_w:f32,max_h:f32)->Grid{
    grid_sized(count,tile_size(style),layout,max_w,max_h,4.0)
}
pub fn grid_config(widgets:&[Widget],cfg:&OverlayConfig,max_w:f32,max_h:f32)->Grid{
    let size=widgets.iter().map(|w|tile_size(w.style)).reduce(|a,b|(a.0.max(b.0),a.1.max(b.1))).unwrap_or(tile_size(cfg.style));
    grid_sized(widgets.len(),size,cfg.layout,max_w,max_h,cfg.spacing as f32)
}
fn grid_sized(count:usize,size:(f32,f32),layout:Layout,max_w:f32,max_h:f32,gap:f32)->Grid{
    let count=count.max(1);
    let (mut tile_w,mut tile_h)=(size.0+gap,size.1+gap);
    // Keep all widgets reachable on small/high-DPI displays.
    let usable_w=(max_w-16.0).max(80.0);let usable_h=(max_h-45.0).max(66.0);
    let mut scale=1.0f32;
    let capacity=|w:f32,h:f32|((usable_w/w).floor() as usize).max(1).saturating_mul(((usable_h/h).floor() as usize).max(1));
    while capacity(tile_w*scale,tile_h*scale)<count && scale>0.15{scale-=0.05;}
    scale=scale.min(usable_w/tile_w).min(usable_h/tile_h).max(0.1);
    tile_w*=scale;tile_h*=scale;
    let max_cols=((usable_w/tile_w).floor() as usize).max(1);
    let max_rows=((usable_h/tile_h).floor() as usize).max(1);
    let cols=match layout{Layout::Horizontal=>count.min(max_cols).min(4).max(count.div_ceil(max_rows)),
        Layout::Vertical=>count.div_ceil(max_rows)}.min(max_cols).max(1);
    let cols=if layout==Layout::Horizontal{count.div_ceil(count.div_ceil(cols))}else{cols};
    let rows=count.div_ceil(cols);
    Grid{columns:cols,tile_w,tile_h,width:cols as f32*tile_w+16.0,height:rows as f32*tile_h+42.0,gap:gap*scale}
}
fn accent(c:&Canvas,w:&Widget)->u32 {
    match w.color{1=>return CYAN,2=>return 0xff69e5a7,3=>return 0xffb99bff,4=>return GOLD,_=>()}
    match w.metric{
        Metric::Health|Metric::Battery=>match w.progress{Some(v) if v<20.0=>RED,Some(v) if v<70.0=>GOLD,_=>c.palette.accent},
        Metric::Cpu|Metric::Gpu|Metric::Ram|Metric::Vram|Metric::Disk=>match w.progress{Some(v) if v>=95.0=>RED,Some(v) if v>=80.0=>GOLD,_=>c.palette.accent},
        _=>c.palette.accent,
    }
}
fn ring(c:&Canvas,w:&Widget,x:f32,y:f32,grid:Grid){
    let tw=grid.tile_w;let th=grid.tile_h;let f=(tw/132.0).min(th/132.0);
    let ox=x+tw/2.0;let oy=y+th*0.43;let r=39.0*f;let color=accent(c,w);
    if let Some(tick)=c.pen(c.palette.line,1.0*f){
        for i in 0..32{
            let a=(i as f32/32.0*std::f32::consts::TAU)-std::f32::consts::FRAC_PI_2;
            let r1=(if i%4==0{44.0}else{46.0})*f;
            let r2=50.0*f;
            c.line(&tick,ox+a.cos()*r1,oy+a.sin()*r1,ox+a.cos()*r2,oy+a.sin()*r2);
        }
    }
    c.arc(ox-r,oy-r,2.0*r,c.palette.line,5.0*f,360.0);
    if let Some(v)=w.progress{if v>0.0{c.arc(ox-r,oy-r,2.0*r,color,5.0*f,(v as f32*3.6).min(360.0));}}
    let size=if w.value.chars().count()>6{13.0}else{23.0};
    c.text(&w.value,ox-38.0*f,oy-20.0*f,76.0*f,29.0*f,size*f,c.palette.white,true,true);
    c.text(w.metric.label(),ox-39.0*f,oy+8.0*f,78.0*f,18.0*f,10.0*f,c.palette.muted,true,false);
    c.text(&w.sub,x+4.0*f,y+th-23.0*f,tw-8.0*f,20.0*f,10.5*f,c.palette.muted,true,false);
}
fn bars(c:&Canvas,w:&Widget,x:f32,y:f32,grid:Grid){
    let tw=grid.tile_w;let th=grid.tile_h;let f=(tw/228.0).min(th/68.0);
    let color=accent(c,w);let pad=9.0*f;
    c.text(w.metric.label(),x+pad,y+3.0*f,tw*0.45,22.0*f,12.0*f,c.palette.muted,false,true);
    c.text(&w.value,x+tw*0.47,y+3.0*f,tw*0.50-pad,22.0*f,15.0*f,c.palette.white,true,true);
    if let Some(p)=w.progress{
        let seg=(tw-2.0*pad)/28.0;
        for i in 0..28{let filled=((p/100.0*28.0)-i as f64).clamp(0.0,1.0) as f32;
            let bx=x+pad+i as f32*seg;
            c.fill(bx,y+29.0*f,seg-2.0*f,7.0*f,c.palette.line);
            if filled>0.0{c.fill(bx,y+29.0*f,(seg-2.0*f)*filled,7.0*f,color);}
        }
    }else{c.fill(x+pad,y+32.0*f,tw-2.0*pad,1.0*f,c.palette.line);}
    c.text(&w.sub,x+pad,y+39.0*f,tw-2.0*pad,23.0*f,10.5*f,c.palette.muted,false,false);
}
fn history_tile(c:&Canvas,w:&Widget,x:f32,y:f32,g:Grid,history:&History){
    let tw=g.tile_w;let th=g.tile_h;let f=(tw/228.0).min(th/108.0);
    let pad=10.0*f;let color=accent(c,w);
    c.text(w.metric.label(),x+pad,y+4.0*f,tw*0.53,22.0*f,12.0*f,c.palette.muted,false,true);
    c.text(&w.value,x+tw*0.55,y+4.0*f,tw*0.45-pad,22.0*f,15.0*f,c.palette.white,true,true);
    let left=x+pad;let right=x+tw-pad;let top=y+31.0*f;let bottom=y+th-29.0*f;
    if matches!(w.metric,Metric::Network|Metric::Uptime){
        c.text("Live reading",left,top,right-left,bottom-top,11.0*f,c.palette.muted,true,false);
    }else{
        if let Some(p)=c.pen(c.palette.line,1.0*f){
            for frac in [0.0,0.5,1.0]{let yy=top+(bottom-top)*frac;c.line(&p,left,yy,right,yy);}
        }
        let series=history.series(w.metric);
        if let Some(p)=c.pen(color,1.8*f){
            let first=HISTORY_CAPACITY-series.len();
            let mut previous=None;
            for (i,value) in series.iter().enumerate(){
                let xx=left+(right-left)*(first+i) as f32/(HISTORY_CAPACITY-1) as f32;
                if let Some(value)=value{
                    let yy=bottom-(bottom-top)*(*value as f32/100.0);
                    if let Some((px,py))=previous{c.line(&p,px,py,xx,yy);}
                    else{c.fill(xx-1.0*f,yy-1.0*f,2.0*f,2.0*f,color);}
                    previous=Some((xx,yy));
                }else{previous=None;}
            }
        }
        if !series.iter().any(Option::is_some){c.text("Waiting for data",left,top,right-left,bottom-top,11.0*f,c.palette.muted,true,false);}
    }
    c.text(&w.sub,left,bottom+3.0*f,right-left,22.0*f,10.5*f,c.palette.muted,false,false);
}
fn draw(dc:H,width:i32,height:i32,scale:f32,widgets:&[Widget],cfg:&OverlayConfig,g:Grid,history:&History){
    let Some(c)=Canvas::new(dc,scale,cfg) else{return;};
    unsafe{GdipGraphicsClear(c.g.h,c.palette.bg);}
    let (w,h)=(width as f32/scale,height as f32/scale);
    c.outline(0.5,0.5,(w-1.0).max(1.0),(h-1.0).max(1.0),c.palette.line);
    c.text("PULSE",12.0,4.0,100.0,24.0,15.0,c.palette.accent,false,true);
    // Minimal status line and drag surface.
    if let Some(p)=c.pen(c.palette.line,1.0){c.line(&p,8.0,31.0,w-8.0,31.0);}
    if widgets.is_empty(){c.text("Select metrics from the tray",10.0,39.0,w-20.0,45.0,12.0,c.palette.muted,true,false);return;}
    for (i,widget) in widgets.iter().enumerate(){
        let x=(w-g.width).max(0.0)/2.0+8.0+(i%g.columns) as f32*g.tile_w;let y=(h-g.height).max(0.0)/2.0+35.0+(i/g.columns) as f32*g.tile_h;
        c.fill(x+g.gap/2.0,y+g.gap/2.0,g.tile_w-g.gap,g.tile_h-g.gap,c.palette.panel);
        c.outline(x+g.gap/2.0,y+g.gap/2.0,g.tile_w-g.gap,g.tile_h-g.gap,c.palette.line);
                let (base_w,base_h)=tile_size(widget.style);
        let f=((g.tile_w-g.gap)/base_w).min((g.tile_h-g.gap)/base_h).min(1.0);
        let tile=Grid{tile_w:base_w*f,tile_h:base_h*f,..g};
        let xx=x+(g.tile_w-tile.tile_w)/2.0;let yy=y+(g.tile_h-tile.tile_h)/2.0;
        match widget.style{Style::Rings=>ring(&c,widget,xx,yy,tile),Style::Bars=>bars(&c,widget,xx,yy,tile),Style::History=>history_tile(&c,widget,xx,yy,tile,history)}
    }
}
pub fn paint(hwnd:H,widgets:&[Widget],cfg:&OverlayConfig,g:Grid,scale:f32,history:&History){
    unsafe{
        let mut ps:Paint=std::mem::zeroed();let dc=BeginPaint(hwnd,&mut ps);
        if dc.is_null(){return;}
        let mut r=Rect::default();GetClientRect(hwnd,&mut r);
        let(w,h)=(r.width(),r.height());
        if w>0&&h>0{
            let buffer=CreateCompatibleDC(dc);
            let bitmap=if buffer.is_null(){NULL}else{CreateCompatibleBitmap(dc,w,h)};
            if !bitmap.is_null(){
                let old=SelectObject(buffer,bitmap);
                if !old.is_null() && old != (-1isize) as H {
                    draw(buffer,w,h,scale,widgets,cfg,g,history);
                    BitBlt(dc,0,0,w,h,buffer,0,0,0x00CC0020);
                    SelectObject(buffer,old);
                }else{draw(dc,w,h,scale,widgets,cfg,g,history);}
                DeleteObject(bitmap);
            }else{draw(dc,w,h,scale,widgets,cfg,g,history);}
            if !buffer.is_null(){DeleteDC(buffer);}
        }
        EndPaint(hwnd,&ps);
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn layout_for_small_screen(){
        for style in [Style::Bars,Style::Rings,Style::History]{for layout in [Layout::Horizontal,Layout::Vertical]{
            let g=grid(9,style,layout,640.0,480.0);
            assert!(g.width<=640.0&&g.height<=480.0);
            assert!(g.columns>=1);
        }}
    }
    #[test]fn balanced_default_layout(){let g=grid(6,Style::Rings,Layout::Horizontal,1200.0,700.0);assert_eq!(g.columns,3);}
}
