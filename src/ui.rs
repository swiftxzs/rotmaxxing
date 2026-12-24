//! Pure-Rust `egui` shell UI: bottom dock bar, Downloads & History page,
//! categorized Settings page with live search, daily limit modal, and toasts.

use std::time::Instant;

use egui::{
    Align, Color32, CornerRadius, FontFamily, FontId, Frame, Layout, Margin, Pos2, Rect, RichText,
    ScrollArea, Sense, Stroke, StrokeKind, TextEdit, Ui, Vec2,
};
use serde_json::{json, Value};

use crate::downloads::Item;
use crate::update::{self, Release};

pub const DOCK_HEIGHT: f64 = 44.0;

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum SettingsTab {
    #[default]
    General,
    Filters,
    ScreenTime,
    Downloads,
    System,
    Accounts,
}

impl SettingsTab {
    const ALL: [Self; 6] = [
        Self::General,
        Self::Filters,
        Self::ScreenTime,
        Self::Downloads,
        Self::System,
        Self::Accounts,
    ];

    fn label(self) -> &'static str {
        match self {
            Self::General => "General",
            Self::Filters => "Filters & Privacy",
            Self::ScreenTime => "Screen Time",
            Self::Downloads => "Downloads",
            Self::System => "Memory & System",
            Self::Accounts => "Accounts & Updates",
        }
    }

    fn short_label(self) -> &'static str {
        match self {
            Self::General => "General",
            Self::Filters => "Filters",
            Self::ScreenTime => "Screen Time",
            Self::Downloads => "Downloads",
            Self::System => "System",
            Self::Accounts => "Accounts",
        }
    }

    fn subtitle(self) -> &'static str {
        match self {
            Self::General => "Startup platform, playback controls, Picture in Picture, and window behavior",
            Self::Filters => "Network ad blocking, feed scrubbing, distraction toggles, and muted keywords",
            Self::ScreenTime => "Daily usage budget, quiet-hours lock, and 7-day activity breakdown",
            Self::Downloads => "Destination folder and yt-dlp video/audio engine",
            Self::System => "Background tab memory, battery saver, GPU acceleration, proxy, and backups",
            Self::Accounts => "Local WebView2 sessions, app updates, and keyboard shortcuts",
        }
    }

    fn icon(self) -> Icon {
        match self {
            Self::General => Icon::Sliders,
            Self::Filters => Icon::Shield,
            Self::ScreenTime => Icon::Clock,
            Self::Downloads => Icon::Download,
            Self::System => Icon::Cpu,
            Self::Accounts => Icon::User,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum DlFilter {
    #[default]
    All,
    Active,
    Done,
    Failed,
}

#[derive(Default)]
pub struct UiState {
    pub address: String,
    pub address_editing: bool,
    pub focus_address: bool,
    pub dl_input: String,
    pub dl_audio_only: bool,
    pub ytdlp_status: Option<(String, String)>, // (version, path)
    pub ytdlp_busy: bool,
    pub ytdlp_progress: f32,
    pub update_status: String,
    pub update_busy: bool,
    pub toast: Option<(String, Instant)>,
    pub muted_kw_buf: String,
    pub proxy_buf: String,
    pub quiet_start_buf: String,
    pub quiet_end_buf: String,
    pub bufs_init: bool,
    settings_tab: SettingsTab,
    settings_query: String,
    dl_filter: DlFilter,
}

impl UiState {
    pub fn set_toast(&mut self, msg: impl Into<String>) {
        self.toast = Some((msg.into(), Instant::now()));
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
    pub usage_days: &'a Value,
    pub limit_minutes: u64,
    pub limit_shown: bool,
    pub limit_reason: &'a str,
    pub bar_color: Option<&'a str>,
    pub settings: &'a Value,
    pub downloads: &'a [Item],
    pub history: &'a [(String, String)], // (platform, url)
    pub download_dir: &'a str,
    pub profile: &'a str,
    pub update: Option<&'a Release>,
}

pub enum UiCmd {
    Show(&'static str),
    ToggleSplit,
    ToggleTopmost,
    CycleSpeed,
    Nav(&'static str),
    Go(String),
    DownloadCurrent,
    DownloadUrl(String, bool),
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
    LimitSnooze(u64),
    LimitClose,
}

// ---- Studio Obsidian Palette (derived from RotMaxxing brand cyan + rose) ----
const BG: Color32 = Color32::from_rgb(0x0B, 0x0C, 0x10);
const RAIL: Color32 = Color32::from_rgb(0x10, 0x12, 0x18);
const PANEL: Color32 = Color32::from_rgb(0x15, 0x18, 0x21);
const PANEL2: Color32 = Color32::from_rgb(0x1C, 0x20, 0x2C);
const PANEL_HOVER: Color32 = Color32::from_rgb(0x24, 0x29, 0x38);
const INPUT_BG: Color32 = Color32::from_rgb(0x0E, 0x10, 0x16);
const LINE: Color32 = Color32::from_rgb(0x23, 0x27, 0x36);
const LINE_STRONG: Color32 = Color32::from_rgb(0x36, 0x3D, 0x52);

const TEXT: Color32 = Color32::from_rgb(0xF3, 0xF5, 0xF8);
const TEXT_SUB: Color32 = Color32::from_rgb(0xB8, 0xBF, 0xCE);
const MUTED: Color32 = Color32::from_rgb(0x8B, 0x93, 0xA7);

const ACCENT: Color32 = Color32::from_rgb(0x22, 0xD3, 0xEE);
const ACCENT_DARK: Color32 = Color32::from_rgb(0x08, 0x91, 0xB2);
const ACCENT_BG: Color32 = Color32::from_rgb(0x0E, 0x29, 0x33);
const ACCENT_TEXT_ON: Color32 = Color32::from_rgb(0x07, 0x13, 0x18);

const TIKTOK: Color32 = Color32::from_rgb(0x22, 0xD3, 0xEE);
const TIKTOK_BG: Color32 = Color32::from_rgb(0x0D, 0x26, 0x2F);
const INSTAGRAM: Color32 = Color32::from_rgb(0xF4, 0x3F, 0x5E);
const INSTAGRAM_BG: Color32 = Color32::from_rgb(0x2D, 0x13, 0x1D);

const SUCCESS: Color32 = Color32::from_rgb(0x34, 0xD3, 0x99);
const WARN: Color32 = Color32::from_rgb(0xFB, 0xBF, 0x24);
const DANGER: Color32 = Color32::from_rgb(0xF8, 0x71, 0x71);
const DANGER_BG: Color32 = Color32::from_rgb(0x2B, 0x14, 0x18);

fn font_sb(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("semibold".into()))
}

fn font_mono(size: f32) -> FontId {
    FontId::new(size, FontFamily::Monospace)
}

fn sb(text: impl Into<String>, size: f32, color: Color32) -> RichText {
    RichText::new(text).font(font_sb(size)).color(color)
}

fn mono(text: impl Into<String>, size: f32, color: Color32) -> RichText {
    RichText::new(text).font(font_mono(size)).color(color)
}

fn parse_rgb(s: &str) -> Option<Color32> {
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

fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round().clamp(0.0, 255.0) as u8;
    Color32::from_rgb(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()))
}

fn fmt_dur(sec: u64) -> String {
    let m = sec / 60;
    if m >= 60 {
        format!("{}h {}m", m / 60, m % 60)
    } else {
        format!("{m}m")
    }
}

fn feed_of(url: &str) -> Option<&'static str> {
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

fn count_active_filters(settings: &Value) -> usize {
    let mut n = 0;
    if settings["blockTrackers"].as_bool().unwrap_or(true) {
        n += 1;
    }
    for k in [
        "hideSponsored",
        "hideSuggested",
        "hideReelsTab",
        "hideExplore",
        "hideLive",
        "hideShop",
        "hideCounts",
        "grayscale",
    ] {
        if settings["filters"][k].as_bool().unwrap_or(false) {
            n += 1;
        }
    }
    if !settings["filters"]["mutedKeywords"].as_str().unwrap_or("").trim().is_empty() {
        n += 1;
    }
    n
}

pub fn draw(ctx: &egui::Context, state: &mut UiState, snap: &UiSnapshot<'_>) -> Vec<UiCmd> {
    let mut cmds = Vec::new();
    let is_site = snap.page == "tiktok" || snap.page == "instagram" || snap.split_view;

    if !state.bufs_init {
        state.muted_kw_buf = snap.settings["filters"]["mutedKeywords"].as_str().unwrap_or("").to_string();
        state.proxy_buf = snap.settings["proxyServer"].as_str().unwrap_or("").to_string();
        state.quiet_start_buf = snap.settings["quietStart"].as_str().unwrap_or("").to_string();
        state.quiet_end_buf = snap.settings["quietEnd"].as_str().unwrap_or("").to_string();
        state.bufs_init = true;
    }

    if !state.address_editing {
        state.address = if is_site { snap.url.to_string() } else { String::new() };
    }

    if let Some((_, t)) = &state.toast {
        if t.elapsed().as_secs_f32() >= 3.5 {
            state.toast = None;
        } else {
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
        }
    }

    draw_dock(ctx, state, snap, is_site, &mut cmds);

    if snap.limit_shown {
        draw_limit_modal(ctx, snap, &mut cmds);
    } else if snap.page == "downloads" {
        draw_downloads(ctx, state, snap, &mut cmds);
    } else if snap.page == "settings" {
        draw_settings(ctx, state, snap, &mut cmds);
    }

    // ---- Toast pill (floating on Settings/Downloads; site pages render it inside the dock) ----
    if !is_site
        && let Some((msg, _)) = &state.toast
    {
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
                            ui.label(RichText::new(msg).size(12.5).color(TEXT));
                        });
                    });
            });
    }

    cmds
}

// ============================================================================
// Bottom Dock Bar
// ============================================================================

