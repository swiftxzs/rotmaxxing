//! Pure-Rust `egui` shell UI: bottom dock bar, Downloads & History page,
//! categorized Settings page with live search, daily limit modal, and toasts.

mod dock;
mod downloads;
mod settings;
mod widgets;

use std::time::Instant;

use egui::{Color32, CornerRadius, FontFamily, FontId, Frame, Margin, RichText, Sense, Stroke, Vec2};
use serde_json::Value;

use crate::downloads::Item;
use crate::store::{DownloadQuality, Settings, UsageData};
use crate::update::Release;

pub const DOCK_HEIGHT: f64 = 44.0;

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum SettingsTab {
    #[default]
    General,
    Filters,
    ScreenTime,
    Downloads,
    System,
    Accounts,
}

impl SettingsTab {
    pub(crate) const ALL: [Self; 6] = [
        Self::General,
        Self::Filters,
        Self::ScreenTime,
        Self::Downloads,
        Self::System,
        Self::Accounts,
    ];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::General => "General",
            Self::Filters => "Filters & Privacy",
            Self::ScreenTime => "Screen Time",
            Self::Downloads => "Downloads",
            Self::System => "Memory & System",
            Self::Accounts => "Accounts & Updates",
        }
    }

    pub(crate) fn short_label(self) -> &'static str {
        match self {
            Self::General => "General",
            Self::Filters => "Filters",
            Self::ScreenTime => "Screen Time",
            Self::Downloads => "Downloads",
            Self::System => "System",
            Self::Accounts => "Accounts",
        }
    }

    pub(crate) fn subtitle(self) -> &'static str {
        match self {
            Self::General => "Startup platform, playback controls, Picture in Picture, and window behavior",
            Self::Filters => "Network ad blocking, feed scrubbing, DMs-only focus, and muted keywords",
            Self::ScreenTime => "Combined and per-site daily limits, quiet hours, and 7-day breakdown",
            Self::Downloads => "Destination folder, default quality, yt-dlp, and ffmpeg status",
            Self::System => "Background tab memory, battery saver, GPU acceleration, proxy, and backups",
            Self::Accounts => "Profiles, local WebView2 sessions, app updates, and keyboard shortcuts",
        }
    }

    pub(crate) fn icon(self) -> widgets::Icon {
        match self {
            Self::General => widgets::Icon::Sliders,
            Self::Filters => widgets::Icon::Shield,
            Self::ScreenTime => widgets::Icon::Clock,
            Self::Downloads => widgets::Icon::Download,
            Self::System => widgets::Icon::Cpu,
            Self::Accounts => widgets::Icon::User,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum DlFilter {
    #[default]
    All,
    Active,
    Done,
    Failed,
}

#[derive(Clone)]
pub struct ToastState {
    pub msg: String,
    pub at: Instant,
    pub action: Option<(String, UiCmd)>,
}

#[derive(Default)]
pub struct UiState {
    pub address: String,
    pub address_editing: bool,
    pub focus_address: bool,
    pub dl_input: String,
    pub ytdlp_status: Option<(String, String)>, // (version, path)
    pub ffmpeg_status: Option<String>,
    pub ytdlp_busy: bool,
    pub ytdlp_progress: f32,
    pub update_status: String,
    pub update_busy: bool,
    pub toast: Option<ToastState>,
    pub muted_kw_buf: String,
    pub proxy_buf: String,
    pub quiet_start_buf: String,
    pub quiet_end_buf: String,
    pub new_profile_buf: String,
    pub bufs_init: bool,
    pub(crate) settings_tab: SettingsTab,
    pub(crate) settings_query: String,
    pub(crate) dl_filter: DlFilter,
}

impl UiState {
    pub fn set_toast(&mut self, msg: impl Into<String>) {
        self.toast = Some(ToastState { msg: msg.into(), at: Instant::now(), action: None });
    }

    pub fn set_toast_action(&mut self, msg: impl Into<String>, btn_label: impl Into<String>, cmd: UiCmd) {
        self.toast = Some(ToastState {
            msg: msg.into(),
            at: Instant::now(),
            action: Some((btn_label.into(), cmd)),
        });
    }
}

pub struct UiSnapshot<'a> {
    pub page: &'static str,
    pub split_view: bool,
    pub always_on_top: bool,
    pub speed: f32,
    pub url: &'a str,
    pub loading: bool,
    pub can_back: bool,
    pub can_fwd: bool,
    pub blocked: u64,
    pub usage_today: (u64, u64), // (tiktok, instagram)
    pub usage: &'a UsageData,
    pub limit_shown: bool,
    pub limit_reason: &'a str,
    pub bar_color: Option<&'a str>,
    pub settings: &'a Settings,
    pub downloads: &'a [Item],
    pub history: &'a [(String, String)], // (platform, url)
    pub download_dir: &'a str,
    pub profile: &'a str,
    pub profiles: &'a [String],
    pub update: Option<&'a Release>,
}

#[derive(Clone)]
pub enum UiCmd {
    Show(&'static str),
    ToggleSplit,
    ToggleTopmost,
    CycleSpeed,
    Nav(&'static str),
    Go(String),
    DownloadCurrent,
    DownloadUrl(String, DownloadQuality),
    DownloadCancel(String),
    DownloadRetry(String),
    DownloadClear,
    ClearHistory,
    ShowFile(String),
    OpenDownloadDir,
    Pip,
    OpenExternal,
    SetSetting(Value),
    ChooseDownloadDir,
    ClearCache,
    ExportBackup,
    ImportBackup,
    OpenCustomCss,
    YtdlpFetch,
    UpdateCheck,
    UpdateInstall,
    SignOut(&'static str),
    LaunchProfile(String),
    LimitSnooze(u64),
    LimitClose,
}

// ---- Studio Obsidian Palette (derived from RotMaxxing brand cyan + rose) ----
pub(crate) const BG: Color32 = Color32::from_rgb(0x0B, 0x0C, 0x10);
pub(crate) const RAIL: Color32 = Color32::from_rgb(0x10, 0x12, 0x18);
pub(crate) const PANEL: Color32 = Color32::from_rgb(0x15, 0x18, 0x21);
pub(crate) const PANEL2: Color32 = Color32::from_rgb(0x1C, 0x20, 0x2C);
pub(crate) const PANEL_HOVER: Color32 = Color32::from_rgb(0x24, 0x29, 0x38);
pub(crate) const INPUT_BG: Color32 = Color32::from_rgb(0x0E, 0x10, 0x16);
pub(crate) const LINE: Color32 = Color32::from_rgb(0x23, 0x27, 0x36);
pub(crate) const LINE_STRONG: Color32 = Color32::from_rgb(0x36, 0x3D, 0x52);

pub(crate) const TEXT: Color32 = Color32::from_rgb(0xF3, 0xF5, 0xF8);
pub(crate) const TEXT_SUB: Color32 = Color32::from_rgb(0xB8, 0xBF, 0xCE);
pub(crate) const MUTED: Color32 = Color32::from_rgb(0x8B, 0x93, 0xA7);

pub(crate) const ACCENT: Color32 = Color32::from_rgb(0x22, 0xD3, 0xEE);
pub(crate) const ACCENT_DARK: Color32 = Color32::from_rgb(0x08, 0x91, 0xB2);
pub(crate) const ACCENT_BG: Color32 = Color32::from_rgb(0x0E, 0x29, 0x33);
pub(crate) const ACCENT_TEXT_ON: Color32 = Color32::from_rgb(0x07, 0x13, 0x18);

pub(crate) const TIKTOK: Color32 = Color32::from_rgb(0x22, 0xD3, 0xEE);
pub(crate) const TIKTOK_BG: Color32 = Color32::from_rgb(0x0D, 0x26, 0x2F);
pub(crate) const INSTAGRAM: Color32 = Color32::from_rgb(0xF4, 0x3F, 0x5E);
pub(crate) const INSTAGRAM_BG: Color32 = Color32::from_rgb(0x2D, 0x13, 0x1D);

pub(crate) const SUCCESS: Color32 = Color32::from_rgb(0x34, 0xD3, 0x99);
pub(crate) const WARN: Color32 = Color32::from_rgb(0xFB, 0xBF, 0x24);
pub(crate) const DANGER: Color32 = Color32::from_rgb(0xF8, 0x71, 0x71);
pub(crate) const DANGER_BG: Color32 = Color32::from_rgb(0x2B, 0x14, 0x18);

pub(crate) fn font_sb(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("semibold".into()))
}

pub(crate) fn font_mono(size: f32) -> FontId {
    FontId::new(size, FontFamily::Monospace)
}

pub(crate) fn sb(text: impl Into<String>, size: f32, color: Color32) -> RichText {
    RichText::new(text).font(font_sb(size)).color(color)
}

pub(crate) fn mono(text: impl Into<String>, size: f32, color: Color32) -> RichText {
    RichText::new(text).font(font_mono(size)).color(color)
}

pub(crate) fn parse_rgb(s: &str) -> Option<Color32> {
    let inner = s.split('(').nth(1)?.split(')').next()?;
    let nums: Vec<u8> = inner
        .split(',')
        .take(3)
        .filter_map(|p| p.trim().parse::<f32>().ok().map(|v| v.clamp(0.0, 255.0) as u8))
        .collect();
    if nums.len() == 3 {
        Some(Color32::from_rgb(nums[0], nums[1], nums[2]))
    } else {
        None
    }
}

pub(crate) fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round().clamp(0.0, 255.0) as u8;
    Color32::from_rgb(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()))
}

pub(crate) fn fmt_dur(sec: u64) -> String {
    let m = sec / 60;
    if m >= 60 {
        format!("{}h {}m", m / 60, m % 60)
    } else {
        format!("{m}m")
    }
}

pub(crate) fn feed_of(url: &str) -> Option<&'static str> {
    if url.contains("tiktok.com/") {
        if url.contains("/following") {
            return Some("following");
        }
        if url.ends_with("tiktok.com/") || url.contains("/foryou") {
            return Some("home");
        }
    } else if url.contains("instagram.com/") {
        if url.contains("variant=following") {
            return Some("following");
        }
        if url.ends_with("instagram.com/") || url.contains("instagram.com/?") {
            return Some("home");
        }
    }
    None
}

