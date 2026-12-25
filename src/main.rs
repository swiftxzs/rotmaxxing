#![windows_subsystem = "windows"]
//! RotMaxxing: TikTok and Instagram in one light Windows app. The app chrome
//! (bottom bar, Settings, Downloads, daily limit dialog) is rendered natively
//! in Rust with `egui`, and only the two websites run in WebView2 views
//! sharing one browser process.

mod downloads;
mod egui_gdi;
mod http;
mod ipc;
mod native_window;
mod pip_overlay;
mod platforms;
mod store;
mod ui;
mod update;
mod webview;
mod win;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use ipc::SiteMsg;
use native_window::{EventProxy, NativeWindow, WinEvent, WindowInit};
use platforms::Platform;
use serde_json::{json, Value};
use store::{DownloadQuality, DownloadsFileData, Settings, TypedJsonFile, UsageData, WindowState};
use ui::{UiCmd, UiSnapshot, UiState, DOCK_HEIGHT};
use webview::{SiteCallbacks, SiteWebView, WebEnv};
use windows::Win32::Foundation::RECT;

const TIKTOK_JS: &str = include_str!("../ui/dist/tiktok.js");
const INSTAGRAM_JS: &str = include_str!("../ui/dist/instagram.js");

const PAUSE_JS: &str = r#"document.querySelectorAll("video,audio").forEach(m=>{try{m.pause()}catch(e){}})"#;
const MUTE_JS: &str = r#"document.querySelectorAll("video,audio").forEach(m=>{try{if(!m.muted){m.__rdBlurMuted=true;m.muted=true}}catch(e){}})"#;
const UNMUTE_JS: &str = r#"document.querySelectorAll("video,audio").forEach(m=>{try{if(m.__rdBlurMuted){m.muted=false;m.__rdBlurMuted=false}}catch(e){}})"#;

const PIP_JS: &str = r#"(async () => {
  if (document.pictureInPictureElement) { await document.exitPictureInPicture(); return 'exit'; }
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

