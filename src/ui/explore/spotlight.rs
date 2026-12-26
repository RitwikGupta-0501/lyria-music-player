use std::time::Instant;
use egui::{pos2, vec2, Align2, Color32, FontId, Rect, Sense, Stroke, Ui};
use lyria_core::AppState;
use lyria_core::queue::{QueueTrack, TrackSourceInfo};
use super::image_cache::RemoteImageCache;
use super::state::{ExploreIcons, ExploreState};
use crate::ui::player_bar::{paint_icon, play_queue_track};


pub fn render_spotlight_carousel(
    ui: &mut Ui,
    state: &AppState,
    explore_state: &mut ExploreState,
    icons: &ExploreIcons,
    image_cache: &mut RemoteImageCache,
) {
    if explore_state.spotlights.is_empty() {
        return;
    }

    // Auto-advance spotlight every 7 seconds when not hovered
    if !explore_state.is_spotlight_hovered
        && explore_state.last_spotlight_advance.elapsed().as_secs() >= 7
        && explore_state.spotlights.len() > 1
    {
        explore_state.active_spotlight_idx =
            (explore_state.active_spotlight_idx + 1) % explore_state.spotlights.len();
        explore_state.last_spotlight_advance = Instant::now();
    }

    let card_h = 280.0_f32;
    let available_w = ui.available_width();
    let (card_rect, card_resp) = ui.allocate_exact_size(vec2(available_w, card_h), Sense::hover());
    explore_state.is_spotlight_hovered = card_resp.hovered();

    let spot_idx = explore_state.active_spotlight_idx % explore_state.spotlights.len();
    let spot = &explore_state.spotlights[spot_idx];

    // Background: Deep dark base with subtle border and layered shadow
    ui.painter().rect_filled(card_rect, 16.0, Color32::from_rgb(20, 20, 23));
    ui.painter().rect_stroke(
        card_rect,
        16.0,
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 20)),
        egui::StrokeKind::Inside,
    );

    // Ambient cover art backdrop (dimmed subtle wash across the card)
    if let Some(art_url) = &spot.cover_art_url {
        if let Some(tex) = image_cache.get_or_request(ui.ctx(), art_url) {
            ui.painter().image(
                tex.id(),
                card_rect,
                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                Color32::from_rgba_unmultiplied(255, 255, 255, 28),
            );
        }
    }

    // Right Column: Album Artwork Container (200x200)
    let art_size = 200.0_f32;
    let art_x = card_rect.right() - art_size - 32.0;
    let art_y = card_rect.center().y - art_size / 2.0;
    let art_rect = Rect::from_min_size(pos2(art_x, art_y), vec2(art_size, art_size));

    ui.painter().rect_filled(art_rect, 12.0, crate::ui::theme::palette().surface_elevated);
    ui.painter().rect_stroke(
        art_rect,
        12.0,
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 30)),
        egui::StrokeKind::Inside,
    );

    if let Some(art_url) = &spot.cover_art_url {
        if let Some(tex) = image_cache.get_or_request(ui.ctx(), art_url) {
            ui.painter().image(
                tex.id(),
                art_rect.shrink(1.0),
                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                Color32::WHITE,
            );
        } else {
            paint_icon(
                ui.painter(),
                icons.disc,
                Rect::from_center_size(art_rect.center(), vec2(48.0, 48.0)),
                Color32::from_rgba_unmultiplied(255, 255, 255, 50),
            );
        }
    } else {
        paint_icon(
            ui.painter(),
            icons.disc,
            Rect::from_center_size(art_rect.center(), vec2(48.0, 48.0)),
            Color32::from_rgba_unmultiplied(255, 255, 255, 50),
        );
    }

    // Left Column: Editorial Content
    let content_left = card_rect.left() + 32.0;
    let content_right = art_x - 24.0;
    let content_w = (content_right - content_left).max(100.0);

    let mut cur_y = card_rect.top() + 34.0;

    // 1. Eyebrow: [Disc] FEATURED RELEASE (media banner always uses light ink over dark scrim)
    let p = crate::ui::theme::palette();
    let eyebrow_rect = Rect::from_min_size(pos2(content_left, cur_y), vec2(content_w, 18.0));
    paint_icon(
        ui.painter(),
        icons.disc,
        Rect::from_center_size(pos2(eyebrow_rect.left() + 7.0, eyebrow_rect.center().y), vec2(13.0, 13.0)),
        p.primary_glow,
    );
    ui.painter().text(
        pos2(eyebrow_rect.left() + 20.0, eyebrow_rect.center().y),
        Align2::LEFT_CENTER,
        "FEATURED RELEASE",
        FontId::proportional(11.0),
        p.primary_glow,
    );
    cur_y += 30.0;

    // 2. Title: 28px Bold (explicit white over dark artwork scrim for guaranteed contrast)
    let clipped_title = truncate_str(&spot.title, (content_w / 16.0) as usize);
    ui.painter().text(
        pos2(content_left, cur_y),
        Align2::LEFT_TOP,
        clipped_title,
        FontId::proportional(28.0),
        Color32::WHITE,
    );
    cur_y += 36.0;

    // 3. Artist: 16px Medium
    let clipped_artist = truncate_str(&spot.artist, (content_w / 10.0) as usize);
    ui.painter().text(
        pos2(content_left, cur_y),
        Align2::LEFT_TOP,
        clipped_artist,
        FontId::proportional(16.0),
        Color32::from_rgba_unmultiplied(255, 255, 255, 210),
    );
    cur_y += 28.0;

    // 4. Description: 13px Muted (light ink over dark artwork scrim)
    if let Some(desc) = &spot.description {
        let clipped_desc = truncate_str(desc, (content_w / 7.2) as usize * 2);
        ui.painter().text(
            pos2(content_left, cur_y),
            Align2::LEFT_TOP,
            clipped_desc,
            FontId::proportional(13.0),
            Color32::from_rgba_unmultiplied(255, 255, 255, 175),
        );
        cur_y += 42.0;
    } else {
        cur_y += 20.0;
    }

    // 5. Actions: Primary Pill "Play Album" + Secondary Pill "Explore Release"
    let btn_h = 36.0_f32;
    let play_btn_w = 128.0_f32;
    let play_btn_rect = Rect::from_min_size(pos2(content_left, cur_y), vec2(play_btn_w, btn_h));
    let play_resp = ui.interact(play_btn_rect, ui.scope_id().with("spot_play_btn"), Sense::click());

    let play_bg = if play_resp.hovered() {
        p.primary_dark
    } else {
        p.primary
    };
    ui.painter().rect_filled(play_btn_rect, 18.0, play_bg);

    // Play icon + text
    paint_icon(
        ui.painter(),
        icons.flame, // Play / primary action
        Rect::from_center_size(pos2(play_btn_rect.left() + 20.0, play_btn_rect.center().y), vec2(14.0, 14.0)),
        p.accent_on_primary,
    );
    ui.painter().text(
        pos2(play_btn_rect.left() + 34.0, play_btn_rect.center().y),
        Align2::LEFT_CENTER,
        "Play Album",
        FontId::proportional(13.0),
        p.accent_on_primary,
    );

    if play_resp.clicked() {
        let spot_title = spot.title.clone();
        let spot_artist = spot.artist.clone();
        let spot_art = spot.cover_art_url.clone();
        let p_id = spot
            .provider_id
            .clone()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| explore_state.fallback_provider().to_string());

        let queue_track = QueueTrack {
            instance_id: uuid::Uuid::new_v4().to_string(),
            title: spot_title,
            artist: Some(spot_artist),
            track_number: Some(1),
            source: TrackSourceInfo::Remote {
                provider_id: p_id,
                remote_track_id: spot.id.clone(),
                stream_url: None,
                quality_hint: Some("lossless".to_string()),
                cover_art_url: spot_art,
                duration_ms: Some(210_000),
            },
        };

        if let Ok(mut q) = state.queue.lock() {
            let _ = q.set_queue(vec![queue_track.clone()], 0);
        }
        play_queue_track(state, &queue_track);
    }

    // Secondary Pill: "Explore Release"
    let explore_btn_w = 144.0_f32;
    let explore_btn_rect = Rect::from_min_size(
        pos2(play_btn_rect.right() + 12.0, cur_y),
        vec2(explore_btn_w, btn_h),
    );
    let explore_resp = ui.interact(explore_btn_rect, ui.scope_id().with("spot_exp_btn"), Sense::click());

    let exp_bg = if explore_resp.hovered() {
        Color32::from_rgba_unmultiplied(255, 255, 255, 25)
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 12)
    };
    ui.painter().rect_filled(explore_btn_rect, 18.0, exp_bg);
    ui.painter().rect_stroke(
        explore_btn_rect,
        18.0,
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 30)),
        egui::StrokeKind::Inside,
    );

    paint_icon(
        ui.painter(),
        icons.disc,
        Rect::from_center_size(pos2(explore_btn_rect.left() + 20.0, explore_btn_rect.center().y), vec2(14.0, 14.0)),
        Color32::WHITE,
    );
    ui.painter().text(
        pos2(explore_btn_rect.left() + 34.0, explore_btn_rect.center().y),
        Align2::LEFT_CENTER,
        "Explore Release",
        FontId::proportional(13.0),
        Color32::WHITE,
    );

    if explore_resp.clicked() {
        // Enqueue and play
        if play_resp.clicked() {
            // Handled above
        }
    }

    // Bottom Carousel Controls (Chevron Left / Right & Indicator Dots or compact counter)
    if explore_state.spotlights.len() > 1 {
        let total_spots = explore_state.spotlights.len();
        let use_counter = total_spots > 8;
        let center_w = if use_counter {
            48.0
        } else {
            18.0 + (total_spots.saturating_sub(1) as f32) * 18.0
        };
        let controls_w = 24.0 + 10.0 + center_w + 10.0 + 24.0;
        let controls_rect = Rect::from_min_size(
            pos2(card_rect.right() - controls_w - 28.0, card_rect.bottom() - 34.0),
            vec2(controls_w, 24.0),
        );

        // Prev chevron
        let prev_rect = Rect::from_center_size(pos2(controls_rect.left() + 12.0, controls_rect.center().y), vec2(22.0, 22.0));
        let prev_resp = ui.interact(prev_rect, ui.scope_id().with("spot_prev"), Sense::click());
        if prev_resp.clicked() {
            explore_state.active_spotlight_idx = (explore_state.active_spotlight_idx + total_spots - 1) % total_spots;
            explore_state.last_spotlight_advance = Instant::now();
        }
        let prev_tint = if prev_resp.hovered() { Color32::WHITE } else { Color32::from_rgba_unmultiplied(255, 255, 255, 190) };
        paint_icon(ui.painter(), icons.caret_left, Rect::from_center_size(prev_rect.center(), vec2(14.0, 14.0)), prev_tint);

        // Counter pill (for > 8 slides) or Indicator Pills
        let center_start = prev_rect.right() + 10.0;
        if use_counter {
            let counter_rect = Rect::from_min_size(
                pos2(center_start, controls_rect.center().y - 10.0),
                vec2(center_w, 20.0),
            );
            ui.painter().rect_filled(counter_rect, 10.0, Color32::from_rgba_unmultiplied(255, 255, 255, 24));
            ui.painter().text(
                counter_rect.center(),
                Align2::CENTER_CENTER,
                format!("{} / {}", spot_idx + 1, total_spots),
                FontId::proportional(11.0),
                Color32::from_rgba_unmultiplied(255, 255, 255, 220),
            );
        } else {
            let mut dot_x = center_start;
            for i in 0..total_spots {
                let is_active = i == spot_idx;
                let dot_w = if is_active { 18.0 } else { 6.0 };
                let dot_rect = Rect::from_min_size(pos2(dot_x, controls_rect.center().y - 3.0), vec2(dot_w, 6.0));
                let dot_color = if is_active { p.primary_glow } else { Color32::from_rgba_unmultiplied(255, 255, 255, 95) };
                ui.painter().rect_filled(dot_rect, 3.0, dot_color);
                dot_x += dot_w + 6.0;
            }
        }

        // Next chevron
        let next_rect = Rect::from_center_size(pos2(controls_rect.right() - 12.0, controls_rect.center().y), vec2(22.0, 22.0));
        let next_resp = ui.interact(next_rect, ui.scope_id().with("spot_next"), Sense::click());
        if next_resp.clicked() {
            explore_state.active_spotlight_idx = (explore_state.active_spotlight_idx + 1) % total_spots;
            explore_state.last_spotlight_advance = Instant::now();
        }
        let next_tint = if next_resp.hovered() { Color32::WHITE } else { Color32::from_rgba_unmultiplied(255, 255, 255, 190) };
        paint_icon(ui.painter(), icons.caret_right, Rect::from_center_size(next_rect.center(), vec2(14.0, 14.0)), next_tint);
    }
}

fn truncate_str(text: &str, max_chars: usize) -> String {
    if text.chars().count() > max_chars {
        let truncated: String = text.chars().take(max_chars.saturating_sub(3)).collect();
        format!("{truncated}...")
    } else {
        text.to_string()
    }
}
