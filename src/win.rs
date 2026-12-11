//! Windows and WebView2 calls wry doesn't wrap: request blocking, element
//! full screen, sleeping hidden views, and a few shell dialogs.
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;

use webview2_com::Microsoft::Web::WebView2::Win32::*;
use webview2_com::{
    CallDevToolsProtocolMethodCompletedHandler, ContainsFullScreenElementChangedEventHandler,
    TrySuspendCompletedHandler, WebResourceRequestedEventHandler,
};
use windows::core::{HSTRING, PWSTR};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_INPROC_SERVER};
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::UI::Shell::{
    FileOpenDialog, IFileOpenDialog, ShellExecuteW, FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS, SIGDN_FILESYSPATH,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, MessageBoxW, IDOK, MB_ICONWARNING, MB_OKCANCEL, SW_SHOWNORMAL,
};

fn take_pwstr(p: PWSTR) -> String {
    if p.is_null() {
        return String::new();
    }
    let s = unsafe { p.to_string() }.unwrap_or_default();
    unsafe { CoTaskMemFree(Some(p.0 as _)) };
    s
}

/// Cancel ad and tracker requests. Only URLs matching the filters reach the
/// handler, so normal traffic is untouched.
pub fn install_blocker(
    core: &ICoreWebView2,
    env: ICoreWebView2Environment,
    enabled: Arc<AtomicBool>,
    counter: Arc<AtomicU64>,
) -> windows::core::Result<()> {
    unsafe {
        for f in crate::platforms::block_filters() {
            let f = HSTRING::from(f);
            match windows::core::Interface::cast::<ICoreWebView2_22>(core) {
                Ok(c22) => c22.AddWebResourceRequestedFilterWithRequestSourceKinds(
                    &f,
                    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
                    COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_ALL,
                )?,
                Err(_) => core.AddWebResourceRequestedFilter(&f, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL)?,
            }
        }
        let mut token = Default::default();
        core.add_WebResourceRequested(
            &WebResourceRequestedEventHandler::create(Box::new(move |_, args| {
                let Some(args) = args else { return Ok(()) };
                if !enabled.load(Ordering::Relaxed) {
                    return Ok(());
                }
                let mut uri = PWSTR::null();
                args.Request()?.Uri(&mut uri)?;
                let uri = take_pwstr(uri);
                if crate::platforms::should_block(&uri) {
                    let resp = env.CreateWebResourceResponse(None, 403, &HSTRING::from("Blocked"), &HSTRING::new())?;
                    args.SetResponse(&resp)?;
                    counter.fetch_add(1, Ordering::Relaxed);
                }
                Ok(())
            })),
            &mut token,
        )?;
    }
    Ok(())
}

pub fn on_fullscreen_element(core: &ICoreWebView2, cb: impl Fn(bool) + 'static) -> windows::core::Result<()> {
    unsafe {
        let mut token = Default::default();
        core.add_ContainsFullScreenElementChanged(
            &ContainsFullScreenElementChangedEventHandler::create(Box::new(move |sender, _| {
                if let Some(s) = sender {
                    let mut b = Default::default();
                    s.ContainsFullScreenElement(&mut b)?;
                    cb(b.as_bool());
                }
                Ok(())
            })),
            &mut token,
        )
    }
}

/// Freeze a hidden view: no timers, no rendering, memory can be trimmed.
pub fn suspend(core: &ICoreWebView2) {
    if let Ok(c3) = windows::core::Interface::cast::<ICoreWebView2_3>(core) {
        let _ = unsafe { c3.TrySuspend(&TrySuspendCompletedHandler::create(Box::new(|_, _| Ok(())))) };
    }
}

pub fn resume(core: &ICoreWebView2) {
    if let Ok(c3) = windows::core::Interface::cast::<ICoreWebView2_3>(core) {
        let _ = unsafe { c3.Resume() };
    }
}

