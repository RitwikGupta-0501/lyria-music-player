use egui::{
    vec2, Align2, Color32, CornerRadius, FontId, Key, Pos2, Rect, ScrollArea, Sense, Stroke, Ui,
};

use lyria_core::queue::{QueueTrack, TrackSourceInfo};
use lyria_core::{AppState, ProviderInfo};

use crate::ui::components::{paint_spinner, primary_button, EmptyState};
use super::icons::ExtensionsIcons;
use super::state::ExtensionsViewState;

pub fn render_sandbox_tab(
    ui: &mut Ui,
    state: &AppState,
    ext_state: &mut ExtensionsViewState,
    icons: &ExtensionsIcons,
    provider: &ProviderInfo,
) {
    ui.vertical(|ui| {
        // ── Search Bar Row ──
        ui.horizontal(|ui| {
            let search_icon_size = 16.0;
            let input_w = ui.available_width() - 80.0;

            let edit_resp = ui.horizontal(|ui| {
                let (icon_rect, _) = ui.allocate_exact_size(vec2(search_icon_size, search_icon_size), Sense::hover());
                if ui.is_rect_visible(icon_rect) {
                    ui.painter().text(
                        icon_rect.center(),
                        Align2::CENTER_CENTER,
                        icons.magnifying_glass,
                        FontId::proportional(search_icon_size),
                        crate::ui::theme::palette().text_2,
                    );
                }
                ui.add_space(4.0);

                ui.add(
                    egui::TextEdit::singleline(&mut ext_state.search_query)
                        .hint_text("Search for tracks...")
                        .desired_width(input_w.max(200.0)),
                )
            }).inner;

            if edit_resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                ext_state.test_search(state);
            }

            ui.add_space(8.0);

            let test_btn = primary_button(
                ui,
                None,
                if ext_state.is_searching { "Testing..." } else { "Test" },
                ext_state.is_searching,
                ext_state.is_searching || ext_state.search_query.trim().is_empty(),
            );
            if test_btn.clicked() {
                ext_state.test_search(state);
            }
        });

        ui.add_space(16.0);

        // ── Results Container ──
        let container_frame = egui::Frame::NONE
            .fill(crate::ui::theme::palette().surface_elevated)
            .stroke(Stroke::new(1.0_f32, crate::ui::theme::palette().border_subtle))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(12);

        container_frame.show(ui, |ui| {
            let avail_w = ui.available_width();
            let avail_h = ui.available_height().max(380.0);
            ui.set_width(avail_w);
            ui.set_min_height(avail_h);

            // Error Banner
            if let Some(ref err) = ext_state.search_error {
                let err_frame = egui::Frame::NONE
                    .fill(Color32::from_rgba_unmultiplied(crate::ui::theme::palette().error.r(), crate::ui::theme::palette().error.g(), crate::ui::theme::palette().error.b(), 25))
                    .stroke(Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(crate::ui::theme::palette().error.r(), crate::ui::theme::palette().error.g(), crate::ui::theme::palette().error.b(), 80)))
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(12);

                err_frame.show(ui, |ui| {
                    ui.label(
                        egui::RichText::new(err)
                            .size(12.5)
                            .monospace()
                            .color(crate::ui::theme::palette().error),
                    );
                });
                ui.add_space(10.0);
            }

            // Results List
            if !ext_state.search_results.is_empty() {
                ScrollArea::vertical()
                    .id_salt("sandbox_results_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing = vec2(0.0, 4.0);

                        let tracks_clone = ext_state.search_results.clone();
                        for track in tracks_clone {
                            let row_h = 60.0;
                            let row_w = ui.available_width();
                            let (row_rect, row_resp) = ui.allocate_exact_size(vec2(row_w, row_h), Sense::hover());

                            // Pre-allocate play button on the right
                            let play_size = 28.0;
                            let play_rect = Rect::from_center_size(
                                Pos2::new(row_rect.max.x - 24.0, row_rect.center().y),
                                vec2(play_size, play_size),
                            );
                            let is_loading_track = ext_state.currently_playing_track_id.as_deref() == Some(&track.id);
                            let play_id = ui.scope_id().with(("sandbox_play", &track.id));
                            let play_resp = ui.interact(play_rect, play_id, Sense::click());

                            if ui.is_rect_visible(row_rect) {
                                let is_hovered = row_resp.hovered();
                                let bg_color = if is_hovered {
                                    crate::ui::theme::palette().border_medium
                                } else {
                                    Color32::TRANSPARENT
                                };

                                let painter = ui.painter();
                                painter.rect(
                                    row_rect,
                                    CornerRadius::same(6),
                                    bg_color,
                                    Stroke::NONE,
                                    egui::StrokeKind::Inside,
                                );

                                // Cover Art (44x44)
                                let cover_size = 44.0;
                                let cover_rect = Rect::from_center_size(
                                    Pos2::new(row_rect.min.x + 30.0, row_rect.center().y),
                                    vec2(cover_size, cover_size),
                                );

                                let mut drew_cover = false;
                                if let Some(ref cover_url) = track.cover_art_url {
                                    if let Some(tex) = ext_state.cover_cache.get_or_request(ui.ctx(), cover_url) {
                                        painter.image(
                                            tex.id(),
                                            cover_rect,
                                            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                            Color32::WHITE,
                                        );
                                        drew_cover = true;
                                    }
                                }

                                if !drew_cover {
                                    painter.rect_filled(
                                        cover_rect,
                                        CornerRadius::same(4),
                                        crate::ui::theme::palette().overlay,
                                    );
                                }

                                // Track Info (Title, Artist + Album, ID)
                                let text_x = row_rect.min.x + 60.0;
                                let title_font = FontId::proportional(14.0);
                                let title_galley = painter.layout_no_wrap(track.title.clone(), title_font, crate::ui::theme::palette().text_1);
                                painter.galley(Pos2::new(text_x, row_rect.center().y - 18.0), title_galley, Color32::TRANSPARENT);

                                let artist_album = if let Some(ref alb) = track.album {
                                    format!("{} • {}", track.artist, alb)
                                } else {
                                    track.artist.clone()
                                };
                                let sub_font = FontId::proportional(12.5);
                                let sub_galley = painter.layout_no_wrap(artist_album, sub_font, crate::ui::theme::palette().text_2);
                                painter.galley(Pos2::new(text_x, row_rect.center().y + 1.0), sub_galley, Color32::TRANSPARENT);

                                let id_font = FontId::monospace(10.5);
                                let id_text = format!("ID: {}", track.id);
                                let id_galley = painter.layout_no_wrap(id_text, id_font, crate::ui::theme::palette().text_3);
                                painter.galley(Pos2::new(text_x, row_rect.center().y + 16.0), id_galley, Color32::TRANSPARENT);

                                // Render Play Button
                                if is_loading_track {
                                    let time = ui.input(|i| i.time);
                                    if ui.ctx().input(|i| i.focused) {
                                        ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
                                    }
                                    paint_spinner(painter, play_rect.center(), 20.0, crate::ui::theme::palette().primary, time);
                                } else {
                                    let play_color = if play_resp.hovered() {
                                        crate::ui::theme::palette().primary_glow
                                    } else {
                                        crate::ui::theme::palette().primary
                                    };
                                    painter.text(
                                        play_rect.center(),
                                        Align2::CENTER_CENTER,
                                        icons.play_circle,
                                        FontId::proportional(play_size * 0.7),
                                        play_color,
                                    );
                                }

                                if play_resp.clicked() && !is_loading_track {
                                    // Add to queue and play
                                    let queue_track = QueueTrack {
                                        instance_id: uuid::Uuid::new_v4().to_string(),
                                        title: track.title.clone(),
                                        artist: Some(track.artist.clone()),
                                        track_number: None,
                                        source: TrackSourceInfo::Remote {
                                            provider_id: provider.id.clone(),
                                            remote_track_id: track.id.clone(),
                                            stream_url: track.stream_url.clone(),
                                            quality_hint: track.quality_hint.clone(),
                                            cover_art_url: track.cover_art_url.clone(),
                                            duration_ms: track.duration_ms,
                                        },
                                    };

                                    // One-time sandbox test play: independent of the active queue.
                                    lyria_core::playback::play_queue_track(state, &queue_track);
                                }
                            }
                        }
                    });
            } else if !ext_state.is_searching && !ext_state.search_query.is_empty() {
                EmptyState::render(
                    ui,
                    None,
                    0.0,
                    "No results found.",
                    Some("Try searching with different keywords."),
                );
            } else if !ext_state.is_searching {
                EmptyState::render(
                    ui,
                    Some(icons.magnifying_glass),
                    32.0,
                    "Enter a query to test the provider.",
                    Some("Search results will appear with preview playback capabilities."),
                );
            }
        });
    });
}
