#![windows_subsystem = "windows"]
//! RotMaxxing: TikTok and Instagram in one light window. The UI and both sites
//! are WebView2 views sharing one browser process; nothing is bundled.

mod downloads;
mod pip_overlay;
mod platforms;
mod store;
mod update;
mod win;

use std::borrow::Cow;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use platforms::Platform;
use serde_json::{json, Value};
use store::JsonFile;
use tao::dpi::{LogicalPosition, LogicalSize};
use tao::event::{Event, StartCause, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
use tao::platform::windows::{IconExtWindows, WindowExtWindows};
use tao::window::{Fullscreen, Icon, Window, WindowBuilder};
use wry::http::Response;
use wry::{
    MemoryUsageLevel, NewWindowResponse, PageLoadEvent, Rect, WebContext, WebView, WebViewBuilder,
    WebViewBuilderExtWindows, WebViewExtWindows,
};

const SHELL_ORIGIN: &str = "http://rotmaxxing.localhost";
const SITE_JS: &str = include_str!("../ui/site.js");

const PAUSE_JS: &str = r#"document.querySelectorAll("video,audio").forEach(m=>{try{m.pause()}catch(e){}})"#;

const PIP_JS: &str = r#"(async () => {
  if (document.pictureInPictureElement) { await document.exitPictureInPicture(); return 'exit'; }
  // On TikTok picture in picture shows the app's mirror, which animates every change of post.
  if (location.hostname.endsWith('tiktok.com') && window.__rdPhotoPip) {
    const r = await window.__rdPhotoPip();
    if (r !== 'none') return r;
  }
  const vis = (v) => { const r = v.getBoundingClientRect();
    return Math.max(0, Math.min(r.right, innerWidth) - Math.max(r.left, 0)) * Math.max(0, Math.min(r.bottom, innerHeight) - Math.max(r.top, 0)); };
  const v = [...document.querySelectorAll('video')].filter(v => v.readyState > 0).sort((a, b) => vis(b) - vis(a))[0];
  if (!v) return 'none';
  v.disablePictureInPicture = false; v.removeAttribute('disablepictureinpicture');
  await v.requestPictureInPicture(); return 'ok';
})()"#;

// The post or video on screen, as a link yt-dlp can download.
const MEDIA_URL_JS: &str = r#"(() => {
  const href = location.href;
  if (/tiktok\.com\/@[^/]+\/(video|photo)\/\d+/.test(href) ||
      /instagram\.com\/(?:[^/]+\/)?(p|reel|reels|tv)\/[^/?#]+/.test(href)) return href.split('?')[0];
  const visible = (el) => { const r = el.getBoundingClientRect();
    const w = Math.max(0, Math.min(r.right, innerWidth) - Math.max(r.left, 0));
    const h = Math.max(0, Math.min(r.bottom, innerHeight) - Math.max(r.top, 0)); return w * h; };
  const cands = [...document.querySelectorAll('video, article')].filter(e => !e.closest('[data-rotmaxxing-hidden]'));
  let best = null, area = 0;
  for (const el of cands) { const a = visible(el); if (a > area) { area = a; best = el; } }
  if (!best) return null;
  const re = /\/(video|photo)\/\d+|\/(p|reel|reels|tv)\/[\w-]+/;
  for (let el = best, i = 0; el && i < 25; el = el.parentElement, i++) {
    const a = [...el.querySelectorAll('a[href]')].find(a => re.test(a.getAttribute('href')));
    if (a) return new URL(a.getAttribute('href'), location.href).href.split('?')[0];
    const m = (el.id || '').match(/(\d{15,})/);
    const author = el.querySelector && el.querySelector('a[href^="/@"]');
    if (m && author && location.hostname.endsWith('tiktok.com'))
      return 'https://www.tiktok.com' + author.getAttribute('href').split('?')[0] + '/video/' + m[1];
  }
  return null;
})()"#;