/// Run script as if the user had clicked (needed for picture in picture).
pub fn eval_with_gesture(core: &ICoreWebView2, expr: &str) {
    let params = serde_json::json!({ "expression": expr, "userGesture": true, "awaitPromise": true }).to_string();
    unsafe {
        let _ = core.CallDevToolsProtocolMethod(
            &HSTRING::from("Runtime.evaluate"),
            &HSTRING::from(params),
            &CallDevToolsProtocolMethodCompletedHandler::create(Box::new(|_, _| Ok(()))),
        );
    }
}

pub fn open_external(target: &str) {
    unsafe {
        ShellExecuteW(None, &HSTRING::from("open"), &HSTRING::from(target), None, None, SW_SHOWNORMAL);
    }
}

pub fn show_in_folder(file: &str) {
    use std::os::windows::process::CommandExt;
    let safe = file.replace('"', "");
    let _ = std::process::Command::new("explorer.exe").raw_arg(format!("/select,\"{safe}\"")).spawn();
}

pub fn pick_folder(owner: isize, start: &str) -> Option<String> {
    unsafe {
        let dlg: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        let opts = dlg.GetOptions().ok()?;
        dlg.SetOptions(opts | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM).ok()?;
        if !start.is_empty() {
            if let Ok(item) = windows::Win32::UI::Shell::SHCreateItemFromParsingName::<_, _, windows::Win32::UI::Shell::IShellItem>(
                &HSTRING::from(start),
                None,
            ) {
                let _ = dlg.SetFolder(&item);
            }
        }
        dlg.Show(Some(HWND(owner as _))).ok()?;
        let item = dlg.GetResult().ok()?;
        Some(take_pwstr(item.GetDisplayName(SIGDN_FILESYSPATH).ok()?))
    }
}

/// A yes/no question (no warning sign).
pub fn ask(owner: isize, title: &str, text: &str) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{IDYES, MB_ICONQUESTION, MB_YESNO};
    unsafe { MessageBoxW(Some(HWND(owner as _)), &HSTRING::from(text), &HSTRING::from(title), MB_YESNO | MB_ICONQUESTION) == IDYES }
}

pub fn confirm(owner: isize, title: &str, text: &str) -> bool {
    unsafe {
        MessageBoxW(Some(HWND(owner as _)), &HSTRING::from(text), &HSTRING::from(title), MB_OKCANCEL | MB_ICONWARNING) == IDOK
    }
}

pub fn is_foreground(hwnd: isize) -> bool {
    unsafe { GetForegroundWindow().0 as isize == hwnd }
}

pub fn today() -> String {
    let t = unsafe { GetLocalTime() };
    format!("{:04}-{:02}-{:02}", t.wYear, t.wMonth, t.wDay)
}

/// Returns the last 7 local dates `(YYYY-MM-DD, short_weekday)` ending with today.
pub fn last_7_days() -> Vec<(String, String)> {
    const NAMES: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
    let t = unsafe { GetLocalTime() };
    let (mut y, mut m, mut d) = (t.wYear as i32, t.wMonth as i32, t.wDay as i32);
    let mut dow = t.wDayOfWeek as i32; // 0 = Sun
    let mut out = Vec::with_capacity(7);
    for _ in 0..7 {
        out.push((format!("{y:04}-{m:02}-{d:02}"), NAMES[(dow.rem_euclid(7)) as usize].to_string()));
        d -= 1;
        dow -= 1;
        if d < 1 {
            m -= 1;
            if m < 1 {
                m = 12;
                y -= 1;
            }
            d = match m {
                1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
                4 | 6 | 9 | 11 => 30,
                _ => if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 { 29 } else { 28 },
            };
        }
    }
    out.reverse();
    out
}

// ---- App icon on the browser's own windows ------------------------------------
// Picture in picture opens a window owned by WebView2's browser process, which
// carries the Edge WebView2 icon. Each window that process shows with a title
// gets RotMaxxing's icon (from the exe's resources) instead.
static ICON_BIG: AtomicU64 = AtomicU64::new(0);
static ICON_SMALL: AtomicU64 = AtomicU64::new(0);