fn draw_dock(
    ctx: &egui::Context,
    state: &mut UiState,
    snap: &UiSnapshot<'_>,
    is_site: bool,
    cmds: &mut Vec<UiCmd>,
) {
    let dock_bg = if is_site {
        snap.bar_color.and_then(parse_rgb).unwrap_or(RAIL)
    } else {
        RAIL
    };
    let luma = 0.2126 * dock_bg.r() as f32 + 0.7152 * dock_bg.g() as f32 + 0.0722 * dock_bg.b() as f32;
    let light = is_site && luma > 140.0;
    let fg = if light { Color32::from_rgb(0x11, 0x13, 0x18) } else { TEXT };
    let muted = if light { Color32::from_rgb(0x52, 0x5A, 0x6B) } else { MUTED };
    let surface = mix(dock_bg, if light { Color32::BLACK } else { Color32::WHITE }, if light { 0.055 } else { 0.065 });
    let surface2 = mix(dock_bg, if light { Color32::BLACK } else { Color32::WHITE }, if light { 0.11 } else { 0.13 });
    let border = mix(dock_bg, if light { Color32::BLACK } else { Color32::WHITE }, if light { 0.14 } else { 0.12 });
    let accent = if light { ACCENT_DARK } else { ACCENT };
    let accent_fg = if light { Color32::WHITE } else { ACCENT_TEXT_ON };

    egui::TopBottomPanel::bottom("dock")
        .exact_height(DOCK_HEIGHT as f32)
        .frame(
            Frame::new()
                .fill(dock_bg)
                .stroke(Stroke::new(1.0_f32, border))
                .inner_margin(Margin::symmetric(10, 6)),
        )
        .show(ctx, |ui| {
            let win_w = ui.available_width();
            ui.spacing_mut().item_spacing.x = 5.0;
            ui.horizontal_centered(|ui| {
                // Unified Platform Switcher Segmented Pill
                let show_labels = win_w > 1060.0;
                Frame::new()
                    .fill(surface)
                    .stroke(Stroke::new(1.0_f32, border))
                    .corner_radius(CornerRadius::same(9))
                    .inner_margin(Margin::same(2))
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;
                        for (id, lbl, short, dot_col) in [
                            ("tiktok", "TikTok", "TT", TIKTOK),
                            ("instagram", "Instagram", "IG", INSTAGRAM),
                        ] {
                            let active = !snap.split_view && snap.page == id;
                            let text = if show_labels { lbl } else { short };
                            if dock_site_pill(ui, text, active, dot_col, fg, muted, surface2) {
                                cmds.push(UiCmd::Show(id));
                            }
                        }
                        if win_w > 840.0
                            && dock_site_pill(ui, "Split", snap.split_view, accent, fg, muted, surface2)
                        {
                            cmds.push(UiCmd::ToggleSplit);
                        }
                    });

                dock_sep(ui, border);

                // Navigation cluster
                if dock_icon_btn(ui, Icon::Back, "Back (Alt+←)", is_site && snap.can_back, fg, muted, surface2, false, accent) {
                    cmds.push(UiCmd::Nav("back"));
                }
                if dock_icon_btn(ui, Icon::Forward, "Forward (Alt+→)", is_site && snap.can_fwd, fg, muted, surface2, false, accent) {
                    cmds.push(UiCmd::Nav("forward"));
                }
                let (rl_icon, rl_tip, rl_act) = if snap.loading {
                    (Icon::Stop, "Stop loading", "stop")
                } else {
                    (Icon::Reload, "Reload (Ctrl+R)", "reload")
                };
                if dock_icon_btn(ui, rl_icon, rl_tip, is_site, fg, muted, surface2, false, accent) {
                    cmds.push(UiCmd::Nav(rl_act));
                }

                // Feed toggle (Home / Following)
                if is_site && win_w > 780.0 {
                    let feed = feed_of(snap.url);
                    Frame::new()
                        .fill(surface)
                        .stroke(Stroke::new(1.0_f32, border))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::same(2))
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.x = 2.0;
                            let home_lbl = if snap.page == "instagram" { "Home" } else { "For you" };
                            for (key, lbl) in [("home", home_lbl), ("following", "Following")] {
                                let act = feed == Some(key);
                                let b = egui::Button::new(if act {
                                    sb(lbl, 11.5, fg)
                                } else {
                                    RichText::new(lbl).size(11.5).color(muted)
                                })
                                .fill(if act { surface2 } else { Color32::TRANSPARENT })
                                .stroke(Stroke::NONE)
                                .corner_radius(CornerRadius::same(6))
                                .min_size(Vec2::new(0.0, 24.0));
                                if ui.add(b).clicked() {
                                    cmds.push(UiCmd::Nav(key));
                                }
                            }
                        });
                }

                // Exact right-cluster width reservation so the address bar fills cleanly
                let active_dls = snap.downloads.iter().filter(|d| d.status == "running" || d.status == "queued").count();
                let mut right_w = 152.0;
                if win_w > 1100.0 && is_site { right_w += 38.0; } // speed
                if win_w > 1100.0 { right_w += 34.0; } // pin
                if win_w > 980.0 { right_w += 34.0; } // external
                if win_w > 900.0 { right_w += 54.0; } // shield count
                if win_w > 1000.0 { right_w += 78.0; } // usage time
                if snap.update.is_some() { right_w += 116.0; }
                let addr_w = (ui.available_width() - right_w).max(130.0);

                // Address / Search pill — transiently shows toast on site pages so WebView2 never occludes it.
                let inline_toast = if is_site && !state.address_editing && !state.focus_address {
                    state.toast.as_ref().map(|(m, _)| m.clone())
                } else {
                    None
                };
                if let Some(msg) = inline_toast {
                    Frame::new()
                        .fill(surface2)
                        .stroke(Stroke::new(1.0_f32, accent.gamma_multiply(0.55)))
                        .corner_radius(CornerRadius::same(15))
                        .inner_margin(Margin::symmetric(10, 5))
                        .show(ui, |ui| {
                            ui.allocate_ui_with_layout(
                                Vec2::new((addr_w - 20.0).max(110.0), 18.0),
                                Layout::left_to_right(Align::Center),
                                |ui| {
                                    let (dot_r, _) = ui.allocate_exact_size(Vec2::new(7.0, 7.0), Sense::hover());
                                    ui.painter().circle_filled(dot_r.center(), 3.2, accent);
                                    ui.add_space(4.0);
                                    let lbl = ui.add(
                                        egui::Label::new(RichText::new(msg).size(12.0).color(fg))
                                            .truncate()
                                            .sense(Sense::click()),
                                    );
                                    if lbl.clicked() {
                                        state.toast = None;
                                        ui.ctx().request_repaint();
                                    }
                                },
                            );
                        });
                } else {
                    Frame::new()
                        .fill(surface)
                        .stroke(Stroke::new(1.0_f32, if state.address_editing { accent } else { border }))
                        .corner_radius(CornerRadius::same(15))
                        .inner_margin(Margin::symmetric(10, 5))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                let (sr, _) = ui.allocate_exact_size(Vec2::new(13.0, 13.0), Sense::hover());
                                paint_icon(ui.painter(), sr.center(), Icon::Search, if state.address_editing { accent } else { muted });
                                ui.add_space(2.0);
                                let hint = if is_site {
                                    format!(
                                        "Search {}, @username, or paste a link",
                                        if snap.page == "tiktok" { "TikTok" } else { "Instagram" }
                                    )
                                } else {
                                    "Search, @username, or paste a link".to_string()
                                };
                                let te = TextEdit::singleline(&mut state.address)
                                    .hint_text(RichText::new(hint).size(12.0).color(muted))
                                    .font(FontId::proportional(12.0))
                                    .text_color(fg)
                                    .frame(false)
                                    .desired_width((addr_w - 38.0).max(80.0));
                                let mut out = te.show(ui);
                                let resp = out.response;
                                if state.focus_address {
                                    resp.request_focus();
                                    let len = state.address.chars().count();
                                    out.state.cursor.set_char_range(Some(egui::text::CCursorRange::two(
                                        egui::text::CCursor::new(0),
                                        egui::text::CCursor::new(len),
                                    )));
                                    out.state.store(ui.ctx(), resp.id);
                                    state.focus_address = false;
                                    state.address_editing = true;
                                } else {
                                    state.address_editing = resp.has_focus();
                                }
                                if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                                    cmds.push(UiCmd::Go(state.address.clone()));
                                }
                            });
                        });
                }

                // Speed pill
                if win_w > 1100.0 && is_site {
                    let boosted = (snap.speed - 1.0).abs() > 0.05;
                    let spd = format!(
                        "{}x",
                        if (snap.speed - snap.speed.round()).abs() < 0.05 {
                            format!("{:.0}", snap.speed)
                        } else {
                            format!("{:.1}", snap.speed)
                        }
                    );
                    let sb_btn = egui::Button::new(mono(spd, 11.5, if boosted { accent } else { muted }))
                        .fill(if boosted { surface2 } else { Color32::TRANSPARENT })
                        .stroke(if boosted { Stroke::new(1.0_f32, accent.gamma_multiply(0.4)) } else { Stroke::NONE })
                        .corner_radius(CornerRadius::same(7))
                        .min_size(Vec2::new(34.0, 28.0));
                    if ui.add(sb_btn).on_hover_text("Playback speed (1x / 1.5x / 2x) · Hold Space for 2x").clicked() {
                        cmds.push(UiCmd::CycleSpeed);
                    }
                }

                // Always-on-top pin icon
                if win_w > 1100.0
                    && dock_icon_btn(ui, Icon::Pin, "Always on top (Ctrl+Shift+T)", true, fg, muted, surface2, snap.always_on_top, accent)
                {
                    cmds.push(UiCmd::ToggleTopmost);
                }

                if dock_icon_btn(ui, Icon::Download, "Download this post (Ctrl+D)", is_site, fg, muted, surface2, false, accent) {
                    cmds.push(UiCmd::DownloadCurrent);
                }
                if dock_icon_btn(ui, Icon::Pip, "Picture in picture (Ctrl+Shift+P)", is_site, fg, muted, surface2, false, accent) {
                    cmds.push(UiCmd::Pip);
                }
                if win_w > 980.0
                    && dock_icon_btn(ui, Icon::External, "Open in browser", is_site, fg, muted, surface2, false, accent)
                {
                    cmds.push(UiCmd::OpenExternal);
                }

                // Telemetry pills (Shield + Screen Time)
                if win_w > 900.0 {
                    let (r, resp) = ui.allocate_exact_size(Vec2::new(14.0, 14.0), Sense::hover());
                    paint_icon(ui.painter(), r.center(), Icon::Shield, if snap.blocked > 0 { accent } else { muted });
                    ui.label(mono(snap.blocked.to_string(), 11.5, muted))
                        .on_hover_text("Ads, trackers, and sponsored posts blocked this session");
                    resp.on_hover_text("Ads, trackers, and sponsored posts blocked this session");
                    ui.add_space(4.0);
                }

                if win_w > 1000.0 {
                    let total = snap.usage_today.0 + snap.usage_today.1;
                    let lim_s = snap.limit_minutes * 60;
                    let col = if lim_s > 0 && total >= lim_s {
                        DANGER
                    } else if lim_s > 0 && total >= (lim_s * 4) / 5 {
                        WARN
                    } else {
                        muted
                    };
                    let txt = if snap.limit_minutes > 0 {
                        format!("{}/{}m", fmt_dur(total), snap.limit_minutes)
                    } else {
                        fmt_dur(total)
                    };
                    ui.label(mono(txt, 11.5, col)).on_hover_text(format!(
                        "Today: TikTok {} · Instagram {}",
                        fmt_dur(snap.usage_today.0),
                        fmt_dur(snap.usage_today.1)
                    ));
                }

                if let Some(rel) = snap.update {
                    let btn = egui::Button::new(sb(format!("Update {}", rel.version), 11.5, accent_fg))
                        .fill(accent)
                        .stroke(Stroke::NONE)
                        .corner_radius(CornerRadius::same(12))
                        .min_size(Vec2::new(0.0, 26.0));
                    if ui.add_enabled(!state.update_busy, btn).clicked() {
                        cmds.push(UiCmd::UpdateInstall);
                    }
                }

                dock_sep(ui, border);

                // Downloads & Settings tabs
                let dl_act = snap.page == "downloads";
                if dock_tab_icon_btn(ui, Icon::Download, active_dls, "Downloads (Ctrl+3)", dl_act, fg, muted, surface2, accent, accent_fg) {
                    cmds.push(UiCmd::Show("downloads"));
                }
                let set_act = snap.page == "settings";
                if dock_tab_icon_btn(ui, Icon::Gear, 0, "Settings (Ctrl+,)", set_act, fg, muted, surface2, accent, accent_fg) {
                    cmds.push(UiCmd::Show("settings"));
                }
            });
        });
}

fn dock_site_pill(
    ui: &mut Ui,
    label: &str,
    active: bool,
    dot_col: Color32,
    fg: Color32,
    muted: Color32,
    active_bg: Color32,
) -> bool {
    let galley = ui.painter().layout_no_wrap(
        label.to_string(),
        if active { font_sb(12.0) } else { FontId::proportional(12.0) },
        if active { fg } else { muted },
    );
    let dot_space = if active { 11.0 } else { 0.0 };
    let w = (galley.size().x + dot_space + 18.0).max(34.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 26.0), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if active {
        ui.painter().rect_filled(rect, CornerRadius::same(7), active_bg);
    } else if resp.hovered() {
        ui.painter().rect_filled(rect, CornerRadius::same(7), active_bg.gamma_multiply(0.55));
    }
    let content_w = galley.size().x + dot_space;
    let start_x = rect.center().x - content_w * 0.5;
    if active {
        ui.painter().circle_filled(Pos2::new(start_x + 3.0, rect.center().y), 3.0, dot_col);
    }
    ui.painter().galley(
        Pos2::new(start_x + dot_space, rect.center().y - galley.size().y * 0.5),
        galley,
        if active { fg } else { muted },
    );
    resp.clicked()
}

fn dock_sep(ui: &mut Ui, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(6.0, 18.0), Sense::hover());
    ui.painter().line_segment(
        [Pos2::new(rect.center().x, rect.top()), Pos2::new(rect.center().x, rect.bottom())],
        Stroke::new(1.0_f32, color),
    );
}

#[allow(clippy::too_many_arguments)]
fn dock_icon_btn(
    ui: &mut Ui,
    icon: Icon,
    tip: &str,
    enabled: bool,
    fg: Color32,
    muted: Color32,
    hover_bg: Color32,
    active: bool,
    accent: Color32,
) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(28.0, 28.0), if enabled { Sense::click() } else { Sense::hover() });
    if active {
        ui.painter().rect_filled(rect, CornerRadius::same(7), hover_bg);
        ui.painter().rect_stroke(rect, CornerRadius::same(7), Stroke::new(1.0_f32, accent.gamma_multiply(0.45)), StrokeKind::Inside);
    } else if enabled && resp.hovered() {
        ui.painter().rect_filled(rect, CornerRadius::same(7), hover_bg);
    }
    if enabled && resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let color = if !enabled {
        muted.gamma_multiply(0.4)
    } else if active {
        accent
    } else if resp.hovered() {
        fg
    } else {
        muted
    };
    paint_icon(ui.painter(), rect.center(), icon, color);
    let clicked = enabled && resp.clicked();
    resp.on_hover_text(tip);
    clicked
}

