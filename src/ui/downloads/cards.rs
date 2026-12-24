use egui::{
    vec2, Align, Align2, Color32, CornerRadius, FontId, Layout, Rect, Response, RichText, Sense,
    Stroke, Ui,
};
use lyria_core::db::queries::DownloadItemRecord;
use lyria_core::AppState;

use super::icons::DownloadsIcons;
use super::state::DownloadsViewState;


struct ActiveCardModel {
    job_id: String,
    item: DownloadItemRecord,
    live: Option<lyria_core::download::manager::DownloadProgressPayload>,
    animated_pct: f32,
}

pub fn render_active_section(
    ui: &mut Ui,
    state: &AppState,
    view_state: &mut DownloadsViewState,
    icons: &DownloadsIcons,
) {
    let card_models: Vec<ActiveCardModel> = view_state
        .active_items()
        .into_iter()
        .map(|(job, item)| {
            let live = view_state.progress_map.get(&item.id).cloned();
            let animated_pct = view_state.get_animated_percent(&item.id, view_state.calculate_percent(item));
            ActiveCardModel {
                job_id: job.id.clone(),
                item: item.clone(),
                live,
                animated_pct,
            }
        })
        .collect();

    if card_models.is_empty() {
        return;
    }

    let active_count = card_models.len();
    let mut actions: Vec<CardAction> = Vec::new();

    ui.vertical(|ui| {
        // Section Header: "Transfers in Progress" + Count Pill
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 0.0);
            ui.label(
                RichText::new("Transfers in Progress")
                    .size(19.0)
                    .strong()
                    .color(crate::ui::theme::palette().text_1),
            );

            let count_badge = egui::Frame::NONE
                .fill(Color32::from_rgba_unmultiplied(255, 255, 255, 15))
                .corner_radius(CornerRadius::same(255))
                .inner_margin(egui::Margin::symmetric(8, 2));

            count_badge.show(ui, |ui| {
                ui.label(
                    RichText::new(active_count.to_string())
                        .size(11.5)
                        .strong()
                        .color(crate::ui::theme::palette().text_2),
                );
            });
        });

        ui.add_space(14.0);

        // Responsive grid computation: auto-fill min 360px
        let avail_w = ui.available_width().max(360.0);
        let gap = 16.0;
        let cols = ((avail_w + gap) / (360.0 + gap)).floor().max(1.0) as usize;
        let col_w = (avail_w - gap * (cols as f32 - 1.0)) / cols as f32;

        // Render rows of cards
        for chunk in card_models.chunks(cols) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing = vec2(gap, 0.0);

                for model in chunk {
                    if let Some(action) = render_active_card(ui, col_w, &model.job_id, &model.item, model.live.as_ref(), model.animated_pct, icons) {
                        actions.push(action);
                    }
                }
            });
            ui.add_space(gap);
        }
    });

    // Execute any user control actions (pause, resume, cancel)
    for action in actions {
        match action {
            CardAction::Pause(job_id) => view_state.pause_download(state, &job_id),
            CardAction::Resume(job_id) => view_state.resume_download(state, &job_id),
            CardAction::Cancel(job_id) => view_state.cancel_download(state, &job_id),
        }
    }
}

enum CardAction {
    Pause(String),
    Resume(String),
    Cancel(String),
}

