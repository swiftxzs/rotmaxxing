//! Direct Win32 main window, DPI-aware geometry, cursor/fullscreen control,
//! thread-safe user-event proxy, and re-entrancy-safe message loop (replaces `tao`).

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateSolidBrush, EndPaint, GetMonitorInfoW, MonitorFromWindow, ScreenToClient,
    MONITORINFO, MONITOR_DEFAULTTONEAREST, PAINTSTRUCT,
};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{
    AdjustWindowRectExForDpi, GetDpiForWindow, SetProcessDpiAwarenessContext,
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    ReleaseCapture, SetCapture, SetFocus, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetClientRect, GetMessageW,
    GetWindowLongPtrW, GetWindowPlacement, GetWindowRect, IsIconic, IsZoomed, KillTimer,
    LoadCursorW, LoadImageW, PostMessageW, PostQuitMessage, RegisterClassExW, SetCursor, SetTimer,
    SetWindowLongPtrW, SetWindowPlacement, SetWindowPos, SetWindowTextW, ShowWindow,
    TranslateMessage, CS_HREDRAW, CS_VREDRAW, CW_USEDEFAULT, GWL_STYLE, GWLP_USERDATA, HCURSOR,
    HICON, HTCLIENT, HWND_NOTOPMOST, HWND_TOPMOST, IDC_ARROW, IDC_HAND, IDC_IBEAM, IDC_SIZENS,
    IDC_SIZEWE, IMAGE_ICON, LR_DEFAULTSIZE, MINMAXINFO, MSG, SWP_FRAMECHANGED, SWP_NOACTIVATE,
    SWP_NOMOVE, SWP_NOOWNERZORDER, SWP_NOSIZE, SWP_NOZORDER, SW_SHOWMAXIMIZED, SW_SHOWNORMAL,
    WINDOWPLACEMENT, WINDOW_EX_STYLE, WM_ACTIVATE, WM_APP, WM_CHAR, WM_CLOSE,
    WM_DESTROY, WM_DPICHANGED, WM_ERASEBKGND, WM_GETMINMAXINFO, WM_KEYDOWN, WM_KEYUP,
    WM_KILLFOCUS, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONDOWN, WM_MBUTTONUP, WM_MOUSEHWHEEL,
    WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_MOVE, WM_PAINT, WM_RBUTTONDOWN, WM_RBUTTONUP,
    WM_SETCURSOR, WM_SETFOCUS, WM_SIZE, WM_SYSKEYDOWN, WM_SYSKEYUP, WM_TIMER, WNDCLASSEXW,
    WS_OVERLAPPEDWINDOW, WS_POPUP, WS_VISIBLE,
};

const WM_APP_USER: u32 = WM_APP + 1;
const WM_APP_WAKE: u32 = WM_APP + 2;
const WM_ENDSESSION: u32 = 0x0016;
const WM_CAPTURECHANGED: u32 = 0x0215;
const WM_MOUSELEAVE: u32 = 0x02A3;
const WAKE_TIMER_ID: usize = 1;

const MIN_LOGICAL_W: f64 = 720.0;
const MIN_LOGICAL_H: f64 = 500.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum NativeCursor {
    #[default]
    Default,
    Hand,
    Text,
    EwResize,
    NsResize,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MouseBtn {
    Left,
    Right,
    Middle,
}

pub enum WinEvent<U> {
    CloseRequested,
    Resized(u32, u32),
    ScaleFactorChanged { scale: f64, width: u32, height: u32 },
    Moved,
    Focused(bool),
    CursorMoved(f32, f32),
    CursorLeft,
    MouseButton { btn: MouseBtn, pressed: bool },
    MouseWheel { dx: f32, dy: f32 },
    Key { vk: u16, pressed: bool, repeat: bool },
    Char(char),
    Paint,
    Wake,
    User(U),
}

pub struct EventProxy<U> {
    hwnd: isize,
    queue: Arc<Mutex<VecDeque<U>>>,
}

impl<U> Clone for EventProxy<U> {
    fn clone(&self) -> Self {
        Self { hwnd: self.hwnd, queue: self.queue.clone() }
    }
}

impl<U: Send + 'static> EventProxy<U> {
    pub fn send_event(&self, ev: U) -> Result<(), ()> {
        if let Ok(mut q) = self.queue.lock() {
            q.push_back(ev);
        } else {
            return Err(());
        }
        unsafe {
            let _ = PostMessageW(Some(HWND(self.hwnd as _)), WM_APP_USER, WPARAM(0), LPARAM(0));
        }
        Ok(())
    }
}

