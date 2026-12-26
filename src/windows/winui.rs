//! Minimal Win32 ABI declarations for the native overlay and tray.
#![allow(non_snake_case,dead_code)]
use std::ffi::c_void;

pub type H = *mut c_void;
pub type LResult = isize;
pub const NULL:H=std::ptr::null_mut();
pub const TOPMOST:H=(-1isize) as H;
pub const NOTOPMOST:H=(-2isize) as H;

#[repr(C)]
#[derive(Default,Clone,Copy,Debug)]
pub struct Point {pub x:i32,pub y:i32}
#[repr(C)]
#[derive(Default,Clone,Copy,Debug)]
pub struct Rect {pub left:i32,pub top:i32,pub right:i32,pub bottom:i32}
impl Rect{pub fn width(self)->i32{self.right-self.left}pub fn height(self)->i32{self.bottom-self.top}}
#[repr(C)]
pub struct WndClass {
    pub style:u32,pub proc:Option<unsafe extern "system" fn(H,u32,usize,isize)->LResult>,
    pub cls_extra:i32,pub wnd_extra:i32,pub instance:H,pub icon:H,pub cursor:H,pub background:H,
    pub menu_name:*const u16,pub class_name:*const u16,
}
#[repr(C)]
pub struct Msg {pub hwnd:H,pub message:u32,pub wparam:usize,pub lparam:isize,pub time:u32,pub pt:Point,pub private:u32}
#[repr(C)]
pub struct Paint {pub dc:H,pub erase:i32,pub rect:Rect,pub restore:i32,pub inc_update:i32,pub reserved:[u8;32]}
#[repr(C)]
pub struct MonitorInfo {pub size:u32,pub monitor:Rect,pub work:Rect,pub flags:u32}
#[repr(C)]
pub struct NotifyIcon {
    pub size:u32,pub hwnd:H,pub id:u32,pub flags:u32,pub callback:u32,pub icon:H,
    pub tip:[u16;128],pub state:u32,pub state_mask:u32,pub info:[u16;256],
    pub version:u32,pub info_title:[u16;64],pub info_flags:u32,pub guid:[u8;16],pub balloon:H,
}

pub const WS_POPUP:u32=0x80000000;
pub const WS_EX_TOOLWINDOW:u32=0x80;
pub const WS_EX_LAYERED:u32=0x80000;
pub const WS_EX_TRANSPARENT:u32=0x20;
pub const WS_EX_NOACTIVATE:u32=0x08000000;
pub const WM_PAINT:u32=0x000F;
pub const WM_CLOSE:u32=0x0010;
pub const WM_DESTROY:u32=0x0002;
pub const WM_ERASEBKGND:u32=0x0014;
pub const WM_NCHITTEST:u32=0x0084;
pub const WM_NCRBUTTONUP:u32=0x00A5;
pub const WM_RBUTTONUP:u32=0x0205;
pub const WM_LBUTTONUP:u32=0x0202;
pub const WM_CONTEXTMENU:u32=0x007B;
pub const WM_TIMER:u32=0x0113;
pub const WM_HOTKEY:u32=0x0312;
pub const WM_EXITSIZEMOVE:u32=0x0232;
pub const WM_DISPLAYCHANGE:u32=0x007E;
pub const WM_DPICHANGED:u32=0x02E0;
pub const WM_POWERBROADCAST:u32=0x0218;
pub const WM_APP:u32=0x8000;
pub const WM_NULL:u32=0;
pub const SW_HIDE:i32=0;
pub const SW_SHOWNOACTIVATE:i32=4;
pub const SWP_NOSIZE:u32=1;
pub const SWP_NOMOVE:u32=2;
pub const SWP_NOZORDER:u32=4;
pub const SWP_NOACTIVATE:u32=0x10;
pub const SWP_FRAMECHANGED:u32=0x20;
pub const GWLP_EXSTYLE:i32=-20;
pub const HTCAPTION:isize=2;
pub const HTTRANSPARENT:isize=-1;
pub const MA_NOACTIVATE:isize=3;
pub const WM_MOUSEACTIVATE:u32=0x0021;
pub const NIM_ADD:u32=0;
pub const NIM_DELETE:u32=2;
pub const NIF_MESSAGE:u32=1;
pub const NIF_ICON:u32=2;
pub const NIF_TIP:u32=4;
pub const MF_STRING:u32=0;
pub const MF_CHECKED:u32=8;
pub const MF_GRAYED:u32=1;
pub const MF_SEPARATOR:u32=0x800;
pub const MF_POPUP:u32=0x10;
pub const TPM_RETURNCMD:u32=0x100;
pub const TPM_NONOTIFY:u32=0x80;
pub const TPM_RIGHTBUTTON:u32=2;

