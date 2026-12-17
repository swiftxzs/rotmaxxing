//! Pure-Rust `egui` shell UI: bottom dock bar, Downloads page, Settings page,
//! daily limit modal, and toast notifications. Replaces the shell WebView2 view.

use std::time::Instant;

use egui::{
    Align, Color32, CornerRadius, FontId, Frame, Layout, Margin, RichText, ScrollArea, Sense,
    Stroke, StrokeKind, TextEdit, Ui, Vec2,
};
use serde_json::{json, Value};

use crate::downloads::Item;
use crate::update::{self, Release};

pub const DOCK_HEIGHT: f64 = 40.0;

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
    pub discord_id_buf: String,
    pub bufs_init: bool,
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

const BG: Color32 = Color32::from_rgb(0x0E, 0x0E, 0x10);
const PANEL: Color32 = Color32::from_rgb(0x15, 0x15, 0x18);
const PANEL2: Color32 = Color32::from_rgb(0x1E, 0x1E, 0x22);
const LINE: Color32 = Color32::from_rgb(0x27, 0x27, 0x2C);
const TEXT: Color32 = Color32::from_rgb(0xF1, 0xF1, 0xF4);
const MUTED: Color32 = Color32::from_rgb(0x8E, 0x8E, 0x98);
const DANGER: Color32 = Color32::from_rgb(0xEF, 0x44, 0x44);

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
    if m >= 60 { format!("{}h {}m", m / 60, m % 60) } else { format!("{m}m") }
}

fn feed_of(url: &str) -> Option<&'static str> {
    if url.contains("tiktok.com/") {
        if url.contains("/following") { return Some("following"); }
        if url.ends_with("tiktok.com/") || url.contains("/foryou") { return Some("home"); }
    } else if url.contains("instagram.com/") {
        if url.contains("variant=following") { return Some("following"); }
        if url.ends_with("instagram.com/") || url.contains("instagram.com/?") { return Some("home"); }
    }
    None
}