#[allow(clippy::too_many_arguments)]
fn dock_tab_icon_btn(
    ui: &mut Ui,
    icon: Icon,
    badge: usize,
    tip: &str,
    active: bool,
    fg: Color32,
    muted: Color32,
    surface2: Color32,
    accent: Color32,
    accent_fg: Color32,
) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(30.0, 28.0), Sense::click());
    if active {
        ui.painter().rect_filled(rect, CornerRadius::same(7), surface2);
        ui.painter().rect_stroke(rect, CornerRadius::same(7), Stroke::new(1.0_f32, accent.gamma_multiply(0.55)), StrokeKind::Inside);
    } else if resp.hovered() {
        ui.painter().rect_filled(rect, CornerRadius::same(7), surface2.gamma_multiply(0.7));
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    paint_icon(ui.painter(), rect.center(), icon, if active { accent } else if resp.hovered() { fg } else { muted });
    if badge > 0 {
        let br = Rect::from_center_size(Pos2::new(rect.right() - 5.0, rect.top() + 5.0), Vec2::new(15.0, 15.0));
        ui.painter().rect_filled(br, CornerRadius::same(8), accent);
        ui.painter().text(br.center(), egui::Align2::CENTER_CENTER, badge.to_string(), font_mono(9.5), accent_fg);
    }
    let clicked = resp.clicked();
    resp.on_hover_text(tip);
    clicked
}

// ============================================================================
// Downloads & Watch History Page
// ============================================================================

fn draw_downloads(ctx: &egui::Context, state: &mut UiState, snap: &UiSnapshot<'_>, cmds: &mut Vec<UiCmd>) {
    egui::CentralPanel::default()
        .frame(Frame::new().fill(BG))
        .show(ctx, |ui| {
            ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                page_container(ui, 760.0, |ui| {
                    // Header
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(sb("Downloads", 22.0, TEXT));
                            ui.add_space(2.0);
                            ui.label(mono(snap.download_dir, 11.5, MUTED));
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ghost_btn(ui, "Clear finished").clicked() {
                                cmds.push(UiCmd::DownloadClear);
                            }
                            if ghost_btn(ui, "Open folder").clicked() {
                                cmds.push(UiCmd::OpenDownloadDir);
                            }
                        });
                    });

                    ui.add_space(16.0);

                    // Unified Download Bar Card
                    card(ui, |ui| {
                        ui.horizontal(|ui| {
                            let w = (ui.available_width() - 228.0).max(160.0);
                            let resp = styled_input(ui, &mut state.dl_input, "Paste a TikTok or Instagram link…", w, false);
                            ui.add_space(4.0);
                            let mode = if state.dl_audio_only { "mp3" } else { "video" };
                            let mut mode_changed = false;
                            segmented_pill(ui, mode, &[("video", "Video"), ("mp3", "MP3")], |v| {
                                state.dl_audio_only = v == "mp3";
                                mode_changed = true;
                            });
                            if mode_changed {
                                ui.ctx().request_repaint();
                            }
                            ui.add_space(4.0);
                            let submit = primary_btn(ui, "Download").clicked()
                                || (resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
                            if submit && !state.dl_input.trim().is_empty() {
                                cmds.push(UiCmd::DownloadUrl(state.dl_input.trim().to_string(), state.dl_audio_only));
                                state.dl_input.clear();
                            }
                        });

                        // yt-dlp status strip
                        if state.ytdlp_status.is_none() || state.ytdlp_busy {
                            ui.add_space(10.0);
                            card_sep_tight(ui);
                            ui.add_space(8.0);
                            ui.horizontal(|ui| {
                                let (r, _) = ui.allocate_exact_size(Vec2::new(8.0, 8.0), Sense::hover());
                                ui.painter().circle_filled(r.center(), 3.5, if state.ytdlp_busy { ACCENT } else { WARN });
                                let msg = if state.ytdlp_busy {
                                    format!("Downloading yt-dlp ({:.0}%)…", state.ytdlp_progress * 100.0)
                                } else {
                                    "yt-dlp is needed for videos and MP3s (photos download directly).".into()
                                };
                                ui.label(RichText::new(msg).size(12.0).color(TEXT_SUB));
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if !state.ytdlp_busy && small_accent_btn(ui, "Install yt-dlp").clicked() {
                                        cmds.push(UiCmd::YtdlpFetch);
                                    }
                                });
                            });
                            if state.ytdlp_busy {
                                ui.add_space(6.0);
                                progress_bar(ui, state.ytdlp_progress, ACCENT);
                            }
                        }
                    });

                    // Queue Filter Bar
                    if !snap.downloads.is_empty() {
                        ui.add_space(16.0);
                        let n_all = snap.downloads.len();
                        let n_act = snap.downloads.iter().filter(|d| d.status == "running" || d.status == "queued").count();
                        let n_done = snap.downloads.iter().filter(|d| d.status == "done").count();
                        let n_fail = snap.downloads.iter().filter(|d| d.status == "error").count();
                        ui.horizontal(|ui| {
                            ui.label(sb("QUEUE", 11.0, MUTED));
                            ui.add_space(10.0);
                            for (f, lbl, count) in [
                                (DlFilter::All, "All", n_all),
                                (DlFilter::Active, "Active", n_act),
                                (DlFilter::Done, "Done", n_done),
                                (DlFilter::Failed, "Failed", n_fail),
                            ] {
                                let active = state.dl_filter == f;
                                let txt = format!("{lbl} {count}");
                                let btn = egui::Button::new(if active {
                                    sb(txt, 11.5, ACCENT)
                                } else {
                                    RichText::new(txt).size(11.5).color(MUTED)
                                })
                                .fill(if active { ACCENT_BG } else { Color32::TRANSPARENT })
                                .stroke(if active {
                                    Stroke::new(1.0_f32, ACCENT.gamma_multiply(0.35))
                                } else {
                                    Stroke::NONE
                                })
                                .corner_radius(CornerRadius::same(7))
                                .min_size(Vec2::new(0.0, 24.0));
                                if ui.add(btn).clicked() {
                                    state.dl_filter = f;
                                    ui.ctx().request_repaint();
                                }
                            }
                        });
                    }

                    ui.add_space(10.0);

                    let filtered: Vec<&Item> = snap
                        .downloads
                        .iter()
                        .filter(|d| match state.dl_filter {
                            DlFilter::All => true,
                            DlFilter::Active => d.status == "running" || d.status == "queued",
                            DlFilter::Done => d.status == "done",
                            DlFilter::Failed => d.status == "error",
                        })
                        .collect();

                    if snap.downloads.is_empty() {
                        // Actionable Empty State
                        card(ui, |ui| {
                            ui.add_space(24.0);
                            ui.vertical_centered(|ui| {
                                let (ir, _) = ui.allocate_exact_size(Vec2::new(36.0, 36.0), Sense::hover());
                                ui.painter().rect_filled(ir, CornerRadius::same(10), PANEL2);
                                ui.painter().rect_stroke(ir, CornerRadius::same(10), Stroke::new(1.0_f32, LINE_STRONG), StrokeKind::Inside);
                                paint_icon(ui.painter(), ir.center(), Icon::Download, ACCENT);
                                ui.add_space(10.0);
                                ui.label(sb("No downloads yet", 14.5, TEXT));
                                ui.add_space(4.0);
                                ui.label(
                                    RichText::new("Press Ctrl+D while watching any post, click the in-page download button, or paste a link above.")
                                        .size(12.5)
                                        .color(MUTED),
                                );
                            });
                            ui.add_space(24.0);
                        });
                    } else if filtered.is_empty() {
                        card(ui, |ui| {
                            ui.add_space(14.0);
                            ui.vertical_centered(|ui| {
                                ui.label(RichText::new("No downloads in this filter.").size(12.5).color(MUTED));
                            });
                            ui.add_space(14.0);
                        });
                    } else {
                        for item in filtered {
                            draw_download_item(ui, item, cmds);
                            ui.add_space(8.0);
                        }
                    }

                    // Recently watched history
                    if !snap.history.is_empty() {
                        ui.add_space(24.0);
                        ui.horizontal(|ui| {
                            ui.label(sb("RECENTLY WATCHED", 11.0, MUTED));
                            ui.add_space(6.0);
                            ui.label(mono(format!("{} posts", snap.history.len().min(20)), 11.0, MUTED));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if small_ghost_btn(ui, "Clear history").clicked() {
                                    cmds.push(UiCmd::ClearHistory);
                                }
                            });
                        });
                        ui.add_space(8.0);
                        card(ui, |ui| {
                            for (idx, (plat, url)) in snap.history.iter().take(20).enumerate() {
                                if idx > 0 {
                                    card_sep_tight(ui);
                                }
                                ui.horizontal(|ui| {
                                    platform_badge(ui, plat == "instagram");
                                    ui.add_space(4.0);
                                    if ui.link(mono(url, 11.5, TEXT_SUB)).clicked() {
                                        cmds.push(UiCmd::Go(url.clone()));
                                    }
                                });
                            }
                        });
                    }
                });
            });
        });
}

fn draw_download_item(ui: &mut Ui, item: &Item, cmds: &mut Vec<UiCmd>) {
    let is_ig = item.platform.as_deref() == Some("instagram");
    Frame::new()
        .fill(PANEL)
        .stroke(Stroke::new(1.0_f32, LINE))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(14, 12))
        .show(ui, |ui| {
            let total_w = ui.available_width();
            let btn_reserve = if item.status == "done" { 126.0 } else { 84.0 };
            let text_w = (total_w - btn_reserve - 44.0).max(140.0);
            ui.horizontal(|ui| {
                platform_badge(ui, is_ig);
                ui.add_space(8.0);
                ui.vertical(|ui| {
                    ui.set_min_width(text_w);
                    ui.set_max_width(text_w);
                    let title = if item.title.is_empty() { &item.url } else { &item.title };
                    ui.add(egui::Label::new(sb(title, 13.0, TEXT)).truncate());
                    ui.add_space(2.0);
                    let (meta, col) = match item.status.as_str() {
                        "running" => {
                            let mut m = format!("{:.0}%", item.percent);
                            if !item.speed.is_empty() {
                                m.push_str(&format!(" · {}", item.speed));
                            }
                            if !item.eta.is_empty() && item.eta != "NA" {
                                m.push_str(&format!(" · {} left", item.eta));
                            }
                            (m, ACCENT)
                        }
                        "queued" => ("Queued…".into(), MUTED),
                        "done" => {
                            let m = if item.files.len() > 1 {
                                format!("Saved {} files", item.files.len())
                            } else {
                                item.files
                                    .first()
                                    .and_then(|f| f.rsplit(['\\', '/']).next())
                                    .unwrap_or("Saved")
                                    .to_string()
                            };
                            (m, SUCCESS)
                        }
                        _ => (if item.error.is_empty() { "Download failed".into() } else { item.error.clone() }, DANGER),
                    };
                    ui.add(egui::Label::new(mono(meta, 11.5, col)).wrap());
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    match item.status.as_str() {
                        "done" => {
                            if small_ghost_btn(ui, "Show in folder").clicked() {
                                cmds.push(UiCmd::ShowFile(item.id.clone()));
                            }
                        }
                        "error" => {
                            if small_ghost_btn(ui, "Retry").clicked() {
                                cmds.push(UiCmd::DownloadRetry(item.id.clone()));
                            }
                        }
                        _ => {
                            if small_ghost_btn(ui, "Cancel").clicked() {
                                cmds.push(UiCmd::DownloadCancel(item.id.clone()));
                            }
                        }
                    }
                });
            });
            if item.status == "running" || item.status == "queued" {
                ui.add_space(8.0);
                progress_bar(ui, (item.percent as f32 / 100.0).clamp(0.0, 1.0), ACCENT);
            }
        });
}

fn platform_badge(ui: &mut Ui, is_instagram: bool) {
    let (lbl, fg, bg) = if is_instagram {
        ("IG", INSTAGRAM, INSTAGRAM_BG)
    } else {
        ("TT", TIKTOK, TIKTOK_BG)
    };
    Frame::new()
        .fill(bg)
        .stroke(Stroke::new(1.0_f32, fg.gamma_multiply(0.35)))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::symmetric(7, 3))
        .show(ui, |ui| {
            ui.label(mono(lbl, 10.5, fg));
        });
}