pub(crate) fn count_active_filters(s: &Settings) -> usize {
    let f = &s.filters;
    let flags = [
        s.block_trackers,
        f.hide_sponsored,
        f.hide_suggested,
        f.hide_reels_tab,
        f.hide_explore,
        f.hide_live,
        f.hide_shop,
        f.hide_counts,
        f.grayscale,
        f.dms_only_instagram,
        !f.muted_keywords.trim().is_empty(),
    ];
    flags.into_iter().filter(|&b| b).count()
}

pub fn draw(ctx: &egui::Context, state: &mut UiState, snap: &UiSnapshot<'_>) -> Vec<UiCmd> {
    let mut cmds = Vec::new();
    let is_site = snap.page == "tiktok" || snap.page == "instagram" || snap.split_view;

    if !state.bufs_init {
        state.muted_kw_buf = snap.settings.filters.muted_keywords.clone();
        state.proxy_buf = snap.settings.proxy_server.clone();
        state.quiet_start_buf = snap.settings.quiet_start.clone();
        state.quiet_end_buf = snap.settings.quiet_end.clone();
        state.bufs_init = true;
    }

    if !state.address_editing {
        state.address = if is_site { snap.url.to_string() } else { String::new() };
    }

    if let Some(t) = &state.toast {
        let ttl = if t.action.is_some() { 6.5 } else { 3.5 };
        if t.at.elapsed().as_secs_f32() >= ttl {
            state.toast = None;
        } else {
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
        }
    }

    dock::draw_dock(ctx, state, snap, is_site, &mut cmds);

    if snap.limit_shown {
        widgets::draw_limit_modal(ctx, snap, &mut cmds);
    } else if snap.page == "downloads" {
        downloads::draw_downloads(ctx, state, snap, &mut cmds);
    } else if snap.page == "settings" {
        settings::draw_settings(ctx, state, snap, &mut cmds);
    }

    // ---- Toast pill (floating on Settings/Downloads; site pages render it inside the dock) ----
    if !is_site
        && let Some(toast) = state.toast.clone()
    {
        let mut clear_toast = false;
        egui::Area::new(egui::Id::new("toast"))
            .anchor(egui::Align2::CENTER_BOTTOM, Vec2::new(0.0, -(DOCK_HEIGHT as f32 + 12.0)))
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                Frame::new()
                    .fill(PANEL)
                    .stroke(Stroke::new(1.0_f32, LINE_STRONG))
                    .corner_radius(CornerRadius::same(16))
                    .inner_margin(Margin::symmetric(14, 7))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let (dot_r, _) = ui.allocate_exact_size(Vec2::new(7.0, 7.0), Sense::hover());
                            ui.painter().circle_filled(dot_r.center(), 3.2, ACCENT);
                            ui.label(RichText::new(&toast.msg).size(12.5).color(TEXT));
                            if let Some((lbl, cmd)) = toast.action {
                                ui.add_space(6.0);
                                if widgets::small_accent_btn(ui, &lbl).clicked() {
                                    cmds.push(cmd);
                                    clear_toast = true;
                                }
                            }
                        });
                    });
            });
        if clear_toast {
            state.toast = None;
        }
    }

    cmds
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::egui_gdi::EguiGdi;
    use crate::store::DayUsage;

    fn write_bmp(path: &std::path::Path, w: u32, h: u32, bgra: &[u32]) {
        let img_bytes = w * h * 4;
        let file_size = 54 + img_bytes;
        let mut out = Vec::with_capacity(file_size as usize);
        out.extend_from_slice(b"BM");
        out.extend_from_slice(&file_size.to_le_bytes());
        out.extend_from_slice(&[0u8; 4]);
        out.extend_from_slice(&54u32.to_le_bytes());
        out.extend_from_slice(&40u32.to_le_bytes());
        out.extend_from_slice(&(w as i32).to_le_bytes());
        out.extend_from_slice(&(-(h as i32)).to_le_bytes()); // top-down
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&32u16.to_le_bytes());
        out.extend_from_slice(&[0u8; 24]);
        for &px in bgra {
            out.extend_from_slice(&px.to_le_bytes());
        }
        let _ = std::fs::write(path, out);
    }

    #[test]
    fn renders_all_ui_surfaces_cleanly() {
        let dump_dir = std::env::var("ROTMAXXING_DUMP_UI_DIR").ok().map(std::path::PathBuf::from);
        if let Some(ref d) = dump_dir {
            let _ = std::fs::create_dir_all(d);
        }

        let settings = Settings { daily_limit_minutes: 60, ..Settings::default() };
        let days = crate::win::last_7_days();
        let mut usage = UsageData::default();
        let samples = [(1800, 900), (2400, 1500), (1200, 600), (3100, 1400), (900, 1800), (2100, 1100), (1500, 840)];
        for ((k, _), (tiktok, instagram)) in days.into_iter().zip(samples) {
            usage.days.insert(k, DayUsage { tiktok, instagram });
        }
        #[allow(clippy::field_reassign_with_default)]
        let downloads = {
            let mut d1 = Item::default();
            d1.id = "1".into();
            d1.url = "https://www.tiktok.com/@creator/video/7400001".into();
            d1.title = "creator - Tokyo rain cinematic edit".into();
            d1.platform = Some("tiktok".into());
            d1.status = "running".into();
            d1.percent = 64.0;
            d1.speed = "4.8 MiB/s".into();
            d1.eta = "00:05".into();

            let mut d2 = Item::default();
            d2.id = "2".into();
            d2.url = "https://www.instagram.com/reel/Cx92abc/".into();
            d2.title = "designstudio - Minimalist desk setup".into();
            d2.platform = Some("instagram".into());
            d2.status = "done".into();
            d2.percent = 100.0;
            d2.files = vec!["C:\\Users\\sw1ft\\Downloads\\RotMaxxing\\designstudio-reel.mp4".into()];

            let mut d3 = Item::default();
            d3.id = "3".into();
            d3.url = "https://www.tiktok.com/@other/video/7400002".into();
            d3.title = "other - Private clip".into();
            d3.platform = Some("tiktok".into());
            d3.status = "error".into();
            d3.error = "Video is private or unavailable".into();

            vec![d1, d2, d3]
        };
        let history = vec![
            ("tiktok".into(), "https://www.tiktok.com/@creator/video/7400001".into()),
            ("instagram".into(), "https://www.instagram.com/reel/Cx92abc/".into()),
        ];
        let profiles = vec!["default".into(), "work".into()];

        let cases: &[(&str, u32, u32, &'static str, SettingsTab, bool)] = &[
            ("settings_general_1440x900.bmp", 1440, 900, "settings", SettingsTab::General, false),
            ("settings_screentime_1440x900.bmp", 1440, 900, "settings", SettingsTab::ScreenTime, false),
            ("settings_filters_1440x900.bmp", 1440, 900, "settings", SettingsTab::Filters, false),
            ("settings_accounts_1440x900.bmp", 1440, 900, "settings", SettingsTab::Accounts, false),
            ("downloads_1440x900.bmp", 1440, 900, "downloads", SettingsTab::General, false),
            ("settings_narrow_760x640.bmp", 760, 640, "settings", SettingsTab::General, false),
            ("limit_modal_1280x800.bmp", 1280, 800, "tiktok", SettingsTab::General, true),
        ];

        for &(fname, w, h, page, tab, limit_shown) in cases {
            let mut gdi = EguiGdi::new(1.0, w, h);
            let mut st = UiState {
                settings_tab: tab,
                ytdlp_status: Some(("2026.12.01".into(), "C:\\Users\\sw1ft\\AppData\\Local\\RotMaxxing\\yt-dlp.exe".into())),
                ffmpeg_status: Some("ffmpeg".into()),
                ..Default::default()
            };
            let snap = UiSnapshot {
                page,
                split_view: false,
                always_on_top: false,
                speed: 1.5,
                url: "https://www.tiktok.com/foryou",
                loading: false,
                can_back: true,
                can_fwd: false,
                blocked: 142,
                usage_today: (1500, 840),
                usage: &usage,
                limit_shown,
                limit_reason: "",
                bar_color: None,
                settings: &settings,
                downloads: &downloads,
                history: &history,
                download_dir: "C:\\Users\\sw1ft\\Downloads\\RotMaxxing",
                profile: "default",
                profiles: &profiles,
                update: None,
            };
            let fb = gdi.render_offscreen(|ctx| {
                let _ = draw(ctx, &mut st, &snap);
            });
            assert_eq!(fb.len(), (w * h) as usize);
            assert!(fb.iter().any(|&p| p != fb[0]), "{fname} rendered blank");
            if let Some(ref d) = dump_dir {
                write_bmp(&d.join(fname), w, h, fb);
            }
        }
    }
}