pub fn draw(ctx: &egui::Context, state: &mut UiState, snap: &UiSnapshot<'_>) -> Vec<UiCmd> {
    let mut cmds = Vec::new();
    let is_site = snap.page == "tiktok" || snap.page == "instagram" || snap.split_view;

    if !state.bufs_init {
        state.muted_kw_buf = snap.settings["filters"]["mutedKeywords"].as_str().unwrap_or("").to_string();
        state.proxy_buf = snap.settings["proxyServer"].as_str().unwrap_or("").to_string();
        state.quiet_start_buf = snap.settings["quietStart"].as_str().unwrap_or("").to_string();
        state.quiet_end_buf = snap.settings["quietEnd"].as_str().unwrap_or("").to_string();
        state.discord_id_buf = snap.settings["discordClientId"].as_str().unwrap_or("").to_string();
        state.bufs_init = true;
    }

    // Keep address bar synced when not editing.
    if !state.address_editing {
        state.address = if is_site { snap.url.to_string() } else { String::new() };
    }

    // Expire toast after 3.5 s.
    if let Some((_, t)) = &state.toast {
        if t.elapsed().as_secs_f32() >= 3.5 {
            state.toast = None;
        } else {
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
        }
    }

    // ---- Bottom dock bar -----------------------------------------------------
    let dock_bg = if is_site {
        snap.bar_color.and_then(parse_rgb).unwrap_or(PANEL)
    } else {
        PANEL
    };
    let luma = 0.2126 * dock_bg.r() as f32 + 0.7152 * dock_bg.g() as f32 + 0.0722 * dock_bg.b() as f32;
    let light = is_site && luma > 140.0;
    let fg = if light { Color32::from_rgb(0x12, 0x12, 0x12) } else { TEXT };
    let muted = if light { Color32::from_rgb(0x5F, 0x63, 0x68) } else { MUTED };
    let surface = mix(dock_bg, if light { Color32::BLACK } else { Color32::WHITE }, if light { 0.06 } else { 0.07 });
    let surface2 = mix(dock_bg, if light { Color32::BLACK } else { Color32::WHITE }, if light { 0.11 } else { 0.12 });
    let border = mix(dock_bg, if light { Color32::BLACK } else { Color32::WHITE }, 0.14);
    let accent_bg = if light { Color32::from_rgb(0x18, 0x18, 0x1B) } else { TEXT };
    let accent_fg = if light { Color32::WHITE } else { Color32::from_rgb(0x11, 0x11, 0x14) };

    egui::TopBottomPanel::bottom("dock")
        .exact_height(DOCK_HEIGHT as f32)
        .frame(
            Frame::new()
                .fill(dock_bg)
                .stroke(Stroke::new(1.0_f32, border))
                .inner_margin(Margin::symmetric(8, 5)),
        )
        .show(ctx, |ui| {
            let win_w = ui.available_width();
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.horizontal_centered(|ui| {
                // Site switcher + Split view toggle
                let show_labels = win_w > 1100.0;
                for (id, lbl) in [("tiktok", "TikTok"), ("instagram", "Instagram")] {
                    let active = !snap.split_view && snap.page == id;
                    let text = if show_labels { lbl } else if id == "tiktok" { "TT" } else { "IG" };
                    let btn = egui::Button::new(RichText::new(text).size(12.0).color(if active { fg } else { muted }))
                        .fill(if active { surface2 } else { Color32::TRANSPARENT })
                        .stroke(Stroke::NONE)
                        .corner_radius(CornerRadius::same(7))
                        .min_size(Vec2::new(if show_labels { 60.0 } else { 30.0 }, 28.0));
                    if ui.add(btn).clicked() {
                        cmds.push(UiCmd::Show(id));
                    }
                }
                if win_w > 880.0 {
                    let b = egui::Button::new(RichText::new("Split").size(11.5).color(if snap.split_view { fg } else { muted }))
                        .fill(if snap.split_view { surface2 } else { Color32::TRANSPARENT })
                        .stroke(Stroke::NONE)
                        .corner_radius(CornerRadius::same(7))
                        .min_size(Vec2::new(40.0, 28.0));
                    if ui.add(b).on_hover_text("Split view: TikTok + Instagram (Ctrl+Shift+V)").clicked() {
                        cmds.push(UiCmd::ToggleSplit);
                    }
                }

                dock_sep(ui, border);

                // Back / Forward / Reload
                if dock_icon_btn(ui, DockIcon::Back, "Back (Alt+←)", is_site && snap.can_back, fg, muted, surface2) {
                    cmds.push(UiCmd::Nav("back"));
                }
                if dock_icon_btn(ui, DockIcon::Forward, "Forward (Alt+→)", is_site && snap.can_fwd, fg, muted, surface2) {
                    cmds.push(UiCmd::Nav("forward"));
                }
                let (rl_icon, rl_tip, rl_act) = if snap.loading {
                    (DockIcon::Stop, "Stop", "stop")
                } else {
                    (DockIcon::Reload, "Reload (Ctrl+R)", "reload")
                };
                if dock_icon_btn(ui, rl_icon, rl_tip, is_site, fg, muted, surface2) {
                    cmds.push(UiCmd::Nav(rl_act));
                }

                // Feed switch (hidden on narrow windows)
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
                                let b = egui::Button::new(RichText::new(lbl).size(11.5).color(if act { fg } else { muted }))
                                    .fill(if act { surface2 } else { Color32::TRANSPARENT })
                                    .stroke(Stroke::NONE)
                                    .corner_radius(CornerRadius::same(6))
                                    .min_size(Vec2::new(0.0, 22.0));
                                if ui.add(b).clicked() {
                                    cmds.push(UiCmd::Nav(key));
                                }
                            }
                        });
                }

                // Right-side controls width estimate so the address bar fills the exact remaining space.
                let active_dls = snap.downloads.iter().filter(|d| d.status == "running" || d.status == "queued").count();
                let mut right_w = 152.0; // download + pip + ext + sep + dl-tab + settings-tab
                if win_w > 1100.0 { right_w += 72.0; } // speed + pin
                if win_w > 900.0 { right_w += 48.0; } // shield
                if win_w > 1000.0 { right_w += 72.0; } // usage
                if snap.update.is_some() { right_w += 112.0; }
                let addr_w = (ui.available_width() - right_w).max(120.0);

                // Address / search box
                Frame::new()
                    .fill(surface)
                    .stroke(Stroke::new(1.0_f32, if state.address_editing { muted } else { border }))
                    .corner_radius(CornerRadius::same(14))
                    .inner_margin(Margin::symmetric(10, 4))
                    .show(ui, |ui| {
                        let hint = if is_site {
                            format!("Search {}, @username, or paste a link", if snap.page == "tiktok" { "TikTok" } else { "Instagram" })
                        } else {
                            "Search, @username, or paste a link".to_string()
                        };
                        let te = TextEdit::singleline(&mut state.address)
                            .hint_text(RichText::new(hint).size(12.0).color(muted))
                            .font(FontId::proportional(12.0))
                            .text_color(fg)
                            .frame(false)
                            .desired_width((addr_w - 22.0).max(90.0));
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

                // Site action buttons
                if win_w > 1100.0 && is_site {
                    let spd = format!("{}x", if (snap.speed - snap.speed.round()).abs() < 0.05 { format!("{:.0}", snap.speed) } else { format!("{:.1}", snap.speed) });
                    let sb = egui::Button::new(RichText::new(spd).size(11.5).color(if (snap.speed - 1.0).abs() > 0.05 { fg } else { muted }))
                        .fill(if (snap.speed - 1.0).abs() > 0.05 { surface2 } else { Color32::TRANSPARENT })
                        .stroke(Stroke::NONE)
                        .corner_radius(CornerRadius::same(7))
                        .min_size(Vec2::new(32.0, 28.0));
                    if ui.add(sb).on_hover_text("Playback speed (1x / 1.5x / 2x) · Hold Space for 2x").clicked() {
                        cmds.push(UiCmd::CycleSpeed);
                    }
                }
                if win_w > 1100.0 {
                    let pb = egui::Button::new(RichText::new("Pin").size(11.5).color(if snap.always_on_top { fg } else { muted }))
                        .fill(if snap.always_on_top { surface2 } else { Color32::TRANSPARENT })
                        .stroke(Stroke::NONE)
                        .corner_radius(CornerRadius::same(7))
                        .min_size(Vec2::new(32.0, 28.0));
                    if ui.add(pb).on_hover_text("Always on top (Ctrl+Shift+T)").clicked() {
                        cmds.push(UiCmd::ToggleTopmost);
                    }
                }
                if dock_icon_btn(ui, DockIcon::Download, "Download this post (Ctrl+D)", is_site, fg, muted, surface2) {
                    cmds.push(UiCmd::DownloadCurrent);
                }
                if dock_icon_btn(ui, DockIcon::Pip, "Picture in picture (Ctrl+Shift+P)", is_site, fg, muted, surface2) {
                    cmds.push(UiCmd::Pip);
                }
                if win_w > 1000.0 && dock_icon_btn(ui, DockIcon::External, "Open in browser", is_site, fg, muted, surface2) {
                    cmds.push(UiCmd::OpenExternal);
                }

                if win_w > 900.0 {
                    let (r, resp) = ui.allocate_exact_size(Vec2::new(14.0, 14.0), Sense::hover());
                    paint_icon(ui.painter(), r.center(), DockIcon::Shield, muted);
                    ui.label(RichText::new(snap.blocked.to_string()).size(11.5).color(muted))
                        .on_hover_text("Ads, trackers, and sponsored posts blocked this session");
                    resp.on_hover_text("Ads, trackers, and sponsored posts blocked this session");
                    ui.add_space(6.0);
                }

                if win_w > 1000.0 {
                    let total = snap.usage_today.0 + snap.usage_today.1;
                    let over = snap.limit_minutes > 0 && total >= snap.limit_minutes * 60;
                    let txt = if snap.limit_minutes > 0 {
                        format!("{} / {}m", fmt_dur(total), snap.limit_minutes)
                    } else {
                        format!("{} today", fmt_dur(total))
                    };
                    ui.label(RichText::new(txt).size(11.5).color(if over { DANGER } else { muted }))
                        .on_hover_text(format!("TikTok {} · Instagram {}", fmt_dur(snap.usage_today.0), fmt_dur(snap.usage_today.1)));
                }

                if let Some(rel) = snap.update {
                    let btn = egui::Button::new(RichText::new(format!("Update {}", rel.version)).size(11.5).strong().color(accent_fg))
                        .fill(accent_bg)
                        .stroke(Stroke::NONE)
                        .corner_radius(CornerRadius::same(12))
                        .min_size(Vec2::new(0.0, 24.0));
                    if ui.add_enabled(!state.update_busy, btn).clicked() {
                        cmds.push(UiCmd::UpdateInstall);
                    }
                }

                dock_sep(ui, border);

                // Downloads & Settings tabs
                let dl_act = snap.page == "downloads";
                if dock_tab_icon_btn(ui, DockIcon::Download, active_dls, "Downloads (Ctrl+3)", dl_act, fg, muted, surface2, accent_bg, accent_fg) {
                    cmds.push(UiCmd::Show("downloads"));
                }
                let set_act = snap.page == "settings";
                if dock_tab_icon_btn(ui, DockIcon::Gear, 0, "Settings (Ctrl+,)", set_act, fg, muted, surface2, accent_bg, accent_fg) {
                    cmds.push(UiCmd::Show("settings"));
                }
            });
        });

    // ---- Central area (Downloads / Settings / Limit dialog) ------------------
    if snap.limit_shown {
        draw_limit_modal(ctx, snap, &mut cmds);
    } else if snap.page == "downloads" {
        draw_downloads(ctx, state, snap, &mut cmds);
    } else if snap.page == "settings" {
        draw_settings(ctx, state, snap, &mut cmds);
    }

    // ---- Toast pill ----------------------------------------------------------
    if let Some((msg, _)) = &state.toast {
        egui::Area::new(egui::Id::new("toast"))
            .anchor(egui::Align2::CENTER_BOTTOM, Vec2::new(0.0, -48.0))
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                Frame::new()
                    .fill(Color32::from_rgb(0x20, 0x20, 0x25))
                    .stroke(Stroke::new(1.0_f32, Color32::from_rgb(0x34, 0x34, 0x3D)))
                    .corner_radius(CornerRadius::same(14))
                    .inner_margin(Margin::symmetric(14, 6))
                    .show(ui, |ui| {
                        ui.label(RichText::new(msg).size(12.0).color(TEXT));
                    });
            });
    }

    cmds
}