pub fn brand_browser_windows(browser_pid: u32) {
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::HINSTANCE;
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::Accessibility::SetWinEventHook;
    use windows::Win32::UI::WindowsAndMessaging::{
        GetSystemMetrics, LoadImageW, EVENT_OBJECT_SHOW, IMAGE_ICON, LR_DEFAULTCOLOR, SM_CXICON, SM_CXSMICON,
        WINEVENT_OUTOFCONTEXT,
    };
    static HOOKED: AtomicBool = AtomicBool::new(false);
    if browser_pid == 0 || HOOKED.swap(true, Ordering::SeqCst) {
        return;
    }
    unsafe {
        let Ok(module) = GetModuleHandleW(None) else { return };
        let load = |metric| {
            let cx = GetSystemMetrics(metric);
            LoadImageW(Some(HINSTANCE(module.0)), PCWSTR(1 as _), IMAGE_ICON, cx, cx, LR_DEFAULTCOLOR)
                .map(|h| h.0 as u64)
                .unwrap_or(0)
        };
        ICON_BIG.store(load(SM_CXICON), Ordering::Relaxed);
        ICON_SMALL.store(load(SM_CXSMICON), Ordering::Relaxed);
        // Out of context: the callback runs on this (the UI) thread's message loop.
        let _ = SetWinEventHook(EVENT_OBJECT_SHOW, EVENT_OBJECT_SHOW, None, Some(on_browser_window_shown), browser_pid, 0, WINEVENT_OUTOFCONTEXT);
        // Picture in picture: keep its size steady when the video's shape changes.
        use windows::Win32::UI::WindowsAndMessaging::{EVENT_OBJECT_LOCATIONCHANGE, EVENT_SYSTEM_MOVESIZEEND, EVENT_SYSTEM_MOVESIZESTART};
        let _ = SetWinEventHook(EVENT_SYSTEM_MOVESIZESTART, EVENT_SYSTEM_MOVESIZEEND, None, Some(on_pip_moved), browser_pid, 0, WINEVENT_OUTOFCONTEXT);
        let _ = SetWinEventHook(EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_LOCATIONCHANGE, None, Some(on_pip_moved), browser_pid, 0, WINEVENT_OUTOFCONTEXT);
    }
}

/// The picture-in-picture window being watched: the size the user wants (its
/// area, as it opened or as the user last resized it) and the screen corner it
/// is pinned to.
struct PipSize {
    hwnd: isize,
    area: f64,
    right: bool,
    bottom: bool,
    corner: (i32, i32),
    sizing: bool,
    /// When the window was first seen (event time, ms): while it opens the
    /// browser sizes it in several steps, and the last of them is what's kept.
    since: u32,
}
static PIP: std::sync::Mutex<PipSize> =
    std::sync::Mutex::new(PipSize { hwnd: 0, area: 0.0, right: false, bottom: false, corner: (0, 0), sizing: false, since: 0 });
/// The page is changing the picture's shape: the browser is resizing the window
/// to follow it, and nothing else may touch the window meanwhile.
static PIP_BUSY: AtomicBool = AtomicBool::new(false);
/// Bumped whenever a fit-back is to stop (a new shape change, the user).
static PIP_FIT: AtomicU64 = AtomicU64::new(0);

fn mouse_down() -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};
    unsafe { GetAsyncKeyState(VK_LBUTTON.0 as i32) as u16 & 0x8000 != 0 }
}

/// The page started changing the picture's shape.
pub fn pip_busy() {
    PIP_BUSY.store(true, Ordering::SeqCst);
    PIP_FIT.fetch_add(1, Ordering::SeqCst);
}

/// The most recently seen picture-in-picture window handle, or 0 if none.
pub fn pip_hwnd() -> isize {
    PIP.lock().map(|p| p.hwnd).unwrap_or(0)
}