const MEDIA_URL_JS: &str = r#"(() => {
  const href = location.href;
  if (/tiktok\.com\/@[^/]+\/(video|photo|story)\/\d+/.test(href) ||
      /instagram\.com\/(?:[^/]+\/)?(p|reel|reels|tv|stories)\/[^/?#]+/.test(href)) return href.split('?')[0];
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
    SiteIpc(&'static str, String),
    Title(&'static str, String),
    PageLoad(&'static str, bool, String),
    Navigate(&'static str, String),
    RedirectInPlace(&'static str, String),
    External(String),
    ElementFullscreen(&'static str, bool),
    Downloads,
    MediaUrl(&'static str, Option<String>),
    Suspend(&'static str),
    YtdlpStatus(Option<(String, String)>, Option<String>),
    YtdlpProgress(f32),
    YtdlpFetchDone(Result<(String, String), String>),
    UpdateFound(update::Release),
    UpdateCheckDone(Result<Option<update::Release>, String>),
    UpdateInstallDone(Result<(), String>),
    Quit,
    PipAction(String),
    Helper(&'static str),
    HostKey(&'static str),
    ProcessFailed(&'static str, bool),
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum LimitScope {
    #[default]
    None,
    Combined,
    TikTok,
    Instagram,
    Quiet,
}

#[derive(Default)]
struct SiteInfo {
    url: String,
    title: String,
    loading: bool,
    bar: String,
}

struct App {
    window: NativeWindow,
    hwnd: isize,
    web_env: WebEnv,
    profile: String,
    profiles: Vec<String>,
    profile_dir: PathBuf,
    gui: egui_gdi::EguiGdi,
    ui_state: UiState,
    sites: HashMap<&'static str, SiteWebView>,
    info: HashMap<&'static str, SiteInfo>,
    page: &'static str,
    split_view: bool,
    always_on_top: bool,
    speed: f32,
    proxy: EventProxy<Ev>,
    minimized: bool,
    in_tray: bool,
    blurred: bool,
    ytdlp_checked: bool,
    hidden_since: HashMap<&'static str, Instant>,
    settings: TypedJsonFile<Settings>,
    usage: TypedJsonFile<UsageData>,
    dl_file: TypedJsonFile<DownloadsFileData>,
    dl: downloads::Downloads,
    dl_items: Vec<downloads::Item>,
    history: Vec<(String, String)>,
    dl_dir: Arc<Mutex<PathBuf>>,
    dl_pending: bool,
    dl_last_emit: Instant,
    dl_dirty: bool,
    blocked: Arc<AtomicU64>,
    block_on: Arc<AtomicBool>,
    ram_saver: Arc<AtomicBool>,
    dms_only_ig: Arc<AtomicBool>,
    element_fullscreen: bool,
    limit_shown: bool,
    limit_scope: LimitScope,
    limit_reason: String,
    snooze_combined: Instant,
    snooze_tiktok: Instant,
    snooze_instagram: Instant,
    snooze_quiet: Instant,
    ig_dms_redirect_at: Option<Instant>,
    ig_dms_redirect_count: u8,
    prev_clip_watcher: bool,
    next_tick: Instant,
    usage_saved: Instant,
    update: Option<update::Release>,
    auto_update: Arc<AtomicBool>,
    pip_tab: Option<&'static str>,
    last_crash_reload: HashMap<&'static str, (Instant, u8)>,
    last_clip_seq: u32,
    closing: bool,
    _instance_guard: Option<isize>,
}

fn browser_args(low_memory: bool, ram_saver: bool, disable_gpu: bool, proxy: &str) -> String {
    let mut features = String::from(
        "msWebOOUI,msPdfOOUI,msSmartScreenProtection,BackForwardCache,MediaRouter,GlobalMediaControlsCastStartStop,CastMediaRouteProvider",
    );
    if ram_saver {
        features.push_str(",PreloadMediaEngagementData,Prerender2,SpeculationRulesPrefetchFuture");
    }
    let mut a = format!(
        "--disable-features={features} \
         --autoplay-policy=no-user-gesture-required \
         --disable-background-timer-throttling \
         --disable-backgrounding-occluded-windows"
    );
    if low_memory || ram_saver {
        a.push_str(" --enable-low-end-device-mode");
    }
    if ram_saver {
        a.push_str(
            " --renderer-process-limit=1 \
             --js-flags=--max-old-space-size=256 \
             --disk-cache-size=33554432 \
             --media-cache-size=33554432",
        );
    }
    if disable_gpu {
        a.push_str(" --disable-gpu");
    }
    let proxy = proxy.trim();
    if !proxy.is_empty() && !proxy.contains(['"', '\'', ' ', '\n', '\r']) {
        a.push_str(" --proxy-server=");
        a.push_str(proxy);
    }
    if let Ok(extra) = std::env::var("ROTMAXXING_EXTRA_ARGS") {
        a.push(' ');
        a.push_str(&extra);
    }
    a
}

fn start_override() -> Option<&'static str> {
    let arg = std::env::args().find_map(|a| a.strip_prefix("--start=").map(String::from))?;
    ["tiktok", "instagram", "downloads", "settings"].into_iter().find(|p| *p == arg)
}

fn profile_arg() -> String {
    std::env::args()
        .find_map(|a| a.strip_prefix("--profile=").map(String::from))
        .map(|s| store::sanitize_profile_name(&s))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "default".into())
}

fn is_platform(p: &str) -> bool {
    platforms::get(p).is_some()
}

fn parse_hhmm(s: &str) -> Option<u16> {
    let (h, m) = s.trim().split_once(':')?;
    let h: u16 = h.parse().ok()?;
    let m: u16 = m.parse().ok()?;
    (h < 24 && m < 60).then_some(h * 60 + m)
}

fn in_quiet_hours(start: &str, end: &str, now: u16) -> bool {
    let (Some(s), Some(e)) = (parse_hhmm(start), parse_hhmm(end)) else { return false };
    if s == e {
        return false;
    }
    if s < e { now >= s && now < e } else { now >= s || now < e }
}

fn decode_base64(input: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(input.len() * 3 / 4);
    let mut buf: u32 = 0;
    let mut bits: u32 = 0;
    for b in input.bytes() {
        let val = match b {
            b'A'..=b'Z' => (b - b'A') as u32,
            b'a'..=b'z' => (b - b'a' + 26) as u32,
            b'0'..=b'9' => (b - b'0' + 52) as u32,
            b'+' => 62,
            b'/' => 63,
            _ => continue,
        };
        buf = (buf << 6) | val;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((buf >> bits) & 0xFF) as u8);
        }
    }
    out
}

fn dir_size(p: &std::path::Path) -> u64 {
    let Ok(rd) = std::fs::read_dir(p) else { return 0 };
    let mut total = 0;
    for e in rd.flatten() {
        let path = e.path();
        if let Ok(m) = e.metadata() {
            total += if m.is_dir() { dir_size(&path) } else { m.len() };
        }
    }
    total
}

impl App {
    // ---- views ---------------------------------------------------------------

    fn start_url(&self, p: &Platform) -> String {
        if p.id == "instagram" && self.settings.data.filters.dms_only_instagram {
            return platforms::INSTAGRAM_DMS.to_string();
        }
        let pref = if p.id == "tiktok" {
            self.settings.data.start_page.tiktok.as_str()
        } else {
            self.settings.data.start_page.instagram.as_str()
        };
        if pref == "following" { p.following } else { p.home }.to_string()
    }

    fn site_rect(&self, id: &str) -> RECT {
        let (pw, ph) = self.window.inner_size();
        let w = pw as i32;
        let h = ph as i32;
        if self.element_fullscreen {
            return RECT { left: 0, top: 0, right: w, bottom: h };
        }
        let dock_px = (DOCK_HEIGHT * self.window.scale_factor()).round() as i32;
        let top_h = (h - dock_px).max(0);
        if self.split_view {
            let half = w / 2;
            if id == "instagram" {
                RECT { left: half, top: 0, right: w, bottom: top_h }
            } else {
                RECT { left: 0, top: 0, right: half, bottom: top_h }
            }
        } else {
            RECT { left: 0, top: 0, right: w, bottom: top_h }
        }
    }

    fn create_site(&mut self, p: &'static Platform, url: String) {
        let id = p.id;
        let env = match self.web_env.get_or_init() {
            Ok(e) => e,
            Err(e) => {
                self.toast(&format!("Couldn't start WebView2: {e}"));
                return;
            }
        };
        let px = self.proxy.clone();
        let defaults = serde_json::to_string(&self.settings.data.filters).unwrap_or_else(|_| "{}".into());
        let custom_css = std::fs::read_to_string(store::config_dir().join("custom.css")).unwrap_or_default();
        let custom_js = if custom_css.trim().is_empty() {
            String::new()
        } else {
            format!("window.__RD_CUSTOM_CSS = {};\n", json!(custom_css))
        };
        let ram_js = if self.settings.data.ram_saver { "window.__RD_RAM_SAVER = true;\n" } else { "" };
        let site_js = if id == "tiktok" { TIKTOK_JS } else { INSTAGRAM_JS };
        let init = format!("window.__RD_DEFAULT_FILTERS = {defaults};\n{ram_js}{custom_js}{site_js}");
        let dl_dir = self.dl_dir.clone();
        let dms_only_ig = self.dms_only_ig.clone();

        let (p1, p2, p3, p4, p5, p6, p7) = (
            px.clone(),
            px.clone(),
            px.clone(),
            px.clone(),
            px.clone(),
            px.clone(),
            px.clone(),
        );
        let bounds = self.site_rect(id);
        let callbacks = SiteCallbacks {
            on_ipc: Box::new(move |body| {
                let _ = p1.send_event(Ev::SiteIpc(id, body));
            }),
            allow_ipc_source: Box::new(move |src| platforms::is_web(src) && p.owns(src)),
            on_nav_start: Box::new(move |url| {
                if !platforms::is_web(url) || platforms::is_auth(url) {
                    return true;
                }
                if p.owns(url) {
                    if id == "instagram" && dms_only_ig.load(Ordering::Relaxed) && !platforms::is_instagram_dms_allowed(url) {
                        let _ = p2.send_event(Ev::RedirectInPlace("instagram", platforms::INSTAGRAM_DMS.to_string()));
                        return false;
                    }
                    return true;
                }
                let _ = match platforms::platform_for(url) {
                    Some(other) => p2.send_event(Ev::Navigate(other.id, url.to_string())),
                    None => p2.send_event(Ev::External(url.to_string())),
                };
                false
            }),
            on_page_load: Box::new(move |started, url| {
                let _ = p5.send_event(Ev::PageLoad(id, started, url));
            }),
            on_new_window: Box::new(move |url| {
                if platforms::is_auth(url) {
                    return true;
                }
                let _ = match platforms::platform_for(url) {
                    Some(other) => p3.send_event(Ev::Navigate(other.id, url.to_string())),
                    None if platforms::is_web(url) => p3.send_event(Ev::External(url.to_string())),
                    None => Ok(()),
                };
                false
            }),
            on_title: Box::new(move |t| {
                let _ = p4.send_event(Ev::Title(id, t));
            }),
            on_accelerator: Box::new(move |vk| {
                // Handle app-shell & navigation shortcuts natively even when a page is loading or offline.
                let (ctrl, alt, shift) = unsafe {
                    use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_CONTROL, VK_MENU, VK_SHIFT};
                    (
                        (GetKeyState(VK_CONTROL.0 as i32) as u16 & 0x8000) != 0,
                        (GetKeyState(VK_MENU.0 as i32) as u16 & 0x8000) != 0,
                        (GetKeyState(VK_SHIFT.0 as i32) as u16 & 0x8000) != 0,
                    )
                };
                let act: Option<&'static str> = match vk {
                    0x7A if !ctrl && !alt => Some("fullscreen"),
                    0x74 if !ctrl && !alt => Some("reload"),
                    0x25 if alt && !ctrl => Some("back"),
                    0x27 if alt && !ctrl => Some("forward"),
                    _ if ctrl && !alt => match (shift, vk) {
                        (false, 0x31) => Some("tiktok"),
                        (false, 0x32) => Some("instagram"),
                        (false, 0x33) => Some("downloads"),
                        (false, 0xBC) => Some("settings"),
                        (false, 0x4C) => Some("address"),
                        (false, 0x52) => Some("reload"),
                        (true, 0x44) => Some("download_clipboard"),
                        (true, 0x54) => Some("topmost"),
                        (true, 0x56) => Some("splitview"),
                        _ => None,
                    },
                    _ => None,
                };
                if let Some(k) = act {
                    let _ = p6.send_event(Ev::HostKey(k));
                    true
                } else {
                    false
                }
            }),
            on_process_failed: Box::new(move |browser_exited| {
                let _ = p7.send_event(Ev::ProcessFailed(id, browser_exited));
            }),
            download_dir: dl_dir,
        };

        let wv = match SiteWebView::new(env, self.window.hwnd_raw(), bounds, &url, &init, callbacks) {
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
        let _ = win::install_blocker(
            &core,
            wv.environment(),
            self.block_on.clone(),
            self.ram_saver.clone(),
            self.blocked.clone(),
        );
        let pf = px.clone();
        let _ = win::on_fullscreen_element(&core, move |on| {
            let _ = pf.send_event(Ev::ElementFullscreen(id, on));
        });
        self.sites.insert(id, wv);
    }

    fn layout(&mut self) {
        let ids: Vec<&'static str> = self.sites.keys().copied().collect();
        for id in ids {
            let visible = !self.limit_shown && (self.split_view || self.page == id);
            let r = self.site_rect(id);
            if let Some(wv) = self.sites.get(id) {
                if visible {
                    wv.set_bounds(r);
                }
                wv.set_visible(visible);
            }
        }
        self.gui.dirty = true;
    }

    fn show_page(&mut self, next: &'static str) {
        if self.element_fullscreen && next != self.page {
            self.element_fullscreen = false;
            self.window.set_fullscreen(false);
        }
        let prev = self.page;
        let was_split = self.split_view;
        self.split_view = false;
        if !was_split && prev == next && (!is_platform(next) || self.sites.contains_key(next)) {
            self.gui.dirty = true;
            return;
        }
        self.page = next;
        self.hidden_since.remove(next);
        if let Some(p) = platforms::get(next) {
            if let Some(wv) = self.sites.get(next) {
                win::resume(&wv.webview());
                wv.set_memory_usage_level(false);
            } else {
                let url = self.start_url(p);
                self.create_site(p, url);
            }
        }
        if was_split {
            for p in platforms::ALL {
                if p.id != next {
                    self.hide_site(p.id);
                }
            }
        } else if is_platform(prev) && prev != next {
            self.hide_site(prev);
        }
        if (next == "downloads" || next == "settings") && !self.ytdlp_checked {
            self.ytdlp_checked = true;
            self.check_ytdlp();
        }
        if next == "settings" {
            self.profiles = store::list_profiles(&self.profile);
        }
        self.refresh_limit_state();
        self.layout();
        if !self.limit_shown {
            if let Some(wv) = self.sites.get(next) {
                wv.focus();
            } else {
                self.window.set_focus();
            }
        } else {
            self.window.set_focus();
        }
        self.update_window_title();
        self.gui.dirty = true;
    }

    fn toggle_split(&mut self) {
        if self.split_view {
            self.show_page(if is_platform(self.page) { self.page } else { "tiktok" });
            return;
        }
        self.split_view = true;
        if !is_platform(self.page) {
            self.page = "tiktok";
        }
        for p in platforms::ALL {
            self.hidden_since.remove(p.id);
            if let Some(wv) = self.sites.get(p.id) {
                win::resume(&wv.webview());
                wv.set_memory_usage_level(false);
            } else {
                let url = self.start_url(p);
                self.create_site(p, url);
            }
        }
        self.refresh_limit_state();
        self.layout();
        self.update_window_title();
        self.gui.dirty = true;
    }

    fn redirect_in_place(&mut self, id: &'static str, url: &str) {
        if id == "instagram" {
            let now = Instant::now();
            if self.ig_dms_redirect_at.is_some_and(|t| now.duration_since(t) < Duration::from_secs(4)) {
                self.ig_dms_redirect_count = self.ig_dms_redirect_count.saturating_add(1);
                if self.ig_dms_redirect_count > 3 {
                    return; // Break potential login/2FA redirect loops.
                }
            } else {
                self.ig_dms_redirect_at = Some(now);
                self.ig_dms_redirect_count = 1;
            }
        }
        if let Some(wv) = self.sites.get(id) {
            win::resume(&wv.webview());
            wv.load_url(url);
        }
    }

    fn check_limit_for_view(&self, page: &'static str, split_view: bool) -> Option<(LimitScope, &'static str)> {
        if !split_view && !is_platform(page) {
            return None;
        }
        let now = Instant::now();
        let (tt_secs, ig_secs) = self.usage_today();
        let total = tt_secs + ig_secs;
        let combined_lim = self.settings.data.daily_limit_minutes;
        let tt_lim = self.settings.data.tiktok_limit_minutes;
        let ig_lim = self.settings.data.instagram_limit_minutes;
        let quiet = in_quiet_hours(&self.settings.data.quiet_start, &self.settings.data.quiet_end, win::local_minutes());

        if quiet && now > self.snooze_quiet {
            return Some((LimitScope::Quiet, "Quiet hours active"));
        }
        if combined_lim > 0 && total >= combined_lim * 60 && now > self.snooze_combined {
            return Some((LimitScope::Combined, "Daily limit reached"));
        }
        let check_tt = split_view || page == "tiktok";
        let check_ig = split_view || page == "instagram";
        if check_tt && tt_lim > 0 && tt_secs >= tt_lim * 60 && now > self.snooze_tiktok {
            return Some((LimitScope::TikTok, "TikTok daily limit reached"));
        }
        if check_ig && ig_lim > 0 && ig_secs >= ig_lim * 60 && now > self.snooze_instagram {
            return Some((LimitScope::Instagram, "Instagram daily limit reached"));
        }
        None
    }

    fn refresh_limit_state(&mut self) {
        if let Some((scope, why)) = self.check_limit_for_view(self.page, self.split_view) {
            if !self.limit_shown {
                for wv in self.sites.values() {
                    wv.evaluate_script(PAUSE_JS);
                }
            }
            self.limit_shown = true;
            self.limit_scope = scope;
            self.limit_reason = why.into();
        } else {
            self.limit_shown = false;
            self.limit_scope = LimitScope::None;
            self.limit_reason.clear();
        }
    }

    fn hide_site(&mut self, id: &'static str) {
        if self.pip_tab == Some(id) || self.split_view {
            return;
        }
        self.hidden_since.insert(id, Instant::now());
        if self.settings.data.unload_hidden {
            self.sites.remove(id);
            self.info.remove(id);
            return;
        }
        let Some(wv) = self.sites.get(id) else { return };
        let pause = self.settings.data.pause_on_switch;
        if pause {
            wv.evaluate_script(PAUSE_JS);
        }
        if pause && self.settings.data.sleep_hidden {
            wv.set_memory_usage_level(true);
            let px = self.proxy.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(1500));
                let _ = px.send_event(Ev::Suspend(id));
            });
        }
    }

    fn navigate(&mut self, id: &'static str, url: &str) {
        match self.sites.get(id) {
            Some(wv) => wv.load_url(url),
            None => self.create_site(platforms::get(id).unwrap(), url.to_string()),
        }
        if !self.split_view {
            self.show_page(id);
        } else {
            self.page = id;
            self.layout();
        }
        if let Some(wv) = self.sites.get(id) {
            wv.focus();
        }
    }

    fn active(&self) -> Option<(&'static str, &SiteWebView)> {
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
        } else if [
            "tiktok.com/", "www.tiktok.com/", "vm.tiktok.com/", "vt.tiktok.com/", "m.tiktok.com/",
            "instagram.com/", "www.instagram.com/", "instagr.am/",
        ].iter().any(|p| lower.starts_with(p)) {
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
        let id = if is_platform(self.page) {
            self.page
        } else {
            platforms::get(&self.settings.data.start_platform).map(|p| p.id).unwrap_or("tiktok")
        };
        let p = platforms::get(id).unwrap();
        let url = match text.strip_prefix('@') {
            Some(u) if !u.is_empty() && u.chars().all(|c| c.is_alphanumeric() || c == '.' || c == '_') => p.profile(u),
            _ => p.search(text),
        };
        self.navigate(id, &url);
    }

    fn record_history(&mut self, id: &'static str, url: &str) {
        let clean = url.split(['?', '#']).next().unwrap_or(url);
        if !platforms::is_post_url(clean) {
            return;
        }
        if self.history.first().is_some_and(|(_, u)| u == clean) {
            return;
        }
        self.history.retain(|(_, u)| u != clean);
        self.history.insert(0, (id.to_string(), clean.to_string()));
        self.history.truncate(50);
        self.usage.data.history = self.history.clone();
        self.usage.touch();
    }

    fn toast(&mut self, msg: &str) {
        self.ui_state.set_toast(msg);
        self.gui.dirty = true;
    }

    fn usage_today(&self) -> (u64, u64) {
        let d = self.usage.data.days.get(&win::today()).copied().unwrap_or_default();
        (d.tiktok, d.instagram)
    }

    fn update_window_title(&self) {
        let title = if self.split_view {
            "TikTok + Instagram — RotMaxxing".into()
        } else if is_platform(self.page) {
            let t = self.info.get(self.page).map(|i| i.title.as_str()).unwrap_or("");
            if t.is_empty() { "RotMaxxing".into() } else { format!("{t} — RotMaxxing") }
        } else {
            "RotMaxxing".into()
        };
        self.window.set_title(&title);
    }

    fn flush_downloads(&mut self) {
        if !self.dl_pending || self.dl_last_emit.elapsed() < Duration::from_millis(150) {
            return;
        }
        self.dl_pending = false;
        self.dl_last_emit = Instant::now();
        self.dl_items = self.dl.items();
        self.dl_file.data.items = self.dl_items.clone();
        self.dl_dirty = true;
        self.gui.dirty = true;
    }

    // ---- downloads & cookies -------------------------------------------------

    fn any_webview(&self, preferred: Option<&str>) -> Option<&SiteWebView> {
        preferred.and_then(|id| self.sites.get(id)).or_else(|| self.sites.values().next())
    }

    fn cookies_for(&self, platform: Option<&str>) -> Option<String> {
        let p = platforms::get(platform?)?;
        let wv = self.any_webview(Some(p.id))?;
        let cookies = wv.cookies_for_url(p.cookie_url);
        downloads::cookies_txt(&cookies)
    }

    fn download_dir(&self) -> PathBuf {
        self.dl_dir.lock().unwrap().clone()
    }

    fn add_download(&self, url: String, platform: Option<&str>, quality: DownloadQuality) {
        let cookies = self.cookies_for(platform);
        self.dl.add(
            url,
            platform.map(String::from),
            cookies,
            self.download_dir(),
            self.settings.data.ytdlp_path.clone(),
            quality,
        );
    }

    fn download_clipboard(&mut self) {
        let Some(txt) = egui_gdi::get_clipboard() else {
            self.toast("Clipboard is empty.");
            return;
        };
        let url = txt.trim().to_string();
        if platforms::is_web(&url) {
            let p = platforms::platform_for(&url).map(|p| p.id);
            let q = self.settings.data.download_quality;
            self.add_download(url, p, q);
            self.toast(if q.is_audio_only() { "Downloading clipboard link as MP3" } else { "Downloading clipboard link" });
        } else {
            self.toast("Clipboard does not contain a valid link.");
        }
    }

    fn download_current(&mut self) {
        let Some((id, wv)) = self.active() else {
            self.toast("Open TikTok or Instagram first.");
            return;
        };
        let px = self.proxy.clone();
        wv.evaluate_script_with_callback(MEDIA_URL_JS, move |res| {
            let url = serde_json::from_str::<Option<String>>(&res).ok().flatten();
            let _ = px.send_event(Ev::MediaUrl(id, url));
        });
    }

    fn check_ytdlp(&self) {
        let (dl, custom, px) = (self.dl.clone(), self.settings.data.ytdlp_path.clone(), self.proxy.clone());
        std::thread::spawn(move || {
            let ytdlp = dl.find_ytdlp(&custom).map(|y| (y.version, y.path));
            let ffmpeg = dl.find_ffmpeg();
            let _ = px.send_event(Ev::YtdlpStatus(ytdlp, ffmpeg));
        });
    }

    fn fetch_ytdlp(&mut self) {
        if self.ui_state.ytdlp_busy {
            return;
        }
        self.ui_state.ytdlp_busy = true;
        self.ui_state.ytdlp_progress = 0.0;
        self.toast("Downloading yt-dlp from GitHub…");
        let (dl, px) = (self.dl.clone(), self.proxy.clone());
        std::thread::spawn(move || {
            let px_p = px.clone();
            let mut last = Instant::now();
            let res = dl
                .fetch_ytdlp_with_progress(|frac| {
                    if last.elapsed() >= Duration::from_millis(80) || frac >= 1.0 {
                        last = Instant::now();
                        let _ = px_p.send_event(Ev::YtdlpProgress(frac));
                    }
                })
                .map(|y| (y.version, y.path));
            let _ = px.send_event(Ev::YtdlpFetchDone(res));
        });
    }

    // ---- egui paint & command dispatch ---------------------------------------

    fn paint(&mut self) {
        let (url, loading, can_back, can_fwd, bar_color) = match self.active() {
            Some((id, wv)) => {
                let info = self.info.get(id);
                (
                    info.map(|i| i.url.clone()).unwrap_or_default(),
                    info.is_some_and(|i| i.loading),
                    wv.can_go_back(),
                    wv.can_go_forward(),
                    info.map(|i| i.bar.clone()).filter(|b| !b.is_empty()),
                )
            }
            None => Default::default(),
        };
        let dl_dir = self.download_dir().to_string_lossy().to_string();
        let usage_today = self.usage_today();
        let blocked = self.blocked.load(Ordering::Relaxed);

        let snap = UiSnapshot {
            page: self.page,
            split_view: self.split_view,
            always_on_top: self.always_on_top,
            speed: self.speed,
            url: &url,
            loading,
            can_back,
            can_fwd,
            blocked,
            usage_today,
            usage: &self.usage.data,
            limit_shown: self.limit_shown,
            limit_reason: &self.limit_reason,
            bar_color: bar_color.as_deref(),
            settings: &self.settings.data,
            downloads: &self.dl_items,
            history: &self.history,
            download_dir: &dl_dir,
            profile: &self.profile,
            profiles: &self.profiles,
            update: self.update.as_ref(),
        };

        let mut cmds = Vec::new();
        let ui_state = &mut self.ui_state;
        let win_h = self.window.inner_size_logical().1 as f32;
        let site_covers = (is_platform(self.page) || self.split_view) && !self.limit_shown;
        let min_y = if site_covers { (win_h - DOCK_HEIGHT as f32 - 2.0).max(0.0) } else { 0.0 };
        if let Some(cursor) = self.gui.run_and_paint(self.hwnd, min_y, |ctx| {
            cmds = ui::draw(ctx, ui_state, &snap);
        }) {
            self.window.set_cursor_icon(cursor);
        }
        for cmd in cmds {
            self.run_cmd(cmd);
        }
    }

    fn apply_runtime_settings(&mut self, prev_filters: Option<&store::FilterSettings>) {
        self.block_on.store(self.settings.data.block_trackers, Ordering::Relaxed);
        let ram_saver = self.settings.data.ram_saver;
        let was_ram_saver = self.ram_saver.swap(ram_saver, Ordering::Relaxed);
        self.auto_update.store(self.settings.data.check_updates, Ordering::Relaxed);
        let dms_only = self.settings.data.filters.dms_only_instagram;
        let was_dms_only = self.dms_only_ig.swap(dms_only, Ordering::Relaxed);
        win::set_global_hotkeys(self.settings.data.global_hotkeys);
        if self.settings.data.clipboard_watcher && !self.prev_clip_watcher {
            // Sync current clipboard sequence so toggling the watcher on doesn't fire on stale links.
            self.last_clip_seq = win::clipboard_seq();
        }
        self.prev_clip_watcher = self.settings.data.clipboard_watcher;
        let dl_dir = match self.settings.data.download_dir.as_str() {
            d if !d.is_empty() => PathBuf::from(d),
            _ => std::env::var_os("USERPROFILE")
                .map(PathBuf::from)
                .unwrap_or_default()
                .join("Downloads")
                .join("RotMaxxing"),
        };
        *self.dl_dir.lock().unwrap() = dl_dir;
        let filters = &self.settings.data.filters;
        if prev_filters.is_none_or(|before| before != filters)
            && let Ok(f_json) = serde_json::to_string(filters)
        {
            let js = format!("window.__rdSetFilters && window.__rdSetFilters({f_json})");
            for wv in self.sites.values() {
                wv.evaluate_script(&js);
            }
        }
        if prev_filters.is_none() || ram_saver != was_ram_saver {
            let js = format!("window.__rdSetRamSaver && window.__rdSetRamSaver({ram_saver})");
            for wv in self.sites.values() {
                wv.evaluate_script(&js);
            }
        }
        if dms_only && !was_dms_only
            && self.info.get("instagram").is_none_or(|i| !platforms::is_instagram_dms_allowed(&i.url))
        {
            self.redirect_in_place("instagram", platforms::INSTAGRAM_DMS);
        }
        self.refresh_limit_state();
        self.layout();
    }

    fn inject_custom_css(&self, id: &'static str) {
        let Some(wv) = self.sites.get(id) else { return };
        let css = std::fs::read_to_string(store::config_dir().join("custom.css")).unwrap_or_default();
        let js = format!(
            "(()=>{{let s=document.getElementById('rd-custom-css');const c={};if(!c.trim()){{if(s)s.remove();return}}if(!s){{s=document.createElement('style');s.id='rd-custom-css';(document.head||document.documentElement).appendChild(s)}}s.textContent=c}})()",
            json!(css)
        );
        wv.evaluate_script(&js);
    }

    fn run_cmd(&mut self, cmd: UiCmd) {
        match cmd {
            UiCmd::Show(p) => self.show_page(p),
            UiCmd::ToggleSplit => self.toggle_split(),
            UiCmd::ToggleTopmost => {
                self.always_on_top = !self.always_on_top;
                self.window.set_always_on_top(self.always_on_top);
                self.toast(if self.always_on_top { "Window pinned on top" } else { "Window unpinned" });
            }
            UiCmd::CycleSpeed => {
                self.speed = if self.speed < 1.25 { 1.5 } else if self.speed < 1.75 { 2.0 } else { 1.0 };
                let js = format!("window.__rdSetSpeed && window.__rdSetSpeed({})", self.speed);
                for wv in self.sites.values() {
                    wv.evaluate_script(&js);
                }
                self.toast(&format!("Playback speed: {}x", self.speed));
            }
            UiCmd::Nav(a) => self.nav(a),
            UiCmd::Go(text) => self.go(&text),
            UiCmd::DownloadCurrent => self.download_current(),
            UiCmd::DownloadUrl(url, quality) => {
                if platforms::is_web(&url) {
                    let p = platforms::platform_for(&url).map(|p| p.id);
                    self.add_download(url, p, quality);
                    self.toast(if quality.is_audio_only() { "Added MP3 to downloads" } else { "Added to downloads" });
                } else {
                    self.toast("That is not a valid link.");
                }
            }
            UiCmd::DownloadCancel(id) => self.dl.cancel(&id),
            UiCmd::DownloadRetry(id) => {
                let cookies = self.cookies_for(self.dl.platform_of(&id).as_deref());
                self.dl.retry(&id, cookies, self.download_dir(), self.settings.data.ytdlp_path.clone());
            }
            UiCmd::DownloadClear => self.dl.clear_finished(),
            UiCmd::ClearHistory => {
                self.history.clear();
                self.usage.data.history.clear();
                self.usage.touch();
                self.usage.save_if_dirty();
                self.toast("Watch history cleared");
            }
            UiCmd::ShowFile(id) => match self.dl.first_file(&id) {
                Some(f) => win::show_in_folder(&f),
                None => win::open_external(&self.download_dir().to_string_lossy()),
            },
            UiCmd::OpenDownloadDir => {
                let d = self.download_dir();
                let _ = std::fs::create_dir_all(&d);
                win::open_external(&d.to_string_lossy());
            }
            UiCmd::Pip => self.key("pip"),
            UiCmd::OpenExternal => {
                if let Some((id, _)) = self.active()
                    && let Some(i) = self.info.get(id)
                    && platforms::is_web(&i.url)
                {
                    win::open_external(&i.url);
                }
            }
            UiCmd::SetSetting(partial) => {
                let before = self.settings.data.filters.clone();
                let before_ytdlp = self.settings.data.ytdlp_path.clone();
                self.settings.merge_partial(&partial);
                self.apply_runtime_settings(Some(&before));
                if self.settings.data.ytdlp_path != before_ytdlp {
                    self.check_ytdlp();
                }
            }
            UiCmd::ChooseDownloadDir => {
                let current = self.download_dir().to_string_lossy().to_string();
                if let Some(dir) = win::pick_folder(self.hwnd, &current) {
                    self.settings.data.download_dir = dir.clone();
                    self.settings.touch();
                    *self.dl_dir.lock().unwrap() = PathBuf::from(dir);
                }
            }
            UiCmd::ClearCache => {
                let def = self.profile_dir.join("EBWebView").join("Default");
                let mut freed: u64 = 0;
                for sub in ["Cache", "Code Cache", "GPUCache", "DawnCache", "DawnGraphiteCache", "DawnWebGPUCache"] {
                    let p = def.join(sub);
                    if p.is_dir() {
                        freed += dir_size(&p);
                        let _ = std::fs::remove_dir_all(&p);
                    }
                }
                self.toast(&format!("Cleared {:.1} MB of cache", freed as f64 / (1024.0 * 1024.0)));
            }
            UiCmd::OpenCustomCss => {
                let p = store::config_dir().join("custom.css");
                if !p.exists() {
                    let _ = std::fs::create_dir_all(store::config_dir());
                    let _ = std::fs::write(&p, "/* Custom CSS injected into TikTok and Instagram. Reload tab to apply. */\n");
                }
                win::open_external(&p.to_string_lossy());
            }
            UiCmd::ExportBackup => {
                if let Some(path) = win::pick_json_file(self.hwnd, true) {
                    let data = json!({ "settings": &self.settings.data, "usage": &self.usage.data });
                    match std::fs::write(&path, serde_json::to_vec_pretty(&data).unwrap_or_default()) {
                        Ok(()) => self.toast("Backup exported"),
                        Err(e) => self.toast(&format!("Export failed: {e}")),
                    }
                }
            }
            UiCmd::ImportBackup => {
                if let Some(path) = win::pick_json_file(self.hwnd, false) {
                    match std::fs::read_to_string(&path).ok().and_then(|s| serde_json::from_str::<Value>(&s).ok()) {
                        Some(v) if v.is_object() => {
                            let mut imported = false;
                            if let Some(s) = v.get("settings").filter(|x| x.is_object())
                                && self.settings.merge_partial(s)
                            {
                                imported = true;
                                self.apply_runtime_settings(None);
                            }
                            if let Some(u) = v.get("usage").filter(|x| x.is_object())
                                && self.usage.merge_partial(u)
                            {
                                imported = true;
                                self.history = self.usage.data.history.clone();
                                self.usage.save_if_dirty();
                            }
                            if imported {
                                self.ui_state.bufs_init = false;
                                self.toast("Backup imported");
                            } else {
                                self.toast("Backup contained no valid settings or usage data");
                            }
                        }
                        _ => self.toast("Invalid backup JSON file"),
                    }
                }
            }
            UiCmd::YtdlpFetch => self.fetch_ytdlp(),
            UiCmd::UpdateCheck => {
                if self.ui_state.update_busy {
                    return;
                }
                self.ui_state.update_busy = true;
                self.ui_state.update_status = "Checking…".into();
                let px = self.proxy.clone();
                std::thread::spawn(move || {
                    let res = update::check();
                    let _ = px.send_event(Ev::UpdateCheckDone(res));
                });
            }
            UiCmd::UpdateInstall => self.prompt_install_update(),
            UiCmd::SignOut(id) => {
                let Some(p) = platforms::get(id) else { return };
                let ok = win::confirm(
                    self.hwnd,
                    &format!("Sign out of {}?", p.name),
                    &format!("This removes the {} cookies RotMaxxing keeps on this computer.", p.name),
                );
                if ok {
                    let spawned_temp = !self.sites.contains_key(p.id) && self.sites.is_empty();
                    if spawned_temp {
                        let url = self.start_url(p);
                        self.create_site(p, url);
                    }
                    if let Some(wv) = self.any_webview(Some(p.id)) {
                        wv.delete_cookies_for_url(p.cookie_url);
                    }
                    if spawned_temp && self.page != p.id && !self.split_view {
                        self.sites.remove(p.id);
                        self.info.remove(p.id);
                    } else if let Some(wv) = self.sites.get(p.id) {
                        let url = self.start_url(p);
                        wv.load_url(&url);
                    }
                    self.toast("Signed out");
                }
            }
            UiCmd::LaunchProfile(name) => {
                let clean = store::sanitize_profile_name(&name);
                if clean.is_empty() {
                    return;
                }
                let _ = std::fs::create_dir_all(store::profile_config_dir(&clean));
                self.profiles = store::list_profiles(&self.profile);
                if let Ok(exe) = std::env::current_exe() {
                    let arg = format!("--profile={clean}");
                    match std::process::Command::new(exe).arg(arg).spawn() {
                        Ok(_) => self.toast(&format!("Launched profile \"{clean}\"")),
                        Err(e) => self.toast(&format!("Could not launch profile: {e}")),
                    }
                }
            }
            UiCmd::LimitSnooze(min) => {
                let until = Instant::now() + Duration::from_secs(min * 60);
                match self.limit_scope {
                    LimitScope::Quiet => self.snooze_quiet = until,
                    LimitScope::Combined => self.snooze_combined = until,
                    LimitScope::TikTok => self.snooze_tiktok = until,
                    LimitScope::Instagram => self.snooze_instagram = until,
                    LimitScope::None => {}
                }
                self.refresh_limit_state();
                self.layout();
            }
            UiCmd::LimitClose => {
                for wv in self.sites.values() {
                    wv.evaluate_script(PAUSE_JS);
                }
                self.show_page("downloads");
            }
        }
        self.gui.dirty = true;
    }

    fn prompt_install_update(&mut self) {
        let Some(rel) = self.update.clone() else {
            self.toast("No update found yet");
            return;
        };
        if !update::installed_copy() {
            win::open_external(&rel.page);
            return;
        }
        let notes: String = rel
            .notes
            .lines()
            .filter(|l| !l.trim().is_empty() && !l.starts_with("Download "))
            .take(8)
            .collect::<Vec<_>>()
            .join("\n");
        let text = format!(
            "RotMaxxing {} is available (you have {}).\n\n{}\n\nRotMaxxing will close, install it and open again. Install now?",
            rel.version,
            update::CURRENT,
            notes.replace("**", "").replace("## ", "")
        );
        if !win::ask(self.hwnd, "Update RotMaxxing", &text) {
            return;
        }
        self.ui_state.update_busy = true;
        self.toast(&format!("Downloading RotMaxxing {}…", rel.version));
        let px = self.proxy.clone();
        std::thread::spawn(move || {
            let res = update::download(&rel).and_then(|msi| update::install_after_exit(&msi));
            let _ = px.send_event(Ev::UpdateInstallDone(res));
        });
    }

    // ---- events --------------------------------------------------------------

    fn handle(&mut self, ev: Ev) {
        match ev {
            Ev::SiteIpc(id, body) => {
                let Some(msg) = ipc::parse_site_ipc(&body) else { return };
                match msg {
                    SiteMsg::Theme(c) => {
                        self.info.entry(id).or_default().bar = c;
                        self.gui.dirty = true;
                    }
                    SiteMsg::Toast(m) => self.toast(&m),
                    SiteMsg::Frame(b64) => {
                        let bytes = decode_base64(&b64);
                        if bytes.len() > 32 && bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
                            let dir = self.download_dir();
                            let _ = std::fs::create_dir_all(&dir);
                            let ts = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
                            let path = dir.join(format!("frame-{id}-{ts}.png"));
                            match std::fs::write(&path, bytes) {
                                Ok(()) => self.toast(&format!("Saved {}", path.file_name().unwrap_or_default().to_string_lossy())),
                                Err(e) => self.toast(&format!("Frame save failed: {e}")),
                            }
                        }
                    }
                    SiteMsg::PipBusy => win::pip_busy(),
                    SiteMsg::PipSettled => win::pip_settled(),
                    SiteMsg::PipState { open, liked, saved, can_like, can_save, volume, muted } => {
                        if open {
                            self.pip_tab = Some(id);
                            pip_overlay::set_state(true, liked, saved, can_like, can_save, volume, muted);
                        } else if self.pip_tab == Some(id) || self.pip_tab.is_none() {
                            self.pip_tab = None;
                            pip_overlay::set_state(false, false, false, false, false, 100, false);
                        }
                    }
                    SiteMsg::Hidden(n) => {
                        self.blocked.fetch_add(n, Ordering::Relaxed);
                        self.gui.dirty = true;
                    }
                    SiteMsg::Url(u) => {
                        self.info.entry(id).or_default().url = u.clone();
                        self.record_history(id, &u);
                        if id == "instagram"
                            && self.settings.data.filters.dms_only_instagram
                            && !platforms::is_instagram_dms_allowed(&u)
                        {
                            self.redirect_in_place("instagram", platforms::INSTAGRAM_DMS);
                        }
                        self.gui.dirty = true;
                    }
                    SiteMsg::Download { url, video, images, name, had_images_field } => {
                        if !images.is_empty() {
                            let n = images.len();
                            self.dl.add_pictures(url.clone(), Some(id.into()), name, images, self.download_dir(), self.settings.data.ytdlp_path.clone());
                            if !video {
                                self.toast(&format!("Downloading {n} picture{}", if n == 1 { "" } else { "s" }));
                            }
                        } else if !video {
                            self.toast(if had_images_field {
                                "Blocked untrusted image links in this post"
                            } else {
                                "Couldn't find anything to download in this post"
                            });
                        }
                        if video {
                            let q = self.settings.data.download_quality;
                            self.add_download(url, Some(id), q);
                            self.toast(if q.is_audio_only() { "Downloading MP3" } else { "Downloading video" });
                        }
                    }
                    SiteMsg::Key(k) if self.page == id || self.split_view => {
                        self.key(&k);
                    }
                    SiteMsg::Key(_) => {}
                }
            }
            Ev::Title(id, t) => {
                self.info.entry(id).or_default().title = t;
                if self.page == id {
                    self.update_window_title();
                }
            }
            Ev::PageLoad(id, started, url) => {
                let info = self.info.entry(id).or_default();
                info.loading = started;
                if platforms::is_web(&url) {
                    info.url = url.clone();
                    if !started {
                        self.record_history(id, &url);
                    }
                }
                if !started {
                    self.inject_custom_css(id);
                    if id == "instagram"
                        && self.settings.data.filters.dms_only_instagram
                        && platforms::is_web(&url)
                        && !platforms::is_instagram_dms_allowed(&url)
                    {
                        self.redirect_in_place("instagram", platforms::INSTAGRAM_DMS);
                    }
                }
                self.gui.dirty = true;
            }
            Ev::Navigate(id, url) => self.navigate(id, &url),
            Ev::RedirectInPlace(id, url) => self.redirect_in_place(id, &url),
            Ev::External(url) => win::open_external(&url),
            Ev::ElementFullscreen(id, on) if self.page == id || self.split_view => {
                self.element_fullscreen = on;
                self.window.set_fullscreen(on);
                self.layout();
            }
            Ev::ElementFullscreen(_, _) => {}
            Ev::Downloads => self.dl_pending = true,
            Ev::YtdlpStatus(st, ff) => {
                self.ui_state.ytdlp_status = st;
                self.ui_state.ffmpeg_status = ff;
                self.gui.dirty = true;
            }
            Ev::YtdlpProgress(f) => {
                self.ui_state.ytdlp_progress = f;
                self.gui.dirty = true;
            }
            Ev::YtdlpFetchDone(res) => {
                self.ui_state.ytdlp_busy = false;
                match res {
                    Ok((ver, path)) => {
                        self.toast(&format!("yt-dlp {ver} is ready"));
                        self.ui_state.ytdlp_status = Some((ver, path));
                    }
                    Err(e) => self.toast(&format!("Couldn't get yt-dlp: {e}")),
                }
                self.gui.dirty = true;
            }
            Ev::UpdateFound(rel) => {
                let fresh = self.update.as_ref().map(|u| u.version.as_str()) != Some(rel.version.as_str());
                if fresh {
                    self.toast(&format!("RotMaxxing {} is available. Click Update in the bar to install it.", rel.version));
                }
                self.update = Some(rel);
                self.gui.dirty = true;
            }
            Ev::UpdateCheckDone(res) => {
                self.ui_state.update_busy = false;
                match res {
                    Ok(Some(rel)) => {
                        self.ui_state.update_status = format!("Version {} is available", rel.version);
                        self.update = Some(rel);
                        self.prompt_install_update();
                    }
                    Ok(None) => self.ui_state.update_status = "You're on the latest version".into(),
                    Err(e) => self.ui_state.update_status = format!("Couldn't check: {e}"),
                }
                self.gui.dirty = true;
            }
            Ev::UpdateInstallDone(res) => {
                self.ui_state.update_busy = false;
                match res {
                    Ok(()) => {
                        self.toast("Installing update. RotMaxxing will reopen in a moment.");
                        let px = self.proxy.clone();
                        std::thread::spawn(move || {
                            std::thread::sleep(Duration::from_millis(300));
                            let _ = px.send_event(Ev::Quit);
                        });
                    }
                    Err(e) => self.toast(&format!("Couldn't update: {e}")),
                }
                self.gui.dirty = true;
            }
            Ev::Quit => {}
            Ev::PipAction(kind) => {
                if kind == "pip_closed" {
                    self.pip_tab = None;
                    return;
                }
                let tab = self.pip_tab.unwrap_or(self.page);
                if let Some(wv) = self.sites.get(tab) {
                    let js = format!("window.__rdPipAction && window.__rdPipAction({kind:?})");
                    win::eval_with_gesture(&wv.webview(), &js);
                }
            }
            Ev::Helper(act) => match act {
                "tray_restore" => {
                    self.in_tray = false;
                    win::set_tray_icon(self.hwnd, false);
                    self.window.set_focus();
                    self.gui.dirty = true;
                }
                "hk_next" => {
                    let tab = self.pip_tab.unwrap_or(self.page);
                    if let Some(wv) = self.sites.get(tab) {
                        win::eval_with_gesture(&wv.webview(), "window.__rdSkip && window.__rdSkip(1)");
                    }
                }
                "hk_prev" => {
                    let tab = self.pip_tab.unwrap_or(self.page);
                    if let Some(wv) = self.sites.get(tab) {
                        win::eval_with_gesture(&wv.webview(), "window.__rdSkip && window.__rdSkip(-1)");
                    }
                }
                "hk_playpause" => {
                    let tab = self.pip_tab.unwrap_or(self.page);
                    if let Some(wv) = self.sites.get(tab) {
                        win::eval_with_gesture(&wv.webview(), "window.__rdPipAction && window.__rdPipAction('playpause')");
                    }
                }
                "hk_like" => {
                    let tab = self.pip_tab.unwrap_or(self.page);
                    if let Some(wv) = self.sites.get(tab) {
                        win::eval_with_gesture(&wv.webview(), "window.__rdPipAction && window.__rdPipAction('like')");
                    }
                }
                _ => {}
            },
            Ev::MediaUrl(id, url) => match url {
                Some(u) => {
                    let q = self.settings.data.download_quality;
                    self.add_download(u, Some(id), q);
                    self.toast(if q.is_audio_only() { "Added MP3 to downloads" } else { "Added to downloads" });
                }
                None => self.toast("No post found on screen. Open a post, or paste its link in Downloads."),
            },
            Ev::HostKey(k) => self.key(k),
            Ev::ProcessFailed(id, browser_exited) => {
                let now = Instant::now();
                let entry = self.last_crash_reload.entry(id).or_insert((now - Duration::from_secs(60), 0));
                if now.duration_since(entry.0) > Duration::from_secs(30) {
                    *entry = (now, 1);
                } else {
                    entry.1 = entry.1.saturating_add(1);
                    if entry.1 > 2 {
                        self.toast("Tab stopped responding — click Reload to retry");
                        return;
                    }
                }
                if browser_exited {
                    self.sites.clear();
                    self.web_env.reset();
                    if let Some(p) = platforms::get(self.page) {
                        let url = self.info.get(p.id).map(|i| i.url.clone()).filter(|u| platforms::is_web(u)).unwrap_or_else(|| self.start_url(p));
                        self.create_site(p, url);
                        self.layout();
                    }
                    self.toast("Browser engine restarted");
                } else if let Some(wv) = self.sites.get(id) {
                    wv.reload();
                    self.toast("Tab reloaded after high memory usage");
                }
            }
            Ev::Suspend(id) => {
                if self.page != id
                    && self.pip_tab != Some(id)
                    && !self.split_view
                    && let Some(wv) = self.sites.get(id)
                {
                    win::suspend(&wv.webview());
                }
            }
        }
    }

    fn key(&mut self, k: &str) {
        match k {
            "tiktok" | "instagram" | "downloads" | "settings" => {
                let p: &'static str = match k {
                    "tiktok" => "tiktok",
                    "instagram" => "instagram",
                    "downloads" => "downloads",
                    _ => "settings",
                };
                self.show_page(p);
            }
            "address" => {
                self.window.set_focus();
                self.ui_state.focus_address = true;
                self.gui.dirty = true;
            }
            "download" => self.download_current(),
            "download_clipboard" => self.download_clipboard(),
            "pip" => {
                if let Some((_, wv)) = self.active() {
                    win::eval_with_gesture(&wv.webview(), PIP_JS);
                }
            }
            "topmost" => self.run_cmd(UiCmd::ToggleTopmost),
            "splitview" => self.toggle_split(),
            "cleanlink" => {
                if let Some((id, _)) = self.active()
                    && let Some(i) = self.info.get(id)
                    && platforms::is_web(&i.url)
                {
                    let clean = i.url.split(['?', '#']).next().unwrap_or(&i.url);
                    egui_gdi::set_clipboard(clean);
                    // Ignore our own clipboard write so clipboard_watcher doesn't self-trigger.
                    self.last_clip_seq = win::clipboard_seq();
                    self.toast("Copied clean link");
                }
            }
            "framegrab" => {
                if let Some((_, wv)) = self.active() {
                    wv.evaluate_script("window.__rdGrabFrame && window.__rdGrabFrame()");
                }
            }
            "cleanview" => {
                if let Some((_, wv)) = self.active() {
                    wv.evaluate_script("window.__rdToggleClean && window.__rdToggleClean()");
                }
            }
            "reload" | "back" | "forward" => self.nav(k),
            "fullscreen" => {
                let fs = self.window.is_fullscreen();
                if fs {
                    if self.element_fullscreen {
                        self.element_fullscreen = false;
                        if let Some((_, wv)) = self.active() {
                            wv.evaluate_script("document.fullscreenElement && document.exitFullscreen()");
                        }
                    }
                    self.window.set_fullscreen(false);
                    self.layout();
                } else {
                    self.window.set_fullscreen(true);
                }
            }
            _ => {}
        }
    }

    fn handle_shortcut(&mut self, vk: u16) -> bool {
        let (ctrl, alt, shift) = unsafe {
            use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_CONTROL, VK_MENU, VK_SHIFT};
            (
                (GetKeyState(VK_CONTROL.0 as i32) as u16 & 0x8000) != 0,
                (GetKeyState(VK_MENU.0 as i32) as u16 & 0x8000) != 0,
                (GetKeyState(VK_SHIFT.0 as i32) as u16 & 0x8000) != 0,
            )
        };
        let typing_in_ui = self.gui.ctx.wants_keyboard_input();
        let act: Option<&str> = match vk {
            0x7A if !ctrl && !alt => Some("fullscreen"), // VK_F11
            0x74 if !ctrl && !alt => Some("reload"),     // VK_F5
            0x25 if alt && !ctrl => Some("back"),        // VK_LEFT
            0x27 if alt && !ctrl => Some("forward"),     // VK_RIGHT
            _ if ctrl && !alt => match (shift, vk) {
                (false, 0x31) => Some("tiktok"),                            // '1'
                (false, 0x32) => Some("instagram"),                         // '2'
                (false, 0x33) => Some("downloads"),                         // '3'
                (false, 0xBC) => Some("settings"),                          // ','
                (false, 0x4C) => Some("address"),                           // 'L'
                (false, 0x44) if !typing_in_ui => Some("download"),         // 'D'
                (true, 0x44) if !typing_in_ui => Some("download_clipboard"),// Shift+'D'
                (false, 0x52) if !typing_in_ui => Some("reload"),           // 'R'
                (true, 0x50) if !typing_in_ui => Some("pip"),               // Shift+'P'
                (true, 0x54) if !typing_in_ui => Some("topmost"),           // Shift+'T'
                (true, 0x56) if !typing_in_ui => Some("splitview"),         // Shift+'V'
                (true, 0x43) if !typing_in_ui => Some("cleanlink"),         // Shift+'C'
                (true, 0x53) if !typing_in_ui => Some("framegrab"),         // Shift+'S'
                (true, 0x48) if !typing_in_ui => Some("cleanview"),         // Shift+'H'
                _ => None,
            },
            _ => None,
        };
        if let Some(a) = act {
            self.key(a);
            true
        } else {
            false
        }
    }

    fn nav(&mut self, action: &str) {
        let Some((id, wv)) = self.active() else { return };
        match action {
            "back" => wv.go_back(),
            "forward" => wv.go_forward(),
            "reload" => wv.reload(),
            "stop" => wv.evaluate_script("window.stop()"),
            "home" => wv.load_url(platforms::get(id).unwrap().home),
            "following" => wv.load_url(platforms::get(id).unwrap().following),
            _ => {}
        }
    }

    // ---- screen time, quiet hours, clipboard watcher -------------------------

    fn tick(&mut self) {
        const TICK: u64 = 5;
        const USAGE_SAVE: Duration = Duration::from_secs(60);
        self.next_tick = Instant::now() + Duration::from_secs(TICK);
        self.settings.save_if_dirty();
        // Screen time and history change constantly; write them once a minute (and on exit).
        if self.usage_saved.elapsed() >= USAGE_SAVE {
            self.usage_saved = Instant::now();
            self.usage.save_if_dirty();
        }
        if self.dl_dirty {
            self.dl_dirty = false;
            self.dl_file.touch();
            self.dl_file.save_if_dirty();
        }
        self.close_stale_sites();

        // Optional clipboard link watcher (zero-alloc sequence check).
        if self.settings.data.clipboard_watcher {
            let seq = win::clipboard_seq();
            if seq != self.last_clip_seq {
                self.last_clip_seq = seq;
                if let Some(txt) = egui_gdi::get_clipboard() {
                    let t = txt.trim();
                    if platforms::is_post_url(t) {
                        let q = self.settings.data.download_quality;
                        self.ui_state.set_toast_action(
                            "Post link copied (Ctrl+Shift+D)",
                            "Download",
                            UiCmd::DownloadUrl(t.to_string(), q),
                        );
                        self.gui.dirty = true;
                    }
                }
            }
        }

        // Re-sync blur/unmute if the user Alt-Tabbed directly into a child WebView2.
        let is_fg = win::is_foreground(self.hwnd);
        if is_fg && self.blurred {
            self.on_focus_change(true);
        } else if !is_fg && !self.blurred {
            self.on_focus_change(false);
        }

        if (!is_platform(self.page) && !self.split_view) || self.limit_shown || !is_fg || self.window.is_minimized() {
            return;
        }
        let today = win::today();
        {
            let day = self.usage.data.days.entry(today).or_default();
            if self.split_view {
                day.tiktok += TICK;
                day.instagram += TICK;
            } else if self.page == "instagram" {
                day.instagram += TICK;
            } else {
                day.tiktok += TICK;
            }
        }
        while self.usage.data.days.len() > 60 {
            if let Some(oldest) = self.usage.data.days.keys().next().cloned() {
                self.usage.data.days.remove(&oldest);
            } else {
                break;
            }
        }
        self.usage.touch();

        let was_shown = self.limit_shown;
        self.refresh_limit_state();
        if self.limit_shown != was_shown {
            self.layout();
        }
        self.gui.dirty = true;
    }

    fn close_stale_sites(&mut self) {
        let mut minutes = self.settings.data.close_hidden_after;
        if minutes == 0 {
            return;
        }
        if self.settings.data.battery_saver && win::on_battery() {
            minutes = minutes.min(2);
        }
        let limit = Duration::from_secs(minutes * 60);
        let stale: Vec<&'static str> = self
            .hidden_since
            .iter()
            .filter(|(id, since)| !self.split_view && **id != self.page && self.pip_tab != Some(**id) && since.elapsed() >= limit)
            .map(|(id, _)| *id)
            .collect();
        for id in stale {
            self.hidden_since.remove(id);
            self.sites.remove(id);
            self.info.remove(id);
        }
    }

    fn on_focus_change(&mut self, focused: bool) {
        // Clicking into a child WebView2 fires WM_KILLFOCUS on the parent HWND
        // even though our top-level window is still the foreground window.
        if !focused && win::is_foreground(self.hwnd) {
            return;
        }
        if self.pip_tab.is_some() {
            self.blurred = !focused;
            return;
        }
        if !focused {
            if self.blurred {
                return;
            }
            self.blurred = true;
            if self.settings.data.pause_on_blur {
                for wv in self.sites.values() {
                    wv.evaluate_script(PAUSE_JS);
                }
            }
            if self.settings.data.mute_on_blur {
                for wv in self.sites.values() {
                    wv.evaluate_script(MUTE_JS);
                }
            }
        } else {
            let was_blurred = self.blurred;
            self.blurred = false;
            if was_blurred {
                if self.settings.data.mute_on_blur {
                    for wv in self.sites.values() {
                        wv.evaluate_script(UNMUTE_JS);
                    }
                }
                // Restore keyboard focus directly into the active site after Alt-Tabbing back.
                if !self.limit_shown
                    && !self.gui.ctx.wants_keyboard_input()
                    && let Some((_, wv)) = self.active()
                {
                    wv.focus();
                }
            }
        }
    }

    fn on_minimize_change(&mut self) {
        let min = self.window.is_minimized();
        if min == self.minimized {
            return;
        }
        self.minimized = min;
        if min && self.settings.data.minimize_to_tray && !self.in_tray {
            self.in_tray = true;
            win::set_tray_icon(self.hwnd, true);
        }
        for (&id, wv) in &self.sites {
            wv.set_memory_usage_level(min && self.pip_tab != Some(id));
        }
    }

    fn remember_window(&mut self) {
        if self.window.is_fullscreen() || self.window.is_minimized() || self.in_tray {
            return;
        }
        let maximized = self.window.is_maximized();
        if !maximized {
            let (width, height) = self.window.inner_size_logical();
            if let Some((x, y)) = self.window.outer_position_logical() {
                self.settings.data.window = Some(WindowState {
                    x: Some(x),
                    y: Some(y),
                    width: Some(width),
                    height: Some(height),
                    maximized: false,
                });
            }
        } else {
            let mut prev = self.settings.data.window.clone().unwrap_or_default();
            prev.maximized = true;
            self.settings.data.window = Some(prev);
        }
        self.settings.touch();
    }

    fn save_all(&mut self) {
        if self.in_tray {
            win::remove_tray_icon_sync();
            self.in_tray = false;
        }
        if let Some(pip) = win::snapshot_pip_prefs() {
            self.settings.data.pip_prefs = Some(pip);
            self.settings.touch();
        }
        win::set_global_hotkeys(false);
        self.dl.sweep_temp_cookies();
        self.settings.save_if_dirty();
        self.usage.save_if_dirty();
        self.dl_file.data.items = self.dl.items();
        self.dl_file.touch();
        self.dl_file.save_if_dirty();
    }
}

fn main() {
    if update::maybe_run_finish_update() {
        return;
    }
    update::cleanup_temp_updater();
    win::set_process_app_id();
    store::migrate_old_name();

    let profile = profile_arg();
    let instance_guard = if std::env::var("ROTMAXXING_MULTI_INSTANCE").is_ok() {
        None
    } else {
        match win::acquire_single_instance(&profile) {
            Some(h) => Some(h),
            None => return, // focused existing window
        }
    };

    native_window::init_process();
    let cfg = store::profile_config_dir(&profile);
    let settings = TypedJsonFile::<Settings>::load(cfg.join("settings.json"));
    let usage = TypedJsonFile::<UsageData>::load(cfg.join("usage.json"));
    let dl_file = TypedJsonFile::<DownloadsFileData>::load(cfg.join("downloads.json"));
    let saved = dl_file.data.items.clone();
    let history = usage.data.history.clone();

    if let Some(pip) = settings.data.pip_prefs {
        win::load_pip_prefs(pip);
    }

    let mut init = WindowInit {
        title: "RotMaxxing",
        x: None,
        y: None,
        width: 1280.0,
        height: 820.0,
        maximized: false,
    };
    if let Some(w) = &settings.data.window {
        if let (Some(width), Some(height)) = (w.width, w.height) {
            let width = width.clamp(720.0, 7680.0);
            let height = height.clamp(500.0, 4320.0);
            init.width = width;
            init.height = height;
            let sys_scale = unsafe { windows::Win32::UI::HiDpi::GetDpiForSystem().max(96) as f64 / 96.0 };
            if let (Some(x), Some(y)) = (w.x, w.y)
                && win::rect_on_any_monitor(
                    (x * sys_scale).round() as i32,
                    (y * sys_scale).round() as i32,
                    (width * sys_scale).round() as i32,
                    (height * sys_scale).round() as i32,
                )
            {
                init.x = Some(x);
                init.y = Some(y);
            }
        }
        init.maximized = w.maximized;
    }
    let (window, proxy) = NativeWindow::create::<Ev>(init);
    let hwnd = window.hwnd();
    win::set_window_app_id(windows::Win32::Foundation::HWND(hwnd as _));
    win::set_dark_titlebar(hwnd);

    let (pw, ph) = window.inner_size();
    let gui = egui_gdi::EguiGdi::new(window.scale_factor(), pw, ph);

    let args = browser_args(
        settings.data.low_memory,
        settings.data.ram_saver,
        settings.data.disable_gpu,
        &settings.data.proxy_server,
    );
    let profile_dir = if profile == "default" {
        store::data_dir().join("WebView2")
    } else {
        store::data_dir().join(format!("WebView2-{profile}"))
    };
    let web_env = WebEnv::new(profile_dir.clone(), args);

    let dl_dir = match settings.data.download_dir.as_str() {
        d if !d.is_empty() => PathBuf::from(d),
        _ => std::env::var_os("USERPROFILE").map(PathBuf::from).unwrap_or_default().join("Downloads").join("RotMaxxing"),
    };
    let np = proxy.clone();
    let dl = downloads::Downloads::new(saved, store::data_dir().join("bin"), Arc::new(move || {
        let _ = np.send_event(Ev::Downloads);
    }));
    let dl_items = dl.items();
    let pp = proxy.clone();
    pip_overlay::init(move |kind| {
        let _ = pp.send_event(Ev::PipAction(kind));
    });
    let hp = proxy.clone();
    win::init_helper(profile.clone(), settings.data.global_hotkeys, move |act| {
        let _ = hp.send_event(Ev::Helper(act));
    });

    let profiles = store::list_profiles(&profile);
    let block_on = Arc::new(AtomicBool::new(settings.data.block_trackers));
    let ram_saver = Arc::new(AtomicBool::new(settings.data.ram_saver));
    let dms_only_ig = Arc::new(AtomicBool::new(settings.data.filters.dms_only_instagram));
    let auto_update = Arc::new(AtomicBool::new(settings.data.check_updates));
    let prev_clip_watcher = settings.data.clipboard_watcher;

    let loop_win = window.clone();
    let mut app = App {
        hwnd,
        block_on,
        ram_saver,
        dms_only_ig,
        window,
        web_env,
        profile,
        profiles,
        profile_dir,
        gui,
        ui_state: UiState::default(),
        sites: HashMap::new(),
        info: HashMap::new(),
        page: "settings",
        split_view: false,
        always_on_top: false,
        speed: 1.0,
        proxy,
        minimized: false,
        in_tray: false,
        blurred: false,
        ytdlp_checked: false,
        hidden_since: HashMap::new(),
        settings,
        usage,
        dl_file,
        dl,
        dl_items,
        history,
        dl_dir: Arc::new(Mutex::new(dl_dir)),
        dl_pending: false,
        dl_last_emit: Instant::now(),
        dl_dirty: false,
        blocked: Arc::new(AtomicU64::new(0)),
        element_fullscreen: false,
        limit_shown: false,
        limit_scope: LimitScope::None,
        limit_reason: String::new(),
        snooze_combined: Instant::now(),
        snooze_tiktok: Instant::now(),
        snooze_instagram: Instant::now(),
        snooze_quiet: Instant::now(),
        ig_dms_redirect_at: None,
        ig_dms_redirect_count: 0,
        prev_clip_watcher,
        next_tick: Instant::now() + Duration::from_secs(5),
        usage_saved: Instant::now(),
        update: None,
        auto_update,
        pip_tab: None,
        last_crash_reload: HashMap::new(),
        last_clip_seq: win::clipboard_seq(),
        closing: false,
        _instance_guard: instance_guard,
    };

    let start: &'static str = start_override()
        .unwrap_or_else(|| platforms::get(&app.settings.data.start_platform).map(|p| p.id).unwrap_or("tiktok"));
    app.page = if start == "settings" { "downloads" } else { "settings" };
    app.show_page(start);

    // Background update check on launch and every 6 hours.
    {
        let (px, on) = (app.proxy.clone(), app.auto_update.clone());
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(8));
            loop {
                if on.load(Ordering::Relaxed)
                    && let Ok(Some(rel)) = update::check()
                {
                    let _ = px.send_event(Ev::UpdateFound(rel));
                }
                std::thread::sleep(Duration::from_secs(6 * 3600));
            }
        });
    }

    loop_win.run_loop(move |event| {
        match event {
            WinEvent::CloseRequested | WinEvent::User(Ev::Quit) => {
                if !app.closing {
                    app.closing = true;
                    app.save_all();
                    app.sites.clear();
                    app.window.request_close();
                }
                return None;
            }
            WinEvent::Resized(w, h) => {
                app.gui.set_size(w, h, app.window.scale_factor());
                app.layout();
                app.remember_window();
                app.on_minimize_change();
            }
            WinEvent::ScaleFactorChanged { scale, width, height } => {
                app.gui.set_size(width, height, scale);
                app.layout();
            }
            WinEvent::Moved => {
                for wv in app.sites.values() {
                    wv.notify_parent_moved();
                }
                app.remember_window();
            }
            WinEvent::Focused(f) => {
                app.on_focus_change(f);
                app.gui.on_event(&WinEvent::<Ev>::Focused(f));
            }
            WinEvent::MouseButton { pressed: true, .. } => {
                // Clicking the native egui dock/chrome must reclaim Win32
                // keyboard focus from the child WebView2 window so typing
                // in the address bar or Settings inputs works immediately.
                app.window.set_focus();
                app.gui.on_event(&event);
            }
            WinEvent::Key { vk, pressed: true, repeat: false } if app.handle_shortcut(vk) => {}
            WinEvent::Paint => {
                app.paint();
            }
            WinEvent::Wake => {
                if Instant::now() >= app.next_tick {
                    app.tick();
                }
            }
            WinEvent::User(ev) => app.handle(ev),
            other => {
                app.gui.on_event(&other);
            }
        }
        app.flush_downloads();
        if app.gui.dirty || app.gui.repaint_at.is_some_and(|t| Instant::now() >= t) {
            app.paint();
        }
        if app.gui.dirty {
            return Some(Instant::now());
        }
        let mut wake = app.next_tick;
        if app.dl_pending {
            wake = wake.min(app.dl_last_emit + Duration::from_millis(160));
        }
        if let Some(rt) = app.gui.repaint_at {
            wake = wake.min(rt);
        }
        Some(wake)
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quiet_hours_same_day_and_midnight_wrap() {
        // Same-day range 09:00 - 17:00
        assert!(!in_quiet_hours("09:00", "17:00", 8 * 60 + 59));
        assert!(in_quiet_hours("09:00", "17:00", 9 * 60));
        assert!(in_quiet_hours("09:00", "17:00", 16 * 60 + 59));
        assert!(!in_quiet_hours("09:00", "17:00", 17 * 60));

        // Midnight wraparound 23:00 - 07:00
        assert!(!in_quiet_hours("23:00", "07:00", 22 * 60 + 59));
        assert!(in_quiet_hours("23:00", "07:00", 23 * 60));
        assert!(in_quiet_hours("23:00", "07:00", 0));
        assert!(in_quiet_hours("23:00", "07:00", 6 * 60 + 59));
        assert!(!in_quiet_hours("23:00", "07:00", 7 * 60));

        // Disabled / invalid inputs
        assert!(!in_quiet_hours("", "", 12 * 60));
        assert!(!in_quiet_hours("23:00", "23:00", 23 * 60));
        assert!(!in_quiet_hours("25:00", "07:00", 0));
    }

    #[test]
    fn base64_decoder_handles_padding_and_payload() {
        assert_eq!(decode_base64("SGVsbG8="), b"Hello");
        assert_eq!(decode_base64("Um90TWF4eGluZw=="), b"RotMaxxing");
        assert_eq!(decode_base64(""), b"");
    }
}