fn dock_sep(ui: &mut Ui, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(5.0, 18.0), Sense::hover());
    ui.painter().line_segment(
        [egui::pos2(rect.center().x, rect.top()), egui::pos2(rect.center().x, rect.bottom())],
        Stroke::new(1.0_f32, color),
    );
}

#[derive(Clone, Copy)]
enum DockIcon {
    Back,
    Forward,
    Reload,
    Stop,
    Download,
    Pip,
    External,
    Shield,
    Gear,
}

fn paint_icon(p: &egui::Painter, c: egui::Pos2, icon: DockIcon, color: Color32) {
    let st = Stroke::new(1.6_f32, color);
    let pt = |dx: f32, dy: f32| egui::pos2(c.x + dx, c.y + dy);
    match icon {
        DockIcon::Back => {
            p.line_segment([pt(2.5, -5.0), pt(-2.5, 0.0)], st);
            p.line_segment([pt(-2.5, 0.0), pt(2.5, 5.0)], st);
        }
        DockIcon::Forward => {
            p.line_segment([pt(-2.5, -5.0), pt(2.5, 0.0)], st);
            p.line_segment([pt(2.5, 0.0), pt(-2.5, 5.0)], st);
        }
        DockIcon::Reload => {
            p.circle_stroke(c, 5.2, st);
            p.line_segment([pt(3.5, -5.5), pt(5.5, -2.5)], st);
            p.line_segment([pt(5.5, -2.5), pt(2.0, -2.0)], st);
        }
        DockIcon::Stop => {
            p.line_segment([pt(-4.5, -4.5), pt(4.5, 4.5)], st);
            p.line_segment([pt(4.5, -4.5), pt(-4.5, 4.5)], st);
        }
        DockIcon::Download => {
            p.line_segment([pt(0.0, -5.5), pt(0.0, 2.5)], st);
            p.line_segment([pt(-3.5, -0.8), pt(0.0, 2.8)], st);
            p.line_segment([pt(3.5, -0.8), pt(0.0, 2.8)], st);
            p.line_segment([pt(-5.0, 5.5), pt(5.0, 5.5)], st);
        }
        DockIcon::Pip => {
            let outer = egui::Rect::from_center_size(c, Vec2::new(13.0, 10.0));
            p.rect_stroke(outer, CornerRadius::same(2), st, StrokeKind::Middle);
            let inner = egui::Rect::from_min_max(pt(0.0, -0.5), pt(5.0, 3.5));
            p.rect_filled(inner, CornerRadius::same(1), color);
        }
        DockIcon::External => {
            p.line_segment([pt(-1.0, 1.0), pt(5.0, -5.0)], st);
            p.line_segment([pt(1.0, -5.0), pt(5.0, -5.0)], st);
            p.line_segment([pt(5.0, -5.0), pt(5.0, -1.0)], st);
            p.line_segment([pt(-1.0, -4.5), pt(-5.0, -4.5)], st);
            p.line_segment([pt(-5.0, -4.5), pt(-5.0, 5.0)], st);
            p.line_segment([pt(-5.0, 5.0), pt(4.5, 5.0)], st);
            p.line_segment([pt(4.5, 5.0), pt(4.5, 1.5)], st);
        }
        DockIcon::Shield => {
            let pts = [pt(0.0, -5.5), pt(5.0, -3.5), pt(4.5, 1.5), pt(0.0, 5.5), pt(-4.5, 1.5), pt(-5.0, -3.5), pt(0.0, -5.5)];
            for w in pts.windows(2) {
                p.line_segment([w[0], w[1]], Stroke::new(1.3_f32, color));
            }
        }
        DockIcon::Gear => {
            p.circle_stroke(c, 3.2, st);
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::FRAC_PI_4;
                let (s, cs) = a.sin_cos();
                p.line_segment([pt(cs * 4.5, s * 4.5), pt(cs * 6.4, s * 6.4)], st);
            }
        }
    }
}

fn dock_icon_btn(ui: &mut Ui, icon: DockIcon, tip: &str, enabled: bool, fg: Color32, muted: Color32, hover_bg: Color32) -> bool {
    let color = if enabled { fg } else { muted.gamma_multiply(0.45) };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(28.0, 28.0), if enabled { Sense::click() } else { Sense::hover() });
    if enabled && resp.hovered() {
        ui.painter().rect_filled(rect, CornerRadius::same(7), hover_bg);
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    paint_icon(ui.painter(), rect.center(), icon, color);
    let clicked = enabled && resp.clicked();
    resp.on_hover_text(tip);
    clicked
}

fn dock_tab_icon_btn(
    ui: &mut Ui,
    icon: DockIcon,
    badge: usize,
    tip: &str,
    active: bool,
    fg: Color32,
    muted: Color32,
    surface2: Color32,
    accent_bg: Color32,
    accent_fg: Color32,
) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(30.0, 28.0), Sense::click());
    if active || resp.hovered() {
        ui.painter().rect_filled(rect, CornerRadius::same(7), surface2);
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    paint_icon(ui.painter(), rect.center(), icon, if active || resp.hovered() { fg } else { muted });
    if badge > 0 {
        let br = egui::Rect::from_center_size(egui::pos2(rect.right() - 5.0, rect.top() + 5.0), Vec2::new(14.0, 14.0));
        ui.painter().rect_filled(br, CornerRadius::same(7), accent_bg);
        ui.painter().text(br.center(), egui::Align2::CENTER_CENTER, badge.to_string(), FontId::proportional(9.5), accent_fg);
    }
    let clicked = resp.clicked();
    resp.on_hover_text(tip);
    clicked
}

