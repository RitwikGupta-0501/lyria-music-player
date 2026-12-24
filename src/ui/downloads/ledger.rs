use std::sync::atomic::Ordering;

use egui::{
    pos2, vec2, Align, Align2, Color32, CornerRadius, FontId, Layout, Rect, RichText, Sense,
    Stroke, Ui,
};
use lyria_core::audio::AudioCommand;
use lyria_core::db::queries::DownloadItemRecord;
use lyria_core::queue::{QueueTrack, TrackSourceInfo};
use lyria_core::AppState;

use super::cards::format_bytes;
use super::icons::DownloadsIcons;
use super::state::DownloadsViewState;


pub fn render_completed_section(
    ui: &mut Ui,
    state: &AppState,
    view_state: &mut DownloadsViewState,
    icons: &DownloadsIcons,
    track_click_behavior: &str,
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
                    .color(crate::ui::theme::palette().text_1),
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
                        .color(crate::ui::theme::palette().text_2),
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
            .stroke(Stroke::new(1.0_f32, crate::ui::theme::palette().border))
            .corner_radius(CornerRadius::same(12))
            .show(ui, |ui| {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing = vec2(0.0, 0.0);

                    let total_len = completed_items.len();
                    for (idx, item) in completed_items.iter().enumerate() {
                        let is_last = idx + 1 == total_len;

                        let is_active = is_completed_item_active(current_track.as_ref(), item);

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

                lyria_core::playback::play_single_track_with_behavior(
                    state,
                    queue_track,
                    track_click_behavior,
                );
            }
        }
    });
}

struct RowResponse {
    row_clicked: bool,
    play_btn_clicked: bool,
}

fn is_completed_item_active(
    current_track: Option<&QueueTrack>,
    item: &DownloadItemRecord,
) -> bool {
    let Some(track) = current_track else {
        return false;
    };

    if let (
        TrackSourceInfo::Local { file_path, .. },
        Some(dest_path),
    ) = (&track.source, item.dest_file_path.as_deref())
    {
        if !file_path.is_empty() && !dest_path.is_empty() {
            return file_path == dest_path;
        }
    }

    track.title == item.track_title
        && track.artist.as_deref().unwrap_or("").trim().to_lowercase()
            == item.artist.trim().to_lowercase()
}

