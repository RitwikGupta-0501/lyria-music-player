use egui::{
    pos2, vec2, Align2, Color32, CornerRadius, FontId, Rect, RichText, Sense, Stroke,
    Ui,
};
use std::sync::atomic::Ordering;

use lyria_core::AppState;
use lyria_core::db::canonical::FederatedTrack;
use crate::ui::explore::image_cache::RemoteImageCache;
use crate::ui::home::icons::HomeIcons;
use crate::ui::home::state::HomeViewState;


pub fn render_quick_picks(
    ui: &mut Ui,
    state: &AppState,
    home_state: &mut HomeViewState,
    icons: &HomeIcons,
    image_cache: &mut RemoteImageCache,
) {
    let quick_picks = home_state
        .local_shelves
        .as_ref()
        .map(|s| s.quick_picks.clone())
        .unwrap_or_default();

    if quick_picks.is_empty() && home_state.phase1_loaded {
        return;
    }

    let is_playing_global = state.shared_audio.is_playing.load(Ordering::Relaxed);
    let current_track_key = state.queue.lock().ok().and_then(|q| {
        q.current_track().map(|t| {
            let title = t.title.trim().to_lowercase();
            let artist = t.artist.as_deref().unwrap_or("").trim().to_lowercase();
            format!("{}::{}", artist, title)
        })
    });

    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing = vec2(0.0, 14.0);

        // Section Title Row
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 0.0);
            let icon_size = 20.0;
            let (icon_rect, _) = ui.allocate_exact_size(vec2(icon_size, icon_size), Sense::hover());
            ui.painter().text(
                icon_rect.center(),
                Align2::CENTER_CENTER,
                icons.lightning_fill,
                FontId::proportional(icon_size),
                crate::ui::theme::palette().primary,
            );
            ui.label(
                RichText::new("Quick Picks")
                    .size(20.0)
                    .strong()
                    .color(crate::ui::theme::palette().text_1),
            );
        });

        // 3x3 Grid of channel pills
        let avail_width = ui.available_width();
        let cols = if avail_width < 600.0 {
            1
        } else if avail_width < 900.0 {
            2
        } else {
            3
        };

        let spacing = 10.0_f32;
        let col_w = ((avail_width - spacing * (cols as f32 - 1.0)) / cols as f32).max(180.0);
        let pill_h = 58.0_f32;

        let display_tracks: Vec<FederatedTrack> = quick_picks.into_iter().take(9).collect();
        let ctx = ui.ctx().clone();

        let mut clicked_track: Option<FederatedTrack> = None;
        let mut toggled_like_track: Option<FederatedTrack> = None;

        let time = ui.input(|i| i.time);

        egui::Grid::new("quick_picks_grid")
            .spacing(vec2(spacing, spacing))
            .show(ui, |ui| {
                for (idx, song) in display_tracks.iter().enumerate() {
                    let song_key = format!(
                        "{}::{}",
                        song.artist.trim().to_lowercase(),
                        song.title.trim().to_lowercase()
                    );
                    let is_active = current_track_key.as_deref() == Some(&song_key);
                    let is_track_playing = is_active && is_playing_global;

                    let (rect, resp) =
                        ui.allocate_exact_size(vec2(col_w, pill_h), Sense::click());
                    let hovered = resp.hovered();

                    // Pill background & border styling
                    let bg_color = if is_active {
                        Color32::from_rgba_unmultiplied(crate::ui::theme::palette().primary_dark.r(), crate::ui::theme::palette().primary_dark.g(), crate::ui::theme::palette().primary_dark.b(), 28)
                    } else if hovered {
                        Color32::from_rgba_unmultiplied(28, 28, 34, 255)
                    } else {
                        Color32::from_rgba_unmultiplied(20, 20, 22, 230)
                    };

                    let border_color = if is_active {
                        Color32::from_rgba_unmultiplied(crate::ui::theme::palette().primary_dark.r(), crate::ui::theme::palette().primary_dark.g(), crate::ui::theme::palette().primary_dark.b(), 110)
                    } else if hovered {
                        Color32::from_rgba_unmultiplied(crate::ui::theme::palette().primary_dark.r(), crate::ui::theme::palette().primary_dark.g(), crate::ui::theme::palette().primary_dark.b(), 70)
                    } else {
                        Color32::from_rgba_unmultiplied(255, 255, 255, 14)
                    };

                    ui.painter().rect_filled(rect, CornerRadius::same(10), bg_color);
                    ui.painter()
                        .rect_stroke(rect, CornerRadius::same(10), Stroke::new(1.0_f32, border_color), egui::StrokeKind::Inside);

                    // 1. Artwork on left (48x48)
                    let art_size = 48.0_f32;
                    let art_rect = Rect::from_min_size(
                        pos2(rect.min.x + 5.0, rect.center().y - art_size / 2.0),
                        vec2(art_size, art_size),
                    );

                    let art_tex = song
                        .cover_art_url
                        .as_deref()
                        .and_then(|url| image_cache.get_or_request(&ctx, url));

                    if let Some(tex) = art_tex {
                        ui.painter().image(
                            tex.id(),
                            art_rect,
                            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                            Color32::WHITE,
                        );
                    } else {
                        ui.painter().rect_filled(
                            art_rect,
                            CornerRadius::same(6),
                            crate::ui::theme::palette().surface_elevated,
                        );
                        let icon_size = 22.0;
                        ui.painter().text(
                            art_rect.center(),
                            Align2::CENTER_CENTER,
                            icons.disc,
                            FontId::proportional(icon_size),
                            Color32::from_rgba_unmultiplied(255, 255, 255, 60),
                        );
                    }

                    // Playing equalizer overlay or Hover play overlay
                    if is_track_playing {
                        ui.painter().rect_filled(
                            art_rect,
                            CornerRadius::same(6),
                            Color32::from_rgba_unmultiplied(0, 0, 0, 130),
                        );
                        // Draw 3 bouncing bars
                        let bar_w = 3.0_f32;
                        let gap = 2.0_f32;
                        let center_x = art_rect.center().x;
                        let bottom_y = art_rect.center().y + 8.0;

                        for bar_idx in 0..3 {
                            let phase = time * 8.0 + (bar_idx as f64) * 1.5;
                            let h = 4.0 + (phase.sin().abs() as f32) * 12.0;
                            let bx = center_x - (bar_w * 1.5 + gap) + (bar_idx as f32) * (bar_w + gap);
                            let bar_rect = Rect::from_min_max(
                                pos2(bx, bottom_y - h),
                                pos2(bx + bar_w, bottom_y),
                            );
                            ui.painter().rect_filled(bar_rect, CornerRadius::same(1), crate::ui::theme::palette().primary);
                        }
                    } else if hovered {
                        ui.painter().rect_filled(
                            art_rect,
                            CornerRadius::same(6),
                            Color32::from_rgba_unmultiplied(0, 0, 0, 110),
                        );
                        let p_icon_size = 16.0;
                        ui.painter().text(
                            art_rect.center(),
                            Align2::CENTER_CENTER,
                            icons.play_fill,
                            FontId::proportional(p_icon_size),
                            Color32::WHITE,
                        );
                    }

                    // 2. Trailing heart button on right (30x30)
                    let heart_rect = Rect::from_center_size(
                        pos2(rect.right() - 20.0, rect.center().y),
                        vec2(28.0, 28.0),
                    );
                    let heart_resp =
                        ui.interact(heart_rect, ui.scope_id().with(("qp_like", idx)), Sense::click());
                    let heart_hovered = heart_resp.hovered();

                    let heart_glyph = if song.liked {
                        icons.heart_fill
                    } else {
                        icons.heart_regular
                    };
                    let heart_tint = if song.liked {
                        crate::ui::theme::palette().primary
                    } else if heart_hovered {
                        Color32::WHITE
                    } else {
                        Color32::from_rgba_unmultiplied(255, 255, 255, 80)
                    };

                    let heart_icon_size = 15.0;
                    let font_family = if song.liked {
                        egui::FontFamily::Name("phosphor-fill".into())
                    } else {
                        egui::FontFamily::Proportional
                    };
                    ui.painter().text(
                        heart_rect.center(),
                        Align2::CENTER_CENTER,
                        heart_glyph,
                        FontId::new(heart_icon_size, font_family),
                        heart_tint,
                    );

                    if heart_resp.clicked() {
                        toggled_like_track = Some(song.clone());
                    }

                    // 3. Middle: Title & Artist + Duration
                    let text_left = art_rect.right() + 10.0;
                    let text_right = heart_rect.left() - 6.0;
                    let text_w = (text_right - text_left).max(20.0);

                    let title_color = if is_active {
                        crate::ui::theme::palette().primary
                    } else if hovered {
                        Color32::WHITE
                    } else {
                        Color32::from_rgb(240, 240, 243)
                    };

                    let title_pos = pos2(text_left, rect.center().y - 14.0);
                    let max_title_chars = (text_w / 7.2) as usize;
                    ui.painter().text(
                        title_pos,
                        Align2::LEFT_TOP,
                        truncate_chars(&song.title, max_title_chars),
                        FontId::proportional(13.5),
                        title_color,
                    );

                    let sub_pos = pos2(text_left, rect.center().y + 2.0);
                    let duration_str = song
                        .duration_ms
                        .map(format_duration_ms)
                        .unwrap_or_default();

                    let sub_text = if !duration_str.is_empty() {
                        format!("{} • {}", truncate_chars(&song.artist, 16), duration_str)
                    } else {
                        truncate_chars(&song.artist, 20)
                    };

                    ui.painter().text(
                        sub_pos,
                        Align2::LEFT_TOP,
                        sub_text,
                        FontId::proportional(11.5),
                        crate::ui::theme::palette().text_2,
                    );

                    // Card click (if heart wasn't clicked)
                    if resp.clicked() && !heart_resp.clicked() {
                        clicked_track = Some(song.clone());
                    }

                    if (idx + 1) % cols == 0 {
                        ui.end_row();
                    }
                }
            });

        if let Some(track) = clicked_track {
            home_state.play_federated_track(state, &track);
        }

        if let Some(track) = toggled_like_track {
            home_state.toggle_like(state, &track);
        }
    });
}

fn truncate_chars(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        s.to_string()
    } else {
        let truncated: String = s.chars().take(max_chars.saturating_sub(1)).collect();
        format!("{}…", truncated)
    }
}

fn format_duration_ms(ms: u64) -> String {
    let total_secs = ms / 1000;
    let mins = total_secs / 60;
    let secs = total_secs % 60;
    format!("{}:{:02}", mins, secs)
}