fn draw_downloads(ctx: &egui::Context, state: &mut UiState, snap: &UiSnapshot<'_>, cmds: &mut Vec<UiCmd>) {
    egui::CentralPanel::default()
        .frame(Frame::new().fill(BG))
        .show(ctx, |ui| {
            ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                page_container(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Downloads").size(22.0).strong().color(TEXT));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ghost_btn(ui, "Clear finished").clicked() {
                                cmds.push(UiCmd::DownloadClear);
                            }
                            if ghost_btn(ui, "Open folder").clicked() {
                                cmds.push(UiCmd::OpenDownloadDir);
                            }
                        });
                    });
                    ui.add_space(14.0);

                    // Paste URL form
                    ui.horizontal(|ui| {
                        let w = (ui.available_width() - 180.0).max(160.0);
                        let resp = Frame::new()
                            .fill(PANEL)
                            .stroke(Stroke::new(1.0_f32, LINE))
                            .corner_radius(CornerRadius::same(7))
                            .inner_margin(Margin::symmetric(10, 8))
                            .show(ui, |ui| {
                                ui.add(
                                    TextEdit::singleline(&mut state.dl_input)
                                        .hint_text(RichText::new("Paste a TikTok or Instagram link").color(MUTED))
                                        .frame(false)
                                        .desired_width(w - 22.0),
                                )
                            })
                            .inner;
                        ui.checkbox(&mut state.dl_audio_only, RichText::new("MP3").size(12.0).color(MUTED));
                        let submit = primary_btn(ui, "Download").clicked()
                            || (resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
                        if submit && !state.dl_input.trim().is_empty() {
                            cmds.push(UiCmd::DownloadUrl(state.dl_input.trim().to_string(), state.dl_audio_only));
                            state.dl_input.clear();
                        }
                    });

                    if state.ytdlp_status.is_none() && !state.ytdlp_busy {
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("yt-dlp isn't installed yet.").size(12.0).color(MUTED));
                            if ui.link(RichText::new("Get it now").size(12.0).color(TEXT)).clicked() {
                                cmds.push(UiCmd::YtdlpFetch);
                            }
                        });
                    }

                    ui.add_space(12.0);
                    if snap.downloads.is_empty() {
                        ui.add_space(36.0);
                        ui.vertical_centered(|ui| {
                            ui.label(RichText::new("Nothing downloaded yet. Press Ctrl+D on any post, or paste a link above.").color(MUTED));
                        });
                    } else {
                        for item in snap.downloads {
                            Frame::new()
                                .fill(PANEL)
                                .stroke(Stroke::new(1.0_f32, LINE))
                                .corner_radius(CornerRadius::same(8))
                                .inner_margin(Margin::symmetric(14, 10))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        let badge = if item.platform.as_deref() == Some("instagram") { "IG" } else { "TT" };
                                        Frame::new()
                                            .fill(PANEL2)
                                            .corner_radius(CornerRadius::same(7))
                                            .inner_margin(Margin::symmetric(8, 6))
                                            .show(ui, |ui| {
                                                ui.label(RichText::new(badge).size(11.0).strong().color(MUTED));
                                            });
                                        ui.add_space(6.0);
                                        ui.vertical(|ui| {
                                            let title = if item.title.is_empty() { &item.url } else { &item.title };
                                            ui.label(RichText::new(title).size(13.0).strong().color(TEXT));
                                            let (meta, is_err) = match item.status.as_str() {
                                                "running" => {
                                                    let mut m = format!("{:.0}%", item.percent);
                                                    if !item.speed.is_empty() { m.push_str(&format!(" · {}", item.speed)); }
                                                    if !item.eta.is_empty() && item.eta != "NA" { m.push_str(&format!(" · {} left", item.eta)); }
                                                    (m, false)
                                                }
                                                "queued" => ("Waiting…".into(), false),
                                                "done" => {
                                                    let m = if item.files.len() > 1 {
                                                        format!("{} files", item.files.len())
                                                    } else {
                                                        item.files.first()
                                                            .and_then(|f| f.rsplit(['\\', '/']).next())
                                                            .unwrap_or("Done")
                                                            .to_string()
                                                    };
                                                    (m, false)
                                                }
                                                _ => (if item.error.is_empty() { "Failed".into() } else { item.error.clone() }, true),
                                            };
                                            ui.label(RichText::new(meta).size(11.5).color(if is_err { DANGER } else { MUTED }));
                                            if item.status == "running" || item.status == "queued" {
                                                ui.add_space(4.0);
                                                progress_bar(ui, (item.percent as f32 / 100.0).clamp(0.0, 1.0));
                                            }
                                        });
                                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                            match item.status.as_str() {
                                                "done" => {
                                                    if small_ghost_btn(ui, "Show").clicked() {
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
                                });
                            ui.add_space(6.0);
                        }
                    }

                    // Recently watched history
                    if !snap.history.is_empty() {
                        ui.add_space(22.0);
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("RECENTLY WATCHED").size(11.5).strong().color(MUTED));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if small_ghost_btn(ui, "Clear").clicked() {
                                    cmds.push(UiCmd::ClearHistory);
                                }
                            });
                        });
                        ui.add_space(6.0);
                        card(ui, |ui| {
                            for (idx, (plat, url)) in snap.history.iter().take(20).enumerate() {
                                if idx > 0 { card_sep(ui); }
                                ui.horizontal(|ui| {
                                    let tag = if plat == "instagram" { "IG" } else { "TT" };
                                    ui.label(RichText::new(tag).size(11.0).strong().color(MUTED));
                                    if ui.link(RichText::new(url).size(12.0).color(TEXT)).clicked() {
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

fn draw_settings(ctx: &egui::Context, state: &mut UiState, snap: &UiSnapshot<'_>, cmds: &mut Vec<UiCmd>) {
    egui::CentralPanel::default()
        .frame(Frame::new().fill(BG))
        .show(ctx, |ui| {
            ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                page_container(ui, |ui| {
                    ui.label(RichText::new("Settings").size(22.0).strong().color(TEXT));

                    // ---- General ----
                    section_heading(ui, "GENERAL");
                    card(ui, |ui| {
                        let start_p = snap.settings["startPlatform"].as_str().unwrap_or("tiktok");
                        select_row(ui, "Open on start", None, start_p, &[("tiktok", "TikTok"), ("instagram", "Instagram")], |v| {
                            cmds.push(UiCmd::SetSetting(json!({ "startPlatform": v })));
                        });
                        card_sep(ui);
                        let tt_p = snap.settings["startPage"]["tiktok"].as_str().unwrap_or("home");
                        select_row(ui, "TikTok starts on", None, tt_p, &[("home", "For you"), ("following", "Following")], |v| {
                            cmds.push(UiCmd::SetSetting(json!({ "startPage": { "tiktok": v } })));
                        });
                        card_sep(ui);
                        let ig_p = snap.settings["startPage"]["instagram"].as_str().unwrap_or("home");
                        select_row(ui, "Instagram starts on", None, ig_p, &[("home", "Home"), ("following", "Following (chronological)")], |v| {
                            cmds.push(UiCmd::SetSetting(json!({ "startPage": { "instagram": v } })));
                        });
                        card_sep(ui);
                        toggle_row(ui, "Pause videos when switching apps", None, snap.settings["pauseOnSwitch"].as_bool().unwrap_or(true), |b| {
                            cmds.push(UiCmd::SetSetting(json!({ "pauseOnSwitch": b })));
                        });
                        card_sep(ui);
                        toggle_row(ui, "Auto next", Some("When a video or reel ends, go on to the next post"), snap.settings["filters"]["autoAdvance"].as_bool().unwrap_or(false), |b| {
                            cmds.push(UiCmd::SetSetting(json!({ "filters": { "autoAdvance": b } })));
                        });
                        card_sep(ui);
                        toggle_row(ui, "Pause when window loses focus", Some("Keeps playing if PiP is open"), snap.settings["pauseOnBlur"].as_bool().unwrap_or(false), |b| {
                            cmds.push(UiCmd::SetSetting(json!({ "pauseOnBlur": b })));
                        });
                        card_sep(ui);
                        toggle_row(ui, "Mute when window loses focus", Some("Keeps sound if PiP is open"), snap.settings["muteOnBlur"].as_bool().unwrap_or(false), |b| {
                            cmds.push(UiCmd::SetSetting(json!({ "muteOnBlur": b })));
                        });
                        card_sep(ui);
                        let vol_cap = snap.settings["filters"]["volumeCap"].as_u64().unwrap_or(100);
                        number_row_range(ui, "Volume cap", Some("Prevents sites from blasting audio at 100%"), vol_cap, 0..=100, "%", |v| {
                            cmds.push(UiCmd::SetSetting(json!({ "filters": { "volumeCap": v } })));
                        });
                        card_sep(ui);
                        toggle_row(ui, "Minimize to system tray", Some("Hide taskbar icon when minimized (great with PiP)"), snap.settings["minimizeToTray"].as_bool().unwrap_or(false), |b| {
                            cmds.push(UiCmd::SetSetting(json!({ "minimizeToTray": b })));
                        });
                        card_sep(ui);
                        toggle_row(ui, "Global PiP hotkeys", Some("Ctrl+Alt+←/→ prev/next, Ctrl+Alt+P play/pause, Ctrl+Alt+L like"), snap.settings["globalHotkeys"].as_bool().unwrap_or(false), |b| {
                            cmds.push(UiCmd::SetSetting(json!({ "globalHotkeys": b })));
                        });
                        card_sep(ui);
                        toggle_row(ui, "Lock PiP window size", Some("Keep the PiP window size fixed when skipping between portrait and landscape videos"), snap.settings["filters"]["lockPipSize"].as_bool().unwrap_or(false), |b| {
                            cmds.push(UiCmd::SetSetting(json!({ "filters": { "lockPipSize": b } })));
                        });
                        card_sep(ui);
                        toggle_row(ui, "Clipboard link watcher", Some("Notify when you copy a TikTok or Instagram link"), snap.settings["clipboardWatcher"].as_bool().unwrap_or(false), |b| {
                            cmds.push(UiCmd::SetSetting(json!({ "clipboardWatcher": b })));
                        });
                        card_sep(ui);
                        let rpc_on = snap.settings["discordRpc"].as_bool().unwrap_or(false);
                        let rpc_sub = if rpc_on {
                            format!("Status: {}", crate::discord::status())
                        } else {
                            "Show active site on Discord".to_string()
                        };
                        toggle_row(ui, "Discord Rich Presence", Some(&rpc_sub), rpc_on, |b| {
                            cmds.push(UiCmd::SetSetting(json!({ "discordRpc": b })));
                        });
                        if rpc_on {
                            card_sep(ui);
                            ui.horizontal(|ui| {
                                setting_label(ui, "Discord Application ID", Some("Create an app at discord.com/developers/applications and paste its ID"));
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    let resp = ui.add(TextEdit::singleline(&mut state.discord_id_buf).desired_width(180.0).hint_text("123456789012345678"));
                                    if resp.lost_focus() || resp.changed() {
                                        let cleaned: String = state.discord_id_buf.chars().filter(|c| c.is_ascii_digit()).take(24).collect();
                                        if cleaned != state.discord_id_buf {
                                            state.discord_id_buf = cleaned.clone();
                                        }
                                        if resp.lost_focus() || cleaned.len() >= 17 {
                                            cmds.push(UiCmd::SetSetting(json!({ "discordClientId": cleaned })));
                                        }
                                    }
                                });
                            });
                        }
                    });

                    // ---- Memory & System ----
                    section_heading(ui, "MEMORY & SYSTEM");
                    card(ui, |ui| {
                        toggle_row(ui, "Sleep background tab", Some("Suspends the inactive site so Windows can reclaim RAM"), snap.settings["sleepHidden"].as_bool().unwrap_or(true), |b| {
                            cmds.push(UiCmd::SetSetting(json!({ "sleepHidden": b })));
                        });
                        card_sep(ui);
                        let close_min = snap.settings["closeHiddenAfter"].as_u64().unwrap_or(10);
                        number_row(ui, "Close background tab after", Some("Unloads the inactive site after being away. 0 = never."), close_min, "min", |v| {
                            cmds.push(UiCmd::SetSetting(json!({ "closeHiddenAfter": v })));
                        });
                        card_sep(ui);
                        toggle_row(ui, "Unload immediately on switch", Some("Lowest memory use; reloads when you switch back"), snap.settings["unloadHidden"].as_bool().unwrap_or(false), |b| {
                            cmds.push(UiCmd::SetSetting(json!({ "unloadHidden": b })));
                        });
                        card_sep(ui);
                        toggle_row(ui, "Low memory mode", Some("Smaller browser caches. Applies on next launch."), snap.settings["lowMemory"].as_bool().unwrap_or(true), |b| {
                            cmds.push(UiCmd::SetSetting(json!({ "lowMemory": b })));
                        });
                        card_sep(ui);
                        toggle_row(ui, "Battery saver", Some("Tightens background tab unload to 2 min on laptop battery"), snap.settings["batterySaver"].as_bool().unwrap_or(true), |b| {
                            cmds.push(UiCmd::SetSetting(json!({ "batterySaver": b })));
                        });
                        card_sep(ui);
                        toggle_row(ui, "Disable GPU acceleration", Some("Fallback for older laptops or GPU flicker (next launch)"), snap.settings["disableGpu"].as_bool().unwrap_or(false), |b| {
                            cmds.push(UiCmd::SetSetting(json!({ "disableGpu": b })));
                        });
                        card_sep(ui);
                        ui.horizontal(|ui| {
                            setting_label(ui, "Proxy server", Some("Optional, e.g. http://127.0.0.1:7890 (next launch)"));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let resp = ui.add(TextEdit::singleline(&mut state.proxy_buf).desired_width(180.0).hint_text("None"));
                                if resp.lost_focus() {
                                    cmds.push(UiCmd::SetSetting(json!({ "proxyServer": state.proxy_buf.trim() })));
                                }
                            });
                        });
                        card_sep(ui);
                        action_row(ui, "WebView2 cache", Some("Clears cached videos/images without signing you out"), "Clear cache", false, || {
                            cmds.push(UiCmd::ClearCache);
                        });
                        card_sep(ui);
                        action_row(ui, "Custom CSS", Some("Edit %APPDATA%\\RotMaxxing\\custom.css (applied on reload)"), "Open file", false, || {
                            cmds.push(UiCmd::OpenCustomCss);
                        });
                        card_sep(ui);
                        ui.horizontal(|ui| {
                            setting_label(ui, "Settings & screen-time backup", Some(&format!("Active profile: {}", snap.profile)));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ghost_btn(ui, "Import").clicked() { cmds.push(UiCmd::ImportBackup); }
                                if ghost_btn(ui, "Export").clicked() { cmds.push(UiCmd::ExportBackup); }
                            });
                        });
                    });

                    // ---- Filters ----
                    section_heading(ui, "FILTERS");
                    card(ui, |ui| {
                        toggle_row(ui, "Block ads and trackers", Some("Cancels ad, pixel, and analytics requests"), snap.settings["blockTrackers"].as_bool().unwrap_or(true), |b| {
                            cmds.push(UiCmd::SetSetting(json!({ "blockTrackers": b })));
                        });
                        let filter_rows: &[(&str, &str, Option<&str>)] = &[
                            ("hideSponsored", "Hide sponsored posts", None),
                            ("hideSuggested", "Hide suggested posts", Some("Instagram")),
                            ("hideReelsTab", "Hide Reels tab", Some("Instagram")),
                            ("hideExplore", "Hide Explore", Some("Instagram")),
                            ("hideLive", "Hide LIVE", Some("TikTok")),
                            ("hideShop", "Hide Shop", Some("TikTok")),
                            ("hideCounts", "Hide engagement counts", Some("Likes, views, comments, and followers")),
                            ("grayscale", "Grayscale", None),
                        ];
                        for (key, title, sub) in filter_rows {
                            card_sep(ui);
                            let cur = snap.settings["filters"][*key].as_bool().unwrap_or(false);
                            toggle_row(ui, title, *sub, cur, |b| {
                                cmds.push(UiCmd::SetSetting(json!({ "filters": { (*key): b } })));
                            });
                        }
                        card_sep(ui);
                        ui.horizontal(|ui| {
                            setting_label(ui, "Muted keywords", Some("Comma-separated words or #hashtags to hide/skip"));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let resp = ui.add(TextEdit::singleline(&mut state.muted_kw_buf).desired_width(210.0).hint_text("#tiktokshop, #ad"));
                                if resp.lost_focus() {
                                    cmds.push(UiCmd::SetSetting(json!({ "filters": { "mutedKeywords": state.muted_kw_buf.trim() } })));
                                }
                            });
                        });
                    });

                    // ---- Screen time ----
                    section_heading(ui, "SCREEN TIME");
                    card(ui, |ui| {
                        number_row(ui, "Daily limit", Some("Combined across both sites. 0 = off."), snap.limit_minutes, "min", |v| {
                            cmds.push(UiCmd::SetSetting(json!({ "dailyLimitMinutes": v })));
                        });
                        card_sep(ui);
                        ui.horizontal(|ui| {
                            setting_label(ui, "Quiet hours", Some("Lock feeds during a daily window (24h HH:MM, empty = off)"));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let r2 = ui.add(TextEdit::singleline(&mut state.quiet_end_buf).desired_width(54.0).hint_text("07:00"));
                                ui.label(RichText::new("to").size(12.0).color(MUTED));
                                let r1 = ui.add(TextEdit::singleline(&mut state.quiet_start_buf).desired_width(54.0).hint_text("23:00"));
                                if r1.lost_focus() || r2.lost_focus() {
                                    cmds.push(UiCmd::SetSetting(json!({
                                        "quietStart": state.quiet_start_buf.trim(),
                                        "quietEnd": state.quiet_end_buf.trim(),
                                    })));
                                }
                            });
                        });
                        card_sep(ui);
                        draw_usage_chart(ui, snap.usage_days, snap.usage_today);
                    });

                    // ---- Downloads ----
                    section_heading(ui, "DOWNLOADS");
                    card(ui, |ui| {
                        action_row(ui, "Save to", Some(snap.download_dir), "Change…", false, || {
                            cmds.push(UiCmd::ChooseDownloadDir);
                        });
                        card_sep(ui);
                        let ytdlp_sub = match &state.ytdlp_status {
                            Some((ver, path)) => format!("Version {ver} · {path}"),
                            None if state.ytdlp_busy => "Downloading yt-dlp…".into(),
                            None => "Not installed".into(),
                        };
                        let btn_lbl = if state.ytdlp_status.is_some() { "Update yt-dlp" } else { "Get yt-dlp" };
                        action_row(ui, "yt-dlp", Some(&ytdlp_sub), btn_lbl, state.ytdlp_busy, || {
                            cmds.push(UiCmd::YtdlpFetch);
                        });
                        if state.ytdlp_busy {
                            ui.add_space(6.0);
                            progress_bar(ui, state.ytdlp_progress);
                        }
                    });

                    // ---- Updates ----
                    section_heading(ui, "UPDATES");
                    card(ui, |ui| {
                        let status = if !state.update_status.is_empty() {
                            state.update_status.as_str()
                        } else if let Some(rel) = snap.update {
                            &format!("Version {} is available", rel.version)
                        } else {
                            "GitHub releases"
                        };
                        let title = format!("RotMaxxing {}", update::CURRENT);
                        action_row(ui, &title, Some(status), if state.update_busy { "Checking…" } else { "Check for updates" }, state.update_busy, || {
                            cmds.push(UiCmd::UpdateCheck);
                        });
                        card_sep(ui);
                        toggle_row(ui, "Check automatically", Some("On launch and every 6 hours. Always asks before installing."), snap.settings["checkUpdates"].as_bool().unwrap_or(true), |b| {
                            cmds.push(UiCmd::SetSetting(json!({ "checkUpdates": b })));
                        });
                    });

                    // ---- Accounts ----
                    section_heading(ui, "ACCOUNTS");
                    card(ui, |ui| {
                        danger_row(ui, "TikTok", Some("Stored locally in WebView2"), "Sign out", || {
                            cmds.push(UiCmd::SignOut("tiktok"));
                        });
                        card_sep(ui);
                        danger_row(ui, "Instagram", Some("Stored locally in WebView2"), "Sign out", || {
                            cmds.push(UiCmd::SignOut("instagram"));
                        });
                    });

                    // ---- Keyboard shortcuts ----
                    section_heading(ui, "KEYBOARD SHORTCUTS");
                    card(ui, |ui| {
                        let items = [
                            ("Ctrl+1 / 2", "TikTok / Instagram"),
                            ("Ctrl+3 / ,", "Downloads / Settings"),
                            ("Ctrl+L", "Search or go to a link"),
                            ("Ctrl+D", "Download current post"),
                            ("Ctrl+Shift+P", "Picture in picture"),
                            ("Ctrl+Shift+T", "Always on top"),
                            ("Ctrl+Shift+V", "Split view (both sites)"),
                            ("Ctrl+Shift+C", "Copy clean post link"),
                            ("Ctrl+Shift+S", "Grab full-res video frame"),
                            ("Ctrl+Shift+H", "Clean view (hide overlays)"),
                            ("Hold Space", "2x playback speed"),
                            ("F11", "Full screen"),
                        ];
                        egui::Grid::new("shortcuts_grid").num_columns(2).spacing([28.0, 8.0]).show(ui, |ui| {
                            for pair in items.chunks(2) {
                                for (k, desc) in pair {
                                    ui.horizontal(|ui| {
                                        Frame::new()
                                            .fill(PANEL2)
                                            .stroke(Stroke::new(1.0_f32, LINE))
                                            .corner_radius(CornerRadius::same(5))
                                            .inner_margin(Margin::symmetric(6, 2))
                                            .show(ui, |ui| {
                                                ui.label(RichText::new(*k).size(11.0).color(TEXT));
                                            });
                                        ui.add_space(6.0);
                                        ui.label(RichText::new(*desc).size(12.0).color(MUTED));
                                    });
                                }
                                ui.end_row();
                            }
                        });
                    });

                    ui.add_space(20.0);
                    ui.label(RichText::new("Not affiliated with TikTok or Instagram.").size(11.5).color(MUTED));
                    ui.add_space(24.0);
                });
            });
        });
}

