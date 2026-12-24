use std::time::Instant;

use egui::{
    pos2, vec2, Align2, Color32, CornerRadius, DragAndDrop, FontId, Frame, Id, Layout, Margin,
    Rect, RichText, ScrollArea, Sense, Stroke, Ui,
};
use lyria_core::queue::QueueTrack;
use lyria_core::AppState;
use tokio::sync::oneshot;

use crate::ui::components::ConfirmationModal;
use crate::ui::library::LibraryViewState;
use crate::ui::player_bar::play_queue_track;
use crate::ui::theme;

#[derive(Default)]
pub struct QueueDrawerState {
    pub show_clear_confirm: bool,
    pub show_save_modal: bool,
    pub save_playlist_name: String,
    pub is_saving: bool,
    pub save_error: Option<String>,
    pub just_reordered_index: Option<(usize, Instant)>,
    pending_save_rx: Option<oneshot::Receiver<Result<i64, String>>>,
}

impl QueueDrawerState {
    pub fn poll(&mut self, ctx: &egui::Context, state: &AppState, library_state: &mut LibraryViewState) {
        if let Some((_, at)) = self.just_reordered_index {
            if at.elapsed().as_secs_f32() >= 0.4 {
                self.just_reordered_index = None;
            }
        }

        if let Some(mut rx) = self.pending_save_rx.take() {
            match rx.try_recv() {
                Ok(Ok(_playlist_id)) => {
                    self.is_saving = false;
                    self.show_save_modal = false;
                    self.save_error = None;
                    library_state.refresh(state);
                    library_state.show_toast("Queue saved as playlist", false);
                    ctx.request_repaint();
                }
                Ok(Err(err)) => {
                    self.is_saving = false;
                    self.save_error = Some(err);
                    ctx.request_repaint();
                }
                Err(oneshot::error::TryRecvError::Empty) => {
                    self.pending_save_rx = Some(rx);
                }
                Err(oneshot::error::TryRecvError::Closed) => {
                    self.is_saving = false;
                    self.save_error = Some("Save task terminated unexpectedly.".to_string());
                    ctx.request_repaint();
                }
            }
        }
    }

    pub fn needs_repaint(&self) -> bool {
        self.just_reordered_index.is_some() || self.pending_save_rx.is_some()
    }

    pub fn open_save_modal(&mut self) {
        let secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let hh = (secs / 3600) % 24;
        let mm = (secs / 60) % 60;
        self.save_playlist_name = format!("Queue Mix ({hh:02}:{mm:02})");
        self.save_error = None;
        self.show_save_modal = true;
    }

    fn trigger_save_playlist(&mut self, state: &AppState, name: String, tracks: Vec<QueueTrack>) {
        if self.is_saving || tracks.is_empty() {
            return;
        }
        let trimmed = name.trim().to_string();
        if trimmed.is_empty() {
            self.save_error = Some("Playlist name cannot be empty.".to_string());
            return;
        }

        self.is_saving = true;
        self.save_error = None;
        let (tx, rx) = oneshot::channel();
        self.pending_save_rx = Some(rx);

        let state_clone = state.clone();
        state.tokio_handle.spawn(async move {
            let res = lyria_core::save_queue_as_playlist(&state_clone, trimmed, tracks).await;
            let _ = tx.send(res);
            state_clone.wake_ui();
        });
    }
}