struct WindowShared {
    cursor: Cell<HCURSOR>,
    fullscreen: Cell<bool>,
    always_on_top: Cell<bool>,
    saved_style: Cell<isize>,
    saved_placement: Cell<WINDOWPLACEMENT>,
    tracking_mouse: Cell<bool>,
    buttons_down: Cell<u8>,
    high_surrogate: Cell<u16>,
    wake_posted: AtomicBool,
}

#[derive(Clone)]
pub struct NativeWindow {
    hwnd: HWND,
    shared: Rc<WindowShared>,
}

pub struct WindowInit {
    pub title: &'static str,
    pub x: Option<f64>,
    pub y: Option<f64>,
    pub width: f64,
    pub height: f64,
    pub maximized: bool,
}

struct LoopDispatch<U> {
    shared: Rc<WindowShared>,
    user_queue: Arc<Mutex<VecDeque<U>>>,
    deferred: RefCell<VecDeque<WinEvent<U>>>,
    #[allow(clippy::type_complexity)]
    handler: RefCell<Option<Box<dyn FnMut(WinEvent<U>) -> Option<Instant>>>>,
    quit: Cell<bool>,
}

impl<U: 'static> LoopDispatch<U> {
    fn emit(&self, hwnd: HWND, ev: WinEvent<U>) {
        if let Ok(mut slot) = self.handler.try_borrow_mut()
            && let Some(cb) = slot.as_mut()
        {
            let mut wake = cb(ev);
            while let Some(next) = self.deferred.borrow_mut().pop_front() {
                if let Some(w) = cb(next) {
                    wake = Some(wake.map_or(w, |cur| cur.min(w)));
                }
            }
            self.schedule_wake(hwnd, wake);
            return;
        }
        self.deferred.borrow_mut().push_back(ev);
    }

    fn drain_user(&self, hwnd: HWND) {
        let items: Vec<U> = {
            let Ok(mut q) = self.user_queue.lock() else { return };
            q.drain(..).collect()
        };
        for ev in items {
            self.emit(hwnd, WinEvent::User(ev));
        }
    }

    fn schedule_wake(&self, hwnd: HWND, wake: Option<Instant>) {
        if self.quit.get() {
            return;
        }
        let Some(target) = wake else {
            unsafe {
                let _ = KillTimer(Some(hwnd), WAKE_TIMER_ID);
            }
            return;
        };
        let now = Instant::now();
        if target <= now {
            if !self.shared.wake_posted.swap(true, Ordering::AcqRel) {
                unsafe {
                    let _ = PostMessageW(Some(hwnd), WM_APP_WAKE, WPARAM(0), LPARAM(0));
                }
            }
        } else {
            let ms = target.duration_since(now).as_millis().clamp(1, u32::MAX as u128) as u32;
            unsafe {
                SetTimer(Some(hwnd), WAKE_TIMER_ID, ms, None);
            }
        }
    }
}

pub fn init_process() {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }
}