fn draw_usage_chart(ui: &mut Ui, days_json: &Value, today_usage: (u64, u64)) {
    let dates = crate::win::last_7_days();
    let mut rows: Vec<(String, u64, u64)> = Vec::with_capacity(7);
    let mut max_s: u64 = 600;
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

    ui.add_space(6.0);
    let chart_h = 96.0;
    let avail_w = ui.available_width();
    let col_w = (avail_w / 7.0).max(40.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        for (label, tt, ig) in &rows {
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(col_w, chart_h), Sense::hover());
            let total = tt + ig;
            let bar_w = 30.0f32.min(col_w - 14.0);
            let bar_max_h = 62.0;
            let total_h = ((total as f32 / max_s as f32) * bar_max_h).max(2.0);
            let bar_bot = rect.bottom() - 18.0;
            let bx = rect.center().x - bar_w * 0.5;

            let p = ui.painter();
            if total == 0 {
                p.rect_filled(egui::Rect::from_min_max(egui::pos2(bx, bar_bot - 2.0), egui::pos2(bx + bar_w, bar_bot)), CornerRadius::same(2), PANEL2);
            } else {
                let tt_h = total_h * (*tt as f32 / total as f32);
                let ig_h = total_h - tt_h;
                if ig_h > 0.5 {
                    p.rect_filled(
                        egui::Rect::from_min_max(egui::pos2(bx, bar_bot - total_h), egui::pos2(bx + bar_w, bar_bot - tt_h)),
                        CornerRadius::same(3),
                        Color32::from_rgb(0x71, 0x71, 0x7A),
                    );
                }
                if tt_h > 0.5 {
                    p.rect_filled(
                        egui::Rect::from_min_max(egui::pos2(bx, bar_bot - tt_h), egui::pos2(bx + bar_w, bar_bot)),
                        CornerRadius::same(3),
                        TEXT,
                    );
                }
            }
            p.text(egui::pos2(rect.center().x, bar_bot - total_h - 8.0), egui::Align2::CENTER_CENTER, fmt_dur(total), FontId::proportional(10.5), MUTED);
            p.text(egui::pos2(rect.center().x, rect.bottom() - 7.0), egui::Align2::CENTER_CENTER, label, FontId::proportional(11.0), MUTED);
            resp.on_hover_text(format!("TikTok {} · Instagram {}", fmt_dur(*tt), fmt_dur(*ig)));
        }
    });
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        legend_dot(ui, TEXT, "TikTok");
        ui.add_space(10.0);
        legend_dot(ui, Color32::from_rgb(0x71, 0x71, 0x7A), "Instagram");
    });
}