/// Exact 1:1 port of SvelteKit `QueueSidebar.svelte`.
pub fn render_queue_pane(
    ui: &mut Ui,
    state: &AppState,
    queue_state: &mut QueueDrawerState,
) {
    let palette = theme::palette();
    let is_playing_audio = state
        .shared_audio
        .is_playing
        .load(std::sync::atomic::Ordering::Relaxed);

    let (tracks, current_instance_id, current_pos) = {
        if let Ok(q) = state.queue.lock() {
            let list = q.get_all().to_vec();
            let cur_id = q.current_track().map(|t| t.instance_id.clone());
            let pos = q.current_position;
            (list, cur_id, pos)
        } else {
            (Vec::new(), None, 0)
        }
    };

    // Sub-header (QueueSidebar.svelte: padding 20px, uppercase "QUEUE", Bookmark + Trash)
    Frame::NONE
        .inner_margin(Margin::symmetric(20, 16))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("QUEUE")
                        .size(12.5)
                        .strong()
                        .color(palette.text_2),
                );

                ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    if !tracks.is_empty() {
                        if render_sub_icon_btn(
                            ui,
                            "queue_drawer_clear_btn",
                            egui_phosphor::bold::TRASH,
                            "Clear queue",
                            queue_state.is_saving,
                        ) {
                            queue_state.show_clear_confirm = true;
                        }
                        if render_sub_icon_btn(
                            ui,
                            "queue_drawer_save_btn",
                            egui_phosphor::bold::BOOKMARK_SIMPLE,
                            "Save queue as playlist",
                            queue_state.is_saving,
                        ) {
                            queue_state.open_save_modal();
                        }
                    }
                });
            });
        });

    // Sub-header divider
    let sep_y = ui.cursor().top();
    let sep_rect = ui.max_rect();
    ui.painter().line_segment(
        [pos2(sep_rect.left(), sep_y), pos2(sep_rect.right(), sep_y)],
        Stroke::new(1.0_f32, palette.border_subtle),
    );
    ui.add_space(1.0);

    // Empty state (QueueSidebar.svelte)
    if tracks.is_empty() {
        ui.vertical_centered(|ui| {
            ui.add_space((ui.available_height() * 0.35).max(40.0));
            ui.label(
                RichText::new("Queue is empty")
                    .size(13.6)
                    .strong()
                    .color(palette.text_2),
            );
            ui.add_space(6.0);
            ui.add_sized(
                vec2(200.0, 36.0),
                egui::Label::new(
                    RichText::new("Play an album or playlist to populate it.")
                        .size(12.0)
                        .color(palette.text_3),
                )
                .wrap(),
            );
        });
        return;
    }

    let mut track_to_play: Option<QueueTrack> = None;
    let mut reorder_action: Option<(usize, usize)> = None;
    let dragged_index = DragAndDrop::payload::<usize>(ui.ctx()).map(|p| *p);
    let row_height = 52.0_f32;
    let now = ui.input(|i| i.time);

    ScrollArea::vertical()
        .id_salt("right_drawer_queue_scroll")
        .auto_shrink([false, false])
        .show_rows(ui, row_height, tracks.len(), |ui, row_range| {
            ui.spacing_mut().item_spacing.y = 0.0;

            for row_idx in row_range {
                let track = &tracks[row_idx];
                let is_current = current_instance_id.as_deref() == Some(&track.instance_id);
                let is_past = current_instance_id.is_some() && row_idx < current_pos && !is_current;
                let is_dragging = dragged_index == Some(row_idx);

                let (rect, row_resp) = ui.allocate_exact_size(
                    vec2(ui.available_width(), row_height),
                    Sense::click_and_drag(),
                );

                if row_resp.drag_started() {
                    DragAndDrop::set_payload(ui.ctx(), row_idx);
                }

                // Just-reordered highlight pulse
                let pulse_alpha = queue_state
                    .just_reordered_index
                    .filter(|(idx, _)| *idx == row_idx)
                    .map(|(_, at)| (1.0 - at.elapsed().as_secs_f32() / 0.35).clamp(0.0, 1.0))
                    .unwrap_or(0.0);

                // Row background
                let painter = ui.painter();
                if pulse_alpha > 0.0 {
                    let c = palette.primary;
                    painter.rect_filled(
                        rect,
                        CornerRadius::ZERO,
                        Color32::from_rgba_unmultiplied(
                            c.r(),
                            c.g(),
                            c.b(),
                            (pulse_alpha * 36.0) as u8,
                        ),
                    );
                } else if is_current || row_resp.hovered() {
                    painter.rect_filled(rect, CornerRadius::ZERO, palette.surface_hover);
                }

                let row_alpha = if is_dragging {
                    0.25_f32
                } else if is_past {
                    0.45_f32
                } else {
                    1.0_f32
                };
                let fade_color = |c: Color32| {
                    Color32::from_rgba_unmultiplied(
                        c.r(),
                        c.g(),
                        c.b(),
                        (c.a() as f32 * row_alpha) as u8,
                    )
                };

                if row_resp.hovered() && dragged_index.is_none() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }

                // Column 1: 28px Track # / EqualizerWave / Pause icon
                let num_rect = Rect::from_min_size(
                    pos2(rect.left() + 20.0, rect.top()),
                    vec2(28.0, rect.height()),
                );
                if is_current {
                    if is_playing_audio {
                        paint_equalizer_wave(painter, num_rect.center(), now, palette.primary);
                    } else {
                        painter.text(
                            num_rect.center(),
                            Align2::CENTER_CENTER,
                            egui_phosphor::bold::PAUSE,
                            FontId::proportional(15.0),
                            fade_color(palette.primary),
                        );
                    }
                } else {
                    painter.text(
                        num_rect.center(),
                        Align2::CENTER_CENTER,
                        format!("{}", row_idx + 1),
                        FontId::proportional(11.5),
                        fade_color(palette.text_3),
                    );
                }

                // Column 2: Title + Artist stacked
                let text_left = num_rect.right() + 14.0;
                let text_right = rect.right() - 48.0;
                let text_w = (text_right - text_left).max(40.0);
                let text_clip = Rect::from_min_max(
                    pos2(text_left, rect.top()),
                    pos2(text_left + text_w, rect.bottom()),
                );
                let text_painter = ui.painter_at(text_clip);

                let title_color = if is_current {
                    palette.primary
                } else {
                    palette.text_1
                };
                text_painter.text(
                    pos2(text_left, rect.center().y - 8.5),
                    Align2::LEFT_CENTER,
                    &track.title,
                    FontId::proportional(12.8),
                    fade_color(title_color),
                );

                let artist_text = track.artist.as_deref().unwrap_or("Unknown");
                text_painter.text(
                    pos2(text_left, rect.center().y + 8.5),
                    Align2::LEFT_CENTER,
                    artist_text,
                    FontId::proportional(11.2),
                    fade_color(palette.text_3),
                );

                // Column 3: Hover-revealed drag handle
                if row_resp.hovered() || is_dragging {
                    let handle_center = pos2(rect.right() - 28.0, rect.center().y);
                    painter.text(
                        handle_center,
                        Align2::CENTER_CENTER,
                        egui_phosphor::bold::DOTS_SIX_VERTICAL,
                        FontId::proportional(15.0),
                        fade_color(if is_dragging {
                            palette.text_1
                        } else {
                            palette.text_3
                        }),
                    );
                }

                // Precision glowing insertion line + 6×6 dot cap (QueueSidebar.svelte)
                if let Some(src_idx) = dragged_index {
                    if row_resp.hovered() && src_idx != row_idx {
                        if let Some(ptr_pos) = row_resp.interact_pointer_pos() {
                            let is_upper = ptr_pos.y < rect.center().y;
                            let line_y = if is_upper {
                                rect.top() + 1.0
                            } else {
                                rect.bottom() - 1.0
                            };
                            let line_start = pos2(rect.left() + 20.0, line_y);
                            let line_end = pos2(rect.right() - 20.0, line_y);
                            painter.line_segment(
                                [line_start, line_end],
                                Stroke::new(2.0_f32, palette.primary),
                            );
                            painter.circle_filled(line_start, 3.0, palette.primary);

                            if ui.input(|i| i.pointer.any_released()) {
                                let target = if is_upper {
                                    if src_idx < row_idx {
                                        row_idx - 1
                                    } else {
                                        row_idx
                                    }
                                } else if src_idx < row_idx {
                                    row_idx
                                } else {
                                    row_idx + 1
                                };
                                reorder_action = Some((src_idx, target));
                            }
                        }
                    }
                }

                if row_resp.clicked() && dragged_index.is_none() {
                    track_to_play = Some(track.clone());
                }
            }

            // Bottom scroll breathing room for floating player bar
            ui.add_space(120.0);
        });

    if ui.input(|i| i.pointer.any_released()) {
        DragAndDrop::clear_payload(ui.ctx());
    }

    if let Some(track) = track_to_play {
        play_queue_track(state, &track);
    }

    if let Some((from_idx, to_idx)) = reorder_action {
        let clamped_to = to_idx.min(tracks.len().saturating_sub(1));
        if from_idx != clamped_to {
            if let Ok(mut q) = state.queue.lock() {
                if q.reorder(from_idx, clamped_to).is_ok() {
                    queue_state.just_reordered_index = Some((clamped_to, Instant::now()));
                }
            }
        }
    }
}

