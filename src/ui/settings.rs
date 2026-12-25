//! Settings page: responsive category sidebar, live search, and 6 typed tabs
//! (General, Filters & Privacy, Screen Time, Downloads, Memory & System, Accounts & Updates).

use egui::{
    Align, Color32, CornerRadius, FontId, Frame, Layout, Margin, Pos2, RichText, ScrollArea, Sense,
    Stroke, StrokeKind, Ui, Vec2,
};
use serde_json::json;

use crate::store::{sanitize_profile_name, Settings};
use crate::update;

use super::widgets::{
    action_row, card, card_sep, danger_btn, draw_usage_chart, ghost_btn, ghost_button_widget,
    number_row, number_row_range, page_container, paint_icon, platform_badge, primary_btn,
    progress_bar, section_heading, segmented_row, setting_label, small_accent_btn, small_ghost_btn,
    styled_input, styled_search_input, toggle_row, Icon,
};
use super::{
    count_active_filters, fmt_dur, font_mono, font_sb, mono, sb, SettingsTab, UiCmd, UiSnapshot,
    UiState, ACCENT, ACCENT_BG, BG, DANGER, INSTAGRAM, LINE, LINE_STRONG, MUTED, PANEL, PANEL2,
    RAIL, SUCCESS, TEXT, TEXT_SUB, TIKTOK, WARN,
};

