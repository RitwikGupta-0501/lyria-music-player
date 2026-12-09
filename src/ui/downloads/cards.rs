use egui::{
    pos2, vec2, Align2, Color32, CornerRadius, FontId, Rect, Response, RichText, Sense,
    Stroke, Ui,
};
use lyria_core::db::queries::DownloadItemRecord;
use lyria_core::AppState;

use super::icons::DownloadsIcons;
use super::state::DownloadsViewState;
use crate::ui::theme::{
    ECHO_BORDER, ECHO_BORDER_MEDIUM, ECHO_PRIMARY, ECHO_TEXT_1, ECHO_TEXT_2,
    ECHO_TEXT_3,
};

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
                    .color(ECHO_TEXT_1),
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
                        .color(ECHO_TEXT_2),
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
    let card_height = 118.0;

    let (rect, resp) = ui.allocate_exact_size(vec2(width, card_height), Sense::hover());
    let mut chosen_action = None;

    if ui.is_rect_visible(rect) {
        let is_hover = resp.hovered();

        // Background & Specular Border
        let bg_color = if is_paused {
            Color32::from_rgba_unmultiplied(16, 16, 20, 160)
        } else {
            Color32::from_rgba_unmultiplied(20, 20, 26, 220)
        };

        let stroke_color = if is_hover {
            ECHO_BORDER_MEDIUM
        } else {
            ECHO_BORDER
        };

        ui.painter().rect(rect, CornerRadius::same(12), bg_color, Stroke::new(1.0_f32, stroke_color), egui::StrokeKind::Inside);

        let inner_rect = rect.shrink(16.0);

        // 1. Top row: Track Title & Artist on left, Control buttons on right
        let title_font = FontId::proportional(14.5);
        let artist_font = FontId::proportional(12.5);

        let artist_text = if let Some(alb) = &item.album {
            format!("{} • {}", item.artist, alb)
        } else {
            item.artist.clone()
        };

        let title_color = if is_paused { ECHO_TEXT_2 } else { ECHO_TEXT_1 };
        let title_galley = ui.painter().layout_no_wrap(item.track_title.clone(), title_font, title_color);
        let artist_galley = ui.painter().layout_no_wrap(artist_text, artist_font, ECHO_TEXT_2);

        // Controls: 30x30 square buttons
        let btn_size = 28.0;
        let btn_gap = 6.0;
        let controls_w = btn_size * 2.0 + btn_gap;

        let max_meta_w = inner_rect.width() - controls_w - 12.0;

        // Clip and paint title
        let title_rect = Rect::from_min_size(inner_rect.min, vec2(max_meta_w, title_galley.size().y));
        let title_clip_rect = title_rect.intersect(ui.clip_rect());
        let title_painter = ui.painter().with_clip_rect(title_clip_rect);
        title_painter.galley(title_rect.min, title_galley, title_color);

        // Subtitle (Artist • Album)
        let artist_rect = Rect::from_min_size(
            pos2(inner_rect.min.x, inner_rect.min.y + 20.0),
            vec2(max_meta_w, artist_galley.size().y),
        );
        let artist_clip_rect = artist_rect.intersect(ui.clip_rect());
        let artist_painter = ui.painter().with_clip_rect(artist_clip_rect);
        artist_painter.galley(artist_rect.min, artist_galley, ECHO_TEXT_2);

        // Buttons rects
        let cancel_rect = Rect::from_min_size(
            pos2(inner_rect.max.x - btn_size, inner_rect.min.y),
            vec2(btn_size, btn_size),
        );
        let pause_rect = Rect::from_min_size(
            pos2(cancel_rect.min.x - btn_gap - btn_size, inner_rect.min.y),
            vec2(btn_size, btn_size),
        );

        // Render Play/Pause toggle
        let (pause_icon, is_resume) = if is_paused {
            (icons.play_fill, true)
        } else {
            (icons.pause_fill, false)
        };

        if render_micro_btn(ui, pause_rect, pause_icon, is_resume).clicked() {
            if is_resume {
                chosen_action = Some(CardAction::Resume(job_id.to_string()));
            } else {
                chosen_action = Some(CardAction::Pause(job_id.to_string()));
            }
        }

        // Render Cancel button
        if render_cancel_btn(ui, cancel_rect, icons.x_bold).clicked() {
            chosen_action = Some(CardAction::Cancel(job_id.to_string()));
        }

        // 2. Middle: Progress Bar (5px height, rounded pill)
        let bar_y = inner_rect.min.y + 54.0;
        let bar_h = 5.0;
        let track_rect = Rect::from_min_size(pos2(inner_rect.min.x, bar_y), vec2(inner_rect.width(), bar_h));

        // Track fill
        ui.painter().rect_filled(
            track_rect,
            CornerRadius::same(255),
            Color32::from_rgba_unmultiplied(255, 255, 255, 15),
        );

        // Animated progress fill with metallic amber
        let fill_w = (track_rect.width() * (animated_pct / 100.0)).clamp(0.0, track_rect.width());
        if fill_w > 0.0 {
            let fill_rect = Rect::from_min_size(track_rect.min, vec2(fill_w, bar_h));
            let fill_color = if is_paused {
                Color32::from_rgb(160, 120, 80)
            } else {
                ECHO_PRIMARY
            };
            ui.painter().rect_filled(fill_rect, CornerRadius::same(255), fill_color);
        }

        // 3. Telemetry Footer
        let footer_y = bar_y + 14.0;

        // Left Telemetry: Percent + Bytes
        let pct_str = format!("{}%", animated_pct.round() as u32);
        let pct_galley = ui.painter().layout_no_wrap(pct_str, FontId::proportional(12.5), ECHO_PRIMARY);

        let dl_bytes = live.map(|p| p.downloaded_bytes).unwrap_or(item.downloaded_bytes);
        let tot_bytes = live.map(|p| p.total_bytes).unwrap_or(item.total_bytes);

        let bytes_str = if tot_bytes > 0 {
            format!("{} / {}", format_bytes(dl_bytes), format_bytes(tot_bytes))
        } else {
            String::new()
        };

        let bytes_galley = ui.painter().layout_no_wrap(bytes_str, FontId::proportional(11.5), ECHO_TEXT_3);

        ui.painter().galley(pos2(inner_rect.min.x, footer_y), pct_galley, ECHO_PRIMARY);
        ui.painter().galley(pos2(inner_rect.min.x + 36.0, footer_y + 1.0), bytes_galley, ECHO_TEXT_3);

        // Right Telemetry: Status tag or Speed
        if is_paused {
            let paused_text = "PAUSED";
            let p_font = FontId::proportional(10.0);
            let p_galley = ui.painter().layout_no_wrap(paused_text.to_string(), p_font, ECHO_PRIMARY);
            let badge_w = p_galley.size().x + 8.0;
            let badge_h = p_galley.size().y + 4.0;
            let badge_rect = Rect::from_min_size(
                pos2(inner_rect.max.x - badge_w, footer_y - 1.0),
                vec2(badge_w, badge_h),
            );
            ui.painter().rect_filled(
                badge_rect,
                CornerRadius::same(4),
                Color32::from_rgba_unmultiplied(226, 169, 115, 35),
            );
            ui.painter().galley(
                pos2(badge_rect.center().x - p_galley.size().x * 0.5, badge_rect.center().y - p_galley.size().y * 0.5),
                p_galley,
                ECHO_PRIMARY,
            );
        } else if let Some(live_prog) = live {
            if live_prog.speed_bytes_per_sec > 0 {
                let speed_str = format_speed(live_prog.speed_bytes_per_sec);
                let s_galley = ui.painter().layout_no_wrap(speed_str, FontId::proportional(11.5), ECHO_TEXT_2);
                ui.painter().galley(pos2(inner_rect.max.x - s_galley.size().x, footer_y), s_galley, ECHO_TEXT_2);
            } else {
                let conn_str = "Connecting...";
                let c_galley = ui.painter().layout_no_wrap(conn_str.to_string(), FontId::proportional(11.0), ECHO_TEXT_3);
                ui.painter().galley(pos2(inner_rect.max.x - c_galley.size().x, footer_y), c_galley, ECHO_TEXT_3);
            }
        } else {
            let conn_str = "Connecting...";
            let c_galley = ui.painter().layout_no_wrap(conn_str.to_string(), FontId::proportional(11.0), ECHO_TEXT_3);
            ui.painter().galley(pos2(inner_rect.max.x - c_galley.size().x, footer_y), c_galley, ECHO_TEXT_3);
        }
    }

    chosen_action
}