/// Renders the Clear Queue confirmation modal and Save Queue as Playlist modal.
pub fn render_queue_modals(
    ctx: &egui::Context,
    state: &AppState,
    queue_state: &mut QueueDrawerState,
) {
    if queue_state.show_clear_confirm {
        let mut open = true;
        let confirmed = ConfirmationModal::show(
            ctx,
            &mut open,
            "Clear Queue",
            "Remove all tracks from the current play queue?",
            Some(egui_phosphor::bold::TRASH),
            "Clear Queue",
            false,
        );

        if confirmed {
            if let Ok(mut q) = state.queue.lock() {
                let _ = q.clear();
            }
            queue_state.show_clear_confirm = false;
        } else if !open {
            queue_state.show_clear_confirm = false;
        }
    }

    if queue_state.show_save_modal {
        let palette = theme::palette();
        let mut should_save = false;
        let mut should_close = false;

        egui::Area::new(Id::unique("save_queue_playlist_backdrop"))
            .order(egui::Order::Foreground)
            .fixed_pos(pos2(0.0, 0.0))
            .show(ctx, |ui| {
                let screen = ctx.viewport_rect();
                ui.allocate_exact_size(screen.size(), Sense::click());
                ui.painter()
                    .rect_filled(screen, CornerRadius::ZERO, Color32::from_black_alpha(150));
            });

        egui::Window::new("Save Queue as Playlist")
            .id(Id::unique("save_queue_playlist_modal"))
            .collapsible(false)
            .resizable(false)
            .title_bar(false)
            .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .fixed_size(vec2(380.0, 0.0))
            .frame(
                Frame::NONE
                    .fill(palette.surface_elevated)
                    .stroke(Stroke::new(1.0_f32, palette.border_medium))
                    .corner_radius(CornerRadius::same(14))
                    .inner_margin(Margin::same(24)),
            )
            .show(ctx, |ui| {
                ui.label(
                    RichText::new("Save Queue as Playlist")
                        .size(16.0)
                        .strong()
                        .color(palette.text_1),
                );
                ui.add_space(12.0);

                let resp = ui.add_sized(
                    vec2(ui.available_width(), 36.0),
                    egui::TextEdit::singleline(&mut queue_state.save_playlist_name)
                        .hint_text("Playlist name...")
                        .margin(Margin::symmetric(12, 8)),
                );
                if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    should_save = true;
                }
                if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    should_close = true;
                }

                if let Some(ref err) = queue_state.save_error {
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(err)
                            .size(12.0)
                            .color(theme::DANGER_NORMAL),
                    );
                }

                ui.add_space(18.0);
                ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;

                    let save_label = if queue_state.is_saving {
                        "Saving..."
                    } else {
                        "Save Playlist"
                    };
                    let save_btn = ui.add_enabled(
                        !queue_state.is_saving,
                        egui::Button::new(
                            RichText::new(save_label)
                                .size(13.0)
                                .strong()
                                .color(palette.bg_app),
                        )
                        .fill(palette.primary)
                        .corner_radius(CornerRadius::same(18))
                        .min_size(vec2(116.0, 34.0)),
                    );
                    if save_btn.clicked() {
                        should_save = true;
                    }

                    let cancel_btn = ui.add_enabled(
                        !queue_state.is_saving,
                        egui::Button::new(
                            RichText::new("Cancel")
                                .size(13.0)
                                .color(palette.text_2),
                        )
                        .fill(Color32::TRANSPARENT)
                        .stroke(Stroke::new(1.0_f32, palette.border_subtle))
                        .corner_radius(CornerRadius::same(18))
                        .min_size(vec2(84.0, 34.0)),
                    );
                    if cancel_btn.clicked() {
                        should_close = true;
                    }
                });
            });

        if should_save {
            let tracks = state
                .queue
                .lock()
                .map(|q| q.get_all().to_vec())
                .unwrap_or_default();
            let name = queue_state.save_playlist_name.clone();
            queue_state.trigger_save_playlist(state, name, tracks);
        } else if should_close {
            queue_state.show_save_modal = false;
            queue_state.save_error = None;
        }
    }
}