fn render_active_card(
    ui: &mut Ui,
    width: f32,
    job_id: &str,
    item: &DownloadItemRecord,
    live: Option<&lyria_core::download::manager::DownloadProgressPayload>,
    animated_pct: f32,
    icons: &DownloadsIcons,
) -> Option<CardAction> {
    let is_paused = item.status == "paused";
    let mut chosen_action = None;

    let bg_color = if is_paused {
        Color32::from_rgba_unmultiplied(16, 16, 20, 160)
    } else {
        Color32::from_rgba_unmultiplied(20, 20, 26, 220)
    };

    let pad = 16.0_f32;
    let inner_w = (width - pad * 2.0).max(120.0);

    let frame = egui::Frame::NONE
        .fill(bg_color)
        .stroke(Stroke::new(1.0_f32, crate::ui::theme::palette().border))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(egui::Margin::same(pad as i8));

    let mut prepared = frame.begin(ui);
    {
        let ui = &mut prepared.content_ui;
        ui.set_width(inner_w);
        ui.spacing_mut().item_spacing = vec2(0.0, 0.0);

        // 1. Top row: Right-aligned controls first, left metadata fills remaining width
        ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 0.0);

            if render_cancel_btn(ui, icons.x_bold).clicked() {
                chosen_action = Some(CardAction::Cancel(job_id.to_string()));
            }

            let (pause_icon, is_resume) = if is_paused {
                (icons.play_fill, true)
            } else {
                (icons.pause_fill, false)
            };
            if render_micro_btn(ui, pause_icon).clicked() {
                chosen_action = Some(if is_resume {
                    CardAction::Resume(job_id.to_string())
                } else {
                    CardAction::Pause(job_id.to_string())
                });
            }

            ui.add_space(6.0);

            ui.with_layout(Layout::top_down(Align::LEFT), |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing = vec2(0.0, 2.0);

                let title_color = if is_paused { crate::ui::theme::palette().text_2 } else { crate::ui::theme::palette().text_1 };
                ui.add(
                    egui::Label::new(
                        RichText::new(&item.track_title)
                            .size(14.5)
                            .color(title_color),
                    )
                    .truncate(),
                );

                let artist_text = if let Some(alb) = &item.album {
                    format!("{} • {}", item.artist, alb)
                } else {
                    item.artist.clone()
                };
                ui.add(
                    egui::Label::new(RichText::new(artist_text).size(12.5).color(crate::ui::theme::palette().text_2))
                        .truncate(),
                );
            });
        });

        ui.add_space(16.0);

        // 2. Middle: Progress Bar (5px height, rounded pill)
        let bar_h = 5.0;
        let (track_rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), bar_h), Sense::hover());
        if ui.is_rect_visible(track_rect) {
            ui.painter().rect_filled(
                track_rect,
                CornerRadius::same(255),
                Color32::from_rgba_unmultiplied(255, 255, 255, 15),
            );

            let fill_w = (track_rect.width() * (animated_pct / 100.0)).clamp(0.0, track_rect.width());
            if fill_w > 0.0 {
                let fill_rect = Rect::from_min_size(track_rect.min, vec2(fill_w, bar_h));
                let fill_color = if is_paused {
                    Color32::from_rgb(160, 120, 80)
                } else {
                    crate::ui::theme::palette().primary
                };
                ui.painter().rect_filled(fill_rect, CornerRadius::same(255), fill_color);
            }
        }

        ui.add_space(12.0);

        // 3. Telemetry Footer: right status/speed, left percent + bytes
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if is_paused {
                egui::Frame::NONE
                    .fill(Color32::from_rgba_unmultiplied(crate::ui::theme::palette().primary.r(), crate::ui::theme::palette().primary.g(), crate::ui::theme::palette().primary.b(), 35))
                    .corner_radius(CornerRadius::same(4))
                    .inner_margin(egui::Margin::symmetric(4, 2))
                    .show(ui, |ui| {
                        ui.label(RichText::new("PAUSED").size(10.0).color(crate::ui::theme::palette().primary));
                    });
            } else if let Some(live_prog) = live.filter(|p| p.speed_bytes_per_sec > 0) {
                ui.label(
                    RichText::new(format_speed(live_prog.speed_bytes_per_sec))
                        .size(11.5)
                        .color(crate::ui::theme::palette().text_2),
                );
            } else {
                ui.label(RichText::new("Connecting...").size(11.0).color(crate::ui::theme::palette().text_3));
            }

            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.spacing_mut().item_spacing = vec2(8.0, 0.0);

                ui.label(
                    RichText::new(format!("{}%", animated_pct.round() as u32))
                        .size(12.5)
                        .color(crate::ui::theme::palette().primary),
                );

                let dl_bytes = live.map(|p| p.downloaded_bytes).unwrap_or(item.downloaded_bytes);
                let tot_bytes = live.map(|p| p.total_bytes).unwrap_or(item.total_bytes);
                if tot_bytes > 0 {
                    ui.label(
                        RichText::new(format!("{} / {}", format_bytes(dl_bytes), format_bytes(tot_bytes)))
                            .size(11.5)
                            .color(crate::ui::theme::palette().text_3),
                    );
                }
            });
        });
    }

    let frame_resp = prepared.end(ui);
    if frame_resp.hovered() {
        ui.painter().rect_stroke(
            frame_resp.rect,
            CornerRadius::same(12),
            Stroke::new(1.0_f32, crate::ui::theme::palette().border_medium),
            egui::StrokeKind::Inside,
        );
    }

    chosen_action
}

fn render_micro_btn(ui: &mut Ui, icon: &str) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let is_hover = resp.hovered();
        let bg = if is_hover {
            Color32::from_rgba_unmultiplied(255, 255, 255, 26)
        } else {
            Color32::from_rgba_unmultiplied(255, 255, 255, 12)
        };
        let stroke = if is_hover {
            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(crate::ui::theme::palette().primary.r(), crate::ui::theme::palette().primary.g(), crate::ui::theme::palette().primary.b(), 80))
        } else {
            Stroke::new(1.0_f32, crate::ui::theme::palette().border)
        };

        ui.painter().rect(rect, CornerRadius::same(6), bg, stroke, egui::StrokeKind::Inside);

        let tint = if is_hover { crate::ui::theme::palette().primary } else { crate::ui::theme::palette().text_2 };
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            icon,
            FontId::proportional(13.0),
            tint,
        );
    }
    resp
}

fn render_cancel_btn(ui: &mut Ui, icon: &str) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let is_hover = resp.hovered();
        let bg = if is_hover {
            Color32::from_rgba_unmultiplied(248, 113, 113, 30)
        } else {
            Color32::from_rgba_unmultiplied(255, 255, 255, 12)
        };
        let stroke = if is_hover {
            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(248, 113, 113, 80))
        } else {
            Stroke::new(1.0_f32, crate::ui::theme::palette().border)
        };

        ui.painter().rect(rect, CornerRadius::same(6), bg, stroke, egui::StrokeKind::Inside);

        let tint = if is_hover {
            Color32::from_rgb(248, 113, 113)
        } else {
            crate::ui::theme::palette().text_2
        };
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            icon,
            FontId::proportional(13.0),
            tint,
        );
    }
    resp
}

pub fn format_bytes(bytes: u64) -> String {
    if bytes == 0 {
        return "0 MB".to_string();
    }
    let mb = bytes as f64 / (1024.0 * 1024.0);
    if mb >= 1000.0 {
        format!("{:.2} GB", mb / 1024.0)
    } else {
        format!("{:.1} MB", mb)
    }
}

pub fn format_speed(bytes_per_sec: u64) -> String {
    if bytes_per_sec == 0 {
        return "0 KB/s".to_string();
    }
    let kb = bytes_per_sec as f64 / 1024.0;
    if kb >= 1024.0 {
        format!("{:.1} MB/s", kb / 1024.0)
    } else {
        format!("{} KB/s", kb.round() as u64)
    }
}
