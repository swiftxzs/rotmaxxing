//! Floating Like and Save buttons attached to the picture-in-picture window.
//!
//! Chromium's built-in Video PiP chrome only supports a fixed set of MediaSession
//! controls, so Like and Save live in a tiny borderless layered Win32 window
//! pinned to the upper-right of the PiP window. It fades in on hover, never
//! steals focus (`WS_EX_NOACTIVATE`), and hides as soon as PiP closes.

use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU64, AtomicU8, Ordering};
use std::sync::OnceLock;
use std::time::Instant;

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, SelectObject, AC_SRC_ALPHA, AC_SRC_OVER,
    BITMAPINFO, BITMAPINFOHEADER, BI_RGB, BLENDFUNCTION, DIB_RGB_COLORS,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, CreateWindowExW, DefWindowProcW, DispatchMessageW, GetAncestor, GetCursorPos, GetMessageW,
    GetWindowRect, IsIconic, IsWindow, IsWindowVisible, KillTimer, LoadCursorW, PostMessageW, RegisterClassW,
    SetCursor, SetTimer, SetWindowPos, SetWindowsHookExW, ShowWindow, TranslateMessage, UnhookWindowsHookEx,
    UpdateLayeredWindow, WindowFromPoint, GA_ROOT, HHOOK, HWND_TOPMOST, IDC_HAND, MA_NOACTIVATE, MSG,
    MSLLHOOKSTRUCT, SWP_ASYNCWINDOWPOS, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER, SWP_SHOWWINDOW, SW_HIDE,
    ULW_ALPHA, WH_MOUSE_LL, WM_APP, WM_CAPTURECHANGED, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEACTIVATE,
    WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_SETCURSOR, WM_TIMER, WM_XBUTTONDOWN, WNDCLASSW, WS_EX_LAYERED,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

const FLAG_OPEN: u8 = 1 << 0;
const FLAG_LIKED: u8 = 1 << 1;
const FLAG_SAVED: u8 = 1 << 2;
const FLAG_CAN_LIKE: u8 = 1 << 3;
const FLAG_CAN_SAVE: u8 = 1 << 4;
const FLAG_MUTED: u8 = 1 << 5;

static FLAGS: AtomicU8 = AtomicU8::new(0);
static VOLUME: AtomicU8 = AtomicU8::new(100);
static OVERLAY_HWND: AtomicIsize = AtomicIsize::new(0);
static VISIBLE: AtomicBool = AtomicBool::new(false);
static SLIDER_OPEN: AtomicBool = AtomicBool::new(false);
static LAST_POS: AtomicU64 = AtomicU64::new(u64::MAX);
static LAST_SIZE: AtomicU64 = AtomicU64::new(0);
static MOUSE_HOOK: AtomicIsize = AtomicIsize::new(0);
static LAST_SKIP_MS: AtomicU64 = AtomicU64::new(0);
static ON_ACTION: OnceLock<Box<dyn Fn(String) + Send + Sync>> = OnceLock::new();

fn ensure_mouse_hook(enable: bool) {
    if enable {
        if MOUSE_HOOK.load(Ordering::Relaxed) != 0 {
            return;
        }
        unsafe {
            if let Ok(hh) = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_hook_proc), None, 0) {
                MOUSE_HOOK.store(hh.0 as isize, Ordering::Relaxed);
            }
        }
    } else {
        let h = MOUSE_HOOK.swap(0, Ordering::Relaxed);
        if h != 0 {
            unsafe {
                let _ = UnhookWindowsHookEx(HHOOK(h as _));
            }
        }
    }
}

fn should_skip_now(now_ms: u64) -> bool {
    let prev = LAST_SKIP_MS.load(Ordering::Relaxed);
    if now_ms.wrapping_sub(prev) < 420 {
        return false;
    }
    LAST_SKIP_MS.store(now_ms, Ordering::Relaxed);
    true
}

/// Low-level mouse hook active ONLY while PiP is open (uninstalled on close).
/// Lets the user scroll the mouse wheel or press mouse Back/Forward buttons
/// directly over the PiP window to skip videos without hunting for tiny buttons.
unsafe extern "system" fn mouse_hook_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 && (wparam.0 as u32 == WM_MOUSEWHEEL || wparam.0 as u32 == WM_XBUTTONDOWN) {
        let pip_raw = crate::win::pip_hwnd();
        if pip_raw != 0 {
            let pip_hwnd = HWND(pip_raw as _);
            unsafe {
                let info = &*(lparam.0 as *const MSLLHOOKSTRUCT);
                let hit = WindowFromPoint(info.pt);
                if !hit.is_invalid() && GetAncestor(hit, GA_ROOT) == pip_hwnd {
                    let action = if wparam.0 as u32 == WM_MOUSEWHEEL {
                        let delta = ((info.mouseData >> 16) as u16) as i16;
                        if delta != 0 && should_skip_now(info.time as u64) {
                            Some(if delta < 0 { "next" } else { "prev" })
                        } else {
                            None
                        }
                    } else {
                        let xbtn = (info.mouseData >> 16) & 0xFFFF;
                        match xbtn {
                            1 => Some("prev"), // XBUTTON1 (Back)
                            2 => Some("next"), // XBUTTON2 (Forward)
                            _ => None,
                        }
                    };
                    if let Some(act) = action
                        && let Some(cb) = ON_ACTION.get()
                    {
                        cb(act.to_string());
                    }
                    // Swallow wheel / X-button over PiP so background apps don't scroll.
                    return LRESULT(1);
                }
            }
        }
    }
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

#[inline]
fn pack_i32(a: i32, b: i32) -> u64 {
    ((a as u32 as u64) << 32) | (b as u32 as u64)
}

const TIMER_ID: usize = 1;
/// Tick rate while the buttons are showing or animating.
const ACTIVE_MS: u32 = 16;
/// Tick rate while they are hidden and only the mouse can bring them back.
const IDLE_MS: u32 = 100;
const WM_SYNC: u32 = WM_APP + 1;