fn render_sub_icon_btn(
    ui: &mut Ui,
    id: &str,
    icon: &str,
    tooltip: &str,
    disabled: bool,
) -> bool {
    let palette = theme::palette();
    let sense = if disabled {
        Sense::hover()
    } else {
        Sense::click()
    };
    let (rect, resp) = ui.allocate_exact_size(vec2(26.0, 26.0), sense);
    let _ = id;
    if resp.hovered() && !disabled {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        ui.painter()
            .rect_filled(rect, CornerRadius::same(6), palette.surface_hover);
    }
    let tint = if disabled {
        Color32::from_rgba_unmultiplied(palette.text_3.r(), palette.text_3.g(), palette.text_3.b(), 120)
    } else if resp.hovered() {
        palette.text_1
    } else {
        palette.text_3
    };
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        icon,
        FontId::proportional(15.0),
        tint,
    );
    resp.on_hover_text(tooltip).clicked() && !disabled
}

/// Exact 1:1 port of SvelteKit `EqualizerWave.svelte` (4 bars, 18×14px, 3px width, staggered 1.2s pulse).
pub fn paint_equalizer_wave(painter: &egui::Painter, center: egui::Pos2, time_secs: f64, color: Color32) {
    let total_w = 18.0_f32;
    let max_h = 14.0_f32;
    let bar_w = 3.0_f32;
    let gap = 2.0_f32;
    let delays = [0.0_f64, 0.35_f64, 0.15_f64, 0.5_f64];
    let left_x = center.x - total_w * 0.5;
    let bottom_y = center.y + max_h * 0.5;

    for (i, delay) in delays.iter().enumerate() {
        let phase = ((time_secs + delay) / 1.2) * std::f64::consts::TAU;
        let t = (0.5 - 0.5 * phase.cos()) as f32; // 0..1 smooth ease-in-out
        let scale_y = 0.25 + 0.75 * t;
        let h = max_h * scale_y;
        let x = left_x + i as f32 * (bar_w + gap);
        let rect = Rect::from_min_max(pos2(x, bottom_y - h), pos2(x + bar_w, bottom_y));
        painter.rect_filled(rect, CornerRadius::same(2), color);
    }
}