impl NativeWindow {
    pub fn create<U: Send + 'static>(init: WindowInit) -> (Self, EventProxy<U>) {
        let hinst = unsafe { GetModuleHandleW(None).expect("GetModuleHandleW") };
        let cls = w!("RotMaxxingMainWnd");
        let arrow = unsafe { LoadCursorW(None, IDC_ARROW).unwrap_or_default() };
        let icon = unsafe {
            LoadImageW(Some(hinst.into()), PCWSTR(1 as _), IMAGE_ICON, 0, 0, LR_DEFAULTSIZE)
                .ok()
                .map(|h| HICON(h.0))
                .unwrap_or_default()
        };
        let bg_brush = unsafe { CreateSolidBrush(COLORREF(0x0010_0C0B)) };

        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(main_wnd_proc::<U>),
            hInstance: hinst.into(),
            hIcon: icon,
            hIconSm: icon,
            hCursor: arrow,
            hbrBackground: bg_brush,
            lpszClassName: cls,
            ..Default::default()
        };
        unsafe {
            RegisterClassExW(&wc);
        }

        // Convert logical initial inner size using primary/system DPI, then adjust for frame.
        let init_dpi = unsafe { windows::Win32::UI::HiDpi::GetDpiForSystem().max(96) };
        let scale = init_dpi as f64 / 96.0;
        let mut r = RECT {
            left: 0,
            top: 0,
            right: (init.width * scale).round() as i32,
            bottom: (init.height * scale).round() as i32,
        };
        unsafe {
            let _ = AdjustWindowRectExForDpi(&mut r, WS_OVERLAPPEDWINDOW, false, WINDOW_EX_STYLE(0), init_dpi);
        }
        let outer_w = (r.right - r.left).max(400);
        let outer_h = (r.bottom - r.top).max(300);
        let (x, y) = match (init.x, init.y) {
            (Some(px), Some(py)) => ((px * scale).round() as i32, (py * scale).round() as i32),
            _ => (CW_USEDEFAULT, CW_USEDEFAULT),
        };

        let shared = Rc::new(WindowShared {
            cursor: Cell::new(arrow),
            fullscreen: Cell::new(false),
            always_on_top: Cell::new(false),
            saved_style: Cell::new(0),
            saved_placement: Cell::new(WINDOWPLACEMENT::default()),
            tracking_mouse: Cell::new(false),
            buttons_down: Cell::new(0),
            high_surrogate: Cell::new(0),
            wake_posted: AtomicBool::new(false),
        });
        let user_queue = Arc::new(Mutex::new(VecDeque::new()));
        let dispatch = Box::new(LoopDispatch::<U> {
            shared: shared.clone(),
            user_queue: user_queue.clone(),
            deferred: RefCell::new(VecDeque::new()),
            handler: RefCell::new(None),
            quit: Cell::new(false),
        });
        let dispatch_ptr = Box::into_raw(dispatch);

        let title = HSTRING::from(init.title);
        let hwnd = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                cls,
                &title,
                WS_OVERLAPPEDWINDOW,
                x,
                y,
                outer_w,
                outer_h,
                None,
                None,
                Some(hinst.into()),
                Some(dispatch_ptr as *const _),
            )
            .expect("CreateWindowExW")
        };

        unsafe {
            let _ = ShowWindow(hwnd, if init.maximized { SW_SHOWMAXIMIZED } else { SW_SHOWNORMAL });
        }

        let proxy = EventProxy { hwnd: hwnd.0 as isize, queue: user_queue };
        (Self { hwnd, shared }, proxy)
    }

    pub fn hwnd(&self) -> isize {
        self.hwnd.0 as isize
    }

    pub fn hwnd_raw(&self) -> HWND {
        self.hwnd
    }

    pub fn scale_factor(&self) -> f64 {
        let dpi = unsafe { GetDpiForWindow(self.hwnd) };
        if dpi == 0 { 1.0 } else { dpi as f64 / 96.0 }
    }

    pub fn inner_size(&self) -> (u32, u32) {
        let mut r = RECT::default();
        unsafe {
            let _ = GetClientRect(self.hwnd, &mut r);
        }
        ((r.right - r.left).max(0) as u32, (r.bottom - r.top).max(0) as u32)
    }

    pub fn inner_size_logical(&self) -> (f64, f64) {
        let (w, h) = self.inner_size();
        let s = self.scale_factor();
        (w as f64 / s, h as f64 / s)
    }

    pub fn outer_position_logical(&self) -> Option<(f64, f64)> {
        let mut r = RECT::default();
        if unsafe { GetWindowRect(self.hwnd, &mut r) }.is_ok() {
            let s = self.scale_factor();
            Some((r.left as f64 / s, r.top as f64 / s))
        } else {
            None
        }
    }

    pub fn is_minimized(&self) -> bool {
        unsafe { IsIconic(self.hwnd).as_bool() }
    }

    pub fn is_maximized(&self) -> bool {
        unsafe { IsZoomed(self.hwnd).as_bool() }
    }

    pub fn set_title(&self, title: &str) {
        unsafe {
            let _ = SetWindowTextW(self.hwnd, &HSTRING::from(title));
        }
    }

    pub fn set_focus(&self) {
        unsafe {
            let _ = SetFocus(Some(self.hwnd));
        }
    }

    pub fn set_always_on_top(&self, on: bool) {
        self.shared.always_on_top.set(on);
        if self.shared.fullscreen.get() {
            return;
        }
        unsafe {
            let _ = SetWindowPos(
                self.hwnd,
                Some(if on { HWND_TOPMOST } else { HWND_NOTOPMOST }),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
    }

    pub fn set_cursor_icon(&self, icon: NativeCursor) {
        let id = match icon {
            NativeCursor::Default => IDC_ARROW,
            NativeCursor::Hand => IDC_HAND,
            NativeCursor::Text => IDC_IBEAM,
            NativeCursor::EwResize => IDC_SIZEWE,
            NativeCursor::NsResize => IDC_SIZENS,
        };
        if let Ok(cur) = unsafe { LoadCursorW(None, id) } {
            self.shared.cursor.set(cur);
            unsafe {
                SetCursor(Some(cur));
            }
        }
    }

    pub fn is_fullscreen(&self) -> bool {
        self.shared.fullscreen.get()
    }

    pub fn set_fullscreen(&self, on: bool) {
        if on == self.shared.fullscreen.get() {
            return;
        }
        unsafe {
            if on {
                let style = GetWindowLongPtrW(self.hwnd, GWL_STYLE);
                let mut wp = WINDOWPLACEMENT {
                    length: std::mem::size_of::<WINDOWPLACEMENT>() as u32,
                    ..Default::default()
                };
                let _ = GetWindowPlacement(self.hwnd, &mut wp);
                self.shared.saved_style.set(style);
                self.shared.saved_placement.set(wp);

                let mon = MonitorFromWindow(self.hwnd, MONITOR_DEFAULTTONEAREST);
                let mut mi = MONITORINFO {
                    cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                    ..Default::default()
                };
                if GetMonitorInfoW(mon, &mut mi).as_bool() {
                    let mr = mi.rcMonitor;
                    SetWindowLongPtrW(self.hwnd, GWL_STYLE, (WS_POPUP | WS_VISIBLE).0 as isize);
                    let _ = SetWindowPos(
                        self.hwnd,
                        Some(HWND_TOPMOST),
                        mr.left,
                        mr.top,
                        mr.right - mr.left,
                        mr.bottom - mr.top,
                        SWP_NOOWNERZORDER | SWP_FRAMECHANGED,
                    );
                    self.shared.fullscreen.set(true);
                }
            } else {
                let style = self.shared.saved_style.get();
                let wp = self.shared.saved_placement.get();
                if style != 0 {
                    SetWindowLongPtrW(self.hwnd, GWL_STYLE, style);
                }
                let _ = SetWindowPlacement(self.hwnd, &wp);
                let z = if self.shared.always_on_top.get() { HWND_TOPMOST } else { HWND_NOTOPMOST };
                let _ = SetWindowPos(
                    self.hwnd,
                    Some(z),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOOWNERZORDER | SWP_FRAMECHANGED,
                );
                self.shared.fullscreen.set(false);
            }
        }
    }

    pub fn request_close(&self) {
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }

    /// Runs the Win32 message loop until the window is destroyed. The callback
    /// returns the next wakeup instant (`Some(Instant::now())` for immediate
    /// repaint, `Some(future)` for timer wakeup, or `None` to sleep until input).
    pub fn run_loop<U: 'static>(self, handler: impl FnMut(WinEvent<U>) -> Option<Instant> + 'static) {
        unsafe {
            let ptr = GetWindowLongPtrW(self.hwnd, GWLP_USERDATA) as *const LoopDispatch<U>;
            if !ptr.is_null() {
                let d = &*ptr;
                *d.handler.borrow_mut() = Some(Box::new(handler));
                // Flush any early user/deferred events captured before run_loop started.
                d.drain_user(self.hwnd);
                d.emit(self.hwnd, WinEvent::Wake);
            }
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            if !ptr.is_null() {
                // Clear handler before freeing dispatch box so Drop runs cleanly.
                let mut boxed = Box::from_raw(ptr as *mut LoopDispatch<U>);
                *boxed.handler.get_mut() = None;
            }
        }
    }
}