// ============================================================================
// Settings Page (Structured Sidebar + Live Search + Responsive Collapse)
// ============================================================================

fn draw_settings(ctx: &egui::Context, state: &mut UiState, snap: &UiSnapshot<'_>, cmds: &mut Vec<UiCmd>) {
    let win_w = ctx.screen_rect().width();
    let wide = win_w >= 840.0;
    let active_filters = count_active_filters(snap.settings);
    let today_total = snap.usage_today.0 + snap.usage_today.1;

    if wide {
        egui::SidePanel::left("settings_rail")
            .exact_width(224.0)
            .resizable(false)
            .frame(
                Frame::new()
                    .fill(RAIL)
                    .stroke(Stroke::new(1.0_f32, LINE))
                    .inner_margin(Margin::symmetric(14, 18)),
            )
            .show(ctx, |ui| {
                // Brand header
                ui.horizontal(|ui| {
                    ui.label(sb("Settings", 18.0, TEXT));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        Frame::new()
                            .fill(PANEL2)
                            .stroke(Stroke::new(1.0_f32, LINE))
                            .corner_radius(CornerRadius::same(6))
                            .inner_margin(Margin::symmetric(6, 2))
                            .show(ui, |ui| {
                                ui.label(mono(format!("v{}", update::CURRENT), 10.5, MUTED));
                            });
                    });
                });
                if snap.profile != "default" && !snap.profile.is_empty() {
                    ui.add_space(4.0);
                    ui.label(mono(format!("profile: {}", snap.profile), 11.0, ACCENT));
                }

                ui.add_space(12.0);

                // Live Search across all settings
                styled_search_input(ui, &mut state.settings_query, "Search settings…", ui.available_width());

                ui.add_space(14.0);

                // Category Rail
                let searching = !state.settings_query.trim().is_empty();
                for tab in SettingsTab::ALL {
                    let badge = match tab {
                        SettingsTab::Filters => Some((format!("{active_filters} on"), MUTED)),
                        SettingsTab::ScreenTime => Some((fmt_dur(today_total), MUTED)),
                        SettingsTab::Accounts if snap.update.is_some() => Some(("Update".into(), ACCENT)),
                        _ => None,
                    };
                    let selected = !searching && state.settings_tab == tab;
                    if rail_nav_btn(ui, tab.icon(), tab.label(), badge.as_ref().map(|(s, c)| (s.as_str(), *c)), selected) {
                        state.settings_query.clear();
                        state.settings_tab = tab;
                        ui.ctx().request_repaint();
                    }
                    ui.add_space(3.0);
                }

                // Bottom footer
                ui.with_layout(Layout::bottom_up(Align::LEFT), |ui| {
                    ui.label(RichText::new("Not affiliated with TikTok or Instagram.").size(11.0).color(MUTED));
                });
            });
    }

    egui::CentralPanel::default()
        .frame(Frame::new().fill(BG))
        .show(ctx, |ui| {
            ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                page_container(ui, 700.0, |ui| {
                    // Narrow window header + horizontal tabs
                    if !wide {
                        ui.horizontal(|ui| {
                            ui.label(sb("Settings", 20.0, TEXT));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                styled_search_input(ui, &mut state.settings_query, "Search…", 180.0);
                            });
                        });
                        ui.add_space(10.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                            let searching = !state.settings_query.trim().is_empty();
                            for tab in SettingsTab::ALL {
                                let act = !searching && state.settings_tab == tab;
                                let b = egui::Button::new(if act {
                                    sb(tab.short_label(), 12.0, ACCENT)
                                } else {
                                    RichText::new(tab.short_label()).size(12.0).color(MUTED)
                                })
                                .fill(if act { ACCENT_BG } else { PANEL })
                                .stroke(Stroke::new(
                                    1.0_f32,
                                    if act { ACCENT.gamma_multiply(0.45) } else { LINE },
                                ))
                                .corner_radius(CornerRadius::same(8))
                                .min_size(Vec2::new(0.0, 28.0));
                                if ui.add(b).clicked() {
                                    state.settings_query.clear();
                                    state.settings_tab = tab;
                                    ui.ctx().request_repaint();
                                }
                            }
                        });
                        ui.add_space(14.0);
                    }

                    let q = state.settings_query.trim().to_ascii_lowercase();
                    if !q.is_empty() {
                        draw_settings_search(ui, state, snap, &q, cmds);
                    } else {
                        // Category Page Header
                        let tab = state.settings_tab;
                        ui.label(sb(tab.label(), 21.0, TEXT));
                        ui.add_space(3.0);
                        ui.label(RichText::new(tab.subtitle()).size(12.5).color(MUTED));

                        match tab {
                            SettingsTab::General => draw_tab_general(ui, snap, cmds),
                            SettingsTab::Filters => draw_tab_filters(ui, state, snap, cmds),
                            SettingsTab::ScreenTime => draw_tab_screen_time(ui, state, snap, cmds),
                            SettingsTab::Downloads => draw_tab_downloads_cfg(ui, state, snap, cmds),
                            SettingsTab::System => draw_tab_system(ui, state, snap, cmds),
                            SettingsTab::Accounts => draw_tab_accounts(ui, state, snap, cmds),
                        }
                    }

                    ui.add_space(28.0);
                });
            });
        });
}

fn rail_nav_btn(
    ui: &mut Ui,
    icon: Icon,
    label: &str,
    badge: Option<(&str, Color32)>,
    selected: bool,
) -> bool {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 34.0), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let p = ui.painter();
    if selected {
        p.rect_filled(rect, CornerRadius::same(8), ACCENT_BG);
        p.rect_stroke(rect, CornerRadius::same(8), Stroke::new(1.0_f32, ACCENT.gamma_multiply(0.35)), StrokeKind::Inside);
    } else if resp.hovered() {
        p.rect_filled(rect, CornerRadius::same(8), PANEL);
    }
    let icon_col = if selected { ACCENT } else if resp.hovered() { TEXT } else { MUTED };
    paint_icon(p, Pos2::new(rect.left() + 18.0, rect.center().y), icon, icon_col);

    let text_col = if selected || resp.hovered() { TEXT } else { TEXT_SUB };
    p.text(
        Pos2::new(rect.left() + 34.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        if selected { font_sb(12.5) } else { FontId::proportional(12.5) },
        text_col,
    );
    if let Some((b_txt, b_col)) = badge {
        p.text(
            Pos2::new(rect.right() - 10.0, rect.center().y),
            egui::Align2::RIGHT_CENTER,
            b_txt,
            font_mono(10.5),
            if selected { ACCENT } else { b_col },
        );
    }
    resp.clicked()
}

fn draw_tab_general(ui: &mut Ui, snap: &UiSnapshot<'_>, cmds: &mut Vec<UiCmd>) {
    section_heading(ui, "STARTUP");
    card(ui, |ui| {
        let start_p = snap.settings["startPlatform"].as_str().unwrap_or("tiktok");
        segmented_row(ui, "Open on start", None, start_p, &[("tiktok", "TikTok"), ("instagram", "Instagram")], |v| {
            cmds.push(UiCmd::SetSetting(json!({ "startPlatform": v })));
        });
        card_sep(ui);
        let tt_p = snap.settings["startPage"]["tiktok"].as_str().unwrap_or("home");
        segmented_row(ui, "TikTok starts on", None, tt_p, &[("home", "For you"), ("following", "Following")], |v| {
            cmds.push(UiCmd::SetSetting(json!({ "startPage": { "tiktok": v } })));
        });
        card_sep(ui);
        let ig_p = snap.settings["startPage"]["instagram"].as_str().unwrap_or("home");
        segmented_row(
            ui,
            "Instagram starts on",
            Some("Following shows chronological posts"),
            ig_p,
            &[("home", "Home"), ("following", "Following")],
            |v| {
                cmds.push(UiCmd::SetSetting(json!({ "startPage": { "instagram": v } })));
            },
        );
    });

    section_heading(ui, "PLAYBACK & AUDIO");
    card(ui, |ui| {
        toggle_row(
            ui,
            "Pause videos when switching tabs",
            None,
            snap.settings["pauseOnSwitch"].as_bool().unwrap_or(true),
            |b| cmds.push(UiCmd::SetSetting(json!({ "pauseOnSwitch": b }))),
        );
        card_sep(ui);
        toggle_row(
            ui,
            "Auto next",
            Some("Advance to the next post automatically when a video or reel finishes"),
            snap.settings["filters"]["autoAdvance"].as_bool().unwrap_or(false),
            |b| cmds.push(UiCmd::SetSetting(json!({ "filters": { "autoAdvance": b } }))),
        );
        card_sep(ui);
        toggle_row(
            ui,
            "Pause when window loses focus",
            Some("Keeps playing if Picture in Picture is open"),
            snap.settings["pauseOnBlur"].as_bool().unwrap_or(false),
            |b| cmds.push(UiCmd::SetSetting(json!({ "pauseOnBlur": b }))),
        );
        card_sep(ui);
        toggle_row(
            ui,
            "Mute when window loses focus",
            Some("Auto-unmutes when refocused; keeps sound in PiP"),
            snap.settings["muteOnBlur"].as_bool().unwrap_or(false),
            |b| cmds.push(UiCmd::SetSetting(json!({ "muteOnBlur": b }))),
        );
        card_sep(ui);
        let vol_cap = snap.settings["filters"]["volumeCap"].as_u64().unwrap_or(100);
        number_row_range(
            ui,
            "Volume cap",
            Some("Prevents sites from blasting audio at 100%"),
            vol_cap,
            0..=100,
            "%",
            |v| cmds.push(UiCmd::SetSetting(json!({ "filters": { "volumeCap": v } }))),
        );
    });

    section_heading(ui, "PICTURE IN PICTURE & WINDOW");
    card(ui, |ui| {
        toggle_row(
            ui,
            "Lock PiP window size",
            Some("Keep PiP dimensions fixed when skipping between portrait and landscape videos"),
            snap.settings["filters"]["lockPipSize"].as_bool().unwrap_or(false),
            |b| cmds.push(UiCmd::SetSetting(json!({ "filters": { "lockPipSize": b } }))),
        );
        card_sep(ui);
        toggle_row(
            ui,
            "Global PiP hotkeys",
            Some("Ctrl+Alt+←/→ skip, Ctrl+Alt+P play/pause, Ctrl+Alt+L like"),
            snap.settings["globalHotkeys"].as_bool().unwrap_or(false),
            |b| cmds.push(UiCmd::SetSetting(json!({ "globalHotkeys": b }))),
        );
        card_sep(ui);
        toggle_row(
            ui,
            "Minimize to system tray",
            Some("Hide taskbar icon when minimized (pairs well with PiP)"),
            snap.settings["minimizeToTray"].as_bool().unwrap_or(false),
            |b| cmds.push(UiCmd::SetSetting(json!({ "minimizeToTray": b }))),
        );
        card_sep(ui);
        toggle_row(
            ui,
            "Clipboard link watcher",
            Some("Notify when you copy a TikTok or Instagram link"),
            snap.settings["clipboardWatcher"].as_bool().unwrap_or(false),
            |b| cmds.push(UiCmd::SetSetting(json!({ "clipboardWatcher": b }))),
        );
    });
}

