//! Downloads queue, quality selector (Best / 1080p / 720p / MP3), engine status,
//! and Recently Watched history.

use egui::{
    Align, Color32, CornerRadius, Frame, Layout, Margin, RichText, ScrollArea, Sense, Stroke,
    StrokeKind, Ui, Vec2,
};
use serde_json::json;

use crate::downloads::Item;
use crate::store::DownloadQuality;

use super::widgets::{
    card, card_sep_tight, ghost_btn, page_container, paint_icon, platform_badge, primary_btn,
    progress_bar, segmented_pill, small_accent_btn, small_ghost_btn, styled_input, Icon,
};
use super::{
    mono, sb, DlFilter, UiCmd, UiSnapshot, UiState, ACCENT, ACCENT_BG, BG, DANGER, LINE,
    LINE_STRONG, MUTED, PANEL, PANEL2, SUCCESS, TEXT, TEXT_SUB, WARN,
};

pub(crate) fn draw_downloads(
    ctx: &egui::Context,
    state: &mut UiState,
    snap: &UiSnapshot<'_>,
    cmds: &mut Vec<UiCmd>,
) {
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
                        let cur_quality = snap.settings.download_quality;
                        ui.horizontal(|ui| {
                            let w = (ui.available_width() - 322.0).max(160.0);
                            let resp = styled_input(ui, &mut state.dl_input, "Paste a TikTok or Instagram link…", w, false);
                            ui.add_space(4.0);
                            let mut picked_q: Option<DownloadQuality> = None;
                            segmented_pill(
                                ui,
                                cur_quality.as_str(),
                                &[("best", "Best"), ("1080p", "1080p"), ("720p", "720p"), ("mp3", "MP3")],
                                |v| picked_q = Some(DownloadQuality::from_str(v)),
                            );
                            if let Some(q) = picked_q {
                                cmds.push(UiCmd::SetSetting(json!({ "downloadQuality": q.as_str() })));
                                ui.ctx().request_repaint();
                            }
                            ui.add_space(4.0);
                            let submit = primary_btn(ui, "Download").clicked()
                                || (resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
                            if submit && !state.dl_input.trim().is_empty() {
                                cmds.push(UiCmd::DownloadUrl(state.dl_input.trim().to_string(), cur_quality));
                                state.dl_input.clear();
                            }
                        });

                        // yt-dlp / ffmpeg status strip
                        let missing_ffmpeg_for_mp3 = cur_quality.is_audio_only() && state.ffmpeg_status.is_none();
                        if state.ytdlp_status.is_none() || state.ytdlp_busy || missing_ffmpeg_for_mp3 {
                            ui.add_space(10.0);
                            card_sep_tight(ui);
                            ui.add_space(8.0);
                            ui.horizontal(|ui| {
                                let (r, _) = ui.allocate_exact_size(Vec2::new(8.0, 8.0), Sense::hover());
                                ui.painter().circle_filled(r.center(), 3.5, if state.ytdlp_busy { ACCENT } else { WARN });
                                let msg = if state.ytdlp_busy {
                                    format!("Downloading yt-dlp ({:.0}%)…", state.ytdlp_progress * 100.0)
                                } else if state.ytdlp_status.is_none() {
                                    "yt-dlp is needed for videos and MP3s (photos download directly).".into()
                                } else {
                                    "ffmpeg was not found on PATH — required for MP3 conversion.".into()
                                };
                                ui.label(RichText::new(msg).size(12.0).color(TEXT_SUB));
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if state.ytdlp_status.is_none()
                                        && !state.ytdlp_busy
                                        && small_accent_btn(ui, "Install yt-dlp").clicked()
                                    {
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
                                    RichText::new("Press Ctrl+D while watching any post, Ctrl+Shift+D for a copied link, or paste a link above.")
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