/// The page finished changing the picture's shape. The browser kept the
/// window's height while it followed (so it may have grown or shrunk); once
/// everything has stood still for a moment the window is scaled back to the
/// user's size, same shape, pinned to its corner, on a short spring. Only one
/// party resizes the window at a time, so the browser never loses track of it.
pub fn pip_settled() {
    PIP_BUSY.store(false, Ordering::SeqCst);
    let run = PIP_FIT.fetch_add(1, Ordering::SeqCst) + 1;
    std::thread::spawn(move || {
        use windows::Win32::Foundation::RECT;
        use windows::Win32::UI::WindowsAndMessaging::{GetWindowRect, SetWindowPos, SWP_NOACTIVATE, SWP_NOOWNERZORDER, SWP_NOZORDER};
        std::thread::sleep(std::time::Duration::from_millis(150));
        let stop = || PIP_FIT.load(Ordering::SeqCst) != run || PIP_BUSY.load(Ordering::SeqCst) || mouse_down();
        if stop() {
            return;
        }
        let Ok(p) = PIP.lock() else { return };
        if p.hwnd == 0 || p.sizing || p.area <= 0.0 {
            return;
        }
        let hwnd = HWND(p.hwnd as _);
        let mut r = RECT::default();
        if unsafe { GetWindowRect(hwnd, &mut r) }.is_err() {
            return;
        }
        let (w, h) = ((r.right - r.left) as f64, (r.bottom - r.top) as f64);
        if w < 100.0 || h < 100.0 {
            return;
        }
        // Same shape, the user's area (never narrower than the browser allows).
        let dpi = unsafe { windows::Win32::UI::HiDpi::GetDpiForWindow(hwnd) }.max(96) as f64;
        let min_w = (240.0 * dpi / 96.0).ceil();
        let k = ((p.area / (w * h)).sqrt()).max(min_w / w);
        let (right, bottom, corner) = (p.right, p.bottom, p.corner);
        drop(p);
        let from = (r.left as f64, r.top as f64, w, h);
        let (tw, th) = (w * k, h * k);
        let to = (if right { corner.0 as f64 - tw } else { corner.0 as f64 }, if bottom { corner.1 as f64 - th } else { corner.1 as f64 }, tw, th);
        if (k - 1.0).abs() < 0.04 && (to.0 - from.0).abs() < 4.0 && (to.1 - from.1).abs() < 4.0 {
            return;
        }
        let omega = 2.0 * std::f64::consts::PI / 0.3;
        let start = std::time::Instant::now();
        // Sync each spring step to DWM VSync (60/120/144 Hz) instead of Windows'
        // 15.6 ms default sleep timer, eliminating resize stutter.
        #[link(name = "dwmapi")]
        unsafe extern "system" {
            fn DwmFlush() -> i32;
        }
        loop {
            if stop() {
                return;
            }
            let t = start.elapsed().as_secs_f64();
            let e = if t >= 0.4 { 1.0 } else { 1.0 - (1.0 + omega * t) * (-omega * t).exp() };
            let lerp = |a: f64, b: f64| a + (b - a) * e;
            let (x, y, cw, ch) = (lerp(from.0, to.0), lerp(from.1, to.1), lerp(from.2, to.2), lerp(from.3, to.3));
            let _ = unsafe {
                SetWindowPos(hwnd, None, x.round() as i32, y.round() as i32, cw.round() as i32, ch.round() as i32,
                    SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOOWNERZORDER)
            };
            if e >= 1.0 {
                return;
            }
            if unsafe { DwmFlush() } != 0 {
                std::thread::sleep(std::time::Duration::from_millis(8));
            }
        }
    });
}

