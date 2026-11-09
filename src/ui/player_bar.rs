use egui::{vec2, Align, Align2, Button, Color32, Layout, Response, RichText, Sense, Ui};
use lyria_core::AppState;
use lyria_core::audio::AudioCommand;
use lyria_core::queue::{QueueMode, QueueTrack, RepeatMode, TrackSourceInfo};
use super::seekbar::{audio_seekbar, format_timestamp, SeekbarState};
use super::sidebar::ActiveTab;
use super::theme::{
    ACCENT_AMBER, ACCENT_AMBER_MUTED, BORDER_SUBTLE, PLAYING_CORAL, SURFACE_ACTIVE,
    SURFACE_ELEVATED, TEXT_MUTED, TEXT_PRIMARY,
};

pub fn render_player_bar(
    ui: &mut Ui,
    state: &AppState,
    seekbar_state: &mut SeekbarState,
    volume: &mut f32,
    is_muted: &mut bool,
    active_tab: &mut ActiveTab,
) {
    let is_playing = state.shared_audio.is_playing.load(std::sync::atomic::Ordering::Relaxed);
    let pos_ms = state.shared_audio.position_ms.load(std::sync::atomic::Ordering::Relaxed);
    let dur_ms = state.shared_audio.duration_ms.load(std::sync::atomic::Ordering::Relaxed);
    let current_secs = pos_ms as f64 / 1000.0;
    let duration_secs = dur_ms as f64 / 1000.0;

    let (current_track, repeat_mode, shuffle_enabled, queue_len) = {
        if let Ok(q) = state.queue.lock() {
            (q.current_track().cloned(), q.repeat_mode, q.mode == QueueMode::Shuffle, q.length())
        } else {
            (None, RepeatMode::Off, false, 0)
        }
    };

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing = vec2(12.0, 0.0);

        // 1. Left Section: Current Playing Metadata (30% available width)
        let left_w = (ui.available_width() * 0.28).max(180.0);
        ui.allocate_ui(vec2(left_w, 64.0), |ui| {
            ui.vertical(|ui| {
                ui.add_space(8.0);
                if let Some(track) = &current_track {
                    ui.label(
                        RichText::new(&track.title)
                            .size(13.0)
                            .strong()
                            .color(TEXT_PRIMARY),
                    );

                    let artist_str = track.artist.as_deref().unwrap_or("Unknown Artist");
                    ui.label(RichText::new(artist_str).size(11.0).color(TEXT_MUTED));

                    let badge_text = match &track.source {
                        TrackSourceInfo::Local { .. } => "LOCAL",
                        TrackSourceInfo::Remote { provider_id, .. } => provider_id.as_str(),
                    };
                    ui.label(
                        RichText::new(format!("[{badge_text}]"))
                            .size(9.0)
                            .color(ACCENT_AMBER_MUTED),
                    );
                } else {
                    ui.label(RichText::new("Lyria Idle").size(13.0).strong().color(TEXT_MUTED));
                    ui.label(RichText::new("Select a track to play").size(11.0).color(TEXT_MUTED));
                }
            });
        });

        // 2. Center Section: Transport Controls & Seekbar (Remaining center space)
        let right_controls_w = 230.0;
        let center_w = (ui.available_width() - right_controls_w).max(240.0);
        ui.allocate_ui(vec2(center_w, 64.0), |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(4.0);

                // Transport Buttons Row
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing = vec2(8.0, 0.0);

                    // Shuffle Toggle
                    let shuffle_color = if shuffle_enabled { ACCENT_AMBER } else { TEXT_MUTED };
                    if icon_btn(ui, "🔀", shuffle_color).clicked() {
                        if let Ok(mut q) = state.queue.lock() {
                            let _ = q.set_shuffle(!shuffle_enabled);
                        }
                    }

                    // Previous Track Button
                    if icon_btn(ui, "⏮", TEXT_PRIMARY).clicked() {
                        skip_prev(state);
                    }

                    // Play / Pause Prominent Pill Button
                    let play_sym = if is_playing { "⏸" } else { "▶" };
                    let play_btn = Button::new(RichText::new(play_sym).size(15.0).strong().color(TEXT_PRIMARY))
                        .fill(if is_playing { PLAYING_CORAL } else { ACCENT_AMBER })
                        .rounding(egui::Rounding::same(16.0))
                        .min_size(vec2(36.0, 32.0));

                    if ui.add(play_btn).clicked() {
                        if let Ok(tx) = state.audio_tx.lock() {
                            if is_playing {
                                let _ = tx.send(AudioCommand::Pause);
                            } else {
                                let _ = tx.send(AudioCommand::Play);
                            }
                        }
                    }

                    // Next Track Button
                    if icon_btn(ui, "⏭", TEXT_PRIMARY).clicked() {
                        skip_next(state);
                    }

                    // Repeat Mode Toggle (Off -> All -> One -> Off)
                    let (repeat_sym, repeat_color) = match repeat_mode {
                        RepeatMode::Off => ("🔁", TEXT_MUTED),
                        RepeatMode::All => ("🔁", ACCENT_AMBER),
                        RepeatMode::One => ("🔂", ACCENT_AMBER),
                    };
                    if icon_btn(ui, repeat_sym, repeat_color).clicked() {
                        if let Ok(mut q) = state.queue.lock() {
                            q.repeat_mode = match repeat_mode {
                                RepeatMode::Off => RepeatMode::All,
                                RepeatMode::All => RepeatMode::One,
                                RepeatMode::One => RepeatMode::Off,
                            };
                        }
                    }

                    // Stop Button
                    if icon_btn(ui, "⏹", TEXT_MUTED).clicked() {
                        if let Ok(tx) = state.audio_tx.lock() {
                            let _ = tx.send(AudioCommand::Stop);
                        }
                    }
                });

                ui.add_space(2.0);

                // Seekbar & Time Row
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing = vec2(6.0, 0.0);

                    // Current Time Label
                    let cur_str = if seekbar_state.is_scrubbing {
                        format_timestamp(seekbar_state.scrub_time_secs)
                    } else {
                        format_timestamp(current_secs)
                    };
                    ui.label(RichText::new(cur_str).size(10.0).color(TEXT_MUTED));

                    // Seekbar with Scrub Hysteresis
                    let outcome = audio_seekbar(ui, seekbar_state, current_secs, duration_secs);
                    if let Some(seek_target) = outcome.committed_seek_secs {
                        if let Ok(tx) = state.audio_tx.lock() {
                            let _ = tx.send(AudioCommand::Seek(seek_target));
                        }
                    }

                    // Duration Label
                    ui.label(RichText::new(format_timestamp(duration_secs)).size(10.0).color(TEXT_MUTED));
                });
            });
        });

        // 3. Right Section: Volume & Audio Utilities (Right-aligned)
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.add_space(8.0);

            // Volume Slider
            let prev_vol = *volume;
            let slider = egui::Slider::new(volume, 0.0..=1.0)
                .show_value(false)
                .step_by(0.01);
            let resp = ui.add_sized(vec2(75.0, 16.0), slider);

            if (resp.changed() || (*volume != prev_vol)) && !*is_muted {
                if let Ok(tx) = state.audio_tx.lock() {
                    let _ = tx.send(AudioCommand::SetVolume(*volume));
                }
            }

            // Mute Button Toggle
            let mute_icon = if *is_muted || *volume == 0.0 { "🔇" } else { "🔊" };
            if icon_btn(ui, mute_icon, if *is_muted { ACCENT_AMBER } else { TEXT_PRIMARY }).clicked() {
                *is_muted = !*is_muted;
                if let Ok(tx) = state.audio_tx.lock() {
                    let _ = tx.send(AudioCommand::SetMute(*is_muted));
                }
            }

            // Queue Toggle Button (matching SvelteKit PlayerBar ListNumbers)
            let is_queue = *active_tab == ActiveTab::Queue;
            let queue_color = if is_queue { ACCENT_AMBER } else { TEXT_PRIMARY };
            let queue_resp = if queue_len > 0 {
                let (rect, resp) = ui.allocate_exact_size(vec2(36.0, 26.0), Sense::click());
                if ui.is_rect_visible(rect) {
                    let is_hovered = resp.hovered();
                    let bg = if is_hovered || is_queue { SURFACE_ACTIVE } else { Color32::TRANSPARENT };
                    ui.painter().rect_filled(rect, 4.0, bg);
                    if is_queue {
                        ui.painter().rect_stroke(rect, 4.0, egui::Stroke::new(1.0_f32, ACCENT_AMBER_MUTED));
                    }
                    ui.painter().text(
                        rect.center(),
                        Align2::CENTER_CENTER,
                        format!("≡{queue_len}"),
                        egui::FontId::proportional(11.0),
                        queue_color,
                    );
                }
                resp
            } else {
                icon_btn(ui, "≡", queue_color)
            };
            if queue_resp.on_hover_text("Up Next / Queue").clicked() {
                if is_queue {
                    *active_tab = ActiveTab::Library;
                } else {
                    *active_tab = ActiveTab::Queue;
                }
            }
        });
    });
}