/// Start the overlay thread once. `on_action` receives `"like"`, `"save"`,
/// `"download"`, `"mute_toggle"`, `"vol_up"`, `"vol_down"`, or `"vol:<0..=100>"`.
pub fn init(on_action: impl Fn(String) + Send + Sync + 'static) {
    if ON_ACTION.set(Box::new(on_action)).is_err() {
        return;
    }
    std::thread::spawn(run_thread);
}

/// Wake the overlay thread (e.g. when the PiP HWND is first discovered).
pub fn wake() {
    let h = OVERLAY_HWND.load(Ordering::Relaxed);
    if h != 0 {
        unsafe {
            let _ = PostMessageW(Some(HWND(h as _)), WM_SYNC, WPARAM(0), LPARAM(0));
        }
    }
}

/// Reposition the overlay to match `pip_rect` without locking `STATE` or
/// blocking the calling thread (`SWP_ASYNCWINDOWPOS`) — called directly from
/// `EVENT_OBJECT_LOCATIONCHANGE` and the DWM-VSync resize spring so the overlay
/// tracks the PiP window smoothly with zero risk of cross-thread deadlock.
pub fn sync_pos_now(pip_rect: RECT, dpi: u32) {
    let h = OVERLAY_HWND.load(Ordering::Relaxed);
    let flags = FLAGS.load(Ordering::Relaxed);
    if h == 0 || flags & FLAG_OPEN == 0 || !VISIBLE.load(Ordering::Relaxed) {
        return;
    }
    let show_slider = SLIDER_OPEN.load(Ordering::Relaxed);
    let Some(layout) = Layout::for_pip(pip_rect, dpi, flags, show_slider) else { return };
    if LAST_SIZE.load(Ordering::Relaxed) != pack_i32(layout.w, layout.h) {
        wake();
        return;
    }
    let pos = pack_i32(layout.x, layout.y);
    if LAST_POS.swap(pos, Ordering::Relaxed) == pos {
        return;
    }
    unsafe {
        let _ = SetWindowPos(
            HWND(h as _),
            None,
            layout.x,
            layout.y,
            0,
            0,
            SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS,
        );
    }
}

/// Update the active post's PiP Like/Save/Volume state (called from IPC on the UI thread).
pub fn set_state(open: bool, liked: bool, saved: bool, can_like: bool, can_save: bool, volume: u8, muted: bool) {
    let mut f = 0u8;
    if open { f |= FLAG_OPEN; }
    if liked { f |= FLAG_LIKED; }
    if saved { f |= FLAG_SAVED; }
    if can_like { f |= FLAG_CAN_LIKE; }
    if can_save { f |= FLAG_CAN_SAVE; }
    if muted { f |= FLAG_MUTED; }
    FLAGS.store(f, Ordering::SeqCst);
    VOLUME.store(volume.min(100), Ordering::SeqCst);
    wake();
}

struct Layout {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    scale: f32,
    btn_d: f32,
    gap: f32,
    has_like: bool,
    has_save: bool,
    show_slider: bool,
    icons_x: f32,
    pill_x: f32,
    pill_y: f32,
    pill_w: f32,
    pill_h: f32,
    track_left: f32,
    track_right: f32,
}

impl Layout {
    fn for_pip(pip: RECT, dpi: u32, flags: u8, show_slider: bool) -> Option<Self> {
        let has_like = flags & FLAG_CAN_LIKE != 0;
        let has_save = flags & FLAG_CAN_SAVE != 0;
        // Single sleek horizontal glass pill: [ (optional slider) | Like | Save | Download | Volume ]
        let count = (has_like as i32) + (has_save as i32) + 2;
        let scale = (dpi.max(96) as f32) / 96.0;
        let btn_d = (24.0 * scale).round();
        let gap = (3.0 * scale).round();
        let pad = (3.0 * scale).round();
        let pill_pad_x = (6.0 * scale).round();
        let pill_h = (30.0 * scale).round();

        let icons_w = btn_d * count as f32 + gap * (count - 1) as f32;
        let pip_w = (pip.right - pip.left) as f32;
        let max_slider_w = (pip_w - icons_w - pill_pad_x * 2.0 - pad * 2.0 - 28.0 * scale).max(40.0 * scale);
        let slider_w = if show_slider { (72.0 * scale).round().min(max_slider_w) } else { 0.0 };
        let slider_gap = if show_slider { (8.0 * scale).round() } else { 0.0 };

        let pill_w = pill_pad_x * 2.0 + icons_w + slider_w + slider_gap;
        let pill_x = pad;
        let pill_y = pad;
        let icons_x = pill_x + pill_pad_x + slider_w + slider_gap;
        let track_left = pill_x + pill_pad_x + (4.0 * scale).round();
        let track_right = (pill_x + pill_pad_x + slider_w - (4.0 * scale).round()).max(track_left + 1.0);

        let w = (pill_w + pad * 2.0).round() as i32;
        let h = (pill_h + pad * 2.0).round() as i32;
        let margin_r = (8.0 * scale).round() as i32;
        // Sit neatly right below the PiP titlebar (well above center controls & bottom progress bar).
        let x = pip.right - w - margin_r;
        let y = pip.top + (34.0 * scale).round() as i32;
        Some(Self {
            x, y, w, h, scale, btn_d, gap, has_like, has_save, show_slider,
            icons_x, pill_x, pill_y, pill_w, pill_h, track_left, track_right,
        })
    }

    fn slot_center(&self, index: usize) -> (f32, f32) {
        let cx = self.icons_x + self.btn_d * 0.5 + (index as f32) * (self.btn_d + self.gap);
        let cy = self.pill_y + self.pill_h * 0.5;
        (cx, cy)
    }

    fn in_slider(&self, lx: f32, ly: f32) -> bool {
        self.show_slider
            && lx >= self.track_left - 6.0 * self.scale
            && lx <= self.track_right + 6.0 * self.scale
            && ly >= self.pill_y
            && ly <= self.pill_y + self.pill_h
    }

    fn volume_from_x(&self, lx: f32) -> u8 {
        let t = ((lx - self.track_left) / (self.track_right - self.track_left)).clamp(0.0, 1.0);
        (t * 100.0).round() as u8
    }

