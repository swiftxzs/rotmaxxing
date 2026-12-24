//! Reusable Studio Obsidian components: cards, buttons, toggles, segmented pills,
//! inputs, 7-day Screen Time chart, daily-limit modal, and 1.6 px vector icons.

use egui::{
    Align, Color32, CornerRadius, FontId, Frame, Layout, Margin, Pos2, Rect, RichText, Sense,
    Stroke, StrokeKind, TextEdit, Ui, Vec2,
};

use crate::store::UsageData;

use super::{
    fmt_dur, font_mono, font_sb, mix, mono, sb, UiCmd, UiSnapshot, ACCENT, ACCENT_BG,
    ACCENT_TEXT_ON, DANGER, DANGER_BG, DOCK_HEIGHT, INPUT_BG, INSTAGRAM, INSTAGRAM_BG, LINE,
    LINE_STRONG, MUTED, PANEL, PANEL2, PANEL_HOVER, TEXT, TEXT_SUB, TIKTOK, TIKTOK_BG, WARN,
};

// ============================================================================
// 7-Day Screen Time Stacked Chart
// ============================================================================

pub(crate) fn draw_usage_chart(ui: &mut Ui, usage: &UsageData, today_usage: (u64, u64), limit_minutes: u64) {
    let dates = crate::win::last_7_days();
    let mut rows: Vec<(String, u64, u64)> = Vec::with_capacity(7);
    let mut max_s: u64 = 600.max(limit_minutes * 60);
    for (i, (key, label)) in dates.into_iter().enumerate() {
        let (tt, ig) = if i == 6 {
            today_usage
        } else {
            let d = usage.days.get(&key).copied().unwrap_or_default();
            (d.tiktok, d.instagram)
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
    let mid_y = bar_bot_y - bar_max_h * 0.5;
    p.line_segment([Pos2::new(chart_rect.left(), bar_bot_y), Pos2::new(chart_rect.right(), bar_bot_y)], Stroke::new(1.0_f32, LINE));
    p.line_segment([Pos2::new(chart_rect.left(), mid_y), Pos2::new(chart_rect.right(), mid_y)], Stroke::new(1.0_f32, LINE.gamma_multiply(0.55)));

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
            format!("{limit_minutes}m limit"),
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

pub(crate) fn draw_limit_modal(ctx: &egui::Context, snap: &UiSnapshot<'_>, cmds: &mut Vec<UiCmd>) {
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

                        let title = if snap.limit_reason.is_empty() { "Daily limit reached" } else { snap.limit_reason };
                        let subtitle = if title.contains("Quiet") {
                            let qs = snap.settings.quiet_start.trim();
                            let qe = snap.settings.quiet_end.trim();
                            if !qs.is_empty() && !qe.is_empty() {
                                format!("Feeds are paused during your scheduled quiet hours ({qs}–{qe}).")
                            } else {
                                "Feeds are paused during your scheduled quiet hours.".to_string()
                            }
                        } else if title.contains("TikTok") {
                            format!(
                                "You've spent {} on TikTok today (limit: {}m).",
                                fmt_dur(snap.usage_today.0),
                                snap.settings.tiktok_limit_minutes
                            )
                        } else if title.contains("Instagram") {
                            format!(
                                "You've spent {} on Instagram today (limit: {}m).",
                                fmt_dur(snap.usage_today.1),
                                snap.settings.instagram_limit_minutes
                            )
                        } else {
                            format!(
                                "You've spent {} across TikTok and Instagram today.",
                                fmt_dur(snap.usage_today.0 + snap.usage_today.1)
                            )
                        };
                        ui.label(sb(title, 18.0, TEXT));
                        ui.add_space(6.0);
                        ui.label(RichText::new(subtitle).size(13.0).color(MUTED));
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
pub(crate) enum Icon {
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

pub(crate) fn paint_icon(p: &egui::Painter, c: Pos2, icon: Icon, color: Color32) {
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

pub(crate) fn platform_badge(ui: &mut Ui, is_instagram: bool) {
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

pub(crate) fn page_container(ui: &mut Ui, max_w: f32, body: impl FnOnce(&mut Ui)) {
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

pub(crate) fn section_heading(ui: &mut Ui, title: &str) {
    ui.add_space(18.0);
    ui.label(sb(title, 11.0, MUTED));
    ui.add_space(7.0);
}

pub(crate) fn card(ui: &mut Ui, body: impl FnOnce(&mut Ui)) {
    Frame::new()
        .fill(PANEL)
        .stroke(Stroke::new(1.0_f32, LINE))
        .corner_radius(CornerRadius::same(11))
        .inner_margin(Margin::symmetric(16, 13))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            body(ui);
        });
}

pub(crate) fn card_sep(ui: &mut Ui) {
    ui.add_space(10.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    ui.painter().line_segment([rect.left_center(), rect.right_center()], Stroke::new(1.0_f32, LINE));
    ui.add_space(10.0);
}

pub(crate) fn card_sep_tight(ui: &mut Ui) {
    ui.add_space(5.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    ui.painter().line_segment([rect.left_center(), rect.right_center()], Stroke::new(1.0_f32, LINE));
    ui.add_space(5.0);
}

pub(crate) fn setting_label(ui: &mut Ui, title: &str, sub: Option<&str>) {
    ui.vertical(|ui| {
        ui.label(RichText::new(title).size(13.5).color(TEXT));
        if let Some(s) = sub {
            ui.add_space(1.0);
            ui.label(RichText::new(s).size(12.0).color(MUTED));
        }
    });
}

pub(crate) fn styled_input(ui: &mut Ui, buf: &mut String, hint: &str, width: f32, monospace: bool) -> egui::Response {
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

pub(crate) fn styled_search_input(ui: &mut Ui, buf: &mut String, hint: &str, width: f32) {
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

pub(crate) fn toggle_row(ui: &mut Ui, title: &str, sub: Option<&str>, mut val: bool, on_change: impl FnOnce(bool)) {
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

pub(crate) fn segmented_pill<'a>(ui: &mut Ui, current: &str, options: &[(&'a str, &str)], mut on_change: impl FnMut(&'a str)) {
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

pub(crate) fn segmented_row<'a>(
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

pub(crate) fn number_row(ui: &mut Ui, title: &str, sub: Option<&str>, current: u64, unit: &str, on_change: impl FnOnce(u64)) {
    number_row_range(ui, title, sub, current, 0..=1440, unit, on_change);
}

pub(crate) fn number_row_range(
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

pub(crate) fn action_row(ui: &mut Ui, title: &str, sub: Option<&str>, btn_text: &str, disabled: bool, on_click: impl FnOnce()) {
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

pub(crate) fn danger_btn(ui: &mut Ui, text: &str) -> egui::Response {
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

pub(crate) fn primary_btn(ui: &mut Ui, text: &str) -> egui::Response {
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

pub(crate) fn small_accent_btn(ui: &mut Ui, text: &str) -> egui::Response {
    let resp = ui.add(
        egui::Button::new(sb(format!(" {text} "), 11.5, ACCENT))
            .fill(ACCENT_BG)
            .stroke(Stroke::new(1.0_f32, ACCENT.gamma_multiply(0.45)))
            .corner_radius(CornerRadius::same(7))
            .min_size(Vec2::new(0.0, 22.0)),
    );
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

pub(crate) fn ghost_button_widget(text: &str) -> egui::Button<'_> {
    egui::Button::new(RichText::new(format!(" {text} ")).size(12.5).color(TEXT))
        .fill(PANEL2)
        .stroke(Stroke::new(1.0_f32, LINE_STRONG))
        .corner_radius(CornerRadius::same(8))
        .min_size(Vec2::new(0.0, 30.0))
}

pub(crate) fn ghost_btn(ui: &mut Ui, text: &str) -> egui::Response {
    let resp = ui.add(ghost_button_widget(text));
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

pub(crate) fn small_ghost_btn(ui: &mut Ui, text: &str) -> egui::Response {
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

pub(crate) fn progress_bar(ui: &mut Ui, frac: f32, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 5.0), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(3), PANEL2);
    let fill = Rect::from_min_size(rect.min, Vec2::new(rect.width() * frac.clamp(0.0, 1.0), rect.height()));
    p.rect_filled(fill, CornerRadius::same(3), color);
}