fn icon_btn(ui: &mut Ui, symbol: &str, color: Color32) -> Response {
    let desired_size = vec2(28.0, 26.0);
    let (rect, response) = ui.allocate_exact_size(desired_size, Sense::click());

    if ui.is_rect_visible(rect) {
        let is_hovered = response.hovered();
        let bg = if is_hovered {
            SURFACE_ACTIVE
        } else {
            SURFACE_ELEVATED
        };

        ui.painter().rect_filled(rect, 4.0, bg);
        ui.painter().rect_stroke(rect, 4.0, egui::Stroke::new(1.0_f32, BORDER_SUBTLE));
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            symbol,
            egui::FontId::proportional(12.0),
            color,
        );
    }

    response
}

pub fn play_queue_track(state: &AppState, track: &QueueTrack) {
    let source = match &track.source {
        TrackSourceInfo::Local { file_path, .. } => {
            lyria_core::audio::TrackSource::Local(std::path::PathBuf::from(file_path))
        }
        TrackSourceInfo::Remote { stream_url, .. } => {
            if let Some(url_str) = stream_url {
                if let Ok(url) = url::Url::parse(url_str.as_str()) {
                    lyria_core::audio::TrackSource::Remote(url, None)
                } else {
                    return;
                }
            } else {
                return;
            }
        }
    };

    let title = track.title.clone();
    let artist = track.artist.clone();
    let duration_hint = match &track.source {
        TrackSourceInfo::Remote { duration_ms, .. } => duration_ms.as_ref().copied(),
        _ => None,
    };

    if let Ok(tx) = state.audio_tx.lock() {
        let _ = tx.send(AudioCommand::Load {
            source,
            title,
            artist,
            album: None,
            duration_hint,
        });
    }
}

pub fn skip_next(state: &AppState) {
    let next_track = {
        if let Ok(mut q) = state.queue.lock() {
            q.next().ok().flatten()
        } else {
            None
        }
    };
    if let Some(track) = next_track {
        play_queue_track(state, &track);
    }
}

pub fn skip_prev(state: &AppState) {
    let prev_track = {
        if let Ok(mut q) = state.queue.lock() {
            q.prev().ok().flatten()
        } else {
            None
        }
    };
    if let Some(track) = prev_track {
        play_queue_track(state, &track);
    }
}