fn render_micro_btn(ui: &mut Ui, rect: Rect, icon: &str, _is_resume: bool) -> Response {
    let (allocated_rect, resp) = ui.allocate_exact_size(rect.size(), Sense::click());
    if ui.is_rect_visible(allocated_rect) {
        let is_hover = resp.hovered();
        let bg = if is_hover {
            Color32::from_rgba_unmultiplied(255, 255, 255, 26)
        } else {
            Color32::from_rgba_unmultiplied(255, 255, 255, 12)
        };
        let stroke = if is_hover {
            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(226, 169, 115, 80))
        } else {
            Stroke::new(1.0_f32, ECHO_BORDER)
        };

        ui.painter().rect(allocated_rect, CornerRadius::same(6), bg, stroke, egui::StrokeKind::Inside);

        let icon_sz = 13.0;
        let tint = if is_hover { ECHO_PRIMARY } else { ECHO_TEXT_2 };
        ui.painter().text(
            allocated_rect.center(),
            Align2::CENTER_CENTER,
            icon,
            FontId::proportional(icon_sz),
            tint,
        );
    }
    resp
}

fn render_cancel_btn(ui: &mut Ui, rect: Rect, icon: &str) -> Response {
    let (allocated_rect, resp) = ui.allocate_exact_size(rect.size(), Sense::click());
    if ui.is_rect_visible(allocated_rect) {
        let is_hover = resp.hovered();
        let bg = if is_hover {
            Color32::from_rgba_unmultiplied(248, 113, 113, 30)
        } else {
            Color32::from_rgba_unmultiplied(255, 255, 255, 12)
        };
        let stroke = if is_hover {
            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(248, 113, 113, 80))
        } else {
            Stroke::new(1.0_f32, ECHO_BORDER)
        };

        ui.painter().rect(allocated_rect, CornerRadius::same(6), bg, stroke, egui::StrokeKind::Inside);

        let icon_sz = 13.0;
        let tint = if is_hover { Color32::from_rgb(248, 113, 113) } else { ECHO_TEXT_2 };
        ui.painter().text(
            allocated_rect.center(),
            Align2::CENTER_CENTER,
            icon,
            FontId::proportional(icon_sz),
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