    /// Returns `Some("like")`, `Some("save")`, `Some("download")`, `Some("volume")`,
    /// or `Some("slider")` if `(lx, ly)` hits a control.
    fn hit_test(&self, lx: f32, ly: f32) -> Option<&'static str> {
        if self.in_slider(lx, ly) {
            return Some("slider");
        }
        let r = self.btn_d * 0.5 + 1.5;
        let mut idx = 0usize;
        if self.has_like {
            let (cx, cy) = self.slot_center(idx);
            if (lx - cx).hypot(ly - cy) <= r {
                return Some("like");
            }
            idx += 1;
        }
        if self.has_save {
            let (cx, cy) = self.slot_center(idx);
            if (lx - cx).hypot(ly - cy) <= r {
                return Some("save");
            }
            idx += 1;
        }
        let (cx, cy) = self.slot_center(idx);
        if (lx - cx).hypot(ly - cy) <= r {
            return Some("download");
        }
        idx += 1;
        let (cx, cy) = self.slot_center(idx);
        if (lx - cx).hypot(ly - cy) <= r {
            return Some("volume");
        }
        None
    }
}

struct CachedSurface {
    hdc: windows::Win32::Graphics::Gdi::HDC,
    hbmp: windows::Win32::Graphics::Gdi::HBITMAP,
    old: windows::Win32::Graphics::Gdi::HGDIOBJ,
    bits: *mut u32,
    w: i32,
    h: i32,
}

unsafe impl Send for CachedSurface {}

impl Drop for CachedSurface {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.hdc, self.old);
            let _ = DeleteObject(self.hbmp.into());
            let _ = DeleteDC(self.hdc);
        }
    }
}

impl CachedSurface {
    fn ensure(slot: &mut Option<Self>, w: i32, h: i32) -> Option<&mut Self> {
        if slot.as_ref().is_some_and(|s| s.w == w && s.h == h) {
            return slot.as_mut();
        }
        *slot = None;
        unsafe {
            let hdc = CreateCompatibleDC(None);
            if hdc.is_invalid() {
                return None;
            }
            let bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w,
                    biHeight: -h, // top-down DIB
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
            let Ok(hbmp) = CreateDIBSection(Some(hdc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0) else {
                let _ = DeleteDC(hdc);
                return None;
            };
            if bits.is_null() {
                let _ = DeleteObject(hbmp.into());
                let _ = DeleteDC(hdc);
                return None;
            }
            let old = SelectObject(hdc, hbmp.into());
            *slot = Some(Self { hdc, hbmp, old, bits: bits as *mut u32, w, h });
            slot.as_mut()
        }
    }

    fn upload(&mut self, pixels: &[u32]) {
        unsafe {
            std::ptr::copy_nonoverlapping(pixels.as_ptr(), self.bits, pixels.len().min((self.w * self.h) as usize));
        }
    }

    fn push(&self, hwnd: HWND, x: i32, y: i32, alpha: u8) {
        unsafe {
            let dst = POINT { x, y };
            let size = SIZE { cx: self.w, cy: self.h };
            let src = POINT { x: 0, y: 0 };
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: alpha,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            let _ = UpdateLayeredWindow(
                hwnd,
                None,
                Some(&dst),
                Some(&size),
                Some(self.hdc),
                Some(&src),
                Default::default(),
                Some(&blend),
                ULW_ALPHA,
            );
        }
    }
}

struct OverlayState {
    visible: bool,
    /// Current timer interval, or 0 when stopped.
    timer_ms: u32,
    alpha: f32,
    leave_ticks: u32,
    peek_ticks: u32,
    slider_ticks: u32,
    missing_ticks: u32,
    dragging_vol: bool,
    last_vol_emit: Option<Instant>,
    prev_flags: u8,
    hover: Option<&'static str>,
    pressed: Option<&'static str>,
    last_key: (i32, i32, i32, i32, u8, u8, u8, u8, u8),
    layout: Option<Layout>,
    surface: Option<CachedSurface>,
}

static STATE: std::sync::Mutex<OverlayState> = std::sync::Mutex::new(OverlayState {
    visible: false,
    timer_ms: 0,
    alpha: 0.0,
    leave_ticks: 0,
    peek_ticks: 0,
    slider_ticks: 0,
    missing_ticks: 0,
    dragging_vol: false,
    last_vol_emit: None,
    prev_flags: 0,
    hover: None,
    pressed: None,
    last_key: (0, 0, 0, 0, 0, 0, 0, 0, 0),
    layout: None,
    surface: None,
});

fn run_thread() {
    unsafe {
        let Ok(hinst) = GetModuleHandleW(None) else { return };
        let cls = w!("RotMaxxingPipOverlay");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wnd_proc),
            hInstance: hinst.into(),
            lpszClassName: cls,
            ..Default::default()
        };
        RegisterClassW(&wc);