fn legend_dot(ui: &mut Ui, color: Color32, label: &str) {
    let (r, _) = ui.allocate_exact_size(Vec2::new(9.0, 9.0), Sense::hover());
    ui.painter().rect_filled(r, CornerRadius::same(2), color);
    ui.label(RichText::new(label).size(11.5).color(MUTED));
}

fn draw_limit_modal(ctx: &egui::Context, snap: &UiSnapshot<'_>, cmds: &mut Vec<UiCmd>) {
    egui::CentralPanel::default()
        .frame(Frame::new().fill(Color32::from_rgb(0x09, 0x09, 0x0B)))
        .show(ctx, |ui| {
            ui.centered_and_justified(|ui| {
                Frame::new()
                    .fill(PANEL)
                    .stroke(Stroke::new(1.0_f32, LINE))
                    .corner_radius(CornerRadius::same(12))
                    .inner_margin(Margin::same(24))
                    .show(ui, |ui| {
                        ui.set_width(310.0);
                        ui.vertical_centered(|ui| {
                            let mins = (snap.usage_today.0 + snap.usage_today.1) / 60;
                            let title = if snap.limit_reason.is_empty() { "Daily limit reached" } else { snap.limit_reason };
                            ui.label(RichText::new(title).size(17.0).strong().color(TEXT));
                            ui.add_space(6.0);
                            ui.label(RichText::new(format!("You've spent {mins} minutes on TikTok and Instagram today.")).size(13.0).color(MUTED));
                            ui.add_space(18.0);
                            ui.horizontal(|ui| {
                                ui.add_space(34.0);
                                if ghost_btn(ui, "5 more minutes").clicked() {
                                    cmds.push(UiCmd::LimitSnooze(5));
                                }
                                ui.add_space(8.0);
                                if primary_btn(ui, "Close for today").clicked() {
                                    cmds.push(UiCmd::LimitClose);
                                }
                            });
                        });
                    });
            });
        });
}