fn draw_tab_filters(ui: &mut Ui, state: &mut UiState, snap: &UiSnapshot<'_>, cmds: &mut Vec<UiCmd>) {
    section_heading(ui, "AD & TRACKER BLOCKING");
    card(ui, |ui| {
        toggle_row(
            ui,
            "Block ads and trackers",
            Some("Cancels ad networks, Meta/TikTok pixels, and analytics at the WebView2 layer"),
            snap.settings["blockTrackers"].as_bool().unwrap_or(true),
            |b| cmds.push(UiCmd::SetSetting(json!({ "blockTrackers": b }))),
        );
        card_sep(ui);
        toggle_row(
            ui,
            "Hide sponsored posts",
            Some("Scrubs sponsored items from TikTok feed JSON and hides ad posts in DOM"),
            snap.settings["filters"]["hideSponsored"].as_bool().unwrap_or(true),
            |b| cmds.push(UiCmd::SetSetting(json!({ "filters": { "hideSponsored": b } }))),
        );
    });

    section_heading(ui, "FEED DECLUTTER");
    card(ui, |ui| {
        let rows: &[(&str, &str, Option<&str>, bool)] = &[
            ("hideSuggested", "Hide suggested posts", Some("Instagram"), true),
            ("hideReelsTab", "Hide Reels tab", Some("Instagram"), false),
            ("hideExplore", "Hide Explore", Some("Instagram"), false),
            ("hideLive", "Hide LIVE", Some("TikTok"), false),
            ("hideShop", "Hide Shop", Some("TikTok"), true),
            ("hideCounts", "Hide engagement counts", Some("Likes, views, comments, and followers"), false),
            ("grayscale", "Grayscale mode", Some("Desaturate feeds to reduce visual pull"), false),
        ];
        for (i, (key, title, sub, def)) in rows.iter().enumerate() {
            if i > 0 {
                card_sep(ui);
            }
            let cur = snap.settings["filters"][*key].as_bool().unwrap_or(*def);
            toggle_row(ui, title, *sub, cur, |b| {
                cmds.push(UiCmd::SetSetting(json!({ "filters": { (*key): b } })));
            });
        }
    });

    section_heading(ui, "MUTED KEYWORDS");
    card(ui, |ui| {
        ui.horizontal(|ui| {
            setting_label(ui, "Muted words & #hashtags", Some("Comma-separated terms to hide or auto-skip"));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let resp = styled_input(ui, &mut state.muted_kw_buf, "#tiktokshop, #ad", 220.0, false);
                if resp.changed() || resp.lost_focus() {
                    cmds.push(UiCmd::SetSetting(json!({ "filters": { "mutedKeywords": state.muted_kw_buf.trim() } })));
                }
            });
        });
    });
}

fn draw_tab_screen_time(ui: &mut Ui, state: &mut UiState, snap: &UiSnapshot<'_>, cmds: &mut Vec<UiCmd>) {
    section_heading(ui, "TODAY & LAST 7 DAYS");
    card(ui, |ui| {
        let total = snap.usage_today.0 + snap.usage_today.1;
        let lim_s = snap.limit_minutes * 60;
        let over = lim_s > 0 && total >= lim_s;

        // Compact integrated summary strip
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new("Today").size(11.5).color(MUTED));
                ui.label(mono(fmt_dur(total), 20.0, if over { DANGER } else { TEXT }));
            });
            ui.add_space(28.0);
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(Vec2::new(7.0, 7.0), Sense::hover());
                    ui.painter().circle_filled(r.center(), 3.2, TIKTOK);
                    ui.label(RichText::new("TikTok").size(11.5).color(MUTED));
                });
                ui.label(mono(fmt_dur(snap.usage_today.0), 15.0, TEXT_SUB));
            });
            ui.add_space(20.0);
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(Vec2::new(7.0, 7.0), Sense::hover());
                    ui.painter().circle_filled(r.center(), 3.2, INSTAGRAM);
                    ui.label(RichText::new("Instagram").size(11.5).color(MUTED));
                });
                ui.label(mono(fmt_dur(snap.usage_today.1), 15.0, TEXT_SUB));
            });
            if snap.limit_minutes > 0 {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let pct = ((total as f32 / lim_s.max(1) as f32) * 100.0).min(999.0);
                    ui.label(mono(
                        format!("{pct:.0}% of {}m", snap.limit_minutes),
                        12.0,
                        if over { DANGER } else if pct >= 80.0 { WARN } else { ACCENT },
                    ));
                });
            }
        });

        if snap.limit_minutes > 0 {
            ui.add_space(10.0);
            let frac = (total as f32 / lim_s.max(1) as f32).clamp(0.0, 1.0);
            let bar_col = if over { DANGER } else if frac >= 0.8 { WARN } else { ACCENT };
            progress_bar(ui, frac, bar_col);
        }

        card_sep(ui);
        draw_usage_chart(ui, snap.usage_days, snap.usage_today, snap.limit_minutes);
    });

    section_heading(ui, "LIMITS & QUIET HOURS");
    card(ui, |ui| {
        number_row(
            ui,
            "Daily limit",
            Some("Combined foreground time across both sites. 0 = off."),
            snap.limit_minutes,
            "min",
            |v| cmds.push(UiCmd::SetSetting(json!({ "dailyLimitMinutes": v }))),
        );
        card_sep(ui);
        ui.horizontal(|ui| {
            let valid_hhmm = |s: &str| {
                let t = s.trim();
                if t.is_empty() {
                    return true;
                }
                t.split_once(':').is_some_and(|(h, m)| {
                    h.parse::<u16>().is_ok_and(|x| x < 24) && m.parse::<u16>().is_ok_and(|x| x < 60)
                })
            };
            let ok = valid_hhmm(&state.quiet_start_buf) && valid_hhmm(&state.quiet_end_buf);
            setting_label(
                ui,
                "Quiet hours",
                Some(if ok {
                    "Lock feeds during a daily 24h window (empty = off)"
                } else {
                    "Use 24-hour HH:MM format, e.g. 23:00 to 07:00"
                }),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let r2 = styled_input(ui, &mut state.quiet_end_buf, "07:00", 62.0, true);
                ui.label(RichText::new("to").size(12.0).color(MUTED));
                let r1 = styled_input(ui, &mut state.quiet_start_buf, "23:00", 62.0, true);
                if (r1.changed() || r2.changed() || r1.lost_focus() || r2.lost_focus())
                    && valid_hhmm(&state.quiet_start_buf)
                    && valid_hhmm(&state.quiet_end_buf)
                {
                    cmds.push(UiCmd::SetSetting(json!({
                        "quietStart": state.quiet_start_buf.trim(),
                        "quietEnd": state.quiet_end_buf.trim(),
                    })));
                }
            });
        });
    });
}

fn draw_tab_downloads_cfg(ui: &mut Ui, state: &mut UiState, snap: &UiSnapshot<'_>, cmds: &mut Vec<UiCmd>) {
    section_heading(ui, "DESTINATION & ENGINE");
    card(ui, |ui| {
        action_row(ui, "Save to", Some(snap.download_dir), "Change…", false, || {
            cmds.push(UiCmd::ChooseDownloadDir);
        });
        card_sep(ui);
        let ytdlp_sub = match &state.ytdlp_status {
            Some((ver, path)) => format!("Version {ver} · {path}"),
            None if state.ytdlp_busy => "Downloading yt-dlp…".into(),
            None => "Not installed yet (required for videos & MP3)".into(),
        };
        let btn_lbl = if state.ytdlp_status.is_some() { "Update yt-dlp" } else { "Install yt-dlp" };
        action_row(ui, "yt-dlp engine", Some(&ytdlp_sub), btn_lbl, state.ytdlp_busy, || {
            cmds.push(UiCmd::YtdlpFetch);
        });
        if state.ytdlp_busy {
            ui.add_space(8.0);
            progress_bar(ui, state.ytdlp_progress, ACCENT);
        }
    });
}

fn draw_tab_system(ui: &mut Ui, state: &mut UiState, snap: &UiSnapshot<'_>, cmds: &mut Vec<UiCmd>) {
    section_heading(ui, "MEMORY & POWER");
    card(ui, |ui| {
        toggle_row(
            ui,
            "Sleep background tab",
            Some("Suspends the inactive site after 1.5s so CPU drops to 0%"),
            snap.settings["sleepHidden"].as_bool().unwrap_or(true),
            |b| cmds.push(UiCmd::SetSetting(json!({ "sleepHidden": b }))),
        );
        card_sep(ui);
        let close_min = snap.settings["closeHiddenAfter"].as_u64().unwrap_or(10);
        number_row(
            ui,
            "Close background tab after",
            Some("Unloads the inactive site when away. 0 = never."),
            close_min,
            "min",
            |v| cmds.push(UiCmd::SetSetting(json!({ "closeHiddenAfter": v }))),
        );
        card_sep(ui);
        toggle_row(
            ui,
            "Unload immediately on switch",
            Some("Lowest RAM footprint; reloads when you switch back"),
            snap.settings["unloadHidden"].as_bool().unwrap_or(false),
            |b| cmds.push(UiCmd::SetSetting(json!({ "unloadHidden": b }))),
        );
        card_sep(ui);
        toggle_row(
            ui,
            "Low memory mode",
            Some("Smaller Chromium caches (applies on next launch)"),
            snap.settings["lowMemory"].as_bool().unwrap_or(true),
            |b| cmds.push(UiCmd::SetSetting(json!({ "lowMemory": b }))),
        );
        card_sep(ui);
        toggle_row(
            ui,
            "Battery saver",
            Some("Tightens idle tab unload to 2 minutes on laptop battery"),
            snap.settings["batterySaver"].as_bool().unwrap_or(true),
            |b| cmds.push(UiCmd::SetSetting(json!({ "batterySaver": b }))),
        );
        card_sep(ui);
        toggle_row(
            ui,
            "Disable GPU acceleration",
            Some("Software fallback for older GPUs or driver flicker (next launch)"),
            snap.settings["disableGpu"].as_bool().unwrap_or(false),
            |b| cmds.push(UiCmd::SetSetting(json!({ "disableGpu": b }))),
        );
    });

    section_heading(ui, "NETWORK, CACHE & DATA");
    card(ui, |ui| {
        ui.horizontal(|ui| {
            setting_label(ui, "WebView2 proxy server", Some("Optional, e.g. http://127.0.0.1:7890 (applies to sites on next launch)"));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let resp = styled_input(ui, &mut state.proxy_buf, "None", 200.0, true);
                if resp.changed() || resp.lost_focus() {
                    cmds.push(UiCmd::SetSetting(json!({ "proxyServer": state.proxy_buf.trim() })));
                }
            });
        });
        card_sep(ui);
        action_row(ui, "WebView2 cache", Some("Clears cached media without signing you out"), "Clear cache", false, || {
            cmds.push(UiCmd::ClearCache);
        });
        card_sep(ui);
        action_row(ui, "Custom CSS", Some("Edit %APPDATA%\\RotMaxxing\\custom.css (applied on reload)"), "Open file", false, || {
            cmds.push(UiCmd::OpenCustomCss);
        });
        card_sep(ui);
        ui.horizontal(|ui| {
            setting_label(ui, "Settings & usage backup", Some(&format!("Active profile: {}", snap.profile)));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ghost_btn(ui, "Import").clicked() {
                    cmds.push(UiCmd::ImportBackup);
                }
                if ghost_btn(ui, "Export").clicked() {
                    cmds.push(UiCmd::ExportBackup);
                }
            });
        });
    });
}

fn draw_tab_accounts(ui: &mut Ui, state: &mut UiState, snap: &UiSnapshot<'_>, cmds: &mut Vec<UiCmd>) {
    section_heading(ui, "SIGNED-IN SESSIONS");
    card(ui, |ui| {
        ui.horizontal(|ui| {
            platform_badge(ui, false);
            ui.add_space(6.0);
            setting_label(ui, "TikTok", Some("Session stored locally in WebView2"));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if danger_btn(ui, "Sign out").clicked() {
                    cmds.push(UiCmd::SignOut("tiktok"));
                }
            });
        });
        card_sep(ui);
        ui.horizontal(|ui| {
            platform_badge(ui, true);
            ui.add_space(6.0);
            setting_label(ui, "Instagram", Some("Session stored locally in WebView2"));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if danger_btn(ui, "Sign out").clicked() {
                    cmds.push(UiCmd::SignOut("instagram"));
                }
            });
        });
    });

    section_heading(ui, "UPDATES");
    card(ui, |ui| {
        let status = if !state.update_status.is_empty() {
            state.update_status.clone()
        } else if let Some(rel) = snap.update {
            format!("Version {} is ready to install", rel.version)
        } else {
            "Verified against GitHub Releases (SHA-256)".into()
        };
        let title = format!("RotMaxxing v{}", update::CURRENT);
        ui.horizontal(|ui| {
            setting_label(ui, &title, Some(&status));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if snap.update.is_some() && !state.update_busy && primary_btn(ui, "Install update").clicked() {
                    cmds.push(UiCmd::UpdateInstall);
                }
                if ui
                    .add_enabled(
                        !state.update_busy,
                        ghost_button_widget(if state.update_busy { "Checking…" } else { "Check for updates" }),
                    )
                    .clicked()
                {
                    cmds.push(UiCmd::UpdateCheck);
                }
            });
        });
        card_sep(ui);
        toggle_row(
            ui,
            "Check automatically",
            Some("On launch and every 6 hours; always asks before installing"),
            snap.settings["checkUpdates"].as_bool().unwrap_or(true),
            |b| cmds.push(UiCmd::SetSetting(json!({ "checkUpdates": b }))),
        );
    });

    section_heading(ui, "KEYBOARD SHORTCUTS");
    card(ui, |ui| {
        let items = [
            ("Ctrl+1 / 2", "TikTok / Instagram"),
            ("Ctrl+3 / ,", "Downloads / Settings"),
            ("Ctrl+L", "Address & search bar"),
            ("Ctrl+D", "Download current post"),
            ("Ctrl+Shift+P", "Picture in picture"),
            ("Ctrl+Shift+T", "Always on top"),
            ("Ctrl+Shift+V", "Split view (both sites)"),
            ("Ctrl+Shift+C", "Copy clean post link"),
            ("Ctrl+Shift+S", "Grab video frame (PNG)"),
            ("Ctrl+Shift+H", "Clean view (hide overlays)"),
            ("Hold Space", "2x playback speed"),
            ("F11", "Toggle full screen"),
        ];
        egui::Grid::new("shortcuts_grid").num_columns(2).spacing([28.0, 9.0]).show(ui, |ui| {
            for pair in items.chunks(2) {
                for (k, desc) in pair {
                    ui.horizontal(|ui| {
                        Frame::new()
                            .fill(PANEL2)
                            .stroke(Stroke::new(1.0_f32, LINE_STRONG))
                            .corner_radius(CornerRadius::same(5))
                            .inner_margin(Margin::symmetric(7, 2))
                            .show(ui, |ui| {
                                ui.label(mono(*k, 11.0, TEXT));
                            });
                        ui.add_space(6.0);
                        ui.label(RichText::new(*desc).size(12.0).color(MUTED));
                    });
                }
                ui.end_row();
            }
        });
    });
}

