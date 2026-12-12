//! Floating Like and Save buttons attached to the picture-in-picture window.
//!
//! Chromium's built-in Video PiP chrome only supports a fixed set of MediaSession
//! controls, so Like and Save live in a tiny borderless layered Win32 window
//! pinned to the upper-right of the PiP window. It fades in on hover, never
//! steals focus (`WS_EX_NOACTIVATE`), and hides as soon as PiP closes.

use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU64, AtomicU8, Ordering};
use std::sync::OnceLock;

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, SelectObject, AC_SRC_ALPHA, AC_SRC_OVER,
    BITMAPINFO, BITMAPINFOHEADER, BI_RGB, BLENDFUNCTION, DIB_RGB_COLORS,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetCursorPos, GetMessageW, GetWindowRect, IsIconic,
    IsWindow, IsWindowVisible, KillTimer, LoadCursorW, PostMessageW, RegisterClassW, SetCursor, SetTimer,
    SetWindowPos, ShowWindow, TranslateMessage, UpdateLayeredWindow, HWND_TOPMOST, IDC_HAND, MA_NOACTIVATE, MSG,
    SWP_ASYNCWINDOWPOS, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER, SWP_SHOWWINDOW, SW_HIDE, ULW_ALPHA, WM_APP,
    WM_LBUTTONDOWN, WM_LBUTTONUP,
    WM_MOUSEACTIVATE, WM_MOUSEWHEEL, WM_SETCURSOR, WM_TIMER, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

const FLAG_OPEN: u8 = 1 << 0;
const FLAG_LIKED: u8 = 1 << 1;
const FLAG_SAVED: u8 = 1 << 2;
const FLAG_CAN_LIKE: u8 = 1 << 3;
const FLAG_CAN_SAVE: u8 = 1 << 4;