        let Ok(hwnd) = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE,
            cls,
            PCWSTR::null(),
            WS_POPUP,
            0,
            0,
            1,
            1,
            None,
            None,
            Some(hinst.into()),
            None,
        ) else {
            return;
        };
        OVERLAY_HWND.store(hwnd.0 as isize, Ordering::Relaxed);
        // Timer starts lazily in tick() only while PiP is open (zero idle wakeups).

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_SETCURSOR => {
            unsafe {
                if let Ok(c) = LoadCursorW(None, IDC_HAND) {
                    SetCursor(Some(c));
                }
            }
            LRESULT(1)
        }
        WM_LBUTTONDOWN => {
            let lx = (lparam.0 & 0xFFFF) as i16 as f32;
            let ly = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
            let mut emit_vol: Option<u8> = None;
            if let Ok(mut st) = STATE.lock() {
                let hit = st.layout.as_ref().and_then(|l| l.hit_test(lx, ly));
                st.pressed = hit;
                if hit == Some("slider")
                    && let Some(l) = &st.layout
                {
                    let vol = l.volume_from_x(lx);
                    VOLUME.store(vol, Ordering::SeqCst);
                    let mut f = FLAGS.load(Ordering::SeqCst);
                    if vol == 0 { f |= FLAG_MUTED; } else { f &= !FLAG_MUTED; }
                    FLAGS.store(f, Ordering::SeqCst);
                    st.dragging_vol = true;
                    st.slider_ticks = 90;
                    st.last_vol_emit = Some(Instant::now());
                    emit_vol = Some(vol);
                    unsafe { SetCapture(hwnd); }
                }
            }
            if let Some(vol) = emit_vol
                && let Some(cb) = ON_ACTION.get()
            {
                cb(format!("vol:{vol}"));
            }
            tick(hwnd, true);
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            let lx = (lparam.0 & 0xFFFF) as i16 as f32;
            let mut emit_vol: Option<u8> = None;
            let mut dragging = false;
            if let Ok(mut st) = STATE.lock()
                && st.dragging_vol
            {
                dragging = true;
                if let Some(l) = &st.layout {
                    let vol = l.volume_from_x(lx);
                    VOLUME.store(vol, Ordering::SeqCst);
                    let mut f = FLAGS.load(Ordering::SeqCst);
                    if vol == 0 { f |= FLAG_MUTED; } else { f &= !FLAG_MUTED; }
                    FLAGS.store(f, Ordering::SeqCst);
                    st.slider_ticks = 90;
                    let should_emit = st
                        .last_vol_emit
                        .is_none_or(|t| t.elapsed().as_millis() >= 25);
                    if should_emit {
                        st.last_vol_emit = Some(Instant::now());
                        emit_vol = Some(vol);
                    }
                }
            }
            if let Some(vol) = emit_vol
                && let Some(cb) = ON_ACTION.get()
            {
                cb(format!("vol:{vol}"));
            }
            if dragging {
                tick(hwnd, true);
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let lx = (lparam.0 & 0xFFFF) as i16 as f32;
            let ly = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
            let mut emit_action: Option<String> = None;
            let mut was_dragging = false;
            if let Ok(mut st) = STATE.lock() {
                if st.dragging_vol {
                    was_dragging = true;
                    st.dragging_vol = false;
                    st.pressed = None;
                    st.slider_ticks = 75;
                    if let Some(l) = &st.layout {
                        let vol = l.volume_from_x(lx);
                        VOLUME.store(vol, Ordering::SeqCst);
                        emit_action = Some(format!("vol:{vol}"));
                    }
                } else {
                    let hit = st.layout.as_ref().and_then(|l| l.hit_test(lx, ly));
                    let act = if hit.is_some() && hit == st.pressed { hit } else { None };
                    st.pressed = None;
                    emit_action = match act {
                        Some("volume") => {
                            st.slider_ticks = 90;
                            Some("mute_toggle".to_string())
                        }
                        Some(k) if k != "slider" => Some(k.to_string()),
                        _ => None,
                    };
                }
            }
            if was_dragging {
                unsafe { let _ = ReleaseCapture(); }
            }
            if let Some(kind) = emit_action
                && let Some(cb) = ON_ACTION.get()
            {
                cb(kind);
            }
            tick(hwnd, true);
            LRESULT(0)
        }
        WM_CAPTURECHANGED => {
            if let Ok(mut st) = STATE.lock() {
                st.dragging_vol = false;
                st.pressed = None;
            }
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            let delta = ((wparam.0 >> 16) as u16) as i16;
            let vol_mode = if let Ok(mut st) = STATE.lock() {
                let over_vol = matches!(st.hover, Some("volume") | Some("slider")) || SLIDER_OPEN.load(Ordering::Relaxed);
                if over_vol {
                    st.slider_ticks = 90;
                    st.peek_ticks = st.peek_ticks.max(90);
                }
                over_vol
            } else {
                false
            };
            if let Some(cb) = ON_ACTION.get() {
                if vol_mode {
                    cb((if delta > 0 { "vol_up" } else { "vol_down" }).to_string());
                } else {
                    cb((if delta < 0 { "next" } else { "prev" }).to_string());
                }
            }
            tick(hwnd, true);
            LRESULT(0)
        }
        WM_TIMER | WM_SYNC => {
            tick(hwnd, msg == WM_SYNC);
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

fn hide(hwnd: HWND, st: &mut OverlayState, kill_timer: bool) {
    if st.visible {
        unsafe { let _ = ShowWindow(hwnd, SW_HIDE); }
        st.visible = false;
    }
    VISIBLE.store(false, Ordering::Relaxed);
    SLIDER_OPEN.store(false, Ordering::Relaxed);
    LAST_POS.store(u64::MAX, Ordering::Relaxed);
    if kill_timer && st.timer_ms != 0 {
        unsafe { let _ = KillTimer(Some(hwnd), TIMER_ID); }
        st.timer_ms = 0;
    }
    if kill_timer {
        ensure_mouse_hook(false);
    }
    st.alpha = 0.0;
    st.leave_ticks = 0;
    st.peek_ticks = 0;
    st.slider_ticks = 0;
    st.dragging_vol = false;
    if kill_timer {
        st.prev_flags = 0;
        st.missing_ticks = 0;
        st.surface = None;
    }
    st.hover = None;
    st.pressed = None;
    st.layout = None;
}

/// Fade and slider countdowns are counted in ticks, so only slow down once they finish.
fn poll_ms(alpha: f32, slider_ticks: u32, dragging: bool) -> u32 {
    if alpha > 0.0 || slider_ticks > 0 || dragging { ACTIVE_MS } else { IDLE_MS }
}

fn tick(hwnd: HWND, force: bool) {
    let flags = FLAGS.load(Ordering::SeqCst);
    let notify_closed = {
        let Ok(mut st) = STATE.lock() else { return };

        if flags & FLAG_OPEN == 0 {
            hide(hwnd, &mut st, true);
            return;
        }
        ensure_mouse_hook(true);
        let closed = update(hwnd, &mut st, flags, force);
        if closed {
            FLAGS.fetch_and(!FLAG_OPEN, Ordering::SeqCst);
            crate::win::clear_pip_hwnd();
            hide(hwnd, &mut st, true);
        } else {
            let ms = poll_ms(st.alpha, st.slider_ticks, st.dragging_vol);
            if st.timer_ms != ms {
                unsafe { SetTimer(Some(hwnd), TIMER_ID, ms, None); }
                st.timer_ms = ms;
            }
        }
        closed
    };
    if notify_closed
        && let Some(cb) = ON_ACTION.get()
    {
        cb("pip_closed".to_string());
    }
}

/// Returns `true` if the PiP window vanished without sending `leavepictureinpicture`.
fn update(hwnd: HWND, st: &mut OverlayState, flags: u8, force: bool) -> bool {
    let pip_raw = crate::win::pip_hwnd();
    if pip_raw == 0 {
        st.missing_ticks = st.missing_ticks.saturating_add(1);
        hide(hwnd, st, false);
        return st.missing_ticks > 150;
    }
    let pip_hwnd = HWND(pip_raw as _);
    unsafe {
        if !IsWindow(Some(pip_hwnd)).as_bool() {
            hide(hwnd, st, false);
            return true;
        }
        if !IsWindowVisible(pip_hwnd).as_bool() || IsIconic(pip_hwnd).as_bool() {
            st.missing_ticks = st.missing_ticks.saturating_add(1);
            hide(hwnd, st, false);
            return st.missing_ticks > 60;
        }
    }
    st.missing_ticks = 0;
    let mut pip_rect = RECT::default();
    if unsafe { GetWindowRect(pip_hwnd, &mut pip_rect) }.is_err() {
        hide(hwnd, st, false);
        return false;
    }
    if pip_rect.right - pip_rect.left < 120 || pip_rect.bottom - pip_rect.top < 120 {
        hide(hwnd, st, false);
        return false;
    }
    let dpi = unsafe { GetDpiForWindow(pip_hwnd) };
    let mut pt = POINT::default();
    let _ = unsafe { GetCursorPos(&mut pt) };
    let in_pip = pt.x >= pip_rect.left && pt.x <= pip_rect.right && pt.y >= pip_rect.top && pt.y <= pip_rect.bottom;

    // Decide whether the vertical volume slider pill should be expanded:
    // keep it open while dragging, hovering the volume button or slider, or
    // briefly after wheel/mute adjustments.
    let mut show_slider = st.dragging_vol || st.slider_ticks > 0;
    if !show_slider
        && let Some(probe) = Layout::for_pip(pip_rect, dpi, flags, false)
        && pt.x >= probe.x
        && pt.x <= probe.x + probe.w
        && pt.y >= probe.y
        && pt.y <= probe.y + probe.h
        && probe.hit_test((pt.x - probe.x) as f32, (pt.y - probe.y) as f32) == Some("volume")
    {
        show_slider = true;
        st.slider_ticks = 30;
    }
    let Some(layout) = Layout::for_pip(pip_rect, dpi, flags, show_slider) else {
        hide(hwnd, st, false);
        return false;
    };
    let in_overlay = pt.x >= layout.x && pt.x <= layout.x + layout.w && pt.y >= layout.y && pt.y <= layout.y + layout.h;
    st.hover = if in_overlay {
        layout.hit_test((pt.x - layout.x) as f32, (pt.y - layout.y) as f32)
    } else {
        None
    };
    if st.dragging_vol || matches!(st.hover, Some("volume") | Some("slider")) {
        st.slider_ticks = 30;
    } else if st.slider_ticks > 0 {
        st.slider_ticks -= 1;
    }
    SLIDER_OPEN.store(show_slider, Ordering::Relaxed);

    // Peek briefly when PiP first opens or when liked/saved flips so the user
    // immediately sees the buttons and state feedback even without hovering.
    let changed = flags ^ st.prev_flags;
    if changed & (FLAG_OPEN | FLAG_LIKED | FLAG_SAVED) != 0 {
        st.peek_ticks = 90; // ~1.5 s at 16 ms/tick
    }
    st.prev_flags = flags;

    if in_pip || in_overlay || st.peek_ticks > 0 || st.dragging_vol {
        if st.peek_ticks > 0 {
            st.peek_ticks -= 1;
        }
        st.leave_ticks = 0;
        st.alpha = (st.alpha + 0.18).min(1.0);
    } else {
        st.leave_ticks = st.leave_ticks.saturating_add(1);
        if st.leave_ticks > 16 {
            st.alpha = (st.alpha - 0.12).max(0.0);
        }
    }

    let alpha_u8 = (st.alpha * 255.0).round() as u8;
    if alpha_u8 == 0 {
        if st.visible {
            unsafe { let _ = ShowWindow(hwnd, SW_HIDE); }
            st.visible = false;
        }
        VISIBLE.store(false, Ordering::Relaxed);
        SLIDER_OPEN.store(false, Ordering::Relaxed);
        LAST_POS.store(u64::MAX, Ordering::Relaxed);
        st.layout = Some(layout);
        return false;
    }

    let vol = VOLUME.load(Ordering::SeqCst);
    let hover_id = match st.hover {
        Some("like") => 1,
        Some("save") => 2,
        Some("download") => 3,
        Some("volume") => 4,
        Some("slider") => 5,
        _ => 0,
    };
    let press_id = match st.pressed {
        Some("like") => 1,
        Some("save") => 2,
        Some("download") => 3,
        Some("volume") => 4,
        Some("slider") => 5,
        _ => 0,
    };
    let key = (layout.x, layout.y, layout.w, layout.h, flags, alpha_u8, hover_id, press_id, vol);
    let content_changed = st.surface.is_none()
        || key.2 != st.last_key.2
        || key.3 != st.last_key.3
        || key.4 != st.last_key.4
        || key.6 != st.last_key.6
        || key.7 != st.last_key.7
        || key.8 != st.last_key.8;
    let alpha_changed = !st.visible || key.5 != st.last_key.5;
    let pos_changed = key.0 != st.last_key.0 || key.1 != st.last_key.1;

    if force || content_changed || alpha_changed {
        if let Some(surf) = CachedSurface::ensure(&mut st.surface, layout.w, layout.h) {
            if force || content_changed {
                let pixels = render(&layout, flags, vol, st.hover, st.pressed);
                surf.upload(&pixels);
            }
            surf.push(hwnd, layout.x, layout.y, alpha_u8);
        }
        if !st.visible {
            unsafe {
                let _ = SetWindowPos(
                    hwnd,
                    Some(HWND_TOPMOST),
                    layout.x,
                    layout.y,
                    layout.w,
                    layout.h,
                    SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
            }
            st.visible = true;
            VISIBLE.store(true, Ordering::Relaxed);
        } else if pos_changed || key.2 != st.last_key.2 || key.3 != st.last_key.3 {
            unsafe {
                let _ = SetWindowPos(
                    hwnd,
                    Some(HWND_TOPMOST),
                    layout.x,
                    layout.y,
                    layout.w,
                    layout.h,
                    SWP_NOACTIVATE,
                );
            }
        }
        st.last_key = key;
        LAST_POS.store(pack_i32(layout.x, layout.y), Ordering::Relaxed);
        LAST_SIZE.store(pack_i32(layout.w, layout.h), Ordering::Relaxed);
    } else if pos_changed {
        let pos = pack_i32(layout.x, layout.y);
        if LAST_POS.swap(pos, Ordering::Relaxed) != pos {
            unsafe {
                let _ = SetWindowPos(
                    hwnd,
                    Some(HWND_TOPMOST),
                    layout.x,
                    layout.y,
                    0,
                    0,
                    SWP_NOSIZE | SWP_NOACTIVATE,
                );
            }
        }
        st.last_key.0 = layout.x;
        st.last_key.1 = layout.y;
    }
    st.layout = Some(layout);
    false
}

// ---- Anti-aliased SDF rasterizer (premultiplied BGRA) -------------------------

fn blend_over(dst: [f32; 4], src: [f32; 4]) -> [f32; 4] {
    let sa = src[3].clamp(0.0, 1.0);
    let inv = 1.0 - sa;
    [
        src[0] * sa + dst[0] * inv,
        src[1] * sa + dst[1] * inv,
        src[2] * sa + dst[2] * inv,
        sa + dst[3] * inv,
    ]
}

fn to_premul_bgra(c: [f32; 4]) -> u32 {
    let a = c[3].clamp(0.0, 1.0);
    let r = (c[0].clamp(0.0, 1.0) * 255.0).round() as u32;
    let g = (c[1].clamp(0.0, 1.0) * 255.0).round() as u32;
    let b = (c[2].clamp(0.0, 1.0) * 255.0).round() as u32;
    let au = (a * 255.0).round() as u32;
    (au << 24) | (r << 16) | (g << 8) | b
}

/// Exact 2D heart SDF (Inigo Quilez), in `[0..1]` space with bottom tip at `(0, 0)`.
fn sd_heart(x: f32, y: f32) -> f32 {
    let ax = x.abs();
    if y + ax > 1.0 {
        let dx = ax - 0.25;
        let dy = y - 0.75;
        (dx * dx + dy * dy).sqrt() - 0.35355338
    } else {
        let d1 = ax * ax + (y - 1.0) * (y - 1.0);
        let m = 0.5 * (ax + y).max(0.0);
        let d2 = (ax - m) * (ax - m) + (y - m) * (y - m);
        d1.min(d2).sqrt() * (ax - y).signum()
    }
}

/// Classic ribbon bookmark SDF centered at `(0, 0)` with half-width `hw` and half-height `hh`.
fn sd_bookmark(px: f32, py: f32, hw: f32, hh: f32, r_top: f32) -> f32 {
    let ax = px.abs();
    // Rounded top corners, flat sides, bottom at +hh.
    let sd_box = if py < -hh + r_top && ax > hw - r_top {
        let dx = ax - (hw - r_top);
        let dy = py - (-hh + r_top);
        (dx * dx + dy * dy).sqrt() - r_top
    } else {
        (ax - hw).max(-hh - py).max(py - hh)
    };
    // Bottom V-notch pointing up to (0, hh - notch_h).
    let notch_h = hw * 0.82;
    let len = hw.hypot(notch_h);
    let sd_notch = ((py - (hh - notch_h)) * hw - ax * notch_h) / len;
    sd_box.max(sd_notch)
}

/// Distance from point `(px, py)` to line segment `(ax, ay)-(bx, by)`.
fn sd_seg(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let (pax, pay) = (px - ax, py - ay);
    let (bax, bay) = (bx - ax, by - ay);
    let h = ((pax * bax + pay * bay) / (bax * bax + bay * bay).max(1e-6)).clamp(0.0, 1.0);
    (pax - bax * h).hypot(pay - bay * h)
}

/// Rounded box SDF centered at `(0, 0)` with half-extents `(hw, hh)` and corner radius `r`.
fn sd_rbox(px: f32, py: f32, hw: f32, hh: f32, r: f32) -> f32 {
    let qx = px.abs() - hw + r;
    let qy = py.abs() - hh + r;
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r
}

fn render(layout: &Layout, flags: u8, volume: u8, hover: Option<&'static str>, pressed: Option<&'static str>) -> Vec<u32> {
    let w = layout.w as usize;
    let h = layout.h as usize;
    let mut buf = vec![0u32; w * h];
    let radius = layout.btn_d * 0.5;
    let stroke = (1.5 * layout.scale).max(1.25);
    let muted = (flags & FLAG_MUTED != 0) || volume == 0;
    let eff_vol = if muted { 0 } else { volume.min(100) };

    let mut buttons: Vec<(&'static str, f32, f32, bool)> = Vec::with_capacity(4);
    let mut idx = 0usize;
    if layout.has_like {
        let (cx, cy) = layout.slot_center(idx);
        buttons.push(("like", cx, cy, flags & FLAG_LIKED != 0));
        idx += 1;
    }
    if layout.has_save {
        let (cx, cy) = layout.slot_center(idx);
        buttons.push(("save", cx, cy, flags & FLAG_SAVED != 0));
        idx += 1;
    }
    let (dcx, dcy) = layout.slot_center(idx);
    buttons.push(("download", dcx, dcy, false));
    idx += 1;
    let (vcx, vcy) = layout.slot_center(idx);
    buttons.push(("volume", vcx, vcy, muted));

    // Single compact horizontal glass pill containing all icons (+ inline slider on hover/scroll).
    let pill_cx = layout.pill_x + layout.pill_w * 0.5;
    let pill_cy = layout.pill_y + layout.pill_h * 0.5;
    let pill_hw = layout.pill_w * 0.5;
    let pill_hh = layout.pill_h * 0.5;
    let pill_r = pill_hh;
    let track_r = (1.8 * layout.scale).max(1.4);
    let thumb_r = (4.2 * layout.scale).max(3.2);
    let fill_x = layout.track_left + (layout.track_right - layout.track_left) * (eff_vol as f32 / 100.0);
    let sep_x = layout.icons_x - (4.0 * layout.scale);

    for py_i in 0..h {
        let py = py_i as f32 + 0.5;
        for px_i in 0..w {
            let px = px_i as f32 + 0.5;
            let mut col = [0.0f32; 4];

            let sd_pill = sd_rbox(px - pill_cx, py - pill_cy, pill_hw - 0.5, pill_hh - 0.5, pill_r - 0.5);
            if sd_pill <= 1.5 {
                let bg_cov = (-sd_pill + 0.5).clamp(0.0, 1.0);
                if bg_cov > 0.0 {
                    col = blend_over(col, [0.07, 0.07, 0.09, 0.74 * bg_cov]);
                }
                let rim = (1.0 - (sd_pill + 0.5).abs()).clamp(0.0, 1.0);
                if rim > 0.0 {
                    col = blend_over(col, [1.0, 1.0, 1.0, rim * 0.16]);
                }

                // Inline horizontal volume slider on the left side of the pill.
                if layout.show_slider {
                    // Subtle vertical divider between slider and icons.
                    let d_sep = sd_seg(px, py, sep_x, pill_cy - 6.0 * layout.scale, sep_x, pill_cy + 6.0 * layout.scale);
                    let sep_cov = (0.6 - d_sep + 0.5).clamp(0.0, 1.0);
                    if sep_cov > 0.0 {
                        col = blend_over(col, [1.0, 1.0, 1.0, 0.16 * sep_cov]);
                    }
                    // Recessed track.
                    let d_track = sd_seg(px, py, layout.track_left, pill_cy, layout.track_right, pill_cy) - track_r;
                    let tr_cov = (-d_track + 0.5).clamp(0.0, 1.0);
                    if tr_cov > 0.0 {
                        col = blend_over(col, [1.0, 1.0, 1.0, 0.24 * tr_cov]);
                    }
                    // Filled bar from left to fill_x.
                    if eff_vol > 0 {
                        let d_fill = sd_seg(px, py, layout.track_left, pill_cy, fill_x, pill_cy) - track_r;
                        let fl_cov = (-d_fill + 0.5).clamp(0.0, 1.0);
                        if fl_cov > 0.0 {
                            col = blend_over(col, [1.0, 1.0, 1.0, 0.92 * fl_cov]);
                        }
                    }
                    // Draggable thumb.
                    let d_thumb = (px - fill_x).hypot(py - pill_cy) - thumb_r;
                    let th_cov = (-d_thumb + 0.5).clamp(0.0, 1.0);
                    if th_cov > 0.0 {
                        let rgb = if muted { [1.0, 0.35, 0.38] } else { [1.0, 1.0, 1.0] };
                        col = blend_over(col, [rgb[0], rgb[1], rgb[2], th_cov]);
                    }
                }
            }

            for &(kind, cx, cy, active) in &buttons {
                let dist = (px - cx).hypot(py - cy);
                if dist > radius + 1.5 {
                    continue;
                }
                let is_pressed = pressed == Some(kind);
                let is_hover = hover == Some(kind);

                // Subtle hover / press highlight circle inside the pill (no heavy per-button borders).
                if is_hover || is_pressed {
                    let bg_cov = (radius - 0.5 - dist).clamp(0.0, 1.0);
                    if bg_cov > 0.0 {
                        let a = if is_pressed { 0.24 } else { 0.14 };
                        col = blend_over(col, [1.0, 1.0, 1.0, a * bg_cov]);
                    }
                }

                // Icon glyph.
                let (icon_cov, icon_rgb) = if kind == "like" {
                    let s = layout.btn_d * 0.48;
                    let hx = (px - cx) / s;
                    let hy = (cy + s * 0.46 - py) / s;
                    let sd = sd_heart(hx, hy) * s;
                    if active {
                        ((-sd + 0.5).clamp(0.0, 1.0), [1.0, 0.19, 0.25]) // #ff3040
                    } else {
                        ((stroke * 0.5 - sd.abs() + 0.5).clamp(0.0, 1.0), [1.0, 1.0, 1.0])
                    }
                } else if kind == "save" {
                    let hw = layout.btn_d * 0.19;
                    let hh = layout.btn_d * 0.25;
                    let r_top = 1.6 * layout.scale;
                    let sd = sd_bookmark(px - cx, py - cy, hw, hh, r_top);
                    if active {
                        ((-sd + 0.5).clamp(0.0, 1.0), [0.96, 0.77, 0.09]) // #f5c518
                    } else {
                        ((stroke * 0.5 - sd.abs() + 0.5).clamp(0.0, 1.0), [1.0, 1.0, 1.0])
                    }
                } else if kind == "download" {
                    // Download arrow + tray bar.
                    let s = layout.btn_d * 0.24;
                    let dx = px - cx;
                    let dy = py - cy;
                    let d1 = sd_seg(dx, dy, 0.0, -s, 0.0, s * 0.55);
                    let d2 = sd_seg(dx, dy, -s * 0.65, -s * 0.05, 0.0, s * 0.6);
                    let d3 = sd_seg(dx, dy, s * 0.65, -s * 0.05, 0.0, s * 0.6);
                    let d4 = sd_seg(dx, dy, -s * 0.85, s * 1.05, s * 0.85, s * 1.05);
                    let d = d1.min(d2).min(d3).min(d4);
                    ((stroke * 0.55 - d + 0.5).clamp(0.0, 1.0), [1.0, 1.0, 1.0])
                } else {
                    // Speaker cone + sound waves (or X when muted).
                    let s = layout.btn_d * 0.25;
                    let dx = px - cx;
                    let dy = py - cy;
                    let b1 = sd_seg(dx, dy, -s * 1.05, -s * 0.42, -s * 0.52, -s * 0.42);
                    let b2 = sd_seg(dx, dy, -s * 1.05, s * 0.42, -s * 0.52, s * 0.42);
                    let b3 = sd_seg(dx, dy, -s * 1.05, -s * 0.42, -s * 1.05, s * 0.42);
                    let b4 = sd_seg(dx, dy, -s * 0.52, -s * 0.42, s * 0.05, -s * 0.92);
                    let b5 = sd_seg(dx, dy, -s * 0.52, s * 0.42, s * 0.05, s * 0.92);
                    let b6 = sd_seg(dx, dy, s * 0.05, -s * 0.92, s * 0.05, s * 0.92);
                    let mut d = b1.min(b2).min(b3).min(b4).min(b5).min(b6);
                    if active {
                        let x1 = sd_seg(dx, dy, s * 0.45, -s * 0.45, s * 1.15, s * 0.45);
                        let x2 = sd_seg(dx, dy, s * 0.45, s * 0.45, s * 1.15, -s * 0.45);
                        d = d.min(x1).min(x2);
                        ((stroke * 0.52 - d + 0.5).clamp(0.0, 1.0), [1.0, 0.35, 0.38])
                    } else {
                        if eff_vol > 0 && dx > s * 0.25 && dy.abs() <= (dx - s * 0.05) * 1.15 {
                            let r1 = (dx - s * 0.05).hypot(dy);
                            d = d.min((r1 - s * 0.58).abs());
                            if eff_vol >= 50 {
                                d = d.min((r1 - s * 1.02).abs());
                            }
                        }
                        ((stroke * 0.52 - d + 0.5).clamp(0.0, 1.0), [1.0, 1.0, 1.0])
                    }
                };
                if icon_cov > 0.0 {
                    col = blend_over(col, [icon_rgb[0], icon_rgb[1], icon_rgb[2], icon_cov]);
                }
            }

            buf[py_i * w + px_i] = to_premul_bgra(col);
        }
    }
    buf
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slows_down_only_when_fully_hidden() {
        assert_eq!(poll_ms(0.0, 0, false), IDLE_MS);
        assert_eq!(poll_ms(0.1, 0, false), ACTIVE_MS);
        assert_eq!(poll_ms(0.0, 3, false), ACTIVE_MS);
        assert_eq!(poll_ms(0.0, 0, true), ACTIVE_MS);
    }

    #[test]
    fn layout_and_hit_test() {
        let pip = RECT { left: 1000, top: 200, right: 1400, bottom: 425 };
        let flags = FLAG_OPEN | FLAG_CAN_LIKE | FLAG_CAN_SAVE;
        let l = Layout::for_pip(pip, 144, flags, false).expect("layout");
        assert!(l.x > pip.left && l.x + l.w < pip.right);
        // Stays compact near top-right, well above bottom controls even on short landscape PiP.
        assert!(l.y + l.h < pip.bottom - 100);
        let (lx, ly) = l.slot_center(0);
        assert_eq!(l.hit_test(lx, ly), Some("like"));
        let (sx, sy) = l.slot_center(1);
        assert_eq!(l.hit_test(sx, sy), Some("save"));
        let (dx, dy) = l.slot_center(2);
        assert_eq!(l.hit_test(dx, dy), Some("download"));
        let (vx, vy) = l.slot_center(3);
        assert_eq!(l.hit_test(vx, vy), Some("volume"));
        assert_eq!(l.hit_test(0.0, 0.0), None);

        // With inline slider expanded, right edge stays pinned and horizontal slider maps 0..=100.
        let ls = Layout::for_pip(pip, 144, flags, true).expect("layout with slider");
        assert_eq!(l.x + l.w, ls.x + ls.w, "right edge must stay pinned when slider opens");
        assert_eq!(l.h, ls.h, "height stays identical when slider expands inline");
        assert_eq!(ls.hit_test((ls.track_left + ls.track_right) * 0.5, ls.pill_y + ls.pill_h * 0.5), Some("slider"));
        assert_eq!(ls.volume_from_x(ls.track_left), 0);
        assert_eq!(ls.volume_from_x(ls.track_right), 100);
        let mid = ls.volume_from_x((ls.track_left + ls.track_right) * 0.5);
        assert!((49..=51).contains(&mid));
    }

    #[test]
    fn render_active_and_inactive() {
        let pip = RECT { left: 0, top: 0, right: 400, bottom: 225 };
        let l = Layout::for_pip(pip, 96, FLAG_OPEN | FLAG_CAN_LIKE | FLAG_CAN_SAVE, true).unwrap();
        let off = render(&l, FLAG_OPEN | FLAG_CAN_LIKE | FLAG_CAN_SAVE, 75, None, None);
        let on = render(&l, FLAG_OPEN | FLAG_CAN_LIKE | FLAG_CAN_SAVE | FLAG_LIKED | FLAG_SAVED | FLAG_MUTED, 0, Some("slider"), None);
        assert_eq!(off.len(), (l.w * l.h) as usize);
        assert_ne!(off, on);
        // Verify premultiplied invariant: r,g,b <= a for every pixel.
        for &px in on.iter().chain(off.iter()) {
            let a = (px >> 24) & 0xFF;
            let r = (px >> 16) & 0xFF;
            let g = (px >> 8) & 0xFF;
            let b = px & 0xFF;
            assert!(r <= a && g <= a && b <= a, "non-premultiplied pixel {px:#010x}");
        }
    }
}

