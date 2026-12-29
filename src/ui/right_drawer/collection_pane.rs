use egui::{
    pos2, vec2, Align2, CornerRadius, FontId, Frame, Margin, Rect, RichText, ScrollArea, Sense,
    Stroke, Ui,
};
use lyria_core::AppState;

use crate::ui::components::render_spinner;
use crate::ui::library::{
    format_duration_hm, paint_collection_hero_art, track_source_duration_secs, ActiveCollection,
    LibraryViewState,
};
use crate::ui::right_drawer::queue_pane::paint_equalizer_wave;
use crate::ui::theme;

/// Compact 400px right-drawer port of SvelteKit `CollectionDetail.svelte`.
pub fn render_collection_pane(
    ui: &mut Ui,
    state: &AppState,
    library_state: &mut LibraryViewState,
    coll: ActiveCollection,
) {
    let palette = theme::palette();
    let is_playing_audio = state
        .shared_audio
        .is_playing
        .load(std::sync::atomic::Ordering::Relaxed);
    let current_instance_id = state
        .queue
        .lock()
        .ok()
        .and_then(|q| q.current_track().map(|t| t.instance_id.clone()));
    let time_secs = ui.input(|i| i.time);

    let tracks = library_state.collection_tracks.clone();
    let is_loading = library_state.collection_tracks_loading;
    let total_dur_secs: i64 = tracks
        .iter()
        .map(|t| track_source_duration_secs(&t.source).unwrap_or(210))
        .sum();

    let mut track_to_play_idx: Option<usize> = None;

    ScrollArea::vertical()
        .id_salt("right_drawer_collection_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            // Compact Hero Header
            Frame::NONE
                .inner_margin(Margin::symmetric(20, 20))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        let (art_rect, _) =
                            ui.allocate_exact_size(vec2(96.0, 96.0), Sense::hover());
                        let hero_tex = match &coll {
                            ActiveCollection::Album { id, cover_art_path: Some(p), .. }
                                if !p.trim().is_empty() =>
                            {
                                library_state.get_album_cover_texture(
                                    ui.ctx(),
                                    &format!("local_album_{id}"),
                                    p,
                                    false,
                                )
                            }
                            ActiveCollection::SavedAlbum { id, cover_art_url: Some(u), .. }
                                if !u.trim().is_empty() =>
                            {
                                library_state.get_album_cover_texture(
                                    ui.ctx(),
                                    &format!("saved_album_{id}"),
                                    u,
                                    true,
                                )
                            }
                            ActiveCollection::SavedPlaylist { id, cover_art_url: Some(u), .. }
                                if !u.trim().is_empty() =>
                            {
                                library_state.get_album_cover_texture(
                                    ui.ctx(),
                                    &format!("saved_playlist_{id}"),
                                    u,
                                    true,
                                )
                            }
                            _ => None,
                        };
                        paint_collection_hero_art(ui, art_rect, &coll, hero_tex.as_ref());

                        ui.add_space(16.0);

                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new(coll.category_badge())
                                    .size(10.0)
                                    .strong()
                                    .color(palette.primary),
                            );
                            ui.add_space(2.0);
                            ui.add(
                                egui::Label::new(
                                    RichText::new(coll.title())
                                        .size(18.0)
                                        .strong()
                                        .color(palette.text_1),
                                )
                                .wrap(),
                            );
                            if let Some(sub) = coll.subtitle() {
                                ui.label(
                                    RichText::new(sub)
                                        .size(12.5)
                                        .color(palette.text_2),
                                );
                            }
                            ui.add_space(4.0);
                            ui.label(
                                RichText::new(format!(
                                    "{} tracks • {}",
                                    tracks.len(),
                                    format_duration_hm(total_dur_secs)
                                ))
                                .size(11.5)
                                .color(palette.text_3),
                            );
                        });
                    });

                    ui.add_space(16.0);

                    // Action pills: Play All + Shuffle
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let play_btn = ui.add(
                            egui::Button::new(
                                RichText::new(format!(
                                    "{}  Play All",
                                    egui_phosphor::regular::PLAY
                                ))
                                .size(12.5)
                                .strong()
                                .color(palette.bg_app),
                            )
                            .fill(palette.primary)
                            .corner_radius(CornerRadius::same(18))
                            .min_size(vec2(104.0, 32.0)),
                        );
                        if play_btn.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if play_btn.clicked() {
                            library_state.play_collection_now(coll.clone(), state);
                        }

                        let shuffle_btn = ui.add(
                            egui::Button::new(
                                RichText::new(format!(
                                    "{}  Shuffle",
                                    egui_phosphor::regular::SHUFFLE
                                ))
                                .size(12.5)
                                .color(palette.text_1),
                            )
                            .fill(palette.surface_elevated)
                            .stroke(Stroke::new(1.0_f32, palette.border_subtle))
                            .corner_radius(CornerRadius::same(18))
                            .min_size(vec2(96.0, 32.0)),
                        );
                        if shuffle_btn.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if shuffle_btn.clicked() {
                            library_state.shuffle_collection_now(coll.clone(), state);
                        }
                    });
                });

            // Divider
            let sep_y = ui.cursor().top();
            let sep_rect = ui.max_rect();
            ui.painter().line_segment(
                [pos2(sep_rect.left(), sep_y), pos2(sep_rect.right(), sep_y)],
                Stroke::new(1.0_f32, palette.border_subtle),
            );
            ui.add_space(4.0);

            if is_loading {
                ui.vertical_centered(|ui| {
                    ui.add_space(36.0);
                    render_spinner(ui, 24.0, palette.primary);
                    ui.add_space(10.0);
                    ui.label(
                        RichText::new("Loading tracks...")
                            .size(13.0)
                            .color(palette.text_2),
                    );
                });
                return;
            }

            if tracks.is_empty() {
                ui.vertical_centered(|ui| {
                    ui.add_space(40.0);
                    ui.label(
                        RichText::new("No tracks in this collection")
                            .size(13.0)
                            .color(palette.text_2),
                    );
                });
                return;
            }

            let row_height = 46.0_f32;
            for (idx, track) in tracks.iter().enumerate() {
                let is_current = current_instance_id.as_deref() == Some(&track.instance_id);
                let (rect, resp) = ui.allocate_exact_size(
                    vec2(ui.available_width(), row_height),
                    Sense::click(),
                );
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if is_current || resp.hovered() {
                    ui.painter()
                        .rect_filled(rect, CornerRadius::ZERO, palette.surface_hover);
                }

                // Track # / EqualizerWave
                let num_rect = Rect::from_min_size(
                    pos2(rect.left() + 14.0, rect.top()),
                    vec2(26.0, rect.height()),
                );
                if is_current && is_playing_audio {
                    paint_equalizer_wave(ui.painter(), num_rect.center(), time_secs, palette.primary);
                } else {
                    ui.painter().text(
                        num_rect.center(),
                        Align2::CENTER_CENTER,
                        format!("{}", idx + 1),
                        FontId::proportional(11.5),
                        if is_current {
                            palette.primary
                        } else {
                            palette.text_3
                        },
                    );
                }

                // Title + Artist
                let text_left = num_rect.right() + 10.0;
                let dur_w = 48.0;
                let text_w = (rect.right() - text_left - dur_w - 14.0).max(40.0);
                let clip = Rect::from_min_max(
                    pos2(text_left, rect.top()),
                    pos2(text_left + text_w, rect.bottom()),
                );
                let tp = ui.painter_at(clip);
                tp.text(
                    pos2(text_left, rect.center().y - 7.5),
                    Align2::LEFT_CENTER,
                    &track.title,
                    FontId::proportional(12.8),
                    if is_current {
                        palette.primary
                    } else {
                        palette.text_1
                    },
                );
                tp.text(
                    pos2(text_left, rect.center().y + 7.5),
                    Align2::LEFT_CENTER,
                    track.artist.as_deref().unwrap_or("Unknown"),
                    FontId::proportional(11.0),
                    palette.text_3,
                );

                // Duration
                if let Some(secs) = track_source_duration_secs(&track.source) {
                    ui.painter().text(
                        pos2(rect.right() - 18.0, rect.center().y),
                        Align2::RIGHT_CENTER,
                        format!("{}:{:02}", secs / 60, secs % 60),
                        FontId::proportional(11.0),
                        palette.text_3,
                    );
                }

                if resp.clicked() {
                    track_to_play_idx = Some(idx);
                }
            }

            ui.add_space(120.0);
        });

    if let Some(start_idx) = track_to_play_idx {
        lyria_core::playback::play_list(state, tracks.clone(), start_idx);
    }
}
