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