enum Ev {
    ShellIpc(String),
    SiteIpc(&'static str, String),
    Title(&'static str, String),
    PageLoad(&'static str, bool, String),
    Navigate(&'static str, String),
    External(String),
    ElementFullscreen(&'static str, bool),
    Downloads,
    Reply(u64, Value),
    MediaUrl(Option<u64>, &'static str, Option<String>),
    Suspend(&'static str),
    /// A newer release was found (by the background check or the Settings button).
    UpdateFound(update::Release),
    /// Close the app (an update is about to be installed).
    Quit,
    /// Like or Save clicked on the picture-in-picture overlay.
    PipAction(&'static str),
}

#[derive(Default)]
struct SiteInfo {
    url: String,
    title: String,
    loading: bool,
    /// The site's background colour, which the bottom bar takes on.
    bar: String,
}

struct App {
    window: Window,
    hwnd: isize,
    ctx: WebContext,
    shell: WebView,
    sites: HashMap<&'static str, WebView>,
    info: HashMap<&'static str, SiteInfo>,
    page: &'static str,
    rect: (f64, f64, f64, f64),
    proxy: EventLoopProxy<Ev>,
    browser_args: String,
    minimized: bool,
    hidden_since: HashMap<&'static str, Instant>,
    settings: JsonFile,
    usage: JsonFile,
    dl_file: JsonFile,
    dl: downloads::Downloads,
    dl_dir: Arc<Mutex<PathBuf>>,
    dl_pending: bool,
    dl_last_emit: Instant,
    dl_dirty: bool,
    blocked: Arc<AtomicU64>,
    block_on: Arc<AtomicBool>,
    element_fullscreen: bool,
    limit_shown: bool,
    snooze_until: Instant,
    next_tick: Instant,
    last_state: String,
    update: Option<update::Release>,
    auto_update: Arc<AtomicBool>,
    pip_tab: Option<&'static str>,
}

fn serve(path: &str) -> Response<Cow<'static, [u8]>> {
    let (mime, body): (&str, &'static [u8]) = match path {
        "/" | "/index.html" => ("text/html", include_bytes!("../ui/index.html")),
        "/styles.css" => ("text/css", include_bytes!("../ui/styles.css")),
        "/renderer.js" => ("text/javascript", include_bytes!("../ui/renderer.js")),
        "/bridge.js" => ("text/javascript", include_bytes!("../ui/bridge.js")),
        _ => {
            return Response::builder().status(404).body(Cow::Borrowed(&b""[..])).unwrap();
        }
    };
    Response::builder()
        .header("Content-Type", mime)
        .header("Content-Security-Policy", "default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:")
        .body(Cow::Borrowed(body))
        .unwrap()
}

fn logical_rect(x: f64, y: f64, w: f64, h: f64) -> Rect {
    Rect { position: LogicalPosition::new(x, y).into(), size: LogicalSize::new(w.max(0.0), h.max(0.0)).into() }
}

/// Flags for the shared WebView2 browser. Every view in one environment must
/// pass the same string. ROTMAXXING_EXTRA_ARGS appends more (for benchmarking).
///
/// BackForwardCache is off: it keeps the previous page alive in memory, which a
/// feed app never needs. Low memory mode turns on Chromium's low-end-device
/// mode (smaller caches and GPU budgets): about 80 MB less on TikTok, measured.
fn browser_args(low_memory: bool) -> String {
    let mut a = String::from(
        "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection,BackForwardCache \
         --autoplay-policy=no-user-gesture-required",
    );
    if low_memory {
        a.push_str(" --enable-low-end-device-mode");
    }
    if let Ok(extra) = std::env::var("ROTMAXXING_EXTRA_ARGS") {
        a.push(' ');
        a.push_str(&extra);
    }
    a
}

/// `--start=<page>` on the command line overrides the start page.
fn start_override() -> Option<&'static str> {
    let arg = std::env::args().find_map(|a| a.strip_prefix("--start=").map(String::from))?;
    ["tiktok", "instagram", "downloads", "settings"].into_iter().find(|p| *p == arg)
}

fn is_platform(p: &str) -> bool {
    platforms::get(p).is_some()
}

impl App {
    // ---- views ---------------------------------------------------------------

    fn start_url(&self, p: &Platform) -> String {
        if self.settings.str(&format!("startPage.{}", p.id)) == "following" { p.following } else { p.home }.to_string()
    }

    fn create_site(&mut self, p: &'static Platform, url: String) {
        let id = p.id;
        let px = self.proxy.clone();
        let defaults = self.settings.get("filters").to_string();
        let init = format!("window.__RD_DEFAULT_FILTERS = {defaults};\n{SITE_JS}");
        let dl_dir = self.dl_dir.clone();

        let (p1, p2, p3, p4, p5) = (px.clone(), px.clone(), px.clone(), px.clone(), px.clone());
        let builder = WebViewBuilder::new_with_web_context(&mut self.ctx)
            .with_additional_browser_args(self.browser_args.clone())
            .with_url(url)
            .with_bounds(logical_rect(self.rect.0, self.rect.1, self.rect.2, self.rect.3))
            .with_visible(false)
            .with_background_color((0, 0, 0, 255))
            .with_autoplay(true)
            .with_initialization_script_for_main_only(init, true)
            .with_devtools(cfg!(debug_assertions))
            .with_ipc_handler(move |req| {
                let _ = p1.send_event(Ev::SiteIpc(id, req.into_body()));
            })
            .with_navigation_handler(move |url| {
                if !platforms::is_web(&url) || p.owns(&url) || platforms::is_auth(&url) {
                    return true;
                }
                let _ = match platforms::platform_for(&url) {
                    Some(other) => p2.send_event(Ev::Navigate(other.id, url)),
                    None => p2.send_event(Ev::External(url)),
                };
                false
            })
            .with_new_window_req_handler(move |url, _features| {
                if platforms::is_auth(&url) {
                    return NewWindowResponse::Allow;
                }
                let _ = match platforms::platform_for(&url) {
                    Some(other) => p3.send_event(Ev::Navigate(other.id, url)),
                    None if platforms::is_web(&url) => p3.send_event(Ev::External(url)),
                    None => Ok(()),
                };
                NewWindowResponse::Deny
            })
            .with_document_title_changed_handler(move |t| {
                let _ = p4.send_event(Ev::Title(id, t));
            })
            .with_on_page_load_handler(move |ev, url| {
                let _ = p5.send_event(Ev::PageLoad(id, matches!(ev, PageLoadEvent::Started), url));
            })
            .with_download_started_handler(move |_url, path| {
                if let Some(name) = path.file_name().map(|n| n.to_owned()) {
                    let dir = dl_dir.lock().unwrap().clone();
                    let _ = std::fs::create_dir_all(&dir);
                    *path = dir.join(name);
                }
                true
            });

        let wv = match builder.build_as_child(&self.window) {
            Ok(wv) => wv,
            Err(e) => {
                self.toast(&format!("Couldn't open {}: {e}", p.name));
                return;
            }
        };
        let core = wv.webview();
        let mut browser_pid = 0u32;
        if unsafe { core.BrowserProcessId(&mut browser_pid) }.is_ok() {
            win::brand_browser_windows(browser_pid);
        }
        let _ = win::install_blocker(&core, wv.environment(), self.block_on.clone(), self.blocked.clone());
        let pf = px.clone();
        let _ = win::on_fullscreen_element(&core, move |on| {
            let _ = pf.send_event(Ev::ElementFullscreen(id, on));
        });
        self.sites.insert(id, wv);
    }

    fn layout(&self) {
        let scale = self.window.scale_factor();
        let size = self.window.inner_size().to_logical::<f64>(scale);
        let _ = self.shell.set_bounds(logical_rect(0.0, 0.0, size.width, size.height));
        for (id, wv) in &self.sites {
            let visible = self.page == *id && !self.limit_shown;
            if visible {
                let r = if self.element_fullscreen {
                    logical_rect(0.0, 0.0, size.width, size.height)
                } else {
                    logical_rect(self.rect.0, self.rect.1, self.rect.2, self.rect.3)
                };
                let _ = wv.set_bounds(r);
            }
            let _ = wv.set_visible(visible);
        }
    }

    fn show_page(&mut self, next: &'static str) {
        let prev = self.page;
        if prev == next && (!is_platform(next) || self.sites.contains_key(next)) {
            self.push_state();
            return;
        }
        self.page = next;
        self.hidden_since.remove(next);
        if let Some(p) = platforms::get(next) {
            if let Some(wv) = self.sites.get(next) {
                win::resume(&wv.webview());
                let _ = wv.set_memory_usage_level(MemoryUsageLevel::Normal);
            } else {
                let url = self.start_url(p);
                self.create_site(p, url);
            }
        }
        if is_platform(prev) && prev != next {
            self.hide_site(prev);
        }
        self.layout();
        if let Some(wv) = self.sites.get(next) {
            let _ = wv.focus();
        }
        self.push_state();
    }

    /// A site going out of view is paused and put to sleep, or closed outright.
    /// Never pauses, suspends or unloads a tab that currently owns picture in picture.
    fn hide_site(&mut self, id: &'static str) {
        if self.pip_tab == Some(id) {
            return;
        }
        self.hidden_since.insert(id, Instant::now());
        if self.settings.bool("unloadHidden") {
            self.sites.remove(id);
            self.info.remove(id);
            return;
        }
        let Some(wv) = self.sites.get(id) else { return };
        let pause = self.settings.bool("pauseOnSwitch");
        if pause {
            let _ = wv.evaluate_script(PAUSE_JS);
        }
        if pause && self.settings.bool("sleepHidden") {
            let _ = wv.set_memory_usage_level(MemoryUsageLevel::Low);
            let px = self.proxy.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(1500));
                let _ = px.send_event(Ev::Suspend(id));
            });
        }
    }

    fn navigate(&mut self, id: &'static str, url: &str) {
        match self.sites.get(id) {
            Some(wv) => {
                let _ = wv.load_url(url);
            }
            None => self.create_site(platforms::get(id).unwrap(), url.to_string()),
        }
        self.show_page(id);
    }

    fn active(&self) -> Option<(&'static str, &WebView)> {
        let id = self.page;
        self.sites.get(id).map(|wv| (id, wv))
    }

    fn go(&mut self, text: &str) {
        let text = text.trim();
        if text.is_empty() {
            return;
        }
        let lower = text.to_ascii_lowercase();
        let as_url = if platforms::is_web(&lower) {
            Some(text.to_string())
        } else if ["tiktok.com/", "www.tiktok.com/", "instagram.com/", "www.instagram.com/"].iter().any(|p| lower.starts_with(p)) {
            Some(format!("https://{text}"))
        } else {
            None
        };
        if let Some(url) = as_url {
            match platforms::platform_for(&url) {
                Some(p) => self.navigate(p.id, &url),
                None => win::open_external(&url),
            }
            return;
        }
        let id = if is_platform(self.page) { self.page } else {
            platforms::get(&self.settings.str("startPlatform")).map(|p| p.id).unwrap_or("tiktok")
        };
        let p = platforms::get(id).unwrap();
        let url = match text.strip_prefix('@') {
            Some(u) if !u.is_empty() && u.chars().all(|c| c.is_alphanumeric() || c == '.' || c == '_') => p.profile(u),
            _ => p.search(text),
        };
        self.navigate(id, &url);
    }

    // ---- shell messaging ------------------------------------------------------

    fn emit(&self, event: &str, data: Value) {
        let _ = self.shell.evaluate_script(&format!("window.__rd_recv({})", json!({ "event": event, "data": data })));
    }

    fn reply(&self, id: u64, data: Value) {
        let _ = self.shell.evaluate_script(&format!("window.__rd_recv({})", json!({ "reply": id, "data": data })));
    }

    fn toast(&self, msg: &str) {
        self.emit("toast", json!(msg));
    }

    fn usage_today(&self) -> Value {
        self.usage.data["days"].get(win::today()).cloned().unwrap_or(json!({ "tiktok": 0, "instagram": 0 }))
    }

    fn push_state(&mut self) {
        let (url, title, loading, back, fwd) = match self.active() {
            Some((id, wv)) => {
                let info = self.info.get(id);
                (
                    info.map(|i| i.url.clone()).unwrap_or_default(),
                    info.map(|i| i.title.clone()).unwrap_or_default(),
                    info.is_some_and(|i| i.loading),
                    wv.can_go_back().unwrap_or(false),
                    wv.can_go_forward().unwrap_or(false),
                )
            }
            None => Default::default(),
        };
        let state = json!({
            "page": self.page,
            "url": url,
            "title": title,
            "loading": loading,
            "canGoBack": back,
            "canGoForward": fwd,
            "blockedCount": self.blocked.load(Ordering::Relaxed),
            "usage": self.usage_today(),
            "limitMinutes": self.settings.get("dailyLimitMinutes").as_u64().unwrap_or(0),
            "barColor": self.info.get(self.page).map(|i| i.bar.clone()).filter(|b| !b.is_empty()),
        });
        let s = state.to_string();
        if s != self.last_state {
            self.last_state = s;
            self.emit("state", state);
        }
    }

    fn flush_downloads(&mut self) {
        if !self.dl_pending || self.dl_last_emit.elapsed() < Duration::from_millis(150) {
            return;
        }
        self.dl_pending = false;
        self.dl_last_emit = Instant::now();
        let items = self.dl.items();
        self.dl_file.data = json!({ "items": items });
        self.dl_dirty = true;
        self.emit("downloads", json!(items));
    }

    // ---- downloads -------------------------------------------------------------

    fn cookies_for(&self, platform: Option<&str>) -> Option<String> {
        let p = platforms::get(platform?)?;
        let cookies = self.shell.cookies_for_url(p.cookie_url).ok()?;
        downloads::cookies_txt(&cookies)
    }

    fn download_dir(&self) -> PathBuf {
        self.dl_dir.lock().unwrap().clone()
    }

    fn add_download(&self, url: String, platform: Option<&str>) {
        let cookies = self.cookies_for(platform);
        self.dl.add(url, platform.map(String::from), cookies, self.download_dir(), self.settings.str("ytdlpPath"));
    }

    fn download_current(&self, reply: Option<u64>) {
        let Some((id, wv)) = self.active() else {
            let msg = json!({ "ok": false, "error": "Open TikTok or Instagram first." });
            match reply {
                Some(r) => self.reply(r, msg),
                None => self.toast("Open TikTok or Instagram first."),
            }
            return;
        };
        let px = self.proxy.clone();
        let _ = wv.evaluate_script_with_callback(MEDIA_URL_JS, move |res| {
            let url = serde_json::from_str::<Option<String>>(&res).ok().flatten();
            let _ = px.send_event(Ev::MediaUrl(reply, id, url));
        });
    }

    // ---- events ----------------------------------------------------------------

    fn handle(&mut self, ev: Ev) {
        match ev {
            Ev::ShellIpc(body) => {
                if let Ok(msg) = serde_json::from_str::<Value>(&body) {
                    self.shell_command(msg);
                }
            }
            Ev::SiteIpc(id, body) => {
                let Ok(msg) = serde_json::from_str::<Value>(&body) else { return };
                match msg["t"].as_str() {
                    Some("theme") => {
                        let c = msg["bg"].as_str().unwrap_or_default();
                        // Only a computed colour such as "rgb(12, 16, 20)" is passed on.
                        let ok = c.len() < 40 && c.starts_with("rgb") && c.chars().all(|ch| ch.is_ascii_digit() || " ,.()/rgba".contains(ch));
                        if ok {
                            self.info.entry(id).or_default().bar = c.to_string();
                            self.push_state();
                        }
                    }
                    Some("pipbusy") => {
                        win::pip_busy();
                        return;
                    }
                    Some("pipsettled") => {
                        win::pip_settled();
                        return;
                    }
                    Some("pipstate") => {
                        let open = msg["open"].as_bool().unwrap_or(false);
                        if open {
                            self.pip_tab = Some(id);
                            pip_overlay::set_state(
                                true,
                                msg["liked"].as_bool().unwrap_or(false),
                                msg["saved"].as_bool().unwrap_or(false),
                                msg["canLike"].as_bool().unwrap_or(false),
                                msg["canSave"].as_bool().unwrap_or(false),
                            );
                        } else if self.pip_tab == Some(id) || self.pip_tab.is_none() {
                            self.pip_tab = None;
                            pip_overlay::set_state(false, false, false, false, false);
                        }
                        return;
                    }
                    Some("hidden") => {
                        self.blocked.fetch_add(msg["n"].as_u64().unwrap_or(0).min(100), Ordering::Relaxed);
                    }
                    Some("url") => {
                        if let Some(u) = msg["u"].as_str() {
                            if platforms::is_web(u) {
                                self.info.entry(id).or_default().url = u.to_string();
                            }
                        }
                    }
                    // A download button on a post or video was clicked.
                    Some("dl") => {
                        let url = msg["url"].as_str().unwrap_or("").to_string();
                        let pictures: Vec<String> = msg["images"]
                            .as_array()
                            .map(|a| a.iter().filter_map(|v| v.as_str()).filter(|u| platforms::is_media_url(u)).take(60).map(String::from).collect())
                            .unwrap_or_default();
                        let video = msg["video"].as_bool().unwrap_or(false) && platforms::is_post_url(&url);
                        if !pictures.is_empty() {
                            let name = msg["name"].as_str().unwrap_or("").to_string();
                            let n = pictures.len();
                            self.dl.add_pictures(url.clone(), Some(id.into()), name, pictures, self.download_dir(), self.settings.str("ytdlpPath"));
                            if !video {
                                self.toast(&format!("Downloading {n} picture{}", if n == 1 { "" } else { "s" }));
                            }
                        }
                        if video {
                            self.add_download(url, Some(id));
                            self.toast("Downloading video");
                        } else if msg["images"].as_array().is_none_or(|a| a.is_empty()) {
                            self.toast("Couldn't find anything to download in this post");
                        }
                    }
                    Some("key") if self.page == id => {
                        let k = msg["k"].as_str().unwrap_or("").to_string();
                        self.key(&k);
                    }
                    _ => {}
                }
            }
            Ev::Title(id, t) => self.info.entry(id).or_default().title = t,
            Ev::PageLoad(id, started, url) => {
                let i = self.info.entry(id).or_default();
                i.loading = started;
                if platforms::is_web(&url) {
                    i.url = url;
                }
            }
            Ev::Navigate(id, url) => self.navigate(id, &url),
            Ev::External(url) => {
                if platforms::is_web(&url) {
                    win::open_external(&url);
                }
            }
            Ev::ElementFullscreen(id, on) => {
                if self.page == id {
                    self.element_fullscreen = on;
                    self.window.set_fullscreen(if on { Some(Fullscreen::Borderless(None)) } else { None });
                    self.layout();
                }
            }
            Ev::Downloads => self.dl_pending = true,
            Ev::Reply(id, v) => self.reply(id, v),
            Ev::UpdateFound(rel) => {
                let fresh = self.update.as_ref().map(|u| u.version != rel.version).unwrap_or(true);
                self.emit("update", rel.to_json());
                if fresh {
                    self.toast(&format!("RotMaxxing {} is available. Click Update in the bar to install it.", rel.version));
                }
                self.update = Some(rel);
            }
            Ev::Quit => {}
            Ev::PipAction(kind) => {
                let tab = self.pip_tab.unwrap_or(self.page);
                if let Some(wv) = self.sites.get(tab) {
                    let js = format!("window.__rdPipAction && window.__rdPipAction({kind:?})");
                    win::eval_with_gesture(&wv.webview(), &js);
                }
                return;
            }
            Ev::MediaUrl(reply, id, url) => {
                let res = match url {
                    Some(u) => {
                        self.add_download(u.clone(), Some(id));
                        json!({ "ok": true, "url": u })
                    }
                    None => json!({ "ok": false, "error": "No post found on screen. Open a post, or paste its link in Downloads." }),
                };
                match reply {
                    Some(r) => self.reply(r, res),
                    None => self.toast(if res["ok"] == true { "Added to downloads" } else { res["error"].as_str().unwrap_or("") }),
                }
            }
            Ev::Suspend(id) => {
                if self.page != id && self.pip_tab != Some(id) {
                    if let Some(wv) = self.sites.get(id) {
                        win::suspend(&wv.webview());
                    }
                }
                return;
            }
        }
        self.push_state();
    }

    fn key(&mut self, k: &str) {
        match k {
            "tiktok" | "instagram" | "downloads" | "settings" => {
                let p: &'static str = match k { "tiktok" => "tiktok", "instagram" => "instagram", "downloads" => "downloads", _ => "settings" };
                self.show_page(p);
            }
            "address" => {
                let _ = self.shell.focus();
                self.emit("focus-address", Value::Null);
            }
            "download" => self.download_current(None),
            "pip" => {
                if let Some((_, wv)) = self.active() {
                    win::eval_with_gesture(&wv.webview(), PIP_JS);
                }
            }
            "reload" | "back" | "forward" => self.nav(k),
            "fullscreen" => {
                let fs = self.window.fullscreen().is_some();
                self.window.set_fullscreen(if fs { None } else { Some(Fullscreen::Borderless(None)) });
            }
            _ => {}
        }
    }

    fn nav(&mut self, action: &str) {
        let Some((id, wv)) = self.active() else { return };
        let _ = match action {
            "back" => wv.go_back(),
            "forward" => wv.go_forward(),
            "reload" => wv.reload(),
            "stop" => wv.evaluate_script("window.stop()"),
            "home" => {
                let url = self.start_url(platforms::get(id).unwrap());
                wv.load_url(&url)
            }
            "following" => wv.load_url(platforms::get(id).unwrap().following),
            _ => Ok(()),
        };
    }

    fn shell_command(&mut self, msg: Value) {
        let id = msg["id"].as_u64();
        let arg = &msg["arg"];
        let reply = |app: &App, v: Value| {
            if let Some(i) = id {
                app.reply(i, v);
            }
        };
        match msg["cmd"].as_str().unwrap_or("") {
            "init" => {
                let platforms: Vec<Value> = platforms::ALL.iter().map(|p| json!({ "id": p.id, "name": p.name })).collect();
                reply(self, json!({
                    "settings": self.settings.data,
                    "platforms": platforms,
                    "downloads": self.dl.items(),
                    "downloadDir": self.download_dir(),
                    "usageDays": self.usage.data["days"],
                    "version": update::CURRENT,
                    "update": self.update.as_ref().map(|u| u.to_json()),
                }));
                let start: &'static str = start_override()
                    .unwrap_or_else(|| platforms::get(&self.settings.str("startPlatform")).map(|p| p.id).unwrap_or("tiktok"));
                self.page = "settings"; // force the first show_page to run
                self.show_page(start);
            }
            "content-rect" => {
                let f = |k: &str| arg[k].as_f64().unwrap_or(0.0);
                self.rect = (f("x"), f("y"), f("width"), f("height"));
                self.layout();
            }
            "show" => {
                if let Some(p) = arg.as_str() {
                    self.key(p);
                }
            }
            "nav" => self.nav(arg.as_str().unwrap_or("")),
            "go" => self.go(arg.as_str().unwrap_or("")),
            "download-current" => self.download_current(id),
            "download-url" => {
                let url = arg.as_str().unwrap_or("").trim().to_string();
                if platforms::is_web(&url) {
                    let p = platforms::platform_for(&url).map(|p| p.id);
                    self.add_download(url, p);
                    reply(self, json!({ "ok": true }));
                } else {
                    reply(self, json!({ "ok": false, "error": "That is not a valid link." }));
                }
            }
            "download-cancel" => self.dl.cancel(arg.as_str().unwrap_or("")),
            "download-retry" => {
                let did = arg.as_str().unwrap_or("");
                let cookies = self.cookies_for(self.dl.platform_of(did).as_deref());
                self.dl.retry(did, cookies, self.download_dir(), self.settings.str("ytdlpPath"));
            }
            "download-clear" => self.dl.clear_finished(),
            "show-file" => match self.dl.first_file(arg.as_str().unwrap_or("")) {
                Some(f) => win::show_in_folder(&f),
                None => win::open_external(&self.download_dir().to_string_lossy()),
            },
            "open-download-dir" => {
                let d = self.download_dir();
                let _ = std::fs::create_dir_all(&d);
                win::open_external(&d.to_string_lossy());
            }
            "pip" => {
                self.key("pip");
                reply(self, json!("ok"));
            }
            "open-external" => {
                if let Some((id, _)) = self.active() {
                    if let Some(i) = self.info.get(id) {
                        if platforms::is_web(&i.url) {
                            win::open_external(&i.url);
                        }
                    }
                }
            }
            "set-settings" => {
                let before = self.settings.get("filters").clone();
                store::merge(&mut self.settings.data, arg);
                self.settings.touch();
                self.block_on.store(self.settings.bool("blockTrackers"), Ordering::Relaxed);
                self.auto_update.store(self.settings.bool("checkUpdates"), Ordering::Relaxed);
                let filters = self.settings.get("filters").clone();
                if filters != before {
                    let js = format!("window.__rdSetFilters && window.__rdSetFilters({filters})");
                    for wv in self.sites.values() {
                        let _ = wv.evaluate_script(&js);
                    }
                }
                reply(self, self.settings.data.clone());
            }
            "choose-download-dir" => {
                let current = self.download_dir().to_string_lossy().to_string();
                let picked = win::pick_folder(self.hwnd, &current);
                if let Some(dir) = &picked {
                    store::merge(&mut self.settings.data, &json!({ "downloadDir": dir }));
                    self.settings.touch();
                    *self.dl_dir.lock().unwrap() = PathBuf::from(dir);
                }
                reply(self, json!(picked));
            }
            "update-check" => {
                let Some(rid) = id else { return };
                let px = self.proxy.clone();
                std::thread::spawn(move || {
                    let v = match update::check() {
                        Ok(Some(rel)) => {
                            let v = json!({ "ok": true, "update": rel.to_json() });
                            let _ = px.send_event(Ev::UpdateFound(rel));
                            v
                        }
                        Ok(None) => json!({ "ok": true, "update": null }),
                        Err(e) => json!({ "ok": false, "error": e }),
                    };
                    let _ = px.send_event(Ev::Reply(rid, v));
                });
            }
            "update-install" => {
                let Some(rel) = self.update.clone() else { return reply(self, json!({ "ok": false, "error": "No update found yet" })) };
                if !update::installed_copy() {
                    // The standalone exe: there is nothing to install over, so show the release.
                    win::open_external(&rel.page);
                    return reply(self, json!({ "ok": true, "opened": true }));
                }
                let notes: String = rel.notes.lines().filter(|l| !l.trim().is_empty() && !l.starts_with("Download ")).take(8).collect::<Vec<_>>().join("\n");
                let text = format!(
                    "RotMaxxing {} is available (you have {}).\n\n{}\n\nRotMaxxing will close, install it and open again. Install now?",
                    rel.version, update::CURRENT, notes.replace("**", "").replace("## ", "")
                );
                if !win::ask(self.hwnd, "Update RotMaxxing", &text) {
                    return reply(self, json!({ "ok": false, "cancelled": true }));
                }
                let Some(rid) = id else { return };
                self.toast(&format!("Downloading RotMaxxing {}…", rel.version));
                let px = self.proxy.clone();
                std::thread::spawn(move || {
                    let res = update::download(&rel).and_then(|msi| update::install_after_exit(&msi));
                    match res {
                        Ok(()) => {
                            let _ = px.send_event(Ev::Reply(rid, json!({ "ok": true })));
                            std::thread::sleep(Duration::from_millis(300));
                            let _ = px.send_event(Ev::Quit);
                        }
                        Err(e) => {
                            let _ = px.send_event(Ev::Reply(rid, json!({ "ok": false, "error": e })));
                        }
                    }
                });
            }
            "ytdlp-status" | "ytdlp-fetch" => {
                let Some(rid) = id else { return };
                let fetch = msg["cmd"] == "ytdlp-fetch";
                let (dl, custom, px) = (self.dl.clone(), self.settings.str("ytdlpPath"), self.proxy.clone());
                std::thread::spawn(move || {
                    let v = if fetch {
                        match dl.fetch_ytdlp() {
                            Ok(y) => json!({ "ok": true, "path": y.path, "version": y.version }),
                            Err(e) => json!({ "ok": false, "error": e }),
                        }
                    } else {
                        dl.find_ytdlp(&custom).map(|y| json!({ "path": y.path, "version": y.version })).unwrap_or(Value::Null)
                    };
                    let _ = px.send_event(Ev::Reply(rid, v));
                });
            }
            "sign-out" => {
                let Some(p) = platforms::get(arg.as_str().unwrap_or("")) else { return reply(self, json!(false)) };
                let ok = win::confirm(
                    self.hwnd,
                    &format!("Sign out of {}?", p.name),
                    &format!("This removes the {} cookies RotMaxxing keeps on this computer.", p.name),
                );
                if ok {
                    if let Ok(cookies) = self.shell.cookies_for_url(p.cookie_url) {
                        for c in &cookies {
                            let _ = self.shell.delete_cookie(c);
                        }
                    }
                    let url = self.start_url(p);
                    if let Some(wv) = self.sites.get(p.id) {
                        let _ = wv.load_url(&url);
                    }
                }
                reply(self, json!(ok));
            }
            "limit-snooze" => {
                let min = arg.as_u64().unwrap_or(5);
                self.snooze_until = Instant::now() + Duration::from_secs(min * 60);
                self.limit_shown = false;
                self.layout();
            }
            "limit-close" => {
                self.limit_shown = false;
                self.snooze_until = Instant::now() + Duration::from_secs(60);
                for wv in self.sites.values() {
                    let _ = wv.evaluate_script(PAUSE_JS);
                }
                self.show_page("downloads");
            }
            "key" => {
                let k = arg.as_str().unwrap_or("").to_string();
                self.key(&k);
            }
            _ => {}
        }
    }

    // ---- screen time -------------------------------------------------------------

    fn tick(&mut self) {
        const TICK: u64 = 5;
        self.next_tick = Instant::now() + Duration::from_secs(TICK);
        self.settings.save_if_dirty();
        if self.dl_dirty {
            self.dl_dirty = false;
            self.dl_file.touch();
            self.dl_file.save_if_dirty();
        }
        self.close_stale_sites();
        if !is_platform(self.page) || self.limit_shown || !win::is_foreground(self.hwnd) || self.window.is_minimized() {
            self.push_state();
            return;
        }
        let today = win::today();
        let days = self.usage.data["days"].as_object_mut().unwrap();
        let day = days.entry(today.clone()).or_insert_with(|| json!({ "tiktok": 0, "instagram": 0 }));
        day[self.page] = json!(day[self.page].as_u64().unwrap_or(0) + TICK);
        let total = day["tiktok"].as_u64().unwrap_or(0) + day["instagram"].as_u64().unwrap_or(0);
        while days.len() > 60 {
            let oldest = days.keys().min().cloned().unwrap();
            days.remove(&oldest);
        }
        self.usage.touch();
        self.usage.save_if_dirty();

        let limit = self.settings.get("dailyLimitMinutes").as_u64().unwrap_or(0);
        if limit > 0 && total >= limit * 60 && Instant::now() > self.snooze_until {
            self.limit_shown = true;
            if let Some((_, wv)) = self.active() {
                let _ = wv.evaluate_script(PAUSE_JS);
            }
            self.layout();
            self.emit("limit-reached", json!({ "minutes": total / 60 }));
        }
        self.push_state();
    }

    /// An app left hidden longer than "closeHiddenAfter" minutes is closed: its
    /// whole renderer process goes away (about 70-120 MB measured), and it
    /// reloads when you switch back.
    fn close_stale_sites(&mut self) {
        let minutes = self.settings.get("closeHiddenAfter").as_u64().unwrap_or(0);
        if minutes == 0 {
            return;
        }
        let limit = Duration::from_secs(minutes * 60);
        let stale: Vec<&'static str> = self
            .hidden_since
            .iter()
            .filter(|(id, since)| **id != self.page && self.pip_tab != Some(**id) && since.elapsed() >= limit)
            .map(|(id, _)| *id)
            .collect();
        for id in stale {
            self.hidden_since.remove(id);
            self.sites.remove(id);
            self.info.remove(id);
        }
    }

    /// While minimized, the visible app is asked to trim its memory too (it
    /// keeps running, so audio carries on).
    fn on_minimize_change(&mut self) {
        let min = self.window.is_minimized();
        if min == self.minimized {
            return;
        }
        self.minimized = min;
        if let Some((_, wv)) = self.active() {
            let _ = wv.set_memory_usage_level(if min { MemoryUsageLevel::Low } else { MemoryUsageLevel::Normal });
        }
    }

    fn remember_window(&mut self) {
        if self.window.fullscreen().is_some() || self.window.is_minimized() {
            return;
        }
        let scale = self.window.scale_factor();
        let maximized = self.window.is_maximized();
        let mut w = json!({ "maximized": maximized });
        if !maximized {
            let size = self.window.inner_size().to_logical::<f64>(scale);
            if let Ok(pos) = self.window.outer_position() {
                let pos = pos.to_logical::<f64>(scale);
                w = json!({ "x": pos.x, "y": pos.y, "width": size.width, "height": size.height, "maximized": false });
            }
        } else if let Some(prev) = self.settings.get("window").as_object() {
            let mut prev = prev.clone();
            prev.insert("maximized".into(), json!(true));
            w = Value::Object(prev);
        }
        store::merge(&mut self.settings.data, &json!({ "window": w }));
        self.settings.touch();
    }

    fn save_all(&mut self) {
        self.settings.save_if_dirty();
        self.usage.save_if_dirty();
        self.dl_file.data = json!({ "items": self.dl.items() });
        self.dl_file.touch();
        self.dl_file.save_if_dirty();
    }
}

fn main() {
    win::set_process_app_id();
    let event_loop = EventLoopBuilder::<Ev>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    store::migrate_old_name();
    let cfg = store::config_dir();
    let settings = JsonFile::load(cfg.join("settings.json"), store::defaults());
    let usage = JsonFile::load(cfg.join("usage.json"), json!({ "days": {} }));
    let dl_file = JsonFile::load(cfg.join("downloads.json"), json!({ "items": [] }));
    let saved: Vec<downloads::Item> = serde_json::from_value(dl_file.data["items"].clone()).unwrap_or_default();

    let mut wb = WindowBuilder::new()
        .with_title("RotMaxxing")
        .with_min_inner_size(LogicalSize::new(720.0, 500.0))
        .with_inner_size(LogicalSize::new(1280.0, 820.0))
        .with_window_icon(Icon::from_resource(1, None).ok()); // the logo embedded in the exe
    let w = settings.get("window");
    if let (Some(width), Some(height)) = (w["width"].as_f64(), w["height"].as_f64()) {
        wb = wb.with_inner_size(LogicalSize::new(width, height));
        if let (Some(x), Some(y)) = (w["x"].as_f64(), w["y"].as_f64()) {
            wb = wb.with_position(LogicalPosition::new(x, y));
        }
    }
    wb = wb.with_maximized(w["maximized"].as_bool().unwrap_or(false));
    let window = wb.build(&event_loop).expect("window");
    let hwnd = window.hwnd();
    win::set_window_app_id(windows::Win32::Foundation::HWND(hwnd as _));

    // Fixed for the whole session: every view in one WebView2 environment must
    // be created with the same flags.
    let args = browser_args(settings.bool("lowMemory"));
    let mut ctx = WebContext::new(Some(store::data_dir().join("WebView2")));
    let sp = proxy.clone();
    let size = window.inner_size().to_logical::<f64>(window.scale_factor());
    let shell = WebViewBuilder::new_with_web_context(&mut ctx)
        .with_additional_browser_args(args.clone())
        .with_custom_protocol("rotmaxxing".into(), |_, req| serve(req.uri().path()))
        .with_url(format!("{SHELL_ORIGIN}/index.html"))
        .with_bounds(logical_rect(0.0, 0.0, size.width, size.height))
        .with_background_color((15, 15, 18, 255))
        .with_browser_accelerator_keys(false)
        .with_default_context_menus(cfg!(debug_assertions))
        .with_devtools(cfg!(debug_assertions))
        .with_navigation_handler(|url| url.starts_with(SHELL_ORIGIN))
        .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
        .with_ipc_handler(move |req| {
            if req.uri().to_string().starts_with(SHELL_ORIGIN) {
                let _ = sp.send_event(Ev::ShellIpc(req.into_body()));
            }
        })
        .build_as_child(&window)
        .expect("WebView2 runtime is required");

    let dl_dir = match settings.str("downloadDir") {
        d if !d.is_empty() => PathBuf::from(d),
        _ => std::env::var_os("USERPROFILE").map(PathBuf::from).unwrap_or_default().join("Downloads").join("RotMaxxing"),
    };
    let np = proxy.clone();
    let dl = downloads::Downloads::new(saved, store::data_dir().join("bin"), Arc::new(move || {
        let _ = np.send_event(Ev::Downloads);
    }));
    let pp = proxy.clone();
    pip_overlay::init(move |kind| {
        let _ = pp.send_event(Ev::PipAction(kind));
    });

    let mut app = App {
        hwnd,
        block_on: Arc::new(AtomicBool::new(settings.bool("blockTrackers"))),
        window,
        ctx,
        shell,
        sites: HashMap::new(),
        info: HashMap::new(),
        page: "tiktok",
        rect: (76.0, 52.0, size.width - 76.0, size.height - 78.0),
        proxy,
        browser_args: args,
        minimized: false,
        hidden_since: HashMap::new(),
        settings,
        usage,
        dl_file,
        dl,
        dl_dir: Arc::new(Mutex::new(dl_dir)),
        dl_pending: false,
        dl_last_emit: Instant::now(),
        dl_dirty: false,
        blocked: Arc::new(AtomicU64::new(0)),
        element_fullscreen: false,
        limit_shown: false,
        snooze_until: Instant::now(),
        next_tick: Instant::now() + Duration::from_secs(5),
        last_state: String::new(),
        update: None,
        auto_update: Arc::new(AtomicBool::new(true)),
        pip_tab: None,
    };
    app.auto_update.store(app.settings.bool("checkUpdates"), Ordering::Relaxed);
    // Look for a new release shortly after starting, then every six hours.
    {
        let (px, on) = (app.proxy.clone(), app.auto_update.clone());
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(8));
            loop {
                if on.load(Ordering::Relaxed) {
                    if let Ok(Some(rel)) = update::check() {
                        let _ = px.send_event(Ev::UpdateFound(rel));
                    }
                }
                std::thread::sleep(Duration::from_secs(6 * 3600));
            }
        });
    }

    event_loop.run(move |event, _, control_flow| {
        match event {
            Event::NewEvents(StartCause::ResumeTimeReached { .. }) if Instant::now() >= app.next_tick => app.tick(),
            Event::WindowEvent { event, .. } => match event {
                WindowEvent::CloseRequested => {
                    app.save_all();
                    app.sites.clear();
                    *control_flow = ControlFlow::Exit;
                    return;
                }
                WindowEvent::Resized(_) => {
                    app.layout();
                    app.remember_window();
                    app.on_minimize_change();
                }
                WindowEvent::Moved(_) => app.remember_window(),
                _ => {}
            },
            Event::UserEvent(Ev::Quit) => {
                app.save_all();
                app.sites.clear();
                *control_flow = ControlFlow::Exit;
                return;
            }
            Event::UserEvent(ev) => app.handle(ev),
            Event::MainEventsCleared => app.flush_downloads(),
            _ => {}
        }
        let mut wake = app.next_tick;
        if app.dl_pending {
            wake = wake.min(app.dl_last_emit + Duration::from_millis(160));
        }
        *control_flow = ControlFlow::WaitUntil(wake);
    });
}