#[link(name="user32")]
extern "system" {
    pub fn SetProcessDpiAwarenessContext(value:isize)->i32;
    pub fn GetDpiForWindow(hwnd:H)->u32;
    pub fn GetDpiForSystem()->u32;
    pub fn RegisterClassW(wc:*const WndClass)->u16;
    pub fn CreateWindowExW(ex:u32,class:*const u16,name:*const u16,style:u32,x:i32,y:i32,w:i32,h:i32,parent:H,menu:H,instance:H,param:H)->H;
    pub fn DefWindowProcW(hwnd:H,msg:u32,w:usize,l:isize)->LResult;
    pub fn DestroyWindow(hwnd:H)->i32;
    pub fn ShowWindow(hwnd:H,cmd:i32)->i32;
    pub fn SetWindowPos(hwnd:H,after:H,x:i32,y:i32,w:i32,h:i32,flags:u32)->i32;
    pub fn SetWindowLongPtrW(hwnd:H,index:i32,value:isize)->isize;
    pub fn SetLayeredWindowAttributes(hwnd:H,key:u32,alpha:u8,flags:u32)->i32;
    pub fn IsWindowVisible(hwnd:H)->i32;
    pub fn GetWindowRect(hwnd:H,rect:*mut Rect)->i32;
    pub fn GetClientRect(hwnd:H,rect:*mut Rect)->i32;
    pub fn GetMessageW(msg:*mut Msg,hwnd:H,min:u32,max:u32)->i32;
    pub fn TranslateMessage(msg:*const Msg)->i32;
    pub fn DispatchMessageW(msg:*const Msg)->LResult;
    pub fn PostQuitMessage(code:i32);
    pub fn PostMessageW(hwnd:H,msg:u32,w:usize,l:isize)->i32;
    pub fn SendMessageW(hwnd:H,msg:u32,w:usize,l:isize)->isize;
    pub fn GetDlgItem(hwnd:H,id:i32)->H;
    pub fn IsDialogMessageW(hwnd:H,msg:*mut Msg)->i32;
    pub fn InvalidateRect(hwnd:H,rect:*const Rect,erase:i32)->i32;
    pub fn BeginPaint(hwnd:H,ps:*mut Paint)->H;
    pub fn EndPaint(hwnd:H,ps:*const Paint)->i32;
    pub fn SetTimer(hwnd:H,id:usize,ms:u32,proc:H)->usize;
    pub fn KillTimer(hwnd:H,id:usize)->i32;
    pub fn RegisterWindowMessageW(name:*const u16)->u32;
    pub fn RegisterHotKey(hwnd:H,id:i32,modifiers:u32,key:u32)->i32;
    pub fn UnregisterHotKey(hwnd:H,id:i32)->i32;
    pub fn LoadCursorW(instance:H,name:*const u16)->H;
    pub fn LoadIconW(instance:H,name:*const u16)->H;
    pub fn CreateIcon(instance:H,w:i32,h:i32,planes:u8,bpp:u8,and:*const u8,xor:*const u8)->H;
    pub fn DestroyIcon(icon:H)->i32;
    pub fn MonitorFromWindow(hwnd:H,flags:u32)->H;
    pub fn MonitorFromPoint(point:Point,flags:u32)->H;
    pub fn GetMonitorInfoW(monitor:H,info:*mut MonitorInfo)->i32;
    pub fn GetCursorPos(point:*mut Point)->i32;
    pub fn GetForegroundWindow()->H;
    pub fn GetDesktopWindow()->H;
    pub fn GetShellWindow()->H;
    pub fn SetForegroundWindow(hwnd:H)->i32;
    pub fn CreatePopupMenu()->H;
    pub fn AppendMenuW(menu:H,flags:u32,id:usize,text:*const u16)->i32;
    pub fn TrackPopupMenu(menu:H,flags:u32,x:i32,y:i32,reserved:i32,hwnd:H,rect:*const Rect)->u32;
    pub fn DestroyMenu(menu:H)->i32;
    pub fn MessageBoxW(hwnd:H,text:*const u16,title:*const u16,flags:u32)->i32;
    pub fn FillRect(dc:H,rect:*const Rect,brush:H)->i32;
}
#[link(name="shell32")]
extern "system" {pub fn Shell_NotifyIconW(message:u32,data:*mut NotifyIcon)->i32;}
#[link(name="kernel32")]
extern "system" {
    pub fn GetModuleHandleW(name:*const u16)->H;
    pub fn CreateMutexW(attributes:H,owner:i32,name:*const u16)->H;
    pub fn GetLastError()->u32;
    pub fn CloseHandle(handle:H)->i32;
}
#[link(name="gdi32")]
extern "system" {
    pub fn CreateCompatibleDC(dc:H)->H;
    pub fn CreateCompatibleBitmap(dc:H,w:i32,h:i32)->H;
    pub fn SelectObject(dc:H,object:H)->H;
    pub fn DeleteObject(object:H)->i32;
    pub fn DeleteDC(dc:H)->i32;
    pub fn BitBlt(dest:H,x:i32,y:i32,w:i32,h:i32,src:H,sx:i32,sy:i32,rop:u32)->i32;
    pub fn CreateSolidBrush(color:u32)->H;
    pub fn SetTextColor(dc:H,color:u32)->u32;
    pub fn SetBkColor(dc:H,color:u32)->u32;
    pub fn SetBkMode(dc:H,mode:i32)->i32;
    pub fn GetStockObject(index:i32)->H;
    pub fn CreateFontW(height:i32,width:i32,escapement:i32,orientation:i32,weight:i32,italic:u32,underline:u32,strike:u32,charset:u32,out_precision:u32,clip_precision:u32,quality:u32,pitch:u32,face:*const u16)->H;
}

pub fn wide(s:&str)->Vec<u16>{s.encode_utf16().chain(Some(0)).collect()}
pub unsafe fn monitor_info(h:H)->Option<MonitorInfo>{
    let mut info:MonitorInfo=std::mem::zeroed();info.size=std::mem::size_of::<MonitorInfo>() as u32;
    (GetMonitorInfoW(h,&mut info)!=0).then_some(info)
}
