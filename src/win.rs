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

/// Cancel ad/tracker requests and, when RAM Saver is enabled, block web fonts
/// and ping/report beacons at the WebView2 layer. Only URLs/contexts matching
/// registered filters cross into Rust, so normal traffic is untouched.
pub fn install_blocker(
    core: &ICoreWebView2,
    env: ICoreWebView2Environment,
    enabled: Arc<AtomicBool>,
    ram_saver: Arc<AtomicBool>,
    counter: Arc<AtomicU64>,
) -> windows::core::Result<()> {
    unsafe {
        let c22 = windows::core::Interface::cast::<ICoreWebView2_22>(core).ok();
        for f in crate::platforms::block_filters() {
            let f = HSTRING::from(f);
            if let Some(ref c) = c22 {
                c.AddWebResourceRequestedFilterWithRequestSourceKinds(
                    &f,
                    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
                    COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_ALL,
                )?;
            } else {
                core.AddWebResourceRequestedFilter(&f, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL)?;
            }
        }
        // Lightweight context-only filters for RAM Saver (web fonts & background beacons).
        let star = HSTRING::from("*");
        for ctx in [
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FONT,
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_PING,
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_CSP_VIOLATION_REPORT,
        ] {
            if let Some(ref c) = c22 {
                let _ = c.AddWebResourceRequestedFilterWithRequestSourceKinds(
                    &star,
                    ctx,
                    COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_ALL,
                );
            } else {
                let _ = core.AddWebResourceRequestedFilter(&star, ctx);
            }
        }
        let mut token = Default::default();
        core.add_WebResourceRequested(
            &WebResourceRequestedEventHandler::create(Box::new(move |_, args| {
                let Some(args) = args else { return Ok(()) };
                let mut ctx = COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL;
                let _ = args.ResourceContext(&mut ctx);
                let is_ram_saver_ctx = ctx == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FONT
                    || ctx == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_PING
                    || ctx == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_CSP_VIOLATION_REPORT;
                if is_ram_saver_ctx && ram_saver.load(Ordering::Relaxed) {
                    let resp = env.CreateWebResourceResponse(None, 403, &HSTRING::from("Blocked"), &HSTRING::new())?;
                    args.SetResponse(&resp)?;
                    return Ok(());
                }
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

/// Pick a file to open or save (JSON backup/restore).
pub fn pick_json_file(owner: isize, save: bool) -> Option<String> {
    use windows::Win32::UI::Shell::{FileSaveDialog, IFileSaveDialog, FOS_OVERWRITEPROMPT};
    use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
    unsafe {
        let name = HSTRING::from("JSON files");
        let spec = HSTRING::from("*.json");
        let filters = [COMDLG_FILTERSPEC { pszName: windows::core::PCWSTR(name.as_ptr()), pszSpec: windows::core::PCWSTR(spec.as_ptr()) }];
        if save {
            let dlg: IFileSaveDialog = CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER).ok()?;
            let _ = dlg.SetFileTypes(&filters);
            let _ = dlg.SetDefaultExtension(&HSTRING::from("json"));
            let _ = dlg.SetFileName(&HSTRING::from("rotmaxxing-backup.json"));
            let opts = dlg.GetOptions().ok()?;
            let _ = dlg.SetOptions(opts | FOS_FORCEFILESYSTEM | FOS_OVERWRITEPROMPT);
            dlg.Show(Some(HWND(owner as _))).ok()?;
            let item = dlg.GetResult().ok()?;
            Some(take_pwstr(item.GetDisplayName(SIGDN_FILESYSPATH).ok()?))
        } else {
            let dlg: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
            let _ = dlg.SetFileTypes(&filters);
            let opts = dlg.GetOptions().ok()?;
            let _ = dlg.SetOptions(opts | FOS_FORCEFILESYSTEM);
            dlg.Show(Some(HWND(owner as _))).ok()?;
            let item = dlg.GetResult().ok()?;
            Some(take_pwstr(item.GetDisplayName(SIGDN_FILESYSPATH).ok()?))
        }
    }
}

/// Force Windows 10/11 dark titlebar regardless of system light/dark mode.
pub fn set_dark_titlebar(hwnd: isize) {
    #[link(name = "dwmapi")]
    unsafe extern "system" {
        fn DwmSetWindowAttribute(hwnd: HWND, attr: u32, val: *const std::ffi::c_void, cb: u32) -> i32;
    }
    let on: i32 = 1;
    unsafe {
        // 20 = DWMWA_USE_IMMERSIVE_DARK_MODE (Win10 2004+ / Win11); fall back to 19 on older Win10.
        if DwmSetWindowAttribute(HWND(hwnd as _), 20, &on as *const i32 as *const _, 4) != 0 {
            let _ = DwmSetWindowAttribute(HWND(hwnd as _), 19, &on as *const i32 as *const _, 4);
        }
    }
}

/// True if the given screen rectangle intersects at least one connected monitor.
pub fn rect_on_any_monitor(x: i32, y: i32, w: i32, h: i32) -> bool {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::Graphics::Gdi::{MonitorFromRect, MONITOR_DEFAULTTONULL};
    let r = RECT { left: x, top: y, right: x + w.max(1), bottom: y + h.max(1) };
    unsafe { !MonitorFromRect(&r, MONITOR_DEFAULTTONULL).is_invalid() }
}

/// Ensure only one instance per profile runs. Returns `Some(handle)` if this
/// is the first instance, or `None` after focusing the existing window.
pub fn acquire_single_instance(profile: &str) -> Option<isize> {
    use windows::core::w;
    use windows::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS, LPARAM, WPARAM};
    use windows::Win32::System::Threading::CreateMutexW;
    use windows::Win32::UI::WindowsAndMessaging::{
        FindWindowW, PostMessageW, SetForegroundWindow, ShowWindow, SW_RESTORE,
    };
    let name = HSTRING::from(format!("Local\\RotMaxxing.SingleInstance.{profile}"));
    unsafe {
        let Ok(h) = CreateMutexW(None, false, &name) else { return Some(0) };
        if GetLastError() == ERROR_ALREADY_EXISTS {
            let helper_title = HSTRING::from(format!("RotMaxxingHelper_{profile}"));
            if let Ok(helper) = FindWindowW(w!("RotMaxxingHelperWnd"), &helper_title)
                && !helper.is_invalid()
            {
                let _ = PostMessageW(Some(helper), WM_RESTORE_INSTANCE, WPARAM(0), LPARAM(0));
            } else if let Ok(existing) = FindWindowW(None, &HSTRING::from("RotMaxxing"))
                && !existing.is_invalid()
            {
                let _ = ShowWindow(existing, SW_RESTORE);
                let _ = SetForegroundWindow(existing);
            }
            let _ = windows::Win32::Foundation::CloseHandle(h);
            return None;
        }
        Some(h.0 as isize)
    }
}

/// True when running on laptop battery (AC power offline).
pub fn on_battery() -> bool {
    use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    let mut s = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut s).is_ok() && s.ACLineStatus == 0 }
}

/// Local wall-clock time as minutes since midnight (0..1440).
pub fn local_minutes() -> u16 {
    let t = unsafe { GetLocalTime() };
    t.wHour * 60 + t.wMinute
}

/// Monotonic clipboard change counter (zero allocation).
pub fn clipboard_seq() -> u32 {
    unsafe { windows::Win32::System::DataExchange::GetClipboardSequenceNumber() }
}

/// Show or hide the window in the system tray, and manage global PiP hotkeys
/// (`Ctrl+Alt+Right` Next, `Ctrl+Alt+Left` Prev, `Ctrl+Alt+P` Play/Pause,
/// `Ctrl+Alt+L` Like) on a dedicated hidden Win32 helper window.
static HELPER_HWND: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);
static DESIRED_HOTKEYS: AtomicBool = AtomicBool::new(false);
static TRAY_VISIBLE: AtomicBool = AtomicBool::new(false);
static WM_TASKBAR_CREATED: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
static HELPER_CB: std::sync::OnceLock<Box<dyn Fn(&'static str) + Send + Sync>> = std::sync::OnceLock::new();

const WM_TRAY_CB: u32 = 0x8000 + 42;
const WM_SET_TRAY: u32 = 0x8000 + 43;
const WM_SET_HOTKEYS: u32 = 0x8000 + 44;
const WM_RESTORE_INSTANCE: u32 = 0x8000 + 45;

pub fn init_helper(profile: String, initial_hotkeys: bool, cb: impl Fn(&'static str) + Send + Sync + 'static) {
    DESIRED_HOTKEYS.store(initial_hotkeys, Ordering::SeqCst);
    if HELPER_CB.set(Box::new(cb)).is_err() {
        return;
    }
    std::thread::spawn(move || unsafe {
        use windows::core::w;
        use windows::Win32::Foundation::{LPARAM, WPARAM};
        use windows::Win32::System::LibraryLoader::GetModuleHandleW;
        use windows::Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, DispatchMessageW, GetMessageW, PostMessageW, RegisterClassW,
            RegisterWindowMessageW, TranslateMessage, MSG, WNDCLASSW,
        };
        WM_TASKBAR_CREATED.store(RegisterWindowMessageW(w!("TaskbarCreated")), Ordering::Relaxed);
        let Ok(hinst) = GetModuleHandleW(None) else { return };
        let cls = w!("RotMaxxingHelperWnd");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(helper_wnd_proc),
            hInstance: hinst.into(),
            lpszClassName: cls,
            ..Default::default()
        };
        RegisterClassW(&wc);
        let title = HSTRING::from(format!("RotMaxxingHelper_{profile}"));
        let Ok(hwnd) = CreateWindowExW(Default::default(), cls, &title, Default::default(), 0, 0, 0, 0, None, None, Some(hinst.into()), None) else {
            return;
        };
        HELPER_HWND.store(hwnd.0 as isize, Ordering::SeqCst);
        if DESIRED_HOTKEYS.load(Ordering::SeqCst) {
            let _ = PostMessageW(Some(hwnd), WM_SET_HOTKEYS, WPARAM(1), LPARAM(0));
        }
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    });
}

pub fn set_tray_icon(main_hwnd: isize, show: bool) {
    use windows::Win32::Foundation::{LPARAM, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, SetForegroundWindow, ShowWindow, SW_HIDE, SW_RESTORE};
    let h = HELPER_HWND.load(Ordering::SeqCst);
    unsafe {
        if h != 0 {
            let _ = PostMessageW(Some(HWND(h as _)), WM_SET_TRAY, WPARAM(show as usize), LPARAM(0));
        }
        let target = HWND(main_hwnd as _);
        let _ = ShowWindow(target, if show { SW_HIDE } else { SW_RESTORE });
        if !show {
            let _ = SetForegroundWindow(target);
        }
    }
}

/// Synchronously remove the tray icon on shutdown so Explorer never keeps a ghost icon.
pub fn remove_tray_icon_sync() {
    use windows::Win32::Foundation::{LPARAM, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{SendMessageTimeoutW, SMTO_ABORTIFHUNG};
    let h = HELPER_HWND.load(Ordering::SeqCst);
    if h != 0 {
        unsafe {
            let mut res = 0usize;
            let _ = SendMessageTimeoutW(
                HWND(h as _),
                WM_SET_TRAY,
                WPARAM(0),
                LPARAM(0),
                SMTO_ABORTIFHUNG,
                500,
                Some(&mut res),
            );
        }
    }
}

pub fn set_global_hotkeys(on: bool) {
    use windows::Win32::Foundation::{LPARAM, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::PostMessageW;
    DESIRED_HOTKEYS.store(on, Ordering::SeqCst);
    let h = HELPER_HWND.load(Ordering::SeqCst);
    if h != 0 {
        unsafe {
            let _ = PostMessageW(Some(HWND(h as _)), WM_SET_HOTKEYS, WPARAM(on as usize), LPARAM(0));
        }
    }
}

unsafe extern "system" fn helper_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: windows::Win32::Foundation::WPARAM,
    lparam: windows::Win32::Foundation::LPARAM,
) -> windows::Win32::Foundation::LRESULT {
    use windows::Win32::Foundation::LRESULT;
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        RegisterHotKey, UnregisterHotKey, HOT_KEY_MODIFIERS, MOD_ALT, MOD_CONTROL,
    };
    use windows::Win32::UI::Shell::{
        Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        DefWindowProcW, GetSystemMetrics, LoadImageW, HICON, IMAGE_ICON, LR_DEFAULTCOLOR, LR_SHARED,
        SM_CXSMICON, WM_HOTKEY, WM_LBUTTONUP, WM_RBUTTONUP,
    };
    let taskbar_msg = WM_TASKBAR_CREATED.load(Ordering::Relaxed);
    if taskbar_msg != 0 && msg == taskbar_msg && TRAY_VISIBLE.load(Ordering::Relaxed) {
        let mut nid = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: 1,
            uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
            uCallbackMessage: WM_TRAY_CB,
            ..Default::default()
        };
        unsafe {
            if let Ok(m) = GetModuleHandleW(None) {
                let cx = GetSystemMetrics(SM_CXSMICON);
                if let Ok(h) = LoadImageW(Some(m.into()), windows::core::PCWSTR(1 as _), IMAGE_ICON, cx, cx, LR_DEFAULTCOLOR | LR_SHARED) {
                    nid.hIcon = HICON(h.0);
                }
            }
            for (dst, src) in nid.szTip.iter_mut().zip("RotMaxxing (click to restore)".encode_utf16()) {
                *dst = src;
            }
            let _ = Shell_NotifyIconW(NIM_ADD, &nid);
        }
        return LRESULT(0);
    }
    match msg {
        WM_SET_TRAY => {
            let show = wparam.0 != 0;
            TRAY_VISIBLE.store(show, Ordering::Relaxed);
            let mut nid = NOTIFYICONDATAW {
                cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: hwnd,
                uID: 1,
                uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
                uCallbackMessage: WM_TRAY_CB,
                ..Default::default()
            };
            unsafe {
                if show {
                    if let Ok(m) = GetModuleHandleW(None) {
                        let cx = GetSystemMetrics(SM_CXSMICON);
                        if let Ok(h) = LoadImageW(Some(m.into()), windows::core::PCWSTR(1 as _), IMAGE_ICON, cx, cx, LR_DEFAULTCOLOR | LR_SHARED) {
                            nid.hIcon = HICON(h.0);
                        }
                    }
                    for (dst, src) in nid.szTip.iter_mut().zip("RotMaxxing (click to restore)".encode_utf16()) {
                        *dst = src;
                    }
                    let _ = Shell_NotifyIconW(NIM_ADD, &nid);
                } else {
                    let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
                }
            }
            LRESULT(0)
        }
        WM_TRAY_CB => {
            let ev = (lparam.0 & 0xFFFF) as u32;
            if (ev == WM_LBUTTONUP || ev == WM_RBUTTONUP)
                && let Some(cb) = HELPER_CB.get()
            {
                cb("tray_restore");
            }
            LRESULT(0)
        }
        WM_RESTORE_INSTANCE => {
            if let Some(cb) = HELPER_CB.get() {
                cb("tray_restore");
            }
            LRESULT(0)
        }
        WM_SET_HOTKEYS => {
            let on = wparam.0 != 0;
            let mods = HOT_KEY_MODIFIERS(MOD_CONTROL.0 | MOD_ALT.0);
            unsafe {
                for id in 1..=4 {
                    let _ = UnregisterHotKey(Some(hwnd), id);
                }
                if on {
                    let _ = RegisterHotKey(Some(hwnd), 1, mods, 0x27); // Ctrl+Alt+Right: next
                    let _ = RegisterHotKey(Some(hwnd), 2, mods, 0x25); // Ctrl+Alt+Left: prev
                    let _ = RegisterHotKey(Some(hwnd), 3, mods, b'P' as u32); // Ctrl+Alt+P: play/pause
                    let _ = RegisterHotKey(Some(hwnd), 4, mods, b'L' as u32); // Ctrl+Alt+L: like
                }
            }
            LRESULT(0)
        }
        WM_HOTKEY => {
            let act = match wparam.0 {
                1 => Some("hk_next"),
                2 => Some("hk_prev"),
                3 => Some("hk_playpause"),
                4 => Some("hk_like"),
                _ => None,
            };
            if let (Some(a), Some(cb)) = (act, HELPER_CB.get()) {
                cb(a);
            }
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

pub fn pick_folder(owner: isize, start: &str) -> Option<String> {
    unsafe {
        let dlg: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        let opts = dlg.GetOptions().ok()?;
        dlg.SetOptions(opts | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM).ok()?;
        if !start.is_empty()
            && let Ok(item) = windows::Win32::UI::Shell::SHCreateItemFromParsingName::<_, _, windows::Win32::UI::Shell::IShellItem>(
                &HSTRING::from(start),
                None,
            )
        {
            let _ = dlg.SetFolder(&item);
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
    dpi: u32,
    right: bool,
    bottom: bool,
    corner: (i32, i32),
    sizing: bool,
    has_saved_prefs: bool,
    /// When the window was first seen (event time, ms): while it opens the
    /// browser sizes it in several steps, and the last of them is what's kept.
    since: u32,
}
static PIP: std::sync::Mutex<PipSize> = std::sync::Mutex::new(PipSize {
    hwnd: 0,
    area: 0.0,
    dpi: 96,
    right: false,
    bottom: false,
    corner: (0, 0),
    sizing: false,
    has_saved_prefs: false,
    since: 0,
});

/// Seed preferred PiP area & pinned corner from persisted `settings.json`.
pub fn load_pip_prefs(prefs: crate::store::PipPrefs) {
    if !prefs.area.is_finite()
        || prefs.area < 40_000.0
        || !rect_on_any_monitor(prefs.corner_x - 200, prefs.corner_y - 200, 400, 400)
    {
        return;
    }
    if let Ok(mut p) = PIP.lock() {
        p.area = prefs.area;
        p.dpi = prefs.dpi.clamp(96, 480);
        p.right = prefs.right;
        p.bottom = prefs.bottom;
        p.corner = (prefs.corner_x, prefs.corner_y);
        p.has_saved_prefs = true;
    }
}

/// Snapshot current PiP area & corner so it can be persisted on exit.
pub fn snapshot_pip_prefs() -> Option<crate::store::PipPrefs> {
    let p = PIP.lock().ok()?;
    if !p.area.is_finite() || p.area < 40_000.0 {
        return None;
    }
    Some(crate::store::PipPrefs {
        area: p.area,
        right: p.right,
        bottom: p.bottom,
        corner_x: p.corner.0,
        corner_y: p.corner.1,
        dpi: p.dpi.max(96),
    })
}
static PIP_HWND_FAST: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);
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
    PIP_HWND_FAST.load(Ordering::Relaxed)
}

/// Clear the tracked PiP HWND once the window has been destroyed.
pub fn clear_pip_hwnd() {
    PIP_HWND_FAST.store(0, Ordering::Relaxed);
    if let Ok(mut p) = PIP.lock() {
        p.hwnd = 0;
        p.sizing = false;
    }
}

/// The page finished changing the picture's shape. The browser kept the
/// window's height while it followed (so it may have grown or shrunk); once
/// everything has stood still for a moment the window is scaled back to the
/// user's size, same shape, pinned to its corner, on a short spring. Only one
/// party resizes the window at a time, so the browser never loses track of it.
pub fn pip_settled() {
    PIP_BUSY.store(false, Ordering::SeqCst);
    pip_fit_spring(30);
}

fn pip_fit_spring(delay_ms: u64) {
    let run = PIP_FIT.fetch_add(1, Ordering::SeqCst) + 1;
    std::thread::spawn(move || {
        use windows::Win32::Foundation::{POINT, RECT};
        use windows::Win32::Graphics::Gdi::{
            GetMonitorInfoW, MonitorFromPoint, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
        };
        use windows::Win32::UI::WindowsAndMessaging::{
            GetWindowRect, SetWindowPos, SWP_NOACTIVATE, SWP_NOOWNERZORDER, SWP_NOZORDER,
        };
        std::thread::sleep(std::time::Duration::from_millis(delay_ms));
        let stop = || PIP_FIT.load(Ordering::SeqCst) != run || PIP_BUSY.load(Ordering::SeqCst) || mouse_down();
        if stop() {
            return;
        }
        let Ok(p) = PIP.lock() else { return };
        if p.hwnd == 0 || p.sizing || !p.area.is_finite() || p.area <= 0.0 {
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
        // Same shape, the user's DPI-adjusted area (never narrower than the browser allows).
        let dpi = unsafe { windows::Win32::UI::HiDpi::GetDpiForWindow(hwnd) }.max(96) as f64;
        let saved_dpi = p.dpi.max(96) as f64;
        let target_area = p.area * (dpi / saved_dpi).powi(2);
        let min_w = (240.0 * dpi / 96.0).ceil();
        let k = ((target_area / (w * h)).sqrt()).max(min_w / w);
        let (right, bottom, corner) = (p.right, p.bottom, p.corner);
        drop(p);
        let from = (r.left as f64, r.top as f64, w, h);
        let (tw, th) = (w * k, h * k);
        let mut tx = if right { corner.0 as f64 - tw } else { corner.0 as f64 };
        let mut ty = if bottom { corner.1 as f64 - th } else { corner.1 as f64 };
        // Clamp against the monitor that owns the target corner (supports secondary monitors).
        let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        let mon = unsafe {
            let by_pt = MonitorFromPoint(POINT { x: corner.0, y: corner.1 }, MONITOR_DEFAULTTONEAREST);
            if !by_pt.is_invalid() { by_pt } else { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) }
        };
        if unsafe { GetMonitorInfoW(mon, &mut mi) }.as_bool() {
            let work = mi.rcWork;
            let max_x = (work.right as f64 - tw).max(work.left as f64);
            let max_y = (work.bottom as f64 - th).max(work.top as f64);
            tx = tx.clamp(work.left as f64, max_x);
            ty = ty.clamp(work.top as f64, max_y);
        }
        let to = (tx, ty, tw, th);
        if (k - 1.0).abs() < 0.04 && (to.0 - from.0).abs() < 4.0 && (to.1 - from.1).abs() < 4.0 {
            return;
        }
        let omega = 2.0 * std::f64::consts::PI / 0.16;
        let start = std::time::Instant::now();
        #[link(name = "dwmapi")]
        unsafe extern "system" {
            fn DwmFlush() -> i32;
        }
        loop {
            if stop() {
                return;
            }
            let t = start.elapsed().as_secs_f64();
            let e = if t >= 0.22 { 1.0 } else { 1.0 - (1.0 + omega * t) * (-omega * t).exp() };
            let lerp = |a: f64, b: f64| a + (b - a) * e;
            let (x, y, cw, ch) = (lerp(from.0, to.0), lerp(from.1, to.1), lerp(from.2, to.2), lerp(from.3, to.3));
            let (xi, yi, wi, hi) = (x.round() as i32, y.round() as i32, cw.round() as i32, ch.round() as i32);
            if unsafe {
                SetWindowPos(hwnd, None, xi, yi, wi, hi, SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOOWNERZORDER)
            }
            .is_err()
            {
                return;
            }
            crate::pip_overlay::sync_pos_now(RECT { left: xi, top: yi, right: xi + wi, bottom: yi + hi }, dpi as u32);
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
        let dpi = windows::Win32::UI::HiDpi::GetDpiForWindow(hwnd);
        crate::pip_overlay::sync_pos_now(r, dpi);
        // Pin to the corner of the screen the window is nearest.
        let pin = |p: &mut PipSize| {
            let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
            let work = if GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut mi).as_bool() { mi.rcWork } else { r };
            p.area = (w * h) as f64;
            p.dpi = dpi.max(96);
            p.right = (r.left + r.right) / 2 > (work.left + work.right) / 2;
            p.bottom = (r.top + r.bottom) / 2 > (work.top + work.bottom) / 2;
            p.corner = (if p.right { r.right } else { r.left }, if p.bottom { r.bottom } else { r.top });
            p.has_saved_prefs = true;
        };
        let Ok(mut p) = PIP.lock() else { return };
        if p.hwnd != hwnd.0 as isize {
            p.hwnd = hwnd.0 as isize;
            PIP_HWND_FAST.store(hwnd.0 as isize, Ordering::Relaxed);
            p.sizing = false;
            p.since = time;
            let restore_saved = p.has_saved_prefs && p.area.is_finite() && p.area >= 40_000.0;
            if !restore_saved {
                pin(&mut p);
            }
            drop(p);
            crate::pip_overlay::wake();
            if restore_saved {
                // Apply saved PiP corner & size after Chromium finishes its initial layout,
                // without clearing PIP_BUSY if an aspect-ratio change is already in flight.
                pip_fit_spring(160);
            }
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
        // Only treat mouse_down() as dragging PiP if the pointer is actually over the PiP window
        // (avoids clobbering saved prefs while clicking the dock PiP button during initial open).
        let cursor_in_pip = || {
            let mut pt = windows::Win32::Foundation::POINT::default();
            windows::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut pt).is_ok()
                && pt.x >= r.left - 12
                && pt.x <= r.right + 12
                && pt.y >= r.top - 12
                && pt.y <= r.bottom + 12
        };
        let user_dragging = p.sizing || (mouse_down() && cursor_in_pip());
        if user_dragging || (!p.has_saved_prefs && time.wrapping_sub(p.since) < 250) {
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