fn draw_settings_search(ui: &mut Ui, state: &mut UiState, snap: &UiSnapshot<'_>, q: &str, cmds: &mut Vec<UiCmd>) {
    ui.horizontal(|ui| {
        ui.label(sb(format!("Results for \"{}\"", state.settings_query.trim()), 18.0, TEXT));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if small_ghost_btn(ui, "Clear search").clicked() {
                state.settings_query.clear();
            }
        });
    });
    ui.add_space(12.0);

    let matches = |hay: &str| hay.to_ascii_lowercase().contains(q);
    let mut hits = 0usize;

    // Collect matching toggleable settings into one clean results card
    let bool_items: &[(&str, &str, &str, bool, &str)] = &[
        ("Pause videos when switching tabs", "General", "pauseOnSwitch", true, "root"),
        ("Auto next video or reel", "General", "autoAdvance", false, "filters"),
        ("Pause when window loses focus", "General", "pauseOnBlur", false, "root"),
        ("Mute when window loses focus", "General", "muteOnBlur", false, "root"),
        ("Lock PiP window size", "General", "lockPipSize", false, "filters"),
        ("Global PiP hotkeys", "General", "globalHotkeys", false, "root"),
        ("Minimize to system tray", "General", "minimizeToTray", false, "root"),
        ("Clipboard link watcher", "General", "clipboardWatcher", false, "root"),
        ("Block ads and trackers", "Filters", "blockTrackers", true, "root"),
        ("Hide sponsored posts", "Filters", "hideSponsored", true, "filters"),
        ("Hide suggested posts (Instagram)", "Filters", "hideSuggested", true, "filters"),
        ("Hide Reels tab (Instagram)", "Filters", "hideReelsTab", false, "filters"),
        ("Hide Explore (Instagram)", "Filters", "hideExplore", false, "filters"),
        ("Hide LIVE (TikTok)", "Filters", "hideLive", false, "filters"),
        ("Hide Shop (TikTok)", "Filters", "hideShop", true, "filters"),
        ("Hide engagement counts", "Filters", "hideCounts", false, "filters"),
        ("Grayscale mode", "Filters", "grayscale", false, "filters"),
        ("Sleep background tab", "System", "sleepHidden", true, "root"),
        ("Unload immediately on switch", "System", "unloadHidden", false, "root"),
        ("Low memory mode", "System", "lowMemory", true, "root"),
        ("Battery saver", "System", "batterySaver", true, "root"),
        ("Disable GPU acceleration", "System", "disableGpu", false, "root"),
        ("Check updates automatically", "Updates", "checkUpdates", true, "root"),
    ];

    let matched_toggles: Vec<_> = bool_items
        .iter()
        .filter(|(title, cat, key, _, _)| matches(title) || matches(cat) || matches(key))
        .collect();

    if !matched_toggles.is_empty() {
        card(ui, |ui| {
            for (i, &&(title, cat, key, def, scope)) in matched_toggles.iter().enumerate() {
                if i > 0 {
                    card_sep(ui);
                }
                let cur = if scope == "filters" {
                    snap.settings["filters"][key].as_bool().unwrap_or(def)
                } else {
                    snap.settings[key].as_bool().unwrap_or(def)
                };
                toggle_row(ui, title, Some(cat), cur, |b| {
                    if scope == "filters" {
                        cmds.push(UiCmd::SetSetting(json!({ "filters": { key: b } })));
                    } else {
                        cmds.push(UiCmd::SetSetting(json!({ key: b })));
                    }
                });
                hits += 1;
            }
        });
        ui.add_space(10.0);
    }

    // Also allow jumping straight to matching category for complex controls (keywords, proxy, quiet hours, yt-dlp, sign out, shortcuts)
    let jump_matches: Vec<SettingsTab> = SettingsTab::ALL
        .into_iter()
        .filter(|t| matches(t.label()) || matches(t.subtitle()))
        .collect();
    if !jump_matches.is_empty() {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Jump to section:").size(12.0).color(MUTED));
            for tab in jump_matches {
                if small_ghost_btn(ui, tab.label()).clicked() {
                    state.settings_tab = tab;
                    state.settings_query.clear();
                }
                hits += 1;
            }
        });
    }

    if hits == 0 {
        card(ui, |ui| {
            ui.add_space(18.0);
            ui.vertical_centered(|ui| {
                ui.label(sb("No matching settings", 13.5, TEXT));
                ui.add_space(4.0);
                ui.label(RichText::new("Try searching for pip, sponsored, volume, memory, proxy, or quiet.").size(12.0).color(MUTED));
            });
            ui.add_space(18.0);
        });
    }
}

// ============================================================================
// 7-Day Screen Time Stacked Chart
// ============================================================================

fn draw_usage_chart(ui: &mut Ui, days_json: &Value, today_usage: (u64, u64), limit_minutes: u64) {
    let dates = crate::win::last_7_days();
    let mut rows: Vec<(String, u64, u64)> = Vec::with_capacity(7);
    let mut max_s: u64 = 600.max(limit_minutes * 60);
    for (i, (key, label)) in dates.into_iter().enumerate() {
        let (tt, ig) = if i == 6 {
            today_usage
        } else {
            let d = &days_json[&key];
            (d["tiktok"].as_u64().unwrap_or(0), d["instagram"].as_u64().unwrap_or(0))
        };
        max_s = max_s.max(tt + ig);
        rows.push((label, tt, ig));
    }
    let scale_max = ((max_s as f32) * 1.15).max(600.0);

    ui.add_space(4.0);
    let chart_h = 128.0;
    let avail_w = ui.available_width();
    let (chart_rect, _) = ui.allocate_exact_size(Vec2::new(avail_w, chart_h), Sense::hover());

    let bar_top_y = chart_rect.top() + 26.0;
    let bar_bot_y = chart_rect.bottom() - 22.0;
    let bar_max_h = (bar_bot_y - bar_top_y).max(24.0);

    let p = ui.painter();
    // Subtle reference gridlines (baseline + mid)
    let mid_y = bar_bot_y - bar_max_h * 0.5;
    p.line_segment([Pos2::new(chart_rect.left(), bar_bot_y), Pos2::new(chart_rect.right(), bar_bot_y)], Stroke::new(1.0_f32, LINE));
    p.line_segment([Pos2::new(chart_rect.left(), mid_y), Pos2::new(chart_rect.right(), mid_y)], Stroke::new(1.0_f32, LINE.gamma_multiply(0.55)));

    // Optional daily limit line (drawn behind bar labels)
    let limit_y = if limit_minutes > 0 {
        let lim_s = limit_minutes * 60;
        let ly = bar_bot_y - (lim_s as f32 / scale_max) * bar_max_h;
        let mut x = chart_rect.left();
        while x < chart_rect.right() {
            let x2 = (x + 5.0).min(chart_rect.right());
            p.line_segment([Pos2::new(x, ly), Pos2::new(x2, ly)], Stroke::new(1.0_f32, WARN.gamma_multiply(0.75)));
            x += 9.0;
        }
        p.text(
            Pos2::new(chart_rect.right() - 2.0, ly - 8.0),
            egui::Align2::RIGHT_CENTER,
            format!("{}m limit", limit_minutes),
            font_mono(9.5),
            WARN,
        );
        Some(ly)
    } else {
        None
    };

    let col_w = (avail_w / 7.0).max(40.0);
    let bar_w = 28.0f32.min(col_w - 16.0);
    let pointer = ui.input(|i| i.pointer.hover_pos());

    for (idx, (label, tt, ig)) in rows.iter().enumerate() {
        let col_left = chart_rect.left() + idx as f32 * col_w;
        let col_rect = Rect::from_min_size(Pos2::new(col_left, chart_rect.top()), Vec2::new(col_w, chart_h));
        let hovered = pointer.is_some_and(|pos| col_rect.contains(pos));
        let cx = col_rect.center().x;
        let bx = cx - bar_w * 0.5;
        let total = tt + ig;
        let total_h = ((total as f32 / scale_max) * bar_max_h).max(if total > 0 { 4.0 } else { 2.0 });

        if hovered {
            p.rect_filled(
                Rect::from_min_max(Pos2::new(bx - 5.0, bar_top_y - 16.0), Pos2::new(bx + bar_w + 5.0, chart_rect.bottom())),
                CornerRadius::same(6),
                PANEL2.gamma_multiply(0.5),
            );
        }

        if total == 0 {
            p.rect_filled(
                Rect::from_min_max(Pos2::new(bx, bar_bot_y - 2.0), Pos2::new(bx + bar_w, bar_bot_y)),
                CornerRadius::same(1),
                LINE_STRONG,
            );
        } else {
            let tt_h = total_h * (*tt as f32 / total as f32);
            let ig_h = total_h - tt_h;
            if ig_h > 0.5 {
                let r_ig = Rect::from_min_max(Pos2::new(bx, bar_bot_y - total_h), Pos2::new(bx + bar_w, bar_bot_y - tt_h));
                p.rect_filled(r_ig, CornerRadius::same(3), INSTAGRAM);
            }
            if tt_h > 0.5 {
                let r_tt = Rect::from_min_max(Pos2::new(bx, bar_bot_y - tt_h), Pos2::new(bx + bar_w, bar_bot_y));
                p.rect_filled(r_tt, CornerRadius::same(3), TIKTOK);
            }
        }

        let is_today = idx == 6;
        if total > 0 || hovered {
            let lbl_y = bar_bot_y - total_h - 10.0;
            // Subtle card-color pill behind label if it sits near the dashed limit line
            if limit_y.is_some_and(|ly| (lbl_y - ly).abs() < 9.0) {
                p.rect_filled(
                    Rect::from_center_size(Pos2::new(cx, lbl_y), Vec2::new(36.0, 13.0)),
                    CornerRadius::same(3),
                    PANEL,
                );
            }
            p.text(
                Pos2::new(cx, lbl_y),
                egui::Align2::CENTER_CENTER,
                fmt_dur(total),
                font_mono(10.0),
                if hovered || is_today { TEXT } else { MUTED },
            );
        }
        p.text(
            Pos2::new(cx, chart_rect.bottom() - 9.0),
            egui::Align2::CENTER_CENTER,
            label,
            if is_today { font_sb(11.0) } else { FontId::proportional(11.0) },
            if is_today { TEXT } else { MUTED },
        );

        let col_resp = ui.interact(col_rect, ui.id().with(("usage_col", idx)), Sense::hover());
        col_resp.on_hover_text(format!("{label}: TikTok {} · Instagram {}", fmt_dur(*tt), fmt_dur(*ig)));
    }

    ui.add_space(6.0);
    ui.horizontal(|ui| {
        legend_dot(ui, TIKTOK, "TikTok");
        ui.add_space(12.0);
        legend_dot(ui, INSTAGRAM, "Instagram");
    });
}

