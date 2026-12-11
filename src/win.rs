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
    let _ = std::process::Command::new("explorer.exe").raw_arg(format!("/select,\"{file}\"")).spawn();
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
/// area, as it opened or as the user last resized it), the screen corner it is
/// pinned to, and whether the user is moving or resizing it now.
struct PipSize {
    hwnd: isize,
    area: f64,
    right: bool,
    bottom: bool,
    corner: (i32, i32),
    /// The window's shape (width / height) when last placed or pinned.
    aspect: f64,
    sizing: bool,
    /// When the window was first seen (event time, ms): while it opens the
    /// browser sizes it in several steps, and the last of them is what's kept.
    since: u32,
}
static PIP: std::sync::Mutex<PipSize> =
    std::sync::Mutex::new(PipSize { hwnd: 0, area: 0.0, right: false, bottom: false, corner: (0, 0), aspect: 0.0, sizing: false, since: 0 });
/// When the page last sent a frame's shape (ms since the app started): while
/// the shape animates, the window is placed from those frames.
static PIP_SHAPE_AT: AtomicU64 = AtomicU64::new(0);
fn app_ms() -> u64 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    START.get_or_init(std::time::Instant::now).elapsed().as_millis() as u64 + 1
}

/// Where the window goes for a video of this shape: the user's area (never
/// narrower than the browser allows), pinned to its corner.
fn pip_target(p: &PipSize, hwnd: HWND, aspect: f64) -> (i32, i32, i32, i32) {
    let dpi = unsafe { windows::Win32::UI::HiDpi::GetDpiForWindow(hwnd) }.max(96) as f64;
    let min_w = (240.0 * dpi / 96.0).ceil();
    let tw = (p.area * aspect).sqrt().max(min_w);
    let th = tw / aspect;
    let (tw, th) = (tw.round() as i32, th.round() as i32);
    let x = if p.right { p.corner.0 - tw } else { p.corner.0 };
    let y = if p.bottom { p.corner.1 - th } else { p.corner.1 };
    (x, y, tw, th)
}

fn pip_place(hwnd: HWND, (x, y, w, h): (i32, i32, i32, i32)) {
    use windows::Win32::UI::WindowsAndMessaging::{
        SetWindowPos, SWP_ASYNCWINDOWPOS, SWP_NOACTIVATE, SWP_NOOWNERZORDER, SWP_NOZORDER,
    };
    let flags = SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_ASYNCWINDOWPOS;
    let _ = unsafe { SetWindowPos(hwnd, None, x, y, w, h, flags) };
}

/// The picture-in-picture mirror is about to show a frame of this size while it
/// changes shape. The window takes that shape first, at the user's size, so when
/// the browser gets the frame the window already fits it and stays put: the
/// window and the picture move together, without jumps or wobble.
pub fn pip_shape(w: f64, h: f64) {
    if w <= 0.0 || h <= 0.0 {
        return;
    }
    let Ok(mut p) = PIP.lock() else { return };
    if p.hwnd == 0 || p.sizing {
        return;
    }
    let hwnd = HWND(p.hwnd as _);
    let target = pip_target(&p, hwnd, w / h);
    p.aspect = target.2 as f64 / target.3 as f64;
    drop(p);
    PIP_SHAPE_AT.store(app_ms(), Ordering::SeqCst);
    pip_place(hwnd, target);
}

/// When the video's shape changes, the browser keeps the window's height and
/// stretches its width (with a minimum width), so going portrait → landscape →
/// portrait makes the window bigger each time and moves it. Instead the window
/// keeps the area the user gave it, takes the new shape, and stays pinned to
/// its corner of the screen.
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
            p.aspect = w as f64 / h as f64;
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
            return;
        }
        if event == EVENT_SYSTEM_MOVESIZESTART {
            p.sizing = true;
            return;
        }
        if event == EVENT_SYSTEM_MOVESIZEEND {
            p.sizing = false;
            pin(&mut p);
            return;
        }
        // The user is dragging or resizing it (a mouse button is down; the
        // browser doesn't always report its own resizing as a move/size loop):
        // whatever they make it is the new size and place.
        let mouse_down = {
            use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};
            GetAsyncKeyState(VK_LBUTTON.0 as i32) as u16 & 0x8000 != 0
        };
        if mouse_down || p.sizing || time.wrapping_sub(p.since) < 250 {
            if !p.sizing {
                pin(&mut p);
            }
            return;
        }
        // While the shape animates, the page's frames place the window.
        if app_ms().saturating_sub(PIP_SHAPE_AT.load(Ordering::SeqCst)) < 150 {
            return;
        }
        // Only a new video shape is the browser's doing; anything else (the user
        // moving it, the system) is left alone and becomes the size to keep.
        let aspect = w as f64 / h as f64;
        if p.aspect > 0.0 && (aspect / p.aspect - 1.0).abs() < 0.01 {
            pin(&mut p);
            return;
        }
        p.aspect = aspect;
        let target = pip_target(&p, hwnd, aspect);
        drop(p);
        let (x, y, tw, th) = target;
        if (tw - w).abs() <= 2 && (th - h).abs() <= 2 && (x - r.left).abs() <= 2 && (y - r.top).abs() <= 2 {
            return;
        }
        pip_place(hwnd, target);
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