pub(crate) fn draw_settings(
    ctx: &egui::Context,
    state: &mut UiState,
    snap: &UiSnapshot<'_>,
    cmds: &mut Vec<UiCmd>,
) {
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
                styled_search_input(ui, &mut state.settings_query, "Search settings…", ui.available_width());
                ui.add_space(14.0);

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

                ui.with_layout(Layout::bottom_up(Align::LEFT), |ui| {
                    ui.label(RichText::new("Not affiliated with TikTok or Instagram.").size(11.0).color(MUTED));
                });
            });
    }

    egui::CentralPanel::default()
        .frame(Frame::new().fill(BG))
        .show(ctx, |ui| {
            ScrollArea::vertical()
                .id_salt(("settings_tab_scroll", state.settings_tab as u8))
                .auto_shrink([false, false])
                .show(ui, |ui| {
                page_container(ui, 700.0, |ui| {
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
    let s = snap.settings;
    section_heading(ui, "STARTUP");
    card(ui, |ui| {
        segmented_row(ui, "Open on start", None, &s.start_platform, &[("tiktok", "TikTok"), ("instagram", "Instagram")], |v| {
            cmds.push(UiCmd::SetSetting(json!({ "startPlatform": v })));
        });
        card_sep(ui);
        segmented_row(ui, "TikTok starts on", None, &s.start_page.tiktok, &[("home", "For you"), ("following", "Following")], |v| {
            cmds.push(UiCmd::SetSetting(json!({ "startPage": { "tiktok": v } })));
        });
        card_sep(ui);
        segmented_row(
            ui,
            "Instagram starts on",
            Some("Following shows chronological posts (overridden when DMs-only mode is on)"),
            &s.start_page.instagram,
            &[("home", "Home"), ("following", "Following")],
            |v| {
                cmds.push(UiCmd::SetSetting(json!({ "startPage": { "instagram": v } })));
            },
        );
    });

    section_heading(ui, "PLAYBACK & AUDIO");
    card(ui, |ui| {
        toggle_row(ui, "Pause videos when switching tabs", None, s.pause_on_switch, |b| {
            cmds.push(UiCmd::SetSetting(json!({ "pauseOnSwitch": b })));
        });
        card_sep(ui);
        toggle_row(
            ui,
            "Auto next",
            Some("Advance to the next post automatically when a video or reel finishes"),
            s.filters.auto_advance,
            |b| cmds.push(UiCmd::SetSetting(json!({ "filters": { "autoAdvance": b } }))),
        );
        card_sep(ui);
        toggle_row(
            ui,
            "Pause when window loses focus",
            Some("Keeps playing if Picture in Picture is open"),
            s.pause_on_blur,
            |b| cmds.push(UiCmd::SetSetting(json!({ "pauseOnBlur": b }))),
        );
        card_sep(ui);
        toggle_row(
            ui,
            "Mute when window loses focus",
            Some("Auto-unmutes when refocused; keeps sound in PiP"),
            s.mute_on_blur,
            |b| cmds.push(UiCmd::SetSetting(json!({ "muteOnBlur": b }))),
        );
        card_sep(ui);
        number_row_range(
            ui,
            "Volume cap",
            Some("Prevents sites from blasting audio at 100%"),
            s.filters.volume_cap,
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
            s.filters.lock_pip_size,
            |b| cmds.push(UiCmd::SetSetting(json!({ "filters": { "lockPipSize": b } }))),
        );
        card_sep(ui);
        toggle_row(
            ui,
            "Global PiP hotkeys",
            Some("Ctrl+Alt+←/→ skip, Ctrl+Alt+P play/pause, Ctrl+Alt+L like"),
            s.global_hotkeys,
            |b| cmds.push(UiCmd::SetSetting(json!({ "globalHotkeys": b }))),
        );
        card_sep(ui);
        toggle_row(
            ui,
            "Minimize to system tray",
            Some("Hide taskbar icon when minimized (pairs well with PiP)"),
            s.minimize_to_tray,
            |b| cmds.push(UiCmd::SetSetting(json!({ "minimizeToTray": b }))),
        );
        card_sep(ui);
        toggle_row(
            ui,
            "Clipboard link watcher",
            Some("Shows a one-click Download button in the dock when you copy a TikTok or Instagram link"),
            s.clipboard_watcher,
            |b| cmds.push(UiCmd::SetSetting(json!({ "clipboardWatcher": b }))),
        );
    });
}

fn draw_tab_filters(ui: &mut Ui, state: &mut UiState, snap: &UiSnapshot<'_>, cmds: &mut Vec<UiCmd>) {
    let s = snap.settings;
    let f = &s.filters;

    section_heading(ui, "AD & TRACKER BLOCKING");
    card(ui, |ui| {
        toggle_row(
            ui,
            "Block ads and trackers",
            Some("Cancels ad networks, Meta/TikTok pixels, and analytics at the WebView2 layer"),
            s.block_trackers,
            |b| cmds.push(UiCmd::SetSetting(json!({ "blockTrackers": b }))),
        );
        card_sep(ui);
        toggle_row(
            ui,
            "Hide sponsored posts",
            Some("Scrubs sponsored items from TikTok feed JSON and hides ad posts in DOM"),
            f.hide_sponsored,
            |b| cmds.push(UiCmd::SetSetting(json!({ "filters": { "hideSponsored": b } }))),
        );
    });

    section_heading(ui, "FOCUS & FEED DECLUTTER");
    card(ui, |ui| {
        toggle_row(
            ui,
            "Instagram DMs-only mode",
            Some("Keeps /direct/inbox/ accessible while blocking Home, Reels, and Explore feeds"),
            f.dms_only_instagram,
            |b| cmds.push(UiCmd::SetSetting(json!({ "filters": { "dmsOnlyInstagram": b } }))),
        );
        card_sep(ui);
        let rows: &[(&str, &str, Option<&str>, bool)] = &[
            ("hideSuggested", "Hide suggested posts", Some("Instagram"), f.hide_suggested),
            ("hideReelsTab", "Hide Reels tab", Some("Instagram"), f.hide_reels_tab),
            ("hideExplore", "Hide Explore", Some("Instagram"), f.hide_explore),
            ("hideLive", "Hide LIVE", Some("TikTok"), f.hide_live),
            ("hideShop", "Hide Shop", Some("TikTok"), f.hide_shop),
            ("hideCounts", "Hide engagement counts", Some("Likes, views, comments, and followers"), f.hide_counts),
            ("grayscale", "Grayscale mode", Some("Desaturate feeds to reduce visual pull"), f.grayscale),
        ];
        for (i, &(key, title, sub, cur)) in rows.iter().enumerate() {
            if i > 0 {
                card_sep(ui);
            }
            toggle_row(ui, title, sub, cur, |b| {
                cmds.push(UiCmd::SetSetting(json!({ "filters": { key: b } })));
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
    let s = snap.settings;
    let limit_minutes = s.daily_limit_minutes;

    section_heading(ui, "TODAY & LAST 7 DAYS");
    card(ui, |ui| {
        let (tt_u, ig_u) = snap.usage_today;
        let total = tt_u + ig_u;
        let lim_s = limit_minutes * 60;
        let over = lim_s > 0 && total >= lim_s;
        let tt_lim = s.tiktok_limit_minutes;
        let ig_lim = s.instagram_limit_minutes;
        let tt_over = tt_lim > 0 && tt_u >= tt_lim * 60;
        let ig_over = ig_lim > 0 && ig_u >= ig_lim * 60;
        let tt_col = if tt_over {
            DANGER
        } else if tt_lim > 0 && tt_u >= (tt_lim * 60 * 4) / 5 {
            WARN
        } else {
            TEXT_SUB
        };
        let ig_col = if ig_over {
            DANGER
        } else if ig_lim > 0 && ig_u >= (ig_lim * 60 * 4) / 5 {
            WARN
        } else {
            TEXT_SUB
        };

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
                let tt_txt = if tt_lim > 0 { format!("{}/{}m", fmt_dur(tt_u), tt_lim) } else { fmt_dur(tt_u) };
                ui.label(mono(tt_txt, 15.0, tt_col));
            });
            ui.add_space(20.0);
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(Vec2::new(7.0, 7.0), Sense::hover());
                    ui.painter().circle_filled(r.center(), 3.2, INSTAGRAM);
                    ui.label(RichText::new("Instagram").size(11.5).color(MUTED));
                });
                let ig_txt = if ig_lim > 0 { format!("{}/{}m", fmt_dur(ig_u), ig_lim) } else { fmt_dur(ig_u) };
                ui.label(mono(ig_txt, 15.0, ig_col));
            });
            if limit_minutes > 0 {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let pct = ((total as f32 / lim_s.max(1) as f32) * 100.0).min(999.0);
                    ui.label(mono(
                        format!("{pct:.0}% of {limit_minutes}m"),
                        12.0,
                        if over { DANGER } else if pct >= 80.0 { WARN } else { ACCENT },
                    ));
                });
            }
        });

        if limit_minutes > 0 {
            ui.add_space(10.0);
            let frac = (total as f32 / lim_s.max(1) as f32).clamp(0.0, 1.0);
            let bar_col = if over { DANGER } else if frac >= 0.8 { WARN } else { ACCENT };
            progress_bar(ui, frac, bar_col);
        } else if tt_lim > 0 || ig_lim > 0 {
            ui.add_space(10.0);
            if tt_lim > 0 {
                let frac = (tt_u as f32 / (tt_lim * 60).max(1) as f32).clamp(0.0, 1.0);
                let col = if tt_over { DANGER } else if frac >= 0.8 { WARN } else { TIKTOK };
                progress_bar(ui, frac, col);
            }
            if ig_lim > 0 {
                if tt_lim > 0 {
                    ui.add_space(5.0);
                }
                let frac = (ig_u as f32 / (ig_lim * 60).max(1) as f32).clamp(0.0, 1.0);
                let col = if ig_over { DANGER } else if frac >= 0.8 { WARN } else { INSTAGRAM };
                progress_bar(ui, frac, col);
            }
        }

        card_sep(ui);
        draw_usage_chart(ui, snap.usage, snap.usage_today, limit_minutes);
    });

    section_heading(ui, "LIMITS & QUIET HOURS");
    card(ui, |ui| {
        number_row(
            ui,
            "Combined daily limit",
            Some("Total foreground time across both sites. 0 = off."),
            s.daily_limit_minutes,
            "min",
            |v| cmds.push(UiCmd::SetSetting(json!({ "dailyLimitMinutes": v }))),
        );
        card_sep(ui);
        number_row(
            ui,
            "TikTok daily limit",
            Some("Optional separate budget for TikTok only. 0 = off."),
            s.tiktok_limit_minutes,
            "min",
            |v| cmds.push(UiCmd::SetSetting(json!({ "tiktokLimitMinutes": v }))),
        );
        card_sep(ui);
        number_row(
            ui,
            "Instagram daily limit",
            Some("Optional separate budget for Instagram only. 0 = off."),
            s.instagram_limit_minutes,
            "min",
            |v| cmds.push(UiCmd::SetSetting(json!({ "instagramLimitMinutes": v }))),
        );
        card_sep(ui);
        ui.horizontal(|ui| {
            let valid_hhmm = |val: &str| {
                let t = val.trim();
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
    section_heading(ui, "DESTINATION & FORMAT");
    card(ui, |ui| {
        action_row(ui, "Save to", Some(snap.download_dir), "Change…", false, || {
            cmds.push(UiCmd::ChooseDownloadDir);
        });
        card_sep(ui);
        segmented_row(
            ui,
            "Default quality",
            Some("Applies to Ctrl+D, clipboard downloads, and the Downloads bar"),
            snap.settings.download_quality.as_str(),
            &[("best", "Best"), ("1080p", "1080p"), ("720p", "720p"), ("mp3", "MP3")],
            |v| cmds.push(UiCmd::SetSetting(json!({ "downloadQuality": v }))),
        );
    });

    section_heading(ui, "ENGINES");
    card(ui, |ui| {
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
        card_sep(ui);
        ui.horizontal(|ui| {
            let ff_sub = match &state.ffmpeg_status {
                Some(path) => format!("Ready · {path}"),
                None => "Not found on PATH — install ffmpeg for MP3 conversion & high-res muxing".into(),
            };
            setting_label(ui, "ffmpeg", Some(&ff_sub));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let (txt, col) = if state.ffmpeg_status.is_some() { ("Ready", SUCCESS) } else { ("Optional", WARN) };
                Frame::new()
                    .fill(PANEL2)
                    .stroke(Stroke::new(1.0_f32, col.gamma_multiply(0.45)))
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(Margin::symmetric(8, 3))
                    .show(ui, |ui| {
                        ui.label(mono(txt, 11.0, col));
                    });
            });
        });
    });
}

fn draw_tab_system(ui: &mut Ui, state: &mut UiState, snap: &UiSnapshot<'_>, cmds: &mut Vec<UiCmd>) {
    let s = snap.settings;
    section_heading(ui, "MEMORY & POWER");
    card(ui, |ui| {
        toggle_row(
            ui,
            "Sleep background tab",
            Some("Suspends the inactive site after 1.5s so CPU drops to 0%"),
            s.sleep_hidden,
            |b| cmds.push(UiCmd::SetSetting(json!({ "sleepHidden": b }))),
        );
        card_sep(ui);
        number_row(
            ui,
            "Close background tab after",
            Some("Unloads the inactive site when away. 0 = never."),
            s.close_hidden_after,
            "min",
            |v| cmds.push(UiCmd::SetSetting(json!({ "closeHiddenAfter": v }))),
        );
        card_sep(ui);
        toggle_row(
            ui,
            "Unload immediately on switch",
            Some("Lowest RAM footprint; reloads when you switch back"),
            s.unload_hidden,
            |b| cmds.push(UiCmd::SetSetting(json!({ "unloadHidden": b }))),
        );
        card_sep(ui);
        toggle_row(
            ui,
            "Low memory mode",
            Some("Smaller Chromium caches (applies on next launch)"),
            s.low_memory,
            |b| cmds.push(UiCmd::SetSetting(json!({ "lowMemory": b }))),
        );
        card_sep(ui);
        toggle_row(
            ui,
            "RAM Saver mode (WebView2)",
            Some("Blocks web fonts & off-screen preloads live; caps JS heap (256 MB) & renderer count on next launch"),
            s.ram_saver,
            |b| cmds.push(UiCmd::SetSetting(json!({ "ramSaver": b }))),
        );
        card_sep(ui);
        toggle_row(
            ui,
            "Battery saver",
            Some("Tightens idle tab unload to 2 minutes on laptop battery"),
            s.battery_saver,
            |b| cmds.push(UiCmd::SetSetting(json!({ "batterySaver": b }))),
        );
        card_sep(ui);
        toggle_row(
            ui,
            "Disable GPU acceleration",
            Some("Software fallback for older GPUs or driver flicker (next launch)"),
            s.disable_gpu,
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
    section_heading(ui, "PROFILES");
    card(ui, |ui| {
        for (i, prof) in snap.profiles.iter().enumerate() {
            if i > 0 {
                card_sep(ui);
            }
            let is_cur = prof == snap.profile;
            ui.horizontal(|ui| {
                let sub = if is_cur { "Currently open" } else { "Separate cookies, settings, and screen time" };
                setting_label(ui, prof, Some(sub));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if is_cur {
                        Frame::new()
                            .fill(ACCENT_BG)
                            .stroke(Stroke::new(1.0_f32, ACCENT.gamma_multiply(0.45)))
                            .corner_radius(CornerRadius::same(6))
                            .inner_margin(Margin::symmetric(8, 3))
                            .show(ui, |ui| {
                                ui.label(mono("Active", 11.0, ACCENT));
                            });
                    } else if small_ghost_btn(ui, "Launch").clicked() {
                        cmds.push(UiCmd::LaunchProfile(prof.clone()));
                    }
                });
            });
        }
        card_sep(ui);
        ui.horizontal(|ui| {
            setting_label(ui, "New profile", Some("Launch an isolated window with its own accounts"));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let clean = sanitize_profile_name(&state.new_profile_buf);
                let can_create = !clean.is_empty() && clean != snap.profile;
                if ui.add_enabled(can_create, egui::Button::new(sb(" Create & launch ", 11.5, ACCENT))
                    .fill(ACCENT_BG)
                    .stroke(Stroke::new(1.0_f32, ACCENT.gamma_multiply(0.45)))
                    .corner_radius(CornerRadius::same(7))
                    .min_size(Vec2::new(0.0, 26.0))).clicked()
                {
                    cmds.push(UiCmd::LaunchProfile(clean));
                    state.new_profile_buf.clear();
                }
                let resp = styled_input(ui, &mut state.new_profile_buf, "e.g. work", 120.0, true);
                if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    let c = sanitize_profile_name(&state.new_profile_buf);
                    if !c.is_empty() && c != snap.profile {
                        cmds.push(UiCmd::LaunchProfile(c));
                        state.new_profile_buf.clear();
                    }
                }
            });
        });
    });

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
            snap.settings.check_updates,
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
            ("Ctrl+Shift+D", "Download clipboard link"),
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

struct BoolToggleDesc {
    title: &'static str,
    cat: &'static str,
    key: &'static str,
    in_filters: bool,
    get: fn(&Settings) -> bool,
}

const BOOL_TOGGLES: &[BoolToggleDesc] = &[
    BoolToggleDesc { title: "Pause videos when switching tabs", cat: "General", key: "pauseOnSwitch", in_filters: false, get: |s| s.pause_on_switch },
    BoolToggleDesc { title: "Auto next video or reel", cat: "General", key: "autoAdvance", in_filters: true, get: |s| s.filters.auto_advance },
    BoolToggleDesc { title: "Pause when window loses focus", cat: "General", key: "pauseOnBlur", in_filters: false, get: |s| s.pause_on_blur },
    BoolToggleDesc { title: "Mute when window loses focus", cat: "General", key: "muteOnBlur", in_filters: false, get: |s| s.mute_on_blur },
    BoolToggleDesc { title: "Lock PiP window size", cat: "General", key: "lockPipSize", in_filters: true, get: |s| s.filters.lock_pip_size },
    BoolToggleDesc { title: "Global PiP hotkeys", cat: "General", key: "globalHotkeys", in_filters: false, get: |s| s.global_hotkeys },
    BoolToggleDesc { title: "Minimize to system tray", cat: "General", key: "minimizeToTray", in_filters: false, get: |s| s.minimize_to_tray },
    BoolToggleDesc { title: "Clipboard link watcher", cat: "General", key: "clipboardWatcher", in_filters: false, get: |s| s.clipboard_watcher },
    BoolToggleDesc { title: "Block ads and trackers", cat: "Filters", key: "blockTrackers", in_filters: false, get: |s| s.block_trackers },
    BoolToggleDesc { title: "Hide sponsored posts", cat: "Filters", key: "hideSponsored", in_filters: true, get: |s| s.filters.hide_sponsored },
    BoolToggleDesc { title: "Instagram DMs-only mode", cat: "Filters", key: "dmsOnlyInstagram", in_filters: true, get: |s| s.filters.dms_only_instagram },
    BoolToggleDesc { title: "Hide suggested posts (Instagram)", cat: "Filters", key: "hideSuggested", in_filters: true, get: |s| s.filters.hide_suggested },
    BoolToggleDesc { title: "Hide Reels tab (Instagram)", cat: "Filters", key: "hideReelsTab", in_filters: true, get: |s| s.filters.hide_reels_tab },
    BoolToggleDesc { title: "Hide Explore (Instagram)", cat: "Filters", key: "hideExplore", in_filters: true, get: |s| s.filters.hide_explore },
    BoolToggleDesc { title: "Hide LIVE (TikTok)", cat: "Filters", key: "hideLive", in_filters: true, get: |s| s.filters.hide_live },
    BoolToggleDesc { title: "Hide Shop (TikTok)", cat: "Filters", key: "hideShop", in_filters: true, get: |s| s.filters.hide_shop },
    BoolToggleDesc { title: "Hide engagement counts", cat: "Filters", key: "hideCounts", in_filters: true, get: |s| s.filters.hide_counts },
    BoolToggleDesc { title: "Grayscale mode", cat: "Filters", key: "grayscale", in_filters: true, get: |s| s.filters.grayscale },
    BoolToggleDesc { title: "Sleep background tab", cat: "System", key: "sleepHidden", in_filters: false, get: |s| s.sleep_hidden },
    BoolToggleDesc { title: "Unload immediately on switch", cat: "System", key: "unloadHidden", in_filters: false, get: |s| s.unload_hidden },
    BoolToggleDesc { title: "Low memory mode", cat: "System", key: "lowMemory", in_filters: false, get: |s| s.low_memory },
    BoolToggleDesc { title: "RAM Saver mode (WebView2)", cat: "System", key: "ramSaver", in_filters: false, get: |s| s.ram_saver },
    BoolToggleDesc { title: "Battery saver", cat: "System", key: "batterySaver", in_filters: false, get: |s| s.battery_saver },
    BoolToggleDesc { title: "Disable GPU acceleration", cat: "System", key: "disableGpu", in_filters: false, get: |s| s.disable_gpu },
    BoolToggleDesc { title: "Check updates automatically", cat: "Updates", key: "checkUpdates", in_filters: false, get: |s| s.check_updates },
];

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

    let matched_toggles: Vec<&BoolToggleDesc> = BOOL_TOGGLES
        .iter()
        .filter(|d| matches(d.title) || matches(d.cat) || matches(d.key))
        .collect();

    if !matched_toggles.is_empty() {
        card(ui, |ui| {
            for (i, d) in matched_toggles.iter().enumerate() {
                if i > 0 {
                    card_sep(ui);
                }
                let cur = (d.get)(snap.settings);
                toggle_row(ui, d.title, Some(d.cat), cur, |b| {
                    if d.in_filters {
                        cmds.push(UiCmd::SetSetting(json!({ "filters": { d.key: b } })));
                    } else {
                        cmds.push(UiCmd::SetSetting(json!({ d.key: b })));
                    }
                });
                hits += 1;
            }
        });
        ui.add_space(10.0);
    }

    let jump_matches: Vec<SettingsTab> = SettingsTab::ALL
        .into_iter()
        .filter(|t| matches(t.label()) || matches(t.subtitle()))
        .collect();
    if !jump_matches.is_empty() {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Jump to section:").size(12.0).color(MUTED));
            for tab in jump_matches {
                if small_accent_btn(ui, tab.label()).clicked() {
                    state.settings_tab = tab;
                    state.settings_query.clear();
                    ui.ctx().request_repaint();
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
                ui.label(RichText::new("Try searching for pip, dm, sponsored, volume, memory, profile, or quiet.").size(12.0).color(MUTED));
            });
            ui.add_space(18.0);
        });
    }
}