fn legend_dot(ui: &mut Ui, color: Color32, label: &str) {
    let (r, _) = ui.allocate_exact_size(Vec2::new(8.0, 8.0), Sense::hover());
    ui.painter().circle_filled(r.center(), 3.5, color);
    ui.label(RichText::new(label).size(11.5).color(MUTED));
}

// ============================================================================
// Daily Limit / Quiet Hours Modal
// ============================================================================

fn draw_limit_modal(ctx: &egui::Context, snap: &UiSnapshot<'_>, cmds: &mut Vec<UiCmd>) {
    egui::CentralPanel::default()
        .frame(Frame::new().fill(Color32::from_rgb(0x08, 0x09, 0x0D)))
        .show(ctx, |_ui| {});

    egui::Area::new(egui::Id::new("limit_modal"))
        .anchor(egui::Align2::CENTER_CENTER, Vec2::new(0.0, -(DOCK_HEIGHT as f32 * 0.5)))
        .order(egui::Order::Foreground)
        .fade_in(false)
        .show(ctx, |ui| {
            Frame::new()
                .fill(PANEL)
                .stroke(Stroke::new(1.0_f32, LINE_STRONG))
                .corner_radius(CornerRadius::same(14))
                .inner_margin(Margin::same(28))
                .show(ui, |ui| {
                    ui.set_width(356.0);
                    ui.vertical_centered(|ui| {
                        let (ir, _) = ui.allocate_exact_size(Vec2::new(42.0, 42.0), Sense::hover());
                        ui.painter().rect_filled(ir, CornerRadius::same(11), ACCENT_BG);
                        ui.painter().rect_stroke(
                            ir,
                            CornerRadius::same(11),
                            Stroke::new(1.0_f32, ACCENT.gamma_multiply(0.45)),
                            StrokeKind::Inside,
                        );
                        paint_icon(ui.painter(), ir.center(), Icon::Clock, ACCENT);
                        ui.add_space(14.0);

                        let mins = (snap.usage_today.0 + snap.usage_today.1) / 60;
                        let title = if snap.limit_reason.is_empty() { "Daily limit reached" } else { snap.limit_reason };
                        ui.label(sb(title, 18.0, TEXT));
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(format!("You've spent {mins} minutes across TikTok and Instagram today."))
                                .size(13.0)
                                .color(MUTED),
                        );
                        ui.add_space(10.0);
                        Frame::new()
                            .fill(INPUT_BG)
                            .stroke(Stroke::new(1.0_f32, LINE))
                            .corner_radius(CornerRadius::same(8))
                            .inner_margin(Margin::symmetric(12, 6))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    let (d1, _) = ui.allocate_exact_size(Vec2::new(7.0, 7.0), Sense::hover());
                                    ui.painter().circle_filled(d1.center(), 3.2, TIKTOK);
                                    ui.label(mono(format!("TikTok {}", fmt_dur(snap.usage_today.0)), 11.5, TEXT_SUB));
                                    ui.add_space(10.0);
                                    let (d2, _) = ui.allocate_exact_size(Vec2::new(7.0, 7.0), Sense::hover());
                                    ui.painter().circle_filled(d2.center(), 3.2, INSTAGRAM);
                                    ui.label(mono(format!("Instagram {}", fmt_dur(snap.usage_today.1)), 11.5, TEXT_SUB));
                                });
                            });
                        ui.add_space(22.0);
                        ui.columns(2, |cols| {
                            cols[0].vertical_centered_justified(|ui| {
                                if ghost_btn(ui, "5 more minutes").clicked() {
                                    cmds.push(UiCmd::LimitSnooze(5));
                                }
                            });
                            cols[1].vertical_centered_justified(|ui| {
                                if primary_btn(ui, "Close for today").clicked() {
                                    cmds.push(UiCmd::LimitClose);
                                }
                            });
                        });
                    });
                });
        });
}

// ============================================================================
// Vector Icon System (Consistent 1.6px Stroke)
// ============================================================================

#[derive(Clone, Copy)]
enum Icon {
    Back,
    Forward,
    Reload,
    Stop,
    Download,
    Pip,
    External,
    Shield,
    Gear,
    Search,
    Pin,
    Sliders,
    Clock,
    Cpu,
    User,
}

fn paint_icon(p: &egui::Painter, c: Pos2, icon: Icon, color: Color32) {
    let st = Stroke::new(1.6_f32, color);
    let pt = |dx: f32, dy: f32| Pos2::new(c.x + dx, c.y + dy);
    match icon {
        Icon::Back => {
            p.line_segment([pt(2.5, -5.0), pt(-2.5, 0.0)], st);
            p.line_segment([pt(-2.5, 0.0), pt(2.5, 5.0)], st);
        }
        Icon::Forward => {
            p.line_segment([pt(-2.5, -5.0), pt(2.5, 0.0)], st);
            p.line_segment([pt(2.5, 0.0), pt(-2.5, 5.0)], st);
        }
        Icon::Reload => {
            p.circle_stroke(c, 5.0, st);
            p.line_segment([pt(3.3, -5.2), pt(5.3, -2.2)], st);
            p.line_segment([pt(5.3, -2.2), pt(2.0, -1.8)], st);
        }
        Icon::Stop => {
            p.line_segment([pt(-4.2, -4.2), pt(4.2, 4.2)], st);
            p.line_segment([pt(4.2, -4.2), pt(-4.2, 4.2)], st);
        }
        Icon::Download => {
            p.line_segment([pt(0.0, -5.5), pt(0.0, 2.2)], st);
            p.line_segment([pt(-3.4, -0.9), pt(0.0, 2.6)], st);
            p.line_segment([pt(3.4, -0.9), pt(0.0, 2.6)], st);
            p.line_segment([pt(-5.0, 5.4), pt(5.0, 5.4)], st);
        }
        Icon::Pip => {
            let outer = Rect::from_center_size(c, Vec2::new(13.0, 10.0));
            p.rect_stroke(outer, CornerRadius::same(2), st, StrokeKind::Middle);
            let inner = Rect::from_min_max(pt(0.0, -0.5), pt(5.0, 3.5));
            p.rect_filled(inner, CornerRadius::same(1), color);
        }
        Icon::External => {
            p.line_segment([pt(-1.0, 1.0), pt(4.8, -4.8)], st);
            p.line_segment([pt(1.0, -4.8), pt(4.8, -4.8)], st);
            p.line_segment([pt(4.8, -4.8), pt(4.8, -1.0)], st);
            p.line_segment([pt(-1.0, -4.4), pt(-4.8, -4.4)], st);
            p.line_segment([pt(-4.8, -4.4), pt(-4.8, 4.8)], st);
            p.line_segment([pt(-4.8, 4.8), pt(4.4, 4.8)], st);
            p.line_segment([pt(4.4, 4.8), pt(4.4, 1.4)], st);
        }
        Icon::Shield => {
            let pts = [
                pt(0.0, -5.5),
                pt(4.8, -3.5),
                pt(4.3, 1.4),
                pt(0.0, 5.5),
                pt(-4.3, 1.4),
                pt(-4.8, -3.5),
                pt(0.0, -5.5),
            ];
            for w in pts.windows(2) {
                p.line_segment([w[0], w[1]], Stroke::new(1.4_f32, color));
            }
        }
        Icon::Gear => {
            p.circle_stroke(c, 3.1, st);
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::FRAC_PI_4;
                let (s, cs) = a.sin_cos();
                p.line_segment([pt(cs * 4.4, s * 4.4), pt(cs * 6.2, s * 6.2)], st);
            }
        }
        Icon::Search => {
            p.circle_stroke(pt(-1.2, -1.2), 4.0, Stroke::new(1.5_f32, color));
            p.line_segment([pt(1.8, 1.8), pt(5.0, 5.0)], Stroke::new(1.6_f32, color));
        }
        Icon::Pin => {
            p.line_segment([pt(-3.5, -4.5), pt(3.5, -4.5)], st);
            p.line_segment([pt(-2.2, -4.5), pt(-2.8, 0.8)], st);
            p.line_segment([pt(2.2, -4.5), pt(2.8, 0.8)], st);
            p.line_segment([pt(-4.5, 0.8), pt(4.5, 0.8)], st);
            p.line_segment([pt(0.0, 0.8), pt(0.0, 5.5)], st);
        }
        Icon::Sliders => {
            for (y, kx) in [(-4.0, -2.0), (0.0, 2.2), (4.0, -1.2)] {
                p.line_segment([pt(-5.5, y), pt(5.5, y)], Stroke::new(1.4_f32, color));
                p.circle_filled(pt(kx, y), 2.0, color);
            }
        }
        Icon::Clock => {
            p.circle_stroke(c, 5.6, Stroke::new(1.5_f32, color));
            p.line_segment([pt(0.0, -3.2), pt(0.0, 0.4)], Stroke::new(1.5_f32, color));
            p.line_segment([pt(0.0, 0.4), pt(2.8, 2.0)], Stroke::new(1.5_f32, color));
        }
        Icon::Cpu => {
            let core = Rect::from_center_size(c, Vec2::new(8.4, 8.4));
            p.rect_stroke(core, CornerRadius::same(1), Stroke::new(1.4_f32, color), StrokeKind::Middle);
            for d in [-2.2, 2.2] {
                p.line_segment([pt(d, -4.4), pt(d, -6.2)], Stroke::new(1.3_f32, color));
                p.line_segment([pt(d, 4.4), pt(d, 6.2)], Stroke::new(1.3_f32, color));
                p.line_segment([pt(-4.4, d), pt(-6.2, d)], Stroke::new(1.3_f32, color));
                p.line_segment([pt(4.4, d), pt(6.2, d)], Stroke::new(1.3_f32, color));
            }
        }
        Icon::User => {
            p.circle_stroke(pt(0.0, -2.8), 2.6, Stroke::new(1.5_f32, color));
            p.line_segment([pt(-4.5, 5.2), pt(-3.4, 2.2)], Stroke::new(1.5_f32, color));
            p.line_segment([pt(-3.4, 2.2), pt(3.4, 2.2)], Stroke::new(1.5_f32, color));
            p.line_segment([pt(3.4, 2.2), pt(4.5, 5.2)], Stroke::new(1.5_f32, color));
        }
    }
}

// ============================================================================
// Reusable Studio Components
// ============================================================================

fn page_container(ui: &mut Ui, max_w: f32, body: impl FnOnce(&mut Ui)) {
    let avail = ui.available_width();
    let inner_w = (avail - 40.0).clamp(280.0, max_w);
    let side = ((avail - inner_w) * 0.5).max(20.0);
    ui.add_space(24.0);
    ui.horizontal(|ui| {
        ui.add_space(side);
        ui.vertical(|ui| {
            ui.set_width(inner_w);
            body(ui);
        });
    });
    ui.add_space(24.0);
}

fn section_heading(ui: &mut Ui, text: &str) {
    ui.add_space(22.0);
    ui.label(sb(text, 11.0, MUTED));
    ui.add_space(7.0);
}

fn card(ui: &mut Ui, body: impl FnOnce(&mut Ui)) {
    Frame::new()
        .fill(PANEL)
        .stroke(Stroke::new(1.0_f32, LINE))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(18, 12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            body(ui);
        });
}