// ---- Reusable monochrome components ------------------------------------------

fn page_container(ui: &mut Ui, body: impl FnOnce(&mut Ui)) {
    let avail = ui.available_width();
    let inner_w = avail.min(720.0);
    let side = ((avail - inner_w) * 0.5).max(16.0);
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
    ui.add_space(20.0);
    ui.label(RichText::new(text).size(11.5).strong().color(MUTED));
    ui.add_space(6.0);
}

fn card(ui: &mut Ui, body: impl FnOnce(&mut Ui)) {
    Frame::new()
        .fill(PANEL)
        .stroke(Stroke::new(1.0_f32, LINE))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(16, 10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            body(ui);
        });
}

fn card_sep(ui: &mut Ui) {
    ui.add_space(8.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    ui.painter().line_segment([rect.left_center(), rect.right_center()], Stroke::new(1.0_f32, LINE));
    ui.add_space(8.0);
}

fn setting_label(ui: &mut Ui, title: &str, sub: Option<&str>) {
    ui.vertical(|ui| {
        ui.label(RichText::new(title).size(13.0).color(TEXT));
        if let Some(s) = sub {
            ui.label(RichText::new(s).size(11.5).color(MUTED));
        }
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
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(36.0, 20.0), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let changed = resp.clicked();
    if changed {
        *on = !*on;
    }
    let p = ui.painter();
    let bg = if *on { TEXT } else { LINE };
    let thumb = if *on { Color32::from_rgb(0x11, 0x11, 0x14) } else { MUTED };
    p.rect_filled(rect, CornerRadius::same(10), bg);
    let cx = if *on { rect.right() - 10.0 } else { rect.left() + 10.0 };
    p.circle_filled(egui::pos2(cx, rect.center().y), 7.0, thumb);
    changed
}

fn select_row(ui: &mut Ui, title: &str, sub: Option<&str>, current: &str, options: &[(&str, &str)], on_change: impl FnOnce(&str)) {
    ui.horizontal(|ui| {
        setting_label(ui, title, sub);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let cur_lbl = options.iter().find(|(k, _)| *k == current).map(|(_, l)| *l).unwrap_or(current);
            let mut next: Option<&str> = None;
            egui::ComboBox::from_id_salt(title)
                .selected_text(RichText::new(cur_lbl).size(12.5).color(TEXT))
                .show_ui(ui, |ui| {
                    for &(k, l) in options {
                        if ui.selectable_label(k == current, l).clicked() {
                            next = Some(k);
                        }
                    }
                });
            if let Some(v) = next {
                if v != current {
                    on_change(v);
                }
            }
        });
    });
}

fn number_row(ui: &mut Ui, title: &str, sub: Option<&str>, current: u64, unit: &str, on_change: impl FnOnce(u64)) {
    number_row_range(ui, title, sub, current, 0..=1440, unit, on_change);
}

fn number_row_range(ui: &mut Ui, title: &str, sub: Option<&str>, current: u64, range: std::ops::RangeInclusive<u64>, unit: &str, on_change: impl FnOnce(u64)) {
    ui.horizontal(|ui| {
        setting_label(ui, title, sub);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(RichText::new(unit).size(12.0).color(MUTED));
            let mut val = current;
            if ui.add(egui::DragValue::new(&mut val).range(range).speed(1)).changed() {
                on_change(val);
            }
        });
    });
}

