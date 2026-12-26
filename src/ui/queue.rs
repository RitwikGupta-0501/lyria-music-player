use egui::{pos2, vec2, Align2, Color32, DragAndDrop, Id, Layout, RichText, ScrollArea, Sense, Ui};
use lyria_core::AppState;
use lyria_core::queue::QueueTrack;


pub fn render_queue_view(ui: &mut Ui, state: &AppState) {
    let (tracks, current_instance_id) = {
        if let Ok(q) = state.queue.lock() {
            let list = q.get_all().to_vec();
            let cur_id = q.current_track().map(|t| t.instance_id.clone());
            (list, cur_id)
        } else {
            (Vec::new(), None)
        }
    };

    ui.vertical(|ui| {
        // Queue Header Bar
        ui.horizontal(|ui| {
            ui.add_space(8.0);
            ui.label(
                RichText::new(format!("Play Queue ({} tracks)", tracks.len()))
                    .size(14.0)
                    .strong()
                    .color(crate::ui::theme::palette().text_1),
            );

            ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_space(8.0);

                // Clear Queue Button
                if ui.button(RichText::new("Clear Queue").size(11.0).color(crate::ui::theme::palette().text_2)).clicked() {
                    if let Ok(mut q) = state.queue.lock() {
                        let _ = q.clear();
                    }
                }

                // Reshuffle Button
                if ui.button(RichText::new("Reshuffle").size(11.0).color(crate::ui::theme::palette().text_2)).clicked() {
                    if let Ok(mut q) = state.queue.lock() {
                        let _ = q.regenerate_shuffle_order();
                    }
                }
            });
        });

        ui.add_space(6.0);
        ui.separator();

        if tracks.is_empty() {
            ui.add_space(40.0);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new("Queue is empty.").size(14.0).color(crate::ui::theme::palette().text_2));
                ui.label(RichText::new("Add songs from your library to start playback.").size(12.0).color(crate::ui::theme::palette().text_2));
            });
            return;
        }

        let mut track_to_play: Option<QueueTrack> = None;
        let mut track_to_remove: Option<String> = None;
        let mut reorder_action: Option<(usize, usize)> = None;

        let dragged_index = DragAndDrop::payload::<usize>(ui.ctx()).map(|p| *p);
        let row_height = 36.0;

        ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for (row_idx, track) in tracks.iter().enumerate() {
                    let is_current = current_instance_id.as_deref() == Some(&track.instance_id);
                    let _row_id = Id::unique("queue_row").with(row_idx);

                    let (rect, row_resp) = ui.allocate_exact_size(
                        vec2(ui.available_width(), row_height),
                        Sense::click_and_drag(),
                    );

                    // 1. Drag source registration
                    if row_resp.drag_started() {
                        DragAndDrop::set_payload(ui.ctx(), row_idx);
                    }

                    // 2. Drop target detection & insertion line rendering
                    if let Some(src_idx) = dragged_index {
                        if row_resp.hovered() && src_idx != row_idx {
                            if let Some(ptr_pos) = row_resp.interact_pointer_pos() {
                                let is_upper_half = ptr_pos.y < rect.center().y;
                                let drop_target_idx = if is_upper_half { row_idx } else { row_idx + 1 };

                                // Paint 2px accent insertion line
                                let line_y = if is_upper_half { rect.top() } else { rect.bottom() };
                                let line_start = pos2(rect.left() + 8.0, line_y);
                                let line_end = pos2(rect.right() - 8.0, line_y);
                                ui.painter().line_segment([line_start, line_end], egui::Stroke::new(2.0_f32, crate::ui::theme::palette().primary));

                                if ui.input(|i| i.pointer.any_released()) {
                                    reorder_action = Some((src_idx, drop_target_idx));
                                }
                            }
                        }
                    }

                    // 3. Row Background & Stroke
                    if ui.is_rect_visible(rect) {
                        let is_hovered = row_resp.hovered();
                        let bg_color = if is_current {
                            Color32::from_rgba_premultiplied(226, 169, 115, 20)
                        } else if is_hovered {
                            crate::ui::theme::palette().surface_hover
                        } else {
                            crate::ui::theme::palette().surface_elevated
                        };

                        let border_stroke = if is_current {
                            egui::Stroke::new(1.0_f32, crate::ui::theme::palette().primary)
                        } else {
                            egui::Stroke::new(1.0_f32, crate::ui::theme::palette().border_subtle)
                        };

                        let inner_rect = rect.shrink2(vec2(6.0, 2.0));
                        ui.painter().rect(inner_rect, 4.0, bg_color, border_stroke, egui::StrokeKind::Inside);

                        // Drag handle glyph (⋮⋮)
                        ui.painter().text(
                            pos2(inner_rect.left() + 10.0, inner_rect.center().y),
                            Align2::CENTER_CENTER,
                            "⋮⋮",
                            egui::FontId::proportional(12.0),
                            crate::ui::theme::palette().text_2,
                        );

                        // Playing Indicator or Row Number
                        let status_x = inner_rect.left() + 28.0;
                        if is_current {
                            ui.painter().text(
                                pos2(status_x, inner_rect.center().y),
                                Align2::CENTER_CENTER,
                                egui_phosphor::regular::PLAY,
                                egui::FontId::proportional(11.0),
                                crate::ui::theme::palette().playing_coral,
                            );
                        } else {
                            ui.painter().text(
                                pos2(status_x, inner_rect.center().y),
                                Align2::CENTER_CENTER,
                                format!("{}", row_idx + 1),
                                egui::FontId::proportional(10.0),
                                crate::ui::theme::palette().text_2,
                            );
                        }

                        // Track Title & Artist
                        let text_x = inner_rect.left() + 45.0;
                        let text_y = inner_rect.center().y;
                        let title_color = if is_current { crate::ui::theme::palette().primary } else { crate::ui::theme::palette().text_1 };
                        let display_title = truncate_str(&track.title, 36);

                        ui.painter().text(
                            pos2(text_x, text_y - 6.0),
                            Align2::LEFT_CENTER,
                            display_title,
                            egui::FontId::proportional(12.0),
                            title_color,
                        );

                        let artist_str = track.artist.as_deref().unwrap_or("Unknown Artist");
                        ui.painter().text(
                            pos2(text_x, text_y + 7.0),
                            Align2::LEFT_CENTER,
                            truncate_str(artist_str, 30),
                            egui::FontId::proportional(10.0),
                            crate::ui::theme::palette().text_2,
                        );

                        // Action Buttons: Play and Remove
                        let action_rect = egui::Rect::from_min_size(
                            pos2(inner_rect.right() - 65.0, inner_rect.top() + 6.0),
                            vec2(55.0, 22.0),
                        );
                        ui.scope_builder(egui::UiBuilder::new().max_rect(action_rect), |ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing = vec2(4.0, 0.0);
                                if !is_current
                                    && ui
                                        .small_button(
                                            RichText::new(egui_phosphor::regular::PLAY)
                                                .size(10.0)
                                                .color(crate::ui::theme::palette().primary),
                                        )
                                        .clicked()
                                {
                                    track_to_play = Some(track.clone());
                                }
                                if ui
                                    .small_button(
                                        RichText::new(egui_phosphor::regular::X)
                                            .size(10.0)
                                            .color(crate::ui::theme::palette().text_2),
                                    )
                                    .clicked()
                                {
                                    track_to_remove = Some(track.instance_id.clone());
                                }
                            });
                        });
                    }

                    if row_resp.double_clicked() {
                        track_to_play = Some(track.clone());
                    }
                }
            });

        // Apply mutations outside the loop
        if let Some((from, to)) = reorder_action {
            if let Ok(mut q) = state.queue.lock() {
                let _ = q.reorder(from, to);
            }
        }

        if let Some(instance_id) = track_to_remove {
            if let Ok(mut q) = state.queue.lock() {
                let _ = q.remove_track(&instance_id);
            }
        }

        if let Some(track) = track_to_play {
            if let Ok(mut q) = state.queue.lock() {
                let _ = q.jump_to_instance_id(track.instance_id.clone());
            }
            lyria_core::playback::play_queue_track(state, &track);
        }
    });
}

fn truncate_str(s: &str, max_chars: usize) -> String {
    if s.chars().count() > max_chars {
        let mut truncated: String = s.chars().take(max_chars.saturating_sub(1)).collect();
        truncated.push('…');
        truncated
    } else {
        s.to_string()
    }
}