/// Keeps track of the size and place the user gives the picture-in-picture
/// window. It never resizes the window itself (see `pip_settled`).
unsafe extern "system" fn on_pip_moved(
    _hook: windows::Win32::UI::Accessibility::HWINEVENTHOOK,
    event: u32,
    hwnd: HWND,
    id_object: i32,
    _id_child: i32,
    _thread: u32,
    time: u32,
) {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST};
    use windows::Win32::UI::WindowsAndMessaging::{
        GetAncestor, GetWindowLongW, GetWindowRect, GetWindowTextLengthW, IsWindowVisible, EVENT_SYSTEM_MOVESIZEEND,
        EVENT_SYSTEM_MOVESIZESTART, GA_ROOT, GWL_EXSTYLE, OBJID_WINDOW, WS_EX_TOPMOST,
    };
    unsafe {
        if id_object != OBJID_WINDOW.0 || hwnd.is_invalid() || GetAncestor(hwnd, GA_ROOT) != hwnd || GetWindowTextLengthW(hwnd) == 0 {
            return;
        }
        // Picture in picture is the browser's only always-on-top window.
        if !IsWindowVisible(hwnd).as_bool() || GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 == 0 {
            return;
        }
        let mut r = RECT::default();
        if GetWindowRect(hwnd, &mut r).is_err() {
            return;
        }
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        if w < 100 || h < 100 {
            return;
        }
        // Pin to the corner of the screen the window is nearest.
        let pin = |p: &mut PipSize| {
            let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
            let work = if GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut mi).as_bool() { mi.rcWork } else { r };
            p.area = (w * h) as f64;
            p.right = (r.left + r.right) / 2 > (work.left + work.right) / 2;
            p.bottom = (r.top + r.bottom) / 2 > (work.top + work.bottom) / 2;
            p.corner = (if p.right { r.right } else { r.left }, if p.bottom { r.bottom } else { r.top });
        };
        let Ok(mut p) = PIP.lock() else { return };
        if p.hwnd != hwnd.0 as isize {
            p.hwnd = hwnd.0 as isize;
            p.sizing = false;
            p.since = time;
            pin(&mut p);
            drop(p);
            crate::pip_overlay::wake();
            return;
        }
        if event == EVENT_SYSTEM_MOVESIZESTART {
            p.sizing = true;
            PIP_FIT.fetch_add(1, Ordering::SeqCst);
            return;
        }
        if event == EVENT_SYSTEM_MOVESIZEEND {
            p.sizing = false;
            pin(&mut p);
            return;
        }
        // The user dragging or resizing it (a mouse button is down; the browser
        // doesn't always report its own resizing as a move/size loop), or the
        // window just opening: that's the size and place to keep.
        if mouse_down() || p.sizing || time.wrapping_sub(p.since) < 250 {
            PIP_FIT.fetch_add(1, Ordering::SeqCst);
            if !p.sizing {
                pin(&mut p);
            }
        }
    }
}

unsafe extern "system" fn on_browser_window_shown(
    _hook: windows::Win32::UI::Accessibility::HWINEVENTHOOK,
    _event: u32,
    hwnd: HWND,
    id_object: i32,
    _id_child: i32,
    _thread: u32,
    _time: u32,
) {
    use windows::Win32::Foundation::{LPARAM, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{
        GetAncestor, GetWindowTextLengthW, SendMessageW, GA_ROOT, ICON_BIG as BIG, ICON_SMALL as SMALL, OBJID_WINDOW, WM_SETICON,
    };
    unsafe {
        if id_object != OBJID_WINDOW.0 || hwnd.is_invalid() || GetAncestor(hwnd, GA_ROOT) != hwnd || GetWindowTextLengthW(hwnd) == 0 {
            return;
        }
        for (kind, icon) in [(BIG, &ICON_BIG), (SMALL, &ICON_SMALL)] {
            let h = icon.load(Ordering::Relaxed);
            if h != 0 {
                SendMessageW(hwnd, WM_SETICON, Some(WPARAM(kind as usize)), Some(LPARAM(h as isize)));
            }
        }
        // Same taskbar button as the main window.
        set_window_app_id(hwnd);
        // Picture in picture: remember the size it opens at.
        on_pip_moved(_hook, _event, hwnd, id_object, _id_child, _thread, _time);
    }
}

/// The app's ID for the taskbar: the main window, the browser's own windows
/// (picture in picture) and the installer's shortcuts all carry it, so Windows
/// shows them as one app with one taskbar button.
pub const APP_ID: &str = "RotMaxxing.App";

/// Called first thing in main, before any window exists.
pub fn set_process_app_id() {
    unsafe {
        let _ = windows::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID(&HSTRING::from(APP_ID));
    }
}

pub fn set_window_app_id(hwnd: HWND) {
    use windows::Win32::Storage::EnhancedStorage::PKEY_AppUserModel_ID;
    use windows::Win32::UI::Shell::PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow};
    use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
    unsafe {
        if let Ok(store) = SHGetPropertyStoreForWindow::<IPropertyStore>(hwnd) {
            let _ = store.SetValue(&PKEY_AppUserModel_ID, &PROPVARIANT::from(APP_ID));
            let _ = store.Commit();
        }
    }
}

