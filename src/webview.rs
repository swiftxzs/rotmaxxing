//! Direct `webview2-com` environment and child WebView2 host (replaces `wry`).

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{mpsc, Arc, Mutex};

use webview2_com::Microsoft::Web::WebView2::Win32::*;
use webview2_com::{
    take_pwstr, AcceleratorKeyPressedEventHandler,
    AddScriptToExecuteOnDocumentCreatedCompletedHandler, CoreWebView2EnvironmentOptions,
    CreateCoreWebView2ControllerCompletedHandler, CreateCoreWebView2EnvironmentCompletedHandler,
    DocumentTitleChangedEventHandler, DownloadStartingEventHandler, ExecuteScriptCompletedHandler,
    GetCookiesCompletedHandler, NavigationCompletedEventHandler, NavigationStartingEventHandler,
    NewWindowRequestedEventHandler, ProcessFailedEventHandler, WebMessageReceivedEventHandler,
};
use windows::core::{Interface, HSTRING, PWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, RECT, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetMessageW, PostQuitMessage, PostThreadMessageW, TranslateMessage, MSG,
    WM_NULL,
};

use crate::downloads::CookieEntry;

fn wake_ui_thread(tid: u32) {
    unsafe {
        let _ = PostThreadMessageW(tid, WM_NULL, WPARAM(0), LPARAM(0));
    }
}