fn card_sep(ui: &mut Ui) {
    ui.add_space(10.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    ui.painter().line_segment([rect.left_center(), rect.right_center()], Stroke::new(1.0_f32, LINE));
    ui.add_space(10.0);
}

fn card_sep_tight(ui: &mut Ui) {
    ui.add_space(5.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    ui.painter().line_segment([rect.left_center(), rect.right_center()], Stroke::new(1.0_f32, LINE));
    ui.add_space(5.0);
}

fn setting_label(ui: &mut Ui, title: &str, sub: Option<&str>) {
    ui.vertical(|ui| {
        ui.label(RichText::new(title).size(13.5).color(TEXT));
        if let Some(s) = sub {
            ui.add_space(1.0);
            ui.label(RichText::new(s).size(12.0).color(MUTED));
        }
    });
}

fn styled_input(ui: &mut Ui, buf: &mut String, hint: &str, width: f32, monospace: bool) -> egui::Response {
    let id = ui.make_persistent_id(("styled_in", hint));
    let has_focus = ui.memory(|m| m.has_focus(id));
    Frame::new()
        .fill(INPUT_BG)
        .stroke(Stroke::new(1.0_f32, if has_focus { ACCENT } else { LINE_STRONG }))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(10, 6))
        .show(ui, |ui| {
            ui.add(
                TextEdit::singleline(buf)
                    .id(id)
                    .hint_text(RichText::new(hint).size(12.0).color(MUTED))
                    .font(if monospace { font_mono(12.0) } else { FontId::proportional(12.5) })
                    .text_color(TEXT)
                    .frame(false)
                    .desired_width((width - 22.0).max(36.0)),
            )
        })
        .inner
}

fn styled_search_input(ui: &mut Ui, buf: &mut String, hint: &str, width: f32) {
    let id = ui.make_persistent_id(("search_in", hint));
    let has_focus = ui.memory(|m| m.has_focus(id));
    Frame::new()
        .fill(INPUT_BG)
        .stroke(Stroke::new(1.0_f32, if has_focus { ACCENT } else { LINE_STRONG }))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(9, 6))
        .show(ui, |ui| {
            let inner_w = (width - 20.0).max(90.0);
            ui.allocate_ui_with_layout(Vec2::new(inner_w, 18.0), Layout::left_to_right(Align::Center), |ui| {
                let (sr, _) = ui.allocate_exact_size(Vec2::new(13.0, 13.0), Sense::hover());
                paint_icon(ui.painter(), sr.center(), Icon::Search, if has_focus { ACCENT } else { MUTED });
                let clear_w = if buf.is_empty() { 0.0 } else { 20.0 };
                ui.add(
                    TextEdit::singleline(buf)
                        .id(id)
                        .hint_text(RichText::new(hint).size(12.0).color(MUTED))
                        .font(FontId::proportional(12.0))
                        .text_color(TEXT)
                        .frame(false)
                        .desired_width((inner_w - 22.0 - clear_w).max(50.0)),
                );
                if !buf.is_empty() {
                    let (cr, cresp) = ui.allocate_exact_size(Vec2::new(14.0, 14.0), Sense::click());
                    if cresp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    paint_icon(ui.painter(), cr.center(), Icon::Stop, if cresp.hovered() { TEXT } else { MUTED });
                    if cresp.clicked() {
                        buf.clear();
                    }
                }
            });
        });
}

fn toggle_row(ui: &mut Ui, title: &str, sub: Option<&str>, mut val: bool, on_change: impl FnOnce(bool)) {
    ui.horizontal(|ui| {
        setting_label(ui, title, sub);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if toggle_switch(ui, &mut val) {
                on_change(val);
            }
        });
    });
}

fn toggle_switch(ui: &mut Ui, on: &mut bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(38.0, 22.0), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let changed = resp.clicked();
    if changed {
        *on = !*on;
    }
    let t = ui.ctx().animate_bool_with_time(resp.id, *on, 0.14);
    let p = ui.painter();
    let track = mix(PANEL2, ACCENT, t);
    let border = if *on {
        ACCENT
    } else if resp.hovered() {
        LINE_STRONG
    } else {
        LINE
    };
    p.rect_filled(rect, CornerRadius::same(11), track);
    p.rect_stroke(rect, CornerRadius::same(11), Stroke::new(1.0_f32, border), StrokeKind::Inside);

    let cx = egui::lerp((rect.left() + 11.0)..=(rect.right() - 11.0), t);
    let thumb = mix(MUTED, ACCENT_TEXT_ON, t);
    p.circle_filled(Pos2::new(cx, rect.center().y), 7.5, thumb);
    changed
}

fn segmented_pill<'a>(ui: &mut Ui, current: &str, options: &[(&'a str, &str)], mut on_change: impl FnMut(&'a str)) {
    let rtl = ui.layout().main_dir() == egui::Direction::RightToLeft;
    Frame::new()
        .fill(INPUT_BG)
        .stroke(Stroke::new(1.0_f32, LINE))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(2))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            let mut render_opt = |k: &'a str, lbl: &str| {
                let act = k == current;
                let b = egui::Button::new(if act {
                    sb(format!(" {lbl} "), 12.0, TEXT)
                } else {
                    RichText::new(format!(" {lbl} ")).size(12.0).color(MUTED)
                })
                .fill(if act { PANEL_HOVER } else { Color32::TRANSPARENT })
                .stroke(if act { Stroke::new(1.0_f32, LINE_STRONG) } else { Stroke::NONE })
                .corner_radius(CornerRadius::same(6))
                .min_size(Vec2::new(0.0, 24.0));
                let resp = ui.add(b);
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if resp.clicked() && !act {
                    on_change(k);
                }
            };
            if rtl {
                for &(k, lbl) in options.iter().rev() {
                    render_opt(k, lbl);
                }
            } else {
                for &(k, lbl) in options {
                    render_opt(k, lbl);
                }
            }
        });
}

fn segmented_row<'a>(
    ui: &mut Ui,
    title: &str,
    sub: Option<&str>,
    current: &str,
    options: &[(&'a str, &str)],
    on_change: impl FnOnce(&'a str),
) {
    let mut picked: Option<&'a str> = None;
    ui.horizontal(|ui| {
        setting_label(ui, title, sub);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            segmented_pill(ui, current, options, |v| picked = Some(v));
        });
    });
    if let Some(v) = picked {
        on_change(v);
    }
}

fn number_row(ui: &mut Ui, title: &str, sub: Option<&str>, current: u64, unit: &str, on_change: impl FnOnce(u64)) {
    number_row_range(ui, title, sub, current, 0..=1440, unit, on_change);
}

fn number_row_range(
    ui: &mut Ui,
    title: &str,
    sub: Option<&str>,
    current: u64,
    range: std::ops::RangeInclusive<u64>,
    unit: &str,
    on_change: impl FnOnce(u64),
) {
    ui.horizontal(|ui| {
        setting_label(ui, title, sub);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(mono(unit, 12.0, MUTED));
            ui.add_space(4.0);
            let mut val = current;
            ui.scope(|ui| {
                let vis = &mut ui.style_mut().visuals.widgets;
                vis.inactive.bg_fill = INPUT_BG;
                vis.inactive.bg_stroke = Stroke::new(1.0_f32, LINE_STRONG);
                vis.inactive.corner_radius = CornerRadius::same(7);
                vis.hovered.bg_fill = PANEL2;
                vis.hovered.bg_stroke = Stroke::new(1.0_f32, ACCENT.gamma_multiply(0.6));
                vis.hovered.corner_radius = CornerRadius::same(7);
                vis.active.bg_fill = INPUT_BG;
                vis.active.bg_stroke = Stroke::new(1.0_f32, ACCENT);
                vis.active.corner_radius = CornerRadius::same(7);
                ui.style_mut().spacing.interact_size = Vec2::new(56.0, 28.0);
                if ui
                    .add(
                        egui::DragValue::new(&mut val)
                            .range(range)
                            .speed(1)
                            .custom_formatter(|n, _| format!("{n:.0}")),
                    )
                    .changed()
                {
                    on_change(val);
                }
            });
        });
    });
}

fn action_row(ui: &mut Ui, title: &str, sub: Option<&str>, btn_text: &str, disabled: bool, on_click: impl FnOnce()) {
    let text_w = (ui.available_width() - 148.0).max(160.0);
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.set_min_width(text_w);
            ui.set_max_width(text_w);
            ui.label(RichText::new(title).size(13.5).color(TEXT));
            if let Some(s) = sub {
                ui.add_space(1.0);
                ui.add(egui::Label::new(RichText::new(s).size(12.0).color(MUTED)).wrap());
            }
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui.add_enabled(!disabled, ghost_button_widget(btn_text)).clicked() {
                on_click();
            }
        });
    });
}

fn danger_btn(ui: &mut Ui, text: &str) -> egui::Response {
    let resp = ui.add(
        egui::Button::new(sb(text, 12.0, DANGER))
            .fill(DANGER_BG)
            .stroke(Stroke::new(1.0_f32, DANGER.gamma_multiply(0.45)))
            .corner_radius(CornerRadius::same(8))
            .min_size(Vec2::new(0.0, 30.0)),
    );
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

fn primary_btn(ui: &mut Ui, text: &str) -> egui::Response {
    let resp = ui.add(
        egui::Button::new(sb(format!("  {text}  "), 12.5, ACCENT_TEXT_ON))
            .fill(ACCENT)
            .stroke(Stroke::NONE)
            .corner_radius(CornerRadius::same(8))
            .min_size(Vec2::new(0.0, 32.0)),
    );
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

fn small_accent_btn(ui: &mut Ui, text: &str) -> egui::Response {
    let resp = ui.add(
        egui::Button::new(sb(format!(" {text} "), 11.5, ACCENT))
            .fill(ACCENT_BG)
            .stroke(Stroke::new(1.0_f32, ACCENT.gamma_multiply(0.45)))
            .corner_radius(CornerRadius::same(7))
            .min_size(Vec2::new(0.0, 26.0)),
    );
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

fn ghost_button_widget(text: &str) -> egui::Button<'_> {
    egui::Button::new(RichText::new(format!(" {text} ")).size(12.5).color(TEXT))
        .fill(PANEL2)
        .stroke(Stroke::new(1.0_f32, LINE_STRONG))
        .corner_radius(CornerRadius::same(8))
        .min_size(Vec2::new(0.0, 30.0))
}

fn ghost_btn(ui: &mut Ui, text: &str) -> egui::Response {
    let resp = ui.add(ghost_button_widget(text));
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

fn small_ghost_btn(ui: &mut Ui, text: &str) -> egui::Response {
    let resp = ui.add(
        egui::Button::new(RichText::new(text).size(11.5).color(TEXT))
            .fill(PANEL2)
            .stroke(Stroke::new(1.0_f32, LINE_STRONG))
            .corner_radius(CornerRadius::same(7))
            .min_size(Vec2::new(0.0, 26.0)),
    );
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

fn progress_bar(ui: &mut Ui, frac: f32, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 5.0), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(3), PANEL2);
    let fill = Rect::from_min_size(rect.min, Vec2::new(rect.width() * frac.clamp(0.0, 1.0), rect.height()));
    p.rect_filled(fill, CornerRadius::same(3), color);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::egui_gdi::EguiGdi;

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

        let settings = crate::store::defaults();
        let days = crate::win::last_7_days();
        let mut days_map = serde_json::Map::new();
        let samples = [(1800, 900), (2400, 1500), (1200, 600), (3100, 1400), (900, 1800), (2100, 1100), (1500, 840)];
        for ((k, _), (tt, ig)) in days.into_iter().zip(samples) {
            days_map.insert(k, json!({ "tiktok": tt, "instagram": ig }));
        }
        let usage_days = Value::Object(days_map);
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

        let downloads = vec![d1, d2, d3];
        let history = vec![
            ("tiktok".into(), "https://www.tiktok.com/@creator/video/7400001".into()),
            ("instagram".into(), "https://www.instagram.com/reel/Cx92abc/".into()),
        ];

        let cases: &[(&str, u32, u32, &'static str, SettingsTab, bool)] = &[
            ("settings_general_1440x900.bmp", 1440, 900, "settings", SettingsTab::General, false),
            ("settings_screentime_1440x900.bmp", 1440, 900, "settings", SettingsTab::ScreenTime, false),
            ("settings_filters_1440x900.bmp", 1440, 900, "settings", SettingsTab::Filters, false),
            ("downloads_1440x900.bmp", 1440, 900, "downloads", SettingsTab::General, false),
            ("settings_narrow_760x640.bmp", 760, 640, "settings", SettingsTab::General, false),
            ("limit_modal_1280x800.bmp", 1280, 800, "tiktok", SettingsTab::General, true),
        ];

        for &(fname, w, h, page, tab, limit_shown) in cases {
            let mut gdi = EguiGdi::new(1.0, w, h);
            let mut st = UiState {
                settings_tab: tab,
                ytdlp_status: Some(("2026.12.01".into(), "C:\\Users\\sw1ft\\AppData\\Local\\RotMaxxing\\yt-dlp.exe".into())),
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
                usage_days: &usage_days,
                limit_minutes: 60,
                limit_shown,
                limit_reason: "",
                bar_color: None,
                settings: &settings,
                downloads: &downloads,
                history: &history,
                download_dir: "C:\\Users\\sw1ft\\Downloads\\RotMaxxing",
                profile: "default",
                update: None,
            };
            let fb = gdi.render_offscreen(|ctx| {
                let _ = draw(ctx, &mut st, &snap);
            });
            assert_eq!(fb.len(), (w * h) as usize);
            if let Some(ref d) = dump_dir {
                write_bmp(&d.join(fname), w, h, fb);
            }
        }
    }
}