fn action_row(ui: &mut Ui, title: &str, sub: Option<&str>, btn_text: &str, disabled: bool, on_click: impl FnOnce()) {
    ui.horizontal(|ui| {
        setting_label(ui, title, sub);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui.add_enabled(!disabled, ghost_button_widget(btn_text)).clicked() {
                on_click();
            }
        });
    });
}

fn danger_row(ui: &mut Ui, title: &str, sub: Option<&str>, btn_text: &str, on_click: impl FnOnce()) {
    ui.horizontal(|ui| {
        setting_label(ui, title, sub);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let b = egui::Button::new(RichText::new(btn_text).size(12.5).color(DANGER))
                .fill(Color32::TRANSPARENT)
                .stroke(Stroke::new(1.0_f32, DANGER.gamma_multiply(0.5)))
                .corner_radius(CornerRadius::same(7))
                .min_size(Vec2::new(0.0, 30.0));
            if ui.add(b).clicked() {
                on_click();
            }
        });
    });
}

fn primary_btn(ui: &mut Ui, text: &str) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(text).size(12.5).strong().color(Color32::from_rgb(0x11, 0x11, 0x14)))
            .fill(TEXT)
            .stroke(Stroke::NONE)
            .corner_radius(CornerRadius::same(7))
            .min_size(Vec2::new(0.0, 32.0)),
    )
}

fn ghost_button_widget(text: &str) -> egui::Button<'_> {
    egui::Button::new(RichText::new(text).size(12.5).color(TEXT))
        .fill(PANEL2)
        .stroke(Stroke::new(1.0_f32, LINE))
        .corner_radius(CornerRadius::same(7))
        .min_size(Vec2::new(0.0, 30.0))
}

fn ghost_btn(ui: &mut Ui, text: &str) -> egui::Response {
    ui.add(ghost_button_widget(text))
}

fn small_ghost_btn(ui: &mut Ui, text: &str) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(text).size(11.5).color(TEXT))
            .fill(PANEL2)
            .stroke(Stroke::new(1.0_f32, LINE))
            .corner_radius(CornerRadius::same(6))
            .min_size(Vec2::new(0.0, 26.0)),
    )
}

fn progress_bar(ui: &mut Ui, frac: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 4.0), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(2), PANEL2);
    let fill = egui::Rect::from_min_size(rect.min, Vec2::new(rect.width() * frac.clamp(0.0, 1.0), rect.height()));
    p.rect_filled(fill, CornerRadius::same(2), TEXT);
    let _ = StrokeKind::Inside;
}
