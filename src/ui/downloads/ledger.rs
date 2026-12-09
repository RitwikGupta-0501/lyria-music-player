use std::sync::atomic::Ordering;

use egui::{
    pos2, vec2, Align2, Color32, CornerRadius, FontId, Rect, RichText, Sense,
    Stroke, Ui,
};
use lyria_core::audio::AudioCommand;
use lyria_core::db::queries::DownloadItemRecord;
use lyria_core::queue::{QueueTrack, TrackSourceInfo};
use lyria_core::AppState;

use super::cards::format_bytes;
use super::icons::DownloadsIcons;
use super::state::DownloadsViewState;
use crate::ui::player_bar::play_queue_track;
use crate::ui::theme::{
    ECHO_BORDER, ECHO_PRIMARY, ECHO_TEXT_1, ECHO_TEXT_2, ECHO_TEXT_3, ECHO_VOID,
};

pub fn render_completed_section(
    ui: &mut Ui,
    state: &AppState,
    view_state: &mut DownloadsViewState,
    icons: &DownloadsIcons,
) {
    let completed_items: Vec<DownloadItemRecord> = view_state
        .completed_items()
        .into_iter()
        .map(|(_, item)| item.clone())
        .collect();

    if completed_items.is_empty() {
        return;
    }

    ui.vertical(|ui| {
        // Section Header: "Completed Tracks" + Count Pill
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 0.0);
            ui.label(
                RichText::new("Completed Tracks")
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
                    RichText::new(completed_items.len().to_string())
                        .size(11.5)
                        .strong()
                        .color(ECHO_TEXT_2),
                );
            });
        });

        ui.add_space(14.0);

        // Ledger Container (Table-like, rounded 12px)
        let is_playing = state.shared_audio.is_playing.load(Ordering::Relaxed);
        let current_track = state.queue.lock().ok().and_then(|q| q.current_track().cloned());

        let mut item_to_play: Option<DownloadItemRecord> = None;
        let mut toggle_pause = false;
        let mut toggle_resume = false;

        egui::Frame::NONE
            .fill(Color32::from_rgba_unmultiplied(18, 18, 22, 115)) // rgba(18, 18, 22, 0.45)
            .stroke(Stroke::new(1.0_f32, ECHO_BORDER))
            .corner_radius(CornerRadius::same(12))
            .show(ui, |ui| {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing = vec2(0.0, 0.0);

                    let total_len = completed_items.len();
                    for (idx, item) in completed_items.iter().enumerate() {
                        let is_last = idx + 1 == total_len;

                        let is_active = current_track.as_ref().map(|t| {
                            t.title == item.track_title
                                && t.artist.as_deref().unwrap_or("").trim().to_lowercase()
                                    == item.artist.trim().to_lowercase()
                        }).unwrap_or(false);

                        let is_this_playing = is_active && is_playing;

                        let row_resp = render_completed_row(
                            ui,
                            item,
                            is_active,
                            is_this_playing,
                            is_last,
                            icons,
                        );

                        if row_resp.play_btn_clicked || row_resp.row_clicked {
                            if is_this_playing {
                                toggle_pause = true;
                            } else if is_active && !is_playing {
                                toggle_resume = true;
                            } else {
                                item_to_play = Some(item.clone());
                            }
                        }
                    }
                });
            });

        // Handle Audio Playback
        if toggle_pause {
            if let Ok(tx) = state.audio_tx.lock() {
                let _ = tx.send(AudioCommand::Pause);
            }
        } else if toggle_resume {
            if let Ok(tx) = state.audio_tx.lock() {
                let _ = tx.send(AudioCommand::Play);
            }
        } else if let Some(item) = item_to_play {
            if let Some(dest_path) = item.dest_file_path {
                let queue_track = QueueTrack {
                    instance_id: uuid::Uuid::new_v4().to_string(),
                    title: item.track_title,
                    artist: Some(item.artist),
                    track_number: item.track_number.map(|n| n as i64),
                    source: TrackSourceInfo::Local {
                        track_id: 0,
                        file_path: dest_path,
                        album_id: None,
                    },
                };

                if let Ok(mut q) = state.queue.lock() {
                    let _ = q.set_queue(vec![queue_track.clone()], 0);
                }
                play_queue_track(state, &queue_track);
            }
        }
    });
}