static FLAGS: AtomicU8 = AtomicU8::new(0);
static OVERLAY_HWND: AtomicIsize = AtomicIsize::new(0);
static VISIBLE: AtomicBool = AtomicBool::new(false);
static LAST_POS: AtomicU64 = AtomicU64::new(u64::MAX);
static LAST_SIZE: AtomicU64 = AtomicU64::new(0);
static ON_ACTION: OnceLock<Box<dyn Fn(&'static str) + Send + Sync>> = OnceLock::new();

#[inline]
fn pack_i32(a: i32, b: i32) -> u64 {
    ((a as u32 as u64) << 32) | (b as u32 as u64)
}

const TIMER_ID: usize = 1;
const WM_SYNC: u32 = WM_APP + 1;

/// Start the overlay thread once. `on_action` receives `"like"` or `"save"`.
pub fn init(on_action: impl Fn(&'static str) + Send + Sync + 'static) {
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
    let Some(layout) = Layout::for_pip(pip_rect, dpi, flags) else { return };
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

/// Update the active post's PiP Like/Save state (called from IPC on the UI thread).
pub fn set_state(open: bool, liked: bool, saved: bool, can_like: bool, can_save: bool) {
    let mut f = 0u8;
    if open { f |= FLAG_OPEN; }
    if liked { f |= FLAG_LIKED; }
    if saved { f |= FLAG_SAVED; }
    if can_like { f |= FLAG_CAN_LIKE; }
    if can_save { f |= FLAG_CAN_SAVE; }
    FLAGS.store(f, Ordering::SeqCst);
    wake();
}

struct Layout {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    scale: f32,
    btn_d: f32,
    pad: f32,
    gap: f32,
    has_like: bool,
    has_save: bool,
}

impl Layout {
    fn for_pip(pip: RECT, dpi: u32, flags: u8) -> Option<Self> {
        let has_like = flags & FLAG_CAN_LIKE != 0;
        let has_save = flags & FLAG_CAN_SAVE != 0;
        // Always include the quick Download button whenever PiP is open.
        let count = (has_like as i32) + (has_save as i32) + 1;
        let scale = (dpi.max(96) as f32) / 96.0;
        let btn_d = (34.0 * scale).round();
        let gap = (8.0 * scale).round();
        let pad = (4.0 * scale).round();
        let w = (btn_d + pad * 2.0).round() as i32;
        let h = (btn_d * count as f32 + gap * (count - 1) as f32 + pad * 2.0).round() as i32;

        let margin_r = (10.0 * scale).round() as i32;
        let top_min = pip.top + (44.0 * scale).round() as i32;
        let bot_max = pip.bottom - h - (66.0 * scale).round() as i32;
        let x = pip.right - w - margin_r;
        let y = (pip.top + (50.0 * scale).round() as i32).min(bot_max).max(top_min);
        Some(Self { x, y, w, h, scale, btn_d, pad, gap, has_like, has_save })
    }

    fn slot_center(&self, index: usize) -> (f32, f32) {
        let cx = self.pad + self.btn_d * 0.5;
        let cy = self.pad + self.btn_d * 0.5 + (index as f32) * (self.btn_d + self.gap);
        (cx, cy)
    }

    /// Returns `Some("like")`, `Some("save")`, or `Some("download")` if `(lx, ly)` hits a button.
    fn hit_test(&self, lx: f32, ly: f32) -> Option<&'static str> {
        let r = self.btn_d * 0.5 + 2.0;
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
        None
    }
}

struct OverlayState {
    visible: bool,
    timer_on: bool,
    alpha: f32,
    leave_ticks: u32,
    peek_ticks: u32,
    prev_flags: u8,
    hover: Option<&'static str>,
    pressed: Option<&'static str>,
    last_key: (i32, i32, i32, i32, u8, u8, u8, u8),
    layout: Option<Layout>,
}

static STATE: std::sync::Mutex<OverlayState> = std::sync::Mutex::new(OverlayState {
    visible: false,
    timer_on: false,
    alpha: 0.0,
    leave_ticks: 0,
    peek_ticks: 0,
    prev_flags: 0,
    hover: None,
    pressed: None,
    last_key: (0, 0, 0, 0, 0, 0, 0, 0),
    layout: None,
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
            if let Ok(mut st) = STATE.lock() {
                st.pressed = st.layout.as_ref().and_then(|l| l.hit_test(lx, ly));
            }
            tick(hwnd, true);
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let lx = (lparam.0 & 0xFFFF) as i16 as f32;
            let ly = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
            let action = if let Ok(mut st) = STATE.lock() {
                let hit = st.layout.as_ref().and_then(|l| l.hit_test(lx, ly));
                let act = if hit.is_some() && hit == st.pressed { hit } else { None };
                st.pressed = None;
                act
            } else {
                None
            };
            if let Some(kind) = action {
                if let Some(cb) = ON_ACTION.get() {
                    cb(kind);
                }
            }
            tick(hwnd, true);
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            let delta = ((wparam.0 >> 16) as u16) as i16;
            if let Some(cb) = ON_ACTION.get() {
                cb(if delta > 0 { "vol_up" } else { "vol_down" });
            }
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
    LAST_POS.store(u64::MAX, Ordering::Relaxed);
    if kill_timer && st.timer_on {
        unsafe { let _ = KillTimer(Some(hwnd), TIMER_ID); }
        st.timer_on = false;
    }
    st.alpha = 0.0;
    st.leave_ticks = 0;
    st.peek_ticks = 0;
    if kill_timer {
        st.prev_flags = 0;
    }
    st.hover = None;
    st.pressed = None;
    st.layout = None;
}

fn tick(hwnd: HWND, force: bool) {
    let flags = FLAGS.load(Ordering::SeqCst);
    let pip_raw = crate::win::pip_hwnd();
    let Ok(mut st) = STATE.lock() else { return };

    if flags & FLAG_OPEN == 0 {
        hide(hwnd, &mut st, true);
        return;
    }
    if !st.timer_on {
        unsafe { SetTimer(Some(hwnd), TIMER_ID, 16, None); }
        st.timer_on = true;
    }
    if pip_raw == 0 {
        hide(hwnd, &mut st, false);
        return;
    }
    let pip_hwnd = HWND(pip_raw as _);
    unsafe {
        if !IsWindow(Some(pip_hwnd)).as_bool() || !IsWindowVisible(pip_hwnd).as_bool() || IsIconic(pip_hwnd).as_bool() {
            hide(hwnd, &mut st, false);
            return;
        }
    }
    let mut pip_rect = RECT::default();
    if unsafe { GetWindowRect(pip_hwnd, &mut pip_rect) }.is_err() {
        hide(hwnd, &mut st, false);
        return;
    }
    if pip_rect.right - pip_rect.left < 120 || pip_rect.bottom - pip_rect.top < 120 {
        hide(hwnd, &mut st, false);
        return;
    }
    let dpi = unsafe { GetDpiForWindow(pip_hwnd) };
    let Some(layout) = Layout::for_pip(pip_rect, dpi, flags) else {
        hide(hwnd, &mut st, false);
        return;
    };

    // Peek briefly when PiP first opens or when liked/saved flips so the user
    // immediately sees the buttons and state feedback even without hovering.
    let changed = flags ^ st.prev_flags;
    if changed & (FLAG_OPEN | FLAG_LIKED | FLAG_SAVED) != 0 {
        st.peek_ticks = 90; // ~1.5 s at 16 ms/tick
    }
    st.prev_flags = flags;

    let mut pt = POINT::default();
    let _ = unsafe { GetCursorPos(&mut pt) };
    let in_pip = pt.x >= pip_rect.left && pt.x <= pip_rect.right && pt.y >= pip_rect.top && pt.y <= pip_rect.bottom;
    let in_overlay = pt.x >= layout.x && pt.x <= layout.x + layout.w && pt.y >= layout.y && pt.y <= layout.y + layout.h;

    if in_pip || in_overlay || st.peek_ticks > 0 {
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

    st.hover = if in_overlay {
        layout.hit_test((pt.x - layout.x) as f32, (pt.y - layout.y) as f32)
    } else {
        None
    };

    let alpha_u8 = (st.alpha * 255.0).round() as u8;
    if alpha_u8 == 0 {
        if st.visible {
            unsafe { let _ = ShowWindow(hwnd, SW_HIDE); }
            st.visible = false;
        }
        VISIBLE.store(false, Ordering::Relaxed);
        LAST_POS.store(u64::MAX, Ordering::Relaxed);
        st.layout = Some(layout);
        return;
    }

    let hover_id = match st.hover { Some("like") => 1, Some("save") => 2, Some("download") => 3, _ => 0 };
    let press_id = match st.pressed { Some("like") => 1, Some("save") => 2, Some("download") => 3, _ => 0 };
    let key = (layout.x, layout.y, layout.w, layout.h, flags, alpha_u8, hover_id, press_id);
    let visual_changed = !st.visible
        || key.2 != st.last_key.2
        || key.3 != st.last_key.3
        || key.4 != st.last_key.4
        || key.5 != st.last_key.5
        || key.6 != st.last_key.6
        || key.7 != st.last_key.7;
    let pos_changed = key.0 != st.last_key.0 || key.1 != st.last_key.1;

    if force || visual_changed {
        let pixels = render(&layout, flags, st.hover, st.pressed);
        push_layered(hwnd, layout.x, layout.y, layout.w, layout.h, alpha_u8, &pixels);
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
}

fn push_layered(hwnd: HWND, x: i32, y: i32, w: i32, h: i32, alpha: u8, pixels: &[u32]) {
    unsafe {
        let hdc = CreateCompatibleDC(None);
        if hdc.is_invalid() {
            return;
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
            return;
        };
        if !bits.is_null() {
            std::ptr::copy_nonoverlapping(pixels.as_ptr(), bits as *mut u32, pixels.len());
        }
        let old = SelectObject(hdc, hbmp.into());
        let dst = POINT { x, y };
        let size = SIZE { cx: w, cy: h };
        let src = POINT { x: 0, y: 0 };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: alpha,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        let _ = UpdateLayeredWindow(hwnd, None, Some(&dst), Some(&size), Some(hdc), Some(&src), Default::default(), Some(&blend), ULW_ALPHA);
        SelectObject(hdc, old);
        let _ = DeleteObject(hbmp.into());
        let _ = DeleteDC(hdc);
    }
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

fn render(layout: &Layout, flags: u8, hover: Option<&'static str>, pressed: Option<&'static str>) -> Vec<u32> {
    let w = layout.w as usize;
    let h = layout.h as usize;
    let mut buf = vec![0u32; w * h];
    let radius = layout.btn_d * 0.5;
    let stroke = (1.75 * layout.scale).max(1.4);

    let mut buttons: Vec<(&'static str, f32, f32, bool)> = Vec::with_capacity(3);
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

    for py_i in 0..h {
        let py = py_i as f32 + 0.5;
        for px_i in 0..w {
            let px = px_i as f32 + 0.5;
            let mut col = [0.0f32; 4];

            for &(kind, cx, cy, active) in &buttons {
                let dist = (px - cx).hypot(py - cy);
                if dist > radius + 1.5 {
                    continue;
                }
                let is_pressed = pressed == Some(kind);
                let is_hover = hover == Some(kind);

                // Translucent dark circle background.
                let bg_cov = (radius - 0.5 - dist).clamp(0.0, 1.0);
                if bg_cov > 0.0 {
                    let bg = if is_pressed {
                        [0.24, 0.24, 0.29, 0.92 * bg_cov]
                    } else if is_hover {
                        [0.18, 0.18, 0.22, 0.88 * bg_cov]
                    } else {
                        [0.08, 0.08, 0.10, 0.72 * bg_cov]
                    };
                    col = blend_over(col, bg);
                }

                // Subtle 1px rim for legibility over dark videos.
                let rim = (1.0 - (dist - (radius - 1.0)).abs()).clamp(0.0, 1.0);
                if rim > 0.0 {
                    let rim_a = if is_hover { 0.30 } else { 0.18 };
                    col = blend_over(col, [1.0, 1.0, 1.0, rim * rim_a]);
                }

                // Icon glyph.
                let (icon_cov, icon_rgb) = if kind == "like" {
                    let s = layout.btn_d * 0.45;
                    let hx = (px - cx) / s;
                    let hy = (cy + s * 0.46 - py) / s;
                    let sd = sd_heart(hx, hy) * s;
                    if active {
                        ((-sd + 0.5).clamp(0.0, 1.0), [1.0, 0.19, 0.25]) // #ff3040
                    } else {
                        ((stroke * 0.5 - sd.abs() + 0.5).clamp(0.0, 1.0), [1.0, 1.0, 1.0])
                    }
                } else if kind == "save" {
                    let hw = layout.btn_d * 0.175;
                    let hh = layout.btn_d * 0.235;
                    let r_top = 1.8 * layout.scale;
                    let sd = sd_bookmark(px - cx, py - cy, hw, hh, r_top);
                    if active {
                        ((-sd + 0.5).clamp(0.0, 1.0), [0.96, 0.77, 0.09]) // #f5c518
                    } else {
                        ((stroke * 0.5 - sd.abs() + 0.5).clamp(0.0, 1.0), [1.0, 1.0, 1.0])
                    }
                } else {
                    // Download arrow + tray bar.
                    let s = layout.btn_d * 0.22;
                    let dx = px - cx;
                    let dy = py - cy;
                    let d1 = sd_seg(dx, dy, 0.0, -s, 0.0, s * 0.55);
                    let d2 = sd_seg(dx, dy, -s * 0.65, -s * 0.05, 0.0, s * 0.6);
                    let d3 = sd_seg(dx, dy, s * 0.65, -s * 0.05, 0.0, s * 0.6);
                    let d4 = sd_seg(dx, dy, -s * 0.85, s * 1.05, s * 0.85, s * 1.05);
                    let d = d1.min(d2).min(d3).min(d4);
                    ((stroke * 0.55 - d + 0.5).clamp(0.0, 1.0), [1.0, 1.0, 1.0])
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
    fn layout_and_hit_test() {
        let pip = RECT { left: 1000, top: 200, right: 1360, bottom: 840 };
        let flags = FLAG_OPEN | FLAG_CAN_LIKE | FLAG_CAN_SAVE;
        let l = Layout::for_pip(pip, 144, flags).expect("layout");
        assert!(l.x > pip.left && l.x + l.w < pip.right);
        assert!(l.y > pip.top + 40 && l.y + l.h < pip.bottom - 60);
        let (lx, ly) = l.slot_center(0);
        assert_eq!(l.hit_test(lx, ly), Some("like"));
        let (sx, sy) = l.slot_center(1);
        assert_eq!(l.hit_test(sx, sy), Some("save"));
        assert_eq!(l.hit_test(0.0, 0.0), None);
    }

    #[test]
    fn render_active_and_inactive() {
        let pip = RECT { left: 0, top: 0, right: 360, bottom: 640 };
        let l = Layout::for_pip(pip, 96, FLAG_OPEN | FLAG_CAN_LIKE | FLAG_CAN_SAVE).unwrap();
        let off = render(&l, FLAG_OPEN | FLAG_CAN_LIKE | FLAG_CAN_SAVE, None, None);
        let on = render(&l, FLAG_OPEN | FLAG_CAN_LIKE | FLAG_CAN_SAVE | FLAG_LIKED | FLAG_SAVED, Some("like"), None);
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

