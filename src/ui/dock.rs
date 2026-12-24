//! Bottom dock bar: platform switcher, navigation, feed toggle, address/toast pill,
//! playback/window controls, telemetry pills, and Downloads/Settings tabs.

use egui::{
    Align, Color32, CornerRadius, FontId, Frame, Layout, Margin, Pos2, Rect, RichText, Sense,
    Stroke, StrokeKind, TextEdit, Ui, Vec2,
};

use super::widgets::{paint_icon, small_accent_btn, Icon};
use super::{
    feed_of, fmt_dur, font_mono, font_sb, mix, mono, parse_rgb, sb, UiCmd, UiSnapshot, UiState,
    ACCENT, ACCENT_DARK, ACCENT_TEXT_ON, DANGER, DOCK_HEIGHT, INSTAGRAM, MUTED, RAIL, TEXT, TIKTOK,
    WARN,
};

pub(crate) fn draw_dock(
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

                // Feed toggle (Home / Following) — hidden when Instagram is locked to DMs-only
                let ig_dms_only = snap.page == "instagram" && snap.settings.filters.dms_only_instagram;
                if is_site && win_w > 780.0 && !ig_dms_only {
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

                // Address / Search pill — transiently shows toast (+ optional action button) on site pages.
                let inline_toast = if is_site && !state.address_editing && !state.focus_address {
                    state.toast.clone()
                } else {
                    None
                };
                if let Some(toast) = inline_toast {
                    let mut clear_toast = false;
                    let inner_w = (addr_w - 20.0).max(110.0);
                    Frame::new()
                        .fill(surface2)
                        .stroke(Stroke::new(1.0_f32, accent.gamma_multiply(0.55)))
                        .corner_radius(CornerRadius::same(15))
                        .inner_margin(Margin::symmetric(10, 4))
                        .show(ui, |ui| {
                            ui.allocate_ui_with_layout(
                                Vec2::new(inner_w, 20.0),
                                Layout::left_to_right(Align::Center),
                                |ui| {
                                    let (dot_r, _) = ui.allocate_exact_size(Vec2::new(7.0, 7.0), Sense::hover());
                                    ui.painter().circle_filled(dot_r.center(), 3.2, accent);
                                    ui.add_space(4.0);
                                    let btn_reserve = if let Some((ref lbl, _)) = toast.action {
                                        (lbl.len() as f32 * 7.2 + 28.0).clamp(64.0, (inner_w * 0.45).max(64.0))
                                    } else {
                                        0.0
                                    };
                                    let msg_w = (inner_w - 18.0 - btn_reserve).max(40.0);
                                    ui.allocate_ui_with_layout(
                                        Vec2::new(msg_w, 20.0),
                                        Layout::left_to_right(Align::Center),
                                        |ui| {
                                            ui.set_max_width(msg_w);
                                            let lbl = ui.add(
                                                egui::Label::new(RichText::new(&toast.msg).size(12.0).color(fg))
                                                    .truncate()
                                                    .sense(Sense::click()),
                                            );
                                            if lbl.clicked() {
                                                clear_toast = true;
                                            }
                                        },
                                    );
                                    if let Some((btn_lbl, cmd)) = toast.action {
                                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                            if small_accent_btn(ui, &btn_lbl).clicked() {
                                                cmds.push(cmd);
                                                clear_toast = true;
                                            }
                                        });
                                    }
                                },
                            );
                        });
                    if clear_toast {
                        state.toast = None;
                        ui.ctx().request_repaint();
                    }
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
                    let (tt_u, ig_u) = snap.usage_today;
                    let total = tt_u + ig_u;
                    let comb_m = snap.settings.daily_limit_minutes;
                    let tt_m = snap.settings.tiktok_limit_minutes;
                    let ig_m = snap.settings.instagram_limit_minutes;

                    // Pick the most relevant budget for the current view (per-site if tighter or combined is off).
                    let site_budget = if snap.split_view {
                        let tt_f = if tt_m > 0 { tt_u as f64 / (tt_m * 60) as f64 } else { -1.0 };
                        let ig_f = if ig_m > 0 { ig_u as f64 / (ig_m * 60) as f64 } else { -1.0 };
                        if tt_f >= ig_f && tt_m > 0 {
                            Some((tt_u, tt_m))
                        } else if ig_m > 0 {
                            Some((ig_u, ig_m))
                        } else {
                            None
                        }
                    } else if snap.page == "tiktok" && tt_m > 0 {
                        Some((tt_u, tt_m))
                    } else if snap.page == "instagram" && ig_m > 0 {
                        Some((ig_u, ig_m))
                    } else {
                        None
                    };

                    let (disp_used, disp_lim_m) = match (comb_m > 0, site_budget) {
                        (true, Some((su, sm))) => {
                            let sf = su as f64 / (sm * 60) as f64;
                            let cf = total as f64 / (comb_m * 60) as f64;
                            if sf > cf { (su, sm) } else { (total, comb_m) }
                        }
                        (true, None) => (total, comb_m),
                        (false, Some((su, sm))) => (su, sm),
                        (false, None) => (total, 0),
                    };
                    let lim_s = disp_lim_m * 60;
                    let col = if lim_s > 0 && disp_used >= lim_s {
                        DANGER
                    } else if lim_s > 0 && disp_used >= (lim_s * 4) / 5 {
                        WARN
                    } else {
                        muted
                    };
                    let txt = if disp_lim_m > 0 {
                        format!("{}/{}m", fmt_dur(disp_used), disp_lim_m)
                    } else {
                        fmt_dur(total)
                    };
                    let tt_tip = if tt_m > 0 { format!("{}/{}m", fmt_dur(tt_u), tt_m) } else { fmt_dur(tt_u) };
                    let ig_tip = if ig_m > 0 { format!("{}/{}m", fmt_dur(ig_u), ig_m) } else { fmt_dur(ig_u) };
                    ui.label(mono(txt, 11.5, col)).on_hover_text(format!(
                        "Today: TikTok {tt_tip} · Instagram {ig_tip}"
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