struct RowResponse {
    row_clicked: bool,
    play_btn_clicked: bool,
}

fn render_completed_row(
    ui: &mut Ui,
    item: &DownloadItemRecord,
    is_active: bool,
    is_playing: bool,
    is_last: bool,
    icons: &DownloadsIcons,
) -> RowResponse {
    let avail_w = ui.available_width();
    let row_h = 52.0;

    let (rect, resp) = ui.allocate_exact_size(vec2(avail_w, row_h), Sense::click());
    let mut play_btn_clicked = false;

    if ui.is_rect_visible(rect) {
        let is_hover = resp.hovered();

        // Row background
        let bg = if is_active {
            Color32::from_rgba_unmultiplied(226, 169, 115, 20) // rgba(226, 169, 115, 0.08)
        } else if is_hover {
            Color32::from_rgba_unmultiplied(226, 169, 115, 10) // rgba(226, 169, 115, 0.04)
        } else {
            Color32::TRANSPARENT
        };

        if bg != Color32::TRANSPARENT {
            ui.painter().rect_filled(rect, CornerRadius::ZERO, bg);
        }

        // Bottom border (except on last row)
        if !is_last {
            ui.painter().line_segment(
                [
                    pos2(rect.min.x, rect.max.y),
                    pos2(rect.max.x, rect.max.y),
                ],
                Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 9)),
            );
        }

        let inner = rect.shrink2(vec2(16.0, 0.0));

        // 1. Column 1: Circular Play Button (30x30)
        let play_btn_sz = 28.0;
        let play_btn_rect = Rect::from_min_size(
            pos2(inner.min.x, inner.center().y - play_btn_sz * 0.5),
            vec2(play_btn_sz, play_btn_sz),
        );

        let (p_alloc, p_resp) = ui.allocate_exact_size(play_btn_rect.size(), Sense::click());
        if ui.is_rect_visible(p_alloc) {
            let p_hover = p_resp.hovered();
            let (p_bg, p_stroke, p_scale) = if is_playing || p_hover {
                (ECHO_PRIMARY, Stroke::new(1.0_f32, ECHO_PRIMARY), 1.08_f32)
            } else {
                (
                    Color32::from_rgba_unmultiplied(255, 255, 255, 20),
                    Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 30)),
                    1.0_f32,
                )
            };

            let scaled_rect = Rect::from_center_size(play_btn_rect.center(), play_btn_rect.size() * p_scale);
            ui.painter().rect(
                scaled_rect,
                CornerRadius::same(((scaled_rect.width() * 0.5).round().clamp(0.0, 255.0)) as u8),
                p_bg,
                p_stroke,
                egui::StrokeKind::Inside,
            );

            let icon_sz = 12.0;
            let icon_tint = if is_playing || p_hover { ECHO_VOID } else { ECHO_TEXT_1 };
            let (icon, x_off) = if is_playing {
                (icons.pause_fill, 0.0)
            } else {
                (icons.play_fill, 1.0) // 1px optical center offset for triangle play icon
            };

            let icon_center = pos2(scaled_rect.center().x + x_off, scaled_rect.center().y);
            ui.painter().text(
                icon_center,
                Align2::CENTER_CENTER,
                icon,
                FontId::proportional(icon_sz),
                icon_tint,
            );
        }
        if p_resp.clicked() {
            play_btn_clicked = true;
        }

        // 2. Column 2: Artwork Thumbnail (36x36)
        let thumb_sz = 34.0;
        let thumb_rect = Rect::from_min_size(
            pos2(play_btn_rect.max.x + 12.0, inner.center().y - thumb_sz * 0.5),
            vec2(thumb_sz, thumb_sz),
        );
        ui.painter().rect(
            thumb_rect,
            CornerRadius::same(6),
            Color32::from_rgba_unmultiplied(255, 255, 255, 10),
            Stroke::new(1.0_f32, ECHO_BORDER),
            egui::StrokeKind::Inside,
        );
        let note_sz = 16.0;
        ui.painter().text(
            thumb_rect.center(),
            Align2::CENTER_CENTER,
            icons.music_notes,
            FontId::proportional(note_sz),
            ECHO_PRIMARY,
        );

        // 3. Right Status & Badges
        let status_sz = 17.0;
        let status_rect = Rect::from_min_size(
            pos2(inner.max.x - status_sz, inner.center().y - status_sz * 0.5),
            vec2(status_sz, status_sz),
        );
        ui.painter().text(
            status_rect.center(),
            Align2::CENTER_CENTER,
            icons.check_circle_fill,
            FontId::proportional(status_sz),
            ECHO_PRIMARY,
        );

        // Format and Size Pills
        let format_str = get_audio_format(item.dest_file_path.as_deref());
        let fmt_font = FontId::monospace(10.5);
        let fmt_galley = ui.painter().layout_no_wrap(format_str, fmt_font, ECHO_PRIMARY);
        let fmt_badge_w = fmt_galley.size().x + 8.0;
        let fmt_badge_h = fmt_galley.size().y + 3.0;

        let size_str = format_bytes(item.total_bytes);
        let size_font = FontId::proportional(11.5);
        let size_galley = ui.painter().layout_no_wrap(size_str, size_font, ECHO_TEXT_3);

        let size_rect = Rect::from_min_size(
            pos2(status_rect.min.x - 14.0 - size_galley.size().x, inner.center().y - size_galley.size().y * 0.5),
            size_galley.size(),
        );
        ui.painter().galley(size_rect.min, size_galley, ECHO_TEXT_3);

        let fmt_rect = Rect::from_min_size(
            pos2(size_rect.min.x - 10.0 - fmt_badge_w, inner.center().y - fmt_badge_h * 0.5),
            vec2(fmt_badge_w, fmt_badge_h),
        );
        ui.painter().rect(
            fmt_rect,
            CornerRadius::same(4),
            Color32::from_rgba_unmultiplied(226, 169, 115, 30),
            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(226, 169, 115, 60)),
            egui::StrokeKind::Inside,
        );
        ui.painter().galley(
            pos2(fmt_rect.center().x - fmt_galley.size().x * 0.5, fmt_rect.center().y - fmt_galley.size().y * 0.5),
            fmt_galley,
            ECHO_PRIMARY,
        );

        // 4. Middle Track Title and Artist (Clipped)
        let info_x = thumb_rect.max.x + 14.0;
        let info_max_w = fmt_rect.min.x - info_x - 14.0;

        let title_color = if is_active { ECHO_PRIMARY } else { ECHO_TEXT_1 };
        let title_galley = ui.painter().layout_no_wrap(item.track_title.clone(), FontId::proportional(14.0), title_color);

        let artist_text = if let Some(alb) = &item.album {
            format!("{} • {}", item.artist, alb)
        } else {
            item.artist.clone()
        };
        let artist_galley = ui.painter().layout_no_wrap(artist_text, FontId::proportional(12.0), ECHO_TEXT_2);

        let title_rect = Rect::from_min_size(pos2(info_x, inner.center().y - 17.0), vec2(info_max_w, 18.0));
        let title_clip = title_rect.intersect(ui.clip_rect());
        let title_painter = ui.painter().with_clip_rect(title_clip);
        title_painter.galley(title_rect.min, title_galley, title_color);

        let artist_rect = Rect::from_min_size(pos2(info_x, inner.center().y + 1.0), vec2(info_max_w, 16.0));
        let artist_clip = artist_rect.intersect(ui.clip_rect());
        let artist_painter = ui.painter().with_clip_rect(artist_clip);
        artist_painter.galley(artist_rect.min, artist_galley, ECHO_TEXT_2);
    }

    RowResponse {
        row_clicked: resp.clicked(),
        play_btn_clicked,
    }
}

fn get_audio_format(file_path: Option<&str>) -> String {
    file_path
        .and_then(|p| p.split('.').next_back())
        .map(|ext| ext.to_uppercase())
        .unwrap_or_else(|| "AUDIO".to_string())
}