fn render_completed_row(
    ui: &mut Ui,
    item: &DownloadItemRecord,
    is_active: bool,
    is_playing: bool,
    is_last: bool,
    icons: &DownloadsIcons,
) -> RowResponse {
    let mut play_btn_clicked = false;
    let mut row_clicked = false;

    let bg = if is_active {
        Color32::from_rgba_unmultiplied(crate::ui::theme::palette().primary.r(), crate::ui::theme::palette().primary.g(), crate::ui::theme::palette().primary.b(), 20)
    } else {
        Color32::TRANSPARENT
    };

    let mut frame = egui::Frame::NONE
        .fill(bg)
        .inner_margin(egui::Margin::symmetric(16, 9))
        .begin(ui);
    {
        let ui = &mut frame.content_ui;
        ui.set_width(ui.available_width());

        let row_rect_start = ui.next_widget_position();
        let mut play_btn_right = row_rect_start.x;

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            // Right-aligned status icon, size, and format badge
            let status_sz = 17.0;
            let (status_rect, _) = ui.allocate_exact_size(vec2(status_sz, status_sz), Sense::hover());
            if ui.is_rect_visible(status_rect) {
                ui.painter().text(
                    status_rect.center(),
                    Align2::CENTER_CENTER,
                    icons.check_circle_fill,
                    FontId::proportional(status_sz),
                    crate::ui::theme::palette().primary,
                );
            }

            ui.add_space(14.0);
            ui.label(
                RichText::new(format_bytes(item.total_bytes))
                    .size(11.5)
                    .color(crate::ui::theme::palette().text_3),
            );

            ui.add_space(10.0);
            let format_str = get_audio_format(item.dest_file_path.as_deref());
            egui::Frame::NONE
                .fill(Color32::from_rgba_unmultiplied(crate::ui::theme::palette().primary.r(), crate::ui::theme::palette().primary.g(), crate::ui::theme::palette().primary.b(), 30))
                .stroke(Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(crate::ui::theme::palette().primary.r(), crate::ui::theme::palette().primary.g(), crate::ui::theme::palette().primary.b(), 60)))
                .corner_radius(CornerRadius::same(4))
                .inner_margin(egui::Margin::symmetric(4, 2))
                .show(ui, |ui| {
                    ui.label(
                        RichText::new(format_str)
                            .monospace()
                            .size(10.5)
                            .color(crate::ui::theme::palette().primary),
                    );
                });

            ui.add_space(14.0);

            // Left side consumes the remaining width
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing = vec2(12.0, 0.0);

                // 1. Circular Play/Pause Button (28x28)
                let (play_btn_rect, p_resp) =
                    ui.allocate_exact_size(vec2(28.0, 28.0), Sense::click());
                play_btn_right = play_btn_rect.max.x;
                if ui.is_rect_visible(play_btn_rect) {
                    let p_hover = p_resp.hovered();
                    let (p_bg, p_stroke, p_scale) = if is_playing || p_hover {
                        (crate::ui::theme::palette().primary, Stroke::new(1.0_f32, crate::ui::theme::palette().primary), 1.08_f32)
                    } else {
                        (
                            Color32::from_rgba_unmultiplied(255, 255, 255, 20),
                            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 30)),
                            1.0_f32,
                        )
                    };

                    let scaled_rect = Rect::from_center_size(
                        play_btn_rect.center(),
                        play_btn_rect.size() * p_scale,
                    );
                    ui.painter().rect(
                        scaled_rect,
                        CornerRadius::same(
                            ((scaled_rect.width() * 0.5).round().clamp(0.0, 255.0)) as u8,
                        ),
                        p_bg,
                        p_stroke,
                        egui::StrokeKind::Inside,
                    );

                    let icon_tint = if is_playing || p_hover {
                        crate::ui::theme::palette().void
                    } else {
                        crate::ui::theme::palette().text_1
                    };
                    let (icon, x_off) = if is_playing {
                        (icons.pause_fill, 0.0)
                    } else {
                        (icons.play_fill, 1.0)
                    };

                    ui.painter().text(
                        pos2(scaled_rect.center().x + x_off, scaled_rect.center().y),
                        Align2::CENTER_CENTER,
                        icon,
                        FontId::proportional(12.0),
                        icon_tint,
                    );
                }
                if p_resp.clicked() {
                    play_btn_clicked = true;
                }

                // 2. Artwork Thumbnail (34x34)
                let (thumb_rect, _) = ui.allocate_exact_size(vec2(34.0, 34.0), Sense::hover());
                if ui.is_rect_visible(thumb_rect) {
                    ui.painter().rect(
                        thumb_rect,
                        CornerRadius::same(6),
                        Color32::from_rgba_unmultiplied(255, 255, 255, 10),
                        Stroke::new(1.0_f32, crate::ui::theme::palette().border),
                        egui::StrokeKind::Inside,
                    );
                    ui.painter().text(
                        thumb_rect.center(),
                        Align2::CENTER_CENTER,
                        icons.music_notes,
                        FontId::proportional(16.0),
                        crate::ui::theme::palette().primary,
                    );
                }

                // 3. Track Title & Artist (truncated to remaining width)
                ui.vertical(|ui| {
                    ui.set_width(ui.available_width());
                    ui.spacing_mut().item_spacing = vec2(0.0, 2.0);

                    let title_color = if is_active { crate::ui::theme::palette().primary } else { crate::ui::theme::palette().text_1 };
                    ui.add(
                        egui::Label::new(
                            RichText::new(&item.track_title)
                                .size(14.0)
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
                        egui::Label::new(RichText::new(artist_text).size(12.0).color(crate::ui::theme::palette().text_2))
                            .truncate(),
                    );
                });
            });
        });

        let content_rect = ui.min_rect();
        let row_body_rect = Rect::from_min_max(
            pos2(play_btn_right + 4.0, content_rect.top()),
            pos2(content_rect.right(), content_rect.bottom()),
        );
        if row_body_rect.width() > 0.0 && row_body_rect.height() > 0.0 {
            let row_resp = ui.interact(
                row_body_rect,
                ui.scope_id().with(("dl_completed_row", &item.id)),
                Sense::click(),
            );
            if row_resp.clicked() {
                row_clicked = true;
            }
        }
    }

    let frame_resp = frame.end(ui);
    if !is_active && frame_resp.hovered() {
        ui.painter().rect_filled(
            frame_resp.rect,
            CornerRadius::ZERO,
            Color32::from_rgba_unmultiplied(crate::ui::theme::palette().primary.r(), crate::ui::theme::palette().primary.g(), crate::ui::theme::palette().primary.b(), 10),
        );
    }

    if !is_last {
        ui.painter().line_segment(
            [
                pos2(frame_resp.rect.min.x, frame_resp.rect.max.y),
                pos2(frame_resp.rect.max.x, frame_resp.rect.max.y),
            ],
            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 9)),
        );
    }

    RowResponse {
        row_clicked,
        play_btn_clicked,
    }
}

fn get_audio_format(file_path: Option<&str>) -> String {
    file_path
        .and_then(|p| p.split('.').next_back())
        .map(|ext| ext.to_uppercase())
        .unwrap_or_else(|| "AUDIO".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_item(title: &str, artist: &str, path: Option<&str>) -> DownloadItemRecord {
        DownloadItemRecord {
            id: "item-1".to_string(),
            download_id: "dl-1".to_string(),
            track_title: title.to_string(),
            artist: artist.to_string(),
            album: None,
            track_number: Some(1),
            provider_id: Some("local".to_string()),
            download_url: None,
            dest_file_path: path.map(|p| p.to_string()),
            temp_file_path: None,
            total_bytes: 1024,
            downloaded_bytes: 1024,
            status: "completed".to_string(),
            error_message: None,
            retry_count: 0,
            created_at: None,
            updated_at: None,
            native_id: None,
        }
    }

    #[test]
    fn test_is_completed_item_active_prefers_file_path() {
        let track = QueueTrack {
            instance_id: "q-1".to_string(),
            title: "Same Title".to_string(),
            artist: Some("Same Artist".to_string()),
            track_number: None,
            source: TrackSourceInfo::Local {
                track_id: 1,
                file_path: "/music/a.flac".to_string(),
                album_id: None,
            },
        };

        let matching = make_item("Different Title", "Other", Some("/music/a.flac"));
        let different_file = make_item("Same Title", "Same Artist", Some("/music/b.flac"));
        let missing_path = make_item("Same Title", " same artist ", None);

        assert!(is_completed_item_active(Some(&track), &matching));
        assert!(!is_completed_item_active(Some(&track), &different_file));
        assert!(is_completed_item_active(Some(&track), &missing_path));
        assert!(!is_completed_item_active(None, &matching));
    }
}