fn loword_i16(v: usize) -> f32 {
    (v & 0xFFFF) as i16 as f32
}

fn hiword_i16(v: usize) -> f32 {
    ((v >> 16) & 0xFFFF) as i16 as f32
}

unsafe extern "system" fn main_wnd_proc<U: 'static>(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    use windows::Win32::UI::WindowsAndMessaging::{CREATESTRUCTW, WM_NCCREATE};

    unsafe {
    if msg == WM_NCCREATE {
        let cs = &*(lparam.0 as *const CREATESTRUCTW);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, cs.lpCreateParams as isize);
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }

    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const LoopDispatch<U>;
    if ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let d = &*ptr;

    match msg {
        WM_ERASEBKGND => LRESULT(1),
        WM_SETCURSOR => {
            if (lparam.0 & 0xFFFF) as u32 == HTCLIENT {
                SetCursor(Some(d.shared.cursor.get()));
                return LRESULT(1);
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_GETMINMAXINFO => {
            let mmi = &mut *(lparam.0 as *mut MINMAXINFO);
            let dpi = GetDpiForWindow(hwnd).max(96);
            let scale = dpi as f64 / 96.0;
            let mut r = RECT {
                left: 0,
                top: 0,
                right: (MIN_LOGICAL_W * scale).round() as i32,
                bottom: (MIN_LOGICAL_H * scale).round() as i32,
            };
            let _ = AdjustWindowRectExForDpi(&mut r, WS_OVERLAPPEDWINDOW, false, WINDOW_EX_STYLE(0), dpi);
            mmi.ptMinTrackSize = POINT { x: r.right - r.left, y: r.bottom - r.top };
            LRESULT(0)
        }
        WM_SIZE => {
            let w = (lparam.0 & 0xFFFF) as u32;
            let h = ((lparam.0 >> 16) & 0xFFFF) as u32;
            d.emit(hwnd, WinEvent::Resized(w, h));
            LRESULT(0)
        }
        WM_DPICHANGED => {
            let dpi = (wparam.0 & 0xFFFF) as u32;
            let scale = (dpi.max(96) as f64) / 96.0;
            let suggested = &*(lparam.0 as *const RECT);
            let _ = SetWindowPos(
                hwnd,
                None,
                suggested.left,
                suggested.top,
                suggested.right - suggested.left,
                suggested.bottom - suggested.top,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
            let mut cr = RECT::default();
            let _ = GetClientRect(hwnd, &mut cr);
            d.emit(
                hwnd,
                WinEvent::ScaleFactorChanged {
                    scale,
                    width: (cr.right - cr.left).max(0) as u32,
                    height: (cr.bottom - cr.top).max(0) as u32,
                },
            );
            LRESULT(0)
        }
        WM_MOVE => {
            d.emit(hwnd, WinEvent::Moved);
            LRESULT(0)
        }
        WM_SETFOCUS => {
            d.emit(hwnd, WinEvent::Focused(true));
            LRESULT(0)
        }
        WM_KILLFOCUS => {
            d.emit(hwnd, WinEvent::Focused(false));
            LRESULT(0)
        }
        WM_ACTIVATE => {
            let active = (wparam.0 & 0xFFFF) != 0;
            d.emit(hwnd, WinEvent::Focused(active));
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_MOUSEMOVE => {
            if !d.shared.tracking_mouse.get() {
                d.shared.tracking_mouse.set(true);
                let mut tme = TRACKMOUSEEVENT {
                    cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                let _ = TrackMouseEvent(&mut tme);
            }
            let x = loword_i16(lparam.0 as usize);
            let y = hiword_i16(lparam.0 as usize);
            d.emit(hwnd, WinEvent::CursorMoved(x, y));
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            d.shared.tracking_mouse.set(false);
            d.emit(hwnd, WinEvent::CursorLeft);
            LRESULT(0)
        }
        WM_CAPTURECHANGED => {
            d.shared.buttons_down.set(0);
            LRESULT(0)
        }
        WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN => {
            let (btn, mask) = match msg {
                WM_LBUTTONDOWN => (MouseBtn::Left, 1u8),
                WM_RBUTTONDOWN => (MouseBtn::Right, 2u8),
                _ => (MouseBtn::Middle, 4u8),
            };
            let prev = d.shared.buttons_down.get();
            if prev == 0 {
                SetCapture(hwnd);
            }
            d.shared.buttons_down.set(prev | mask);
            d.emit(hwnd, WinEvent::MouseButton { btn, pressed: true });
            LRESULT(0)
        }
        WM_LBUTTONUP | WM_RBUTTONUP | WM_MBUTTONUP => {
            let (btn, mask) = match msg {
                WM_LBUTTONUP => (MouseBtn::Left, 1u8),
                WM_RBUTTONUP => (MouseBtn::Right, 2u8),
                _ => (MouseBtn::Middle, 4u8),
            };
            let next = d.shared.buttons_down.get() & !mask;
            d.shared.buttons_down.set(next);
            if next == 0 {
                let _ = ReleaseCapture();
            }
            d.emit(hwnd, WinEvent::MouseButton { btn, pressed: false });
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            let mut pt = POINT { x: loword_i16(lparam.0 as usize) as i32, y: hiword_i16(lparam.0 as usize) as i32 };
            if ScreenToClient(hwnd, &mut pt).as_bool() {
                d.emit(hwnd, WinEvent::CursorMoved(pt.x as f32, pt.y as f32));
            }
            let delta = hiword_i16(wparam.0) / 120.0;
            d.emit(hwnd, WinEvent::MouseWheel { dx: 0.0, dy: delta });
            LRESULT(0)
        }
        WM_MOUSEHWHEEL => {
            let mut pt = POINT { x: loword_i16(lparam.0 as usize) as i32, y: hiword_i16(lparam.0 as usize) as i32 };
            if ScreenToClient(hwnd, &mut pt).as_bool() {
                d.emit(hwnd, WinEvent::CursorMoved(pt.x as f32, pt.y as f32));
            }
            let delta = hiword_i16(wparam.0) / 120.0;
            d.emit(hwnd, WinEvent::MouseWheel { dx: -delta, dy: 0.0 });
            LRESULT(0)
        }
        WM_KEYDOWN | WM_SYSKEYDOWN => {
            let vk = (wparam.0 & 0xFFFF) as u16;
            let repeat = (lparam.0 & (1 << 30)) != 0;
            d.emit(hwnd, WinEvent::Key { vk, pressed: true, repeat });
            if msg == WM_SYSKEYDOWN && vk != 0x25 && vk != 0x27 {
                // Keep Windows system chords (Alt+F4, Alt+Space, F10, etc.) working normally.
                return DefWindowProcW(hwnd, msg, wparam, lparam);
            }
            LRESULT(0)
        }
        WM_KEYUP | WM_SYSKEYUP => {
            let vk = (wparam.0 & 0xFFFF) as u16;
            d.emit(hwnd, WinEvent::Key { vk, pressed: false, repeat: false });
            LRESULT(0)
        }
        WM_CHAR => {
            let code = (wparam.0 & 0xFFFF) as u16;
            if (0xD800..=0xDBFF).contains(&code) {
                d.shared.high_surrogate.set(code);
            } else if (0xDC00..=0xDFFF).contains(&code) {
                let hi = d.shared.high_surrogate.replace(0);
                if hi != 0
                    && let Some(ch) = std::char::decode_utf16([hi, code]).next().and_then(|r| r.ok())
                {
                    d.emit(hwnd, WinEvent::Char(ch));
                }
            } else {
                d.shared.high_surrogate.set(0);
                if let Some(ch) = char::from_u32(code as u32) {
                    d.emit(hwnd, WinEvent::Char(ch));
                }
            }
            LRESULT(0)
        }
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let _ = BeginPaint(hwnd, &mut ps);
            let _ = EndPaint(hwnd, &ps);
            d.emit(hwnd, WinEvent::Paint);
            LRESULT(0)
        }
        WM_TIMER if wparam.0 == WAKE_TIMER_ID => {
            let _ = KillTimer(Some(hwnd), WAKE_TIMER_ID);
            d.emit(hwnd, WinEvent::Wake);
            LRESULT(0)
        }
        WM_APP_WAKE => {
            d.shared.wake_posted.store(false, Ordering::Release);
            d.emit(hwnd, WinEvent::Wake);
            LRESULT(0)
        }
        WM_APP_USER => {
            d.drain_user(hwnd);
            LRESULT(0)
        }
        WM_CLOSE => {
            d.emit(hwnd, WinEvent::CloseRequested);
            LRESULT(0)
        }
        WM_ENDSESSION => {
            if wparam.0 != 0 {
                d.emit(hwnd, WinEvent::CloseRequested);
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            d.quit.set(true);
            let _ = KillTimer(Some(hwnd), WAKE_TIMER_ID);
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
    }
}