/// Unicode-safe message pump wait for STA COM callbacks on the UI thread.
fn wait_with_pump_w<T>(rx: mpsc::Receiver<T>) -> Result<T, String> {
    let mut msg = MSG::default();
    loop {
        if let Ok(v) = rx.try_recv() {
            return Ok(v);
        }
        unsafe {
            match GetMessageW(&mut msg, None, 0, 0).0 {
                -1 => return Err("Win32 GetMessageW failed".into()),
                0 => {
                    PostQuitMessage(msg.wParam.0 as i32);
                    return Err("Window closed while waiting for WebView2".into());
                }
                _ => {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
        }
    }
}

/// Shared WebView2 browser environment (one browser process for all site tabs).
pub struct WebEnv {
    env: Option<ICoreWebView2Environment>,
    data_dir: PathBuf,
    browser_args: String,
}

impl WebEnv {
    pub fn new(data_dir: PathBuf, browser_args: String) -> Self {
        Self { env: None, data_dir, browser_args }
    }

    pub fn reset(&mut self) {
        self.env = None;
    }

    pub fn get_or_init(&mut self) -> Result<ICoreWebView2Environment, String> {
        if let Some(ref env) = self.env {
            return Ok(env.clone());
        }
        let _ = std::fs::create_dir_all(&self.data_dir);
        let opts = CoreWebView2EnvironmentOptions::default();
        unsafe {
            opts.set_additional_browser_arguments(self.browser_args.clone());
        }
        let opts_iface: ICoreWebView2EnvironmentOptions = opts.into();
        let data_h = HSTRING::from(self.data_dir.as_os_str());
        let (tx, rx) = mpsc::channel();
        let tid = unsafe { GetCurrentThreadId() };
        let handler = CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(move |hr, env| {
            let res = if hr.is_ok() {
                env.ok_or_else(|| "WebView2 environment returned null".to_string())
            } else {
                Err(format!("WebView2 environment error: {hr:?}"))
            };
            let _ = tx.send(res);
            wake_ui_thread(tid);
            Ok(())
        }));
        unsafe {
            CreateCoreWebView2EnvironmentWithOptions(None, &data_h, &opts_iface, &handler)
                .map_err(|e| format!("CreateCoreWebView2EnvironmentWithOptions failed: {e}"))?;
        }
        let env = wait_with_pump_w(rx)??;
        self.env = Some(env.clone());
        Ok(env)
    }
}

pub struct SiteCallbacks {
    pub on_ipc: Box<dyn Fn(String) + 'static>,
    pub allow_ipc_source: Box<dyn Fn(&str) -> bool + 'static>,
    pub on_nav_start: Box<dyn Fn(&str) -> bool + 'static>,
    pub on_page_load: Box<dyn Fn(bool, String) + 'static>,
    pub on_new_window: Box<dyn Fn(&str) -> bool + 'static>,
    pub on_title: Box<dyn Fn(String) + 'static>,
    pub on_accelerator: Box<dyn Fn(u32) -> bool + 'static>,
    pub on_process_failed: Box<dyn Fn(bool) + 'static>,
    pub download_dir: Arc<Mutex<PathBuf>>,
}

pub struct SiteWebView {
    controller: ICoreWebView2Controller,
    webview: ICoreWebView2,
    env: ICoreWebView2Environment,
}

impl Drop for SiteWebView {
    fn drop(&mut self) {
        let _ = unsafe { self.controller.Close() };
    }
}

impl SiteWebView {
    pub fn new(
        env: ICoreWebView2Environment,
        parent: HWND,
        bounds: RECT,
        url: &str,
        init_script: &str,
        cb: SiteCallbacks,
    ) -> Result<Self, String> {
        let (tx, rx) = mpsc::channel();
        let tid = unsafe { GetCurrentThreadId() };
        let handler = CreateCoreWebView2ControllerCompletedHandler::create(Box::new(move |hr, ctrl| {
            let res = if hr.is_ok() {
                ctrl.ok_or_else(|| "WebView2 controller returned null".to_string())
            } else {
                Err(format!("CreateCoreWebView2Controller failed: {hr:?}"))
            };
            let _ = tx.send(res);
            wake_ui_thread(tid);
            Ok(())
        }));
        unsafe {
            env.CreateCoreWebView2Controller(parent, &handler)
                .map_err(|e| format!("CreateCoreWebView2Controller failed: {e}"))?;
        }
        let controller = wait_with_pump_w(rx)??;
        let webview = unsafe {
            controller
                .CoreWebView2()
                .map_err(|e| format!("CoreWebView2 failed: {e}"))?
        };

        unsafe {
            if let Ok(settings) = webview.Settings() {
                let _ = settings.SetAreDevToolsEnabled(cfg!(debug_assertions));
                let _ = settings.SetIsStatusBarEnabled(false);
                let _ = settings.SetAreDefaultContextMenusEnabled(true);
                let _ = settings.SetIsZoomControlEnabled(true);
                let _ = settings.SetIsWebMessageEnabled(true);
            }
            if let Ok(c2) = controller.cast::<ICoreWebView2Controller2>() {
                let _ = c2.SetDefaultBackgroundColor(COREWEBVIEW2_COLOR { A: 255, R: 0, G: 0, B: 0 });
            }
            let _ = controller.SetBounds(bounds);
            let _ = controller.SetIsVisible(false);

            let mut tok = 0i64;
            let on_ipc = cb.on_ipc;
            let allow_ipc_source = cb.allow_ipc_source;
            let _ = webview.add_WebMessageReceived(
                &WebMessageReceivedEventHandler::create(Box::new(move |_, args| {
                    if let Some(args) = args {
                        let mut src_raw = PWSTR::null();
                        if args.Source(&mut src_raw).is_ok() {
                            let src = take_pwstr(src_raw);
                            if !allow_ipc_source(&src) {
                                return Ok(());
                            }
                        }
                        let mut raw = PWSTR::null();
                        if args.TryGetWebMessageAsString(&mut raw).is_ok() {
                            on_ipc(take_pwstr(raw));
                        }
                    }
                    Ok(())
                })),
                &mut tok,
            );

            let on_nav_start = cb.on_nav_start;
            let on_page_load = Rc::new(cb.on_page_load);
            let on_load_start = on_page_load.clone();
            let _ = webview.add_NavigationStarting(
                &NavigationStartingEventHandler::create(Box::new(move |_, args| {
                    if let Some(args) = args {
                        let mut raw = PWSTR::null();
                        if args.Uri(&mut raw).is_ok() {
                            let uri = take_pwstr(raw);
                            if !on_nav_start(&uri) {
                                let _ = args.SetCancel(true);
                            } else {
                                on_load_start(true, uri);
                            }
                        }
                    }
                    Ok(())
                })),
                &mut tok,
            );

            let on_load_done = on_page_load;
            let _ = webview.add_NavigationCompleted(
                &NavigationCompletedEventHandler::create(Box::new(move |sender, _| {
                    if let Some(s) = sender {
                        let mut raw = PWSTR::null();
                        if s.Source(&mut raw).is_ok() {
                            on_load_done(false, take_pwstr(raw));
                        }
                    }
                    Ok(())
                })),
                &mut tok,
            );

            let on_new_win = cb.on_new_window;
            let _ = webview.add_NewWindowRequested(
                &NewWindowRequestedEventHandler::create(Box::new(move |_, args| {
                    if let Some(args) = args {
                        let mut raw = PWSTR::null();
                        if args.Uri(&mut raw).is_ok() {
                            let uri = take_pwstr(raw);
                            if !on_new_win(&uri) {
                                let _ = args.SetHandled(true);
                            }
                        }
                    }
                    Ok(())
                })),
                &mut tok,
            );

            let on_title = cb.on_title;
            let _ = webview.add_DocumentTitleChanged(
                &DocumentTitleChangedEventHandler::create(Box::new(move |sender, _| {
                    if let Some(s) = sender {
                        let mut raw = PWSTR::null();
                        if s.DocumentTitle(&mut raw).is_ok() {
                            on_title(take_pwstr(raw));
                        }
                    }
                    Ok(())
                })),
                &mut tok,
            );

            if let Ok(wv4) = webview.cast::<ICoreWebView2_4>() {
                let dl_dir = cb.download_dir;
                let _ = wv4.add_DownloadStarting(
                    &DownloadStartingEventHandler::create(Box::new(move |_, args| {
                        if let Some(args) = args {
                            let mut raw = PWSTR::null();
                            if args.ResultFilePath(&mut raw).is_ok() {
                                let orig = PathBuf::from(take_pwstr(raw));
                                if let Some(name) = orig.file_name() {
                                    let dir = dl_dir.lock().unwrap().clone();
                                    let _ = std::fs::create_dir_all(&dir);
                                    let dst = dir.join(name);
                                    let _ = args.SetResultFilePath(&HSTRING::from(dst.as_os_str()));
                                }
                            }
                        }
                        Ok(())
                    })),
                    &mut tok,
                );
            }

            let on_accel = cb.on_accelerator;
            let _ = controller.add_AcceleratorKeyPressed(
                &AcceleratorKeyPressedEventHandler::create(Box::new(move |_, args| {
                    if let Some(args) = args {
                        let mut kind = COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN;
                        let mut vk = 0u32;
                        let mut status = COREWEBVIEW2_PHYSICAL_KEY_STATUS::default();
                        if args.KeyEventKind(&mut kind).is_ok()
                            && (kind == COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN
                                || kind == COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN)
                            && (args.PhysicalKeyStatus(&mut status).is_err() || !status.WasKeyDown.as_bool())
                            && args.VirtualKey(&mut vk).is_ok()
                            && on_accel(vk)
                        {
                            let _ = args.SetHandled(true);
                        }
                    }
                    Ok(())
                })),
                &mut tok,
            );

            let on_proc_fail = cb.on_process_failed;
            let _ = webview.add_ProcessFailed(
                &ProcessFailedEventHandler::create(Box::new(move |_, args| {
                    if let Some(args) = args {
                        let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED;
                        if args.ProcessFailedKind(&mut kind).is_ok() {
                            let browser_exited = kind == COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED;
                            let renderer_failed = kind == COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED
                                || kind == COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_UNRESPONSIVE
                                || kind == COREWEBVIEW2_PROCESS_FAILED_KIND_FRAME_RENDER_PROCESS_EXITED;
                            if browser_exited || renderer_failed {
                                on_proc_fail(browser_exited);
                            }
                        }
                    }
                    Ok(())
                })),
                &mut tok,
            );

            // Register the main-frame init script first, then navigate once registered so the
            // first document load never races ahead of script injection.
            let wrapped = format!("if (window === window.top) {{\n{init_script}\n}}");
            let wv_nav = webview.clone();
            let url_owned = url.to_string();
            let reg = webview.AddScriptToExecuteOnDocumentCreated(
                &HSTRING::from(wrapped),
                &AddScriptToExecuteOnDocumentCreatedCompletedHandler::create(Box::new(move |_, _| {
                    let _ = wv_nav.Navigate(&HSTRING::from(&url_owned));
                    Ok(())
                })),
            );
            if reg.is_err() {
                let _ = webview.Navigate(&HSTRING::from(url));
            }
        }

        Ok(Self { controller, webview, env })
    }

    pub fn webview(&self) -> ICoreWebView2 {
        self.webview.clone()
    }

    pub fn environment(&self) -> ICoreWebView2Environment {
        self.env.clone()
    }

    pub fn set_bounds(&self, rect: RECT) {
        let _ = unsafe { self.controller.SetBounds(rect) };
    }

    pub fn notify_parent_moved(&self) {
        let _ = unsafe { self.controller.NotifyParentWindowPositionChanged() };
    }

    pub fn set_visible(&self, visible: bool) {
        let _ = unsafe { self.controller.SetIsVisible(visible) };
    }

    pub fn focus(&self) {
        let _ = unsafe { self.controller.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC) };
    }

    pub fn load_url(&self, url: &str) {
        let _ = unsafe { self.webview.Navigate(&HSTRING::from(url)) };
    }

    pub fn reload(&self) {
        let _ = unsafe { self.webview.Reload() };
    }

    pub fn go_back(&self) {
        let _ = unsafe { self.webview.GoBack() };
    }

    pub fn go_forward(&self) {
        let _ = unsafe { self.webview.GoForward() };
    }

    pub fn can_go_back(&self) -> bool {
        let mut b = Default::default();
        unsafe { self.webview.CanGoBack(&mut b).is_ok() && b.as_bool() }
    }

    pub fn can_go_forward(&self) -> bool {
        let mut b = Default::default();
        unsafe { self.webview.CanGoForward(&mut b).is_ok() && b.as_bool() }
    }

    pub fn evaluate_script(&self, js: &str) {
        let _ = unsafe { self.webview.ExecuteScript(&HSTRING::from(js), None) };
    }

    pub fn evaluate_script_with_callback(&self, js: &str, cb: impl FnOnce(String) + 'static) {
        let cb = RefCell::new(Some(cb));
        let handler = ExecuteScriptCompletedHandler::create(Box::new(move |hr, res| {
            if hr.is_ok()
                && let Some(f) = cb.borrow_mut().take()
            {
                f(res);
            }
            Ok(())
        }));
        let _ = unsafe { self.webview.ExecuteScript(&HSTRING::from(js), &handler) };
    }

    pub fn set_memory_usage_level(&self, low: bool) {
        if let Ok(wv19) = self.webview.cast::<ICoreWebView2_19>() {
            let lvl = if low {
                COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW
            } else {
                COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL
            };
            let _ = unsafe { wv19.SetMemoryUsageTargetLevel(lvl) };
        }
    }

    fn raw_cookies_for_url(&self, url: &str) -> Option<(ICoreWebView2CookieManager, Vec<ICoreWebView2Cookie>)> {
        let wv2 = self.webview.cast::<ICoreWebView2_2>().ok()?;
        let mgr = unsafe { wv2.CookieManager().ok()? };
        let (tx, rx) = mpsc::channel();
        let tid = unsafe { GetCurrentThreadId() };
        let handler = GetCookiesCompletedHandler::create(Box::new(move |hr, list| {
            let mut out = Vec::new();
            if hr.is_ok()
                && let Some(list) = list
            {
                let mut count = 0u32;
                if unsafe { list.Count(&mut count) }.is_ok() {
                    for i in 0..count {
                        if let Ok(c) = unsafe { list.GetValueAtIndex(i) } {
                            out.push(c);
                        }
                    }
                }
            }
            let _ = tx.send(out);
            wake_ui_thread(tid);
            Ok(())
        }));
        unsafe {
            mgr.GetCookies(&HSTRING::from(url), &handler).ok()?;
        }
        let cookies = wait_with_pump_w(rx).ok()?;
        Some((mgr, cookies))
    }

    pub fn cookies_for_url(&self, url: &str) -> Vec<CookieEntry> {
        let Some((_, list)) = self.raw_cookies_for_url(url) else { return Vec::new() };
        let mut out = Vec::with_capacity(list.len());
        for c in list {
            unsafe {
                let mut domain = PWSTR::null();
                let mut path = PWSTR::null();
                let mut name = PWSTR::null();
                let mut value = PWSTR::null();
                let mut secure = Default::default();
                let mut expires = 0.0f64;
                if c.Domain(&mut domain).is_err()
                    || c.Name(&mut name).is_err()
                    || c.Value(&mut value).is_err()
                {
                    continue;
                }
                let _ = c.Path(&mut path);
                let _ = c.IsSecure(&mut secure);
                let _ = c.Expires(&mut expires);
                let exp = if expires.is_finite() && expires > 0.0 { expires as i64 } else { 0 };
                let path_str = take_pwstr(path);
                out.push(CookieEntry {
                    domain: take_pwstr(domain),
                    path: if path_str.is_empty() { "/".into() } else { path_str },
                    secure: secure.as_bool(),
                    expires: exp,
                    name: take_pwstr(name),
                    value: take_pwstr(value),
                });
            }
        }
        out
    }

    pub fn delete_cookies_for_url(&self, url: &str) {
        if let Some((mgr, list)) = self.raw_cookies_for_url(url) {
            for c in list {
                let _ = unsafe { mgr.DeleteCookie(&c) };
            }
        }
    }
}
