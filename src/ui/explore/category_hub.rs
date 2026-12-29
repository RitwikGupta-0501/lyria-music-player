use egui::{pos2, vec2, Align2, Color32, FontId, Key, Rect, ScrollArea, Sense, Stroke, Ui};
use lyria_core::providers::{AlbumItem, CategoryShelf, GenreItem, PlaylistItem, TrackResult};
use lyria_core::AppState;

use super::category_grid::parse_hex_color;
use super::image_cache::RemoteImageCache;
use super::state::{
    play_album_item_helper, play_track_result_helper, ExploreIcons, ExploreState,
};
use crate::ui::components::{render_spinner, EmptyState, ErrorState};
use crate::ui::player_bar::paint_icon;


pub fn render_category_hub_view(
    ui: &mut Ui,
    state: &AppState,
    explore_state: &mut ExploreState,
    icons: &ExploreIcons,
    image_cache: &mut RemoteImageCache,
) {
    let cat = match &explore_state.active_category {
        Some(c) => c.clone(),
        None => return,
    };

    let width = ui.available_width();

    // Handle Esc key to go back
    if ui.input(|i| i.key_pressed(Key::Escape)) {
        explore_state.close_category();
        return;
    }

    // ── 1. Hub Header ──
    let back_btn_w = 140.0_f32;
    let back_btn_h = 28.0_f32;
    let (back_rect, back_resp) = ui.allocate_exact_size(vec2(back_btn_w, back_btn_h), Sense::click());

    let back_bg = if back_resp.hovered() {
        Color32::from_rgba_unmultiplied(255, 255, 255, 25)
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 12)
    };
    ui.painter().rect_filled(back_rect, 14.0, back_bg);
    ui.painter().rect_stroke(
        back_rect,
        14.0,
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 25)),
        egui::StrokeKind::Inside,
    );

    paint_icon(
        ui.painter(),
        icons.arrow_left,
        Rect::from_center_size(pos2(back_rect.left() + 14.0, back_rect.center().y), vec2(13.0, 13.0)),
        crate::ui::theme::palette().text_1,
    );
    ui.painter().text(
        pos2(back_rect.left() + 26.0, back_rect.center().y),
        Align2::LEFT_CENTER,
        "Back to Explore",
        FontId::proportional(12.0),
        crate::ui::theme::palette().text_1,
    );

    if back_resp.clicked() {
        explore_state.close_category();
        return;
    }

    ui.add_space(16.0);

    // Title Row with Category Color Badge
    let accent_color = cat
        .color_hex
        .as_deref()
        .map(parse_hex_color)
        .unwrap_or(crate::ui::theme::palette().primary_dark);

    let title_h = 38.0_f32;
    let (title_rect, _) = ui.allocate_exact_size(vec2(width, title_h), Sense::hover());

    let badge_size = 12.0_f32;
    let badge_rect = Rect::from_center_size(
        pos2(title_rect.left() + badge_size / 2.0, title_rect.center().y),
        vec2(badge_size, badge_size),
    );
    ui.painter().rect_filled(badge_rect, 3.0, accent_color);

    ui.painter().text(
        pos2(title_rect.left() + badge_size + 12.0, title_rect.center().y),
        Align2::LEFT_CENTER,
        &cat.title,
        FontId::proportional(28.0),
        crate::ui::theme::palette().text_1,
    );

    ui.add_space(2.0);

    let (sub_rect, _) = ui.allocate_exact_size(vec2(width, 18.0), Sense::hover());
    ui.painter().text(
        pos2(sub_rect.left(), sub_rect.center().y),
        Align2::LEFT_CENTER,
        "Ranked charts & curated editorial mixes",
        FontId::proportional(13.0),
        crate::ui::theme::palette().text_2,
    );

    ui.add_space(24.0);

    // ── 2. Loading / Error / Empty / Content Sections ──
    if explore_state.is_category_loading {
        ui.vertical_centered(|ui| {
            ui.add_space(64.0);
            render_spinner(ui, 26.0, crate::ui::theme::palette().primary);
            ui.add_space(12.0);
            ui.label(
                egui::RichText::new(format!("Loading {}...", cat.title))
                    .size(14.0)
                    .color(crate::ui::theme::palette().text_2),
            );
            ui.add_space(64.0);
        });
        return;
    }

    if let Some(err) = explore_state.category_error.clone() {
        if ErrorState::render_large(ui, "Failed to load category", &err, Some("Retry")) {
            explore_state.open_category(state, cat, true);
        }
        return;
    }

    if explore_state.is_category_empty() {
        EmptyState::render_large(
            ui,
            Some(icons.squares_four),
            &format!("No content in {}", cat.title),
            "This category returned no playlists, songs, or albums.",
        );
        return;
    }

    let fallback_provider = cat
        .provider_id
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| explore_state.fallback_provider())
        .to_string();

    if !explore_state.category_shelves.is_empty() {
        let shelves = explore_state.category_shelves.clone();
        for shelf in &shelves {
            render_category_playlist_shelf(
                ui,
                state,
                shelf,
                &fallback_provider,
                icons,
                image_cache,
            );
            ui.add_space(24.0);
        }
    }

    if !explore_state.category_playlists.is_empty() {
        let playlist_shelf = CategoryShelf {
            title: format!("{} Playlists", cat.title),
            items: explore_state.category_playlists.clone(),
        };
        render_category_playlist_shelf(
            ui,
            state,
            &playlist_shelf,
            &fallback_provider,
            icons,
            image_cache,
        );
        ui.add_space(24.0);
    }

    if !explore_state.category_tracks.is_empty() {
        render_category_top_songs(
            ui,
            state,
            explore_state,
            &cat,
            &fallback_provider,
            icons,
            image_cache,
        );
        ui.add_space(24.0);
    }

    if !explore_state.category_albums.is_empty() {
        render_category_albums(
            ui,
            state,
            explore_state,
            &cat,
            &fallback_provider,
            icons,
            image_cache,
        );
    }
}

fn render_category_playlist_shelf(
    ui: &mut Ui,
    state: &AppState,
    shelf: &CategoryShelf,
    fallback_provider: &str,
    icons: &ExploreIcons,
    image_cache: &mut RemoteImageCache,
) {
    let width = ui.available_width();

    let header_h = 32.0_f32;
    let (header_rect, _) = ui.allocate_exact_size(vec2(width, header_h), Sense::hover());

    paint_icon(
        ui.painter(),
        icons.disc,
        Rect::from_center_size(pos2(header_rect.left() + 10.0, header_rect.center().y), vec2(16.0, 16.0)),
        crate::ui::theme::palette().primary,
    );
    ui.painter().text(
        pos2(header_rect.left() + 24.0, header_rect.center().y),
        Align2::LEFT_CENTER,
        &shelf.title,
        FontId::proportional(17.0),
        crate::ui::theme::palette().text_1,
    );

    ui.add_space(10.0);

    let card_w = 160.0_f32;
    let card_h = 220.0_f32;
    let gap = 16.0_f32;

    ScrollArea::horizontal()
        .id_salt(format!("shelf_{}", shelf.title))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing = vec2(gap, 0.0);
                for pl in &shelf.items {
                    render_playlist_card(ui, state, pl, fallback_provider, icons, image_cache, card_w, card_h);
                }
            });
        });
}

#[allow(clippy::too_many_arguments)]
fn render_playlist_card(
    ui: &mut Ui,
    state: &AppState,
    item: &PlaylistItem,
    fallback_provider: &str,
    icons: &ExploreIcons,
    image_cache: &mut RemoteImageCache,
    width: f32,
    height: f32,
) {
    let (card_rect, resp) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    if !ui.is_rect_visible(card_rect) {
        return;
    }
    let is_hovered = resp.hovered();

    let bg_color = if is_hovered {
        Color32::from_rgba_unmultiplied(28, 28, 34, 210)
    } else {
        Color32::from_rgba_unmultiplied(18, 18, 22, 150)
    };

    let stroke = if is_hovered {
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(crate::ui::theme::palette().primary_dark.r(), crate::ui::theme::palette().primary_dark.g(), crate::ui::theme::palette().primary_dark.b(), 110))
    } else {
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 18))
    };

    ui.painter().rect_filled(card_rect, 10.0, bg_color);
    ui.painter().rect_stroke(card_rect, 10.0, stroke, egui::StrokeKind::Inside);

    let pad = 8.0_f32;
    let art_size = width - pad * 2.0;
    let art_rect = Rect::from_min_size(
        pos2(card_rect.left() + pad, card_rect.top() + pad),
        vec2(art_size, art_size),
    );

    let mut painted_art = false;
    if let Some(url) = &item.cover_art_url {
        if let Some(tex) = image_cache.get_or_request(ui.ctx(), url) {
            ui.painter().image(
                tex.id(),
                art_rect,
                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                Color32::WHITE,
            );
            painted_art = true;
        }
    }

    if !painted_art {
        ui.painter().rect_filled(art_rect, 6.0, crate::ui::theme::palette().surface_hover);
        paint_icon(
            ui.painter(),
            icons.disc,
            Rect::from_center_size(art_rect.center(), vec2(32.0, 32.0)),
            Color32::from_rgba_unmultiplied(255, 255, 255, 50),
        );
    }

    ui.painter().rect_stroke(
        art_rect,
        6.0,
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 20)),
        egui::StrokeKind::Inside,
    );

    let meta_y = art_rect.bottom() + 8.0;
    let title_font = FontId::proportional(13.0);
    let title_galley = ui.painter().layout_no_wrap(item.title.clone(), title_font, crate::ui::theme::palette().text_1);
    ui.painter().galley(pos2(card_rect.left() + pad + 2.0, meta_y), title_galley, crate::ui::theme::palette().text_1);

    let subtitle = item.author.clone().or_else(|| item.item_count.map(|c| format!("{} tracks", c))).unwrap_or_default();
    let sub_font = FontId::proportional(11.0);
    let sub_galley = ui.painter().layout_no_wrap(subtitle, sub_font, crate::ui::theme::palette().text_2);
    ui.painter().galley(pos2(card_rect.left() + pad + 2.0, meta_y + 16.0), sub_galley, crate::ui::theme::palette().text_2);

    if resp.clicked() {
        let p_id = item
            .provider_id
            .clone()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| fallback_provider.to_string());
        let track = lyria_core::providers::TrackResult {
            id: item.id.clone(),
            title: item.title.clone(),
            artist: item.author.clone().unwrap_or_else(|| "Playlist".to_string()),
            album: None,
            cover_art_url: item.cover_art_url.clone(),
            stream_url: None,
            quality_hint: Some("lossless".to_string()),
            duration_ms: Some(210_000),
            isrc: None,
            plays: None,
            provider_id: Some(p_id.clone()),
        };
        play_track_result_helper(state, &track, &p_id);
    }
}

fn render_category_top_songs(
    ui: &mut Ui,
    state: &AppState,
    explore_state: &mut ExploreState,
    cat: &GenreItem,
    fallback_provider: &str,
    icons: &ExploreIcons,
    image_cache: &mut RemoteImageCache,
) {
    let width = ui.available_width();

    let header_h = 32.0_f32;
    let (header_rect, _) = ui.allocate_exact_size(vec2(width, header_h), Sense::hover());

    paint_icon(
        ui.painter(),
        icons.music_notes,
        Rect::from_center_size(pos2(header_rect.left() + 10.0, header_rect.center().y), vec2(16.0, 16.0)),
        crate::ui::theme::palette().primary,
    );
    ui.painter().text(
        pos2(header_rect.left() + 24.0, header_rect.center().y),
        Align2::LEFT_CENTER,
        format!("Top {} Songs", cat.title),
        FontId::proportional(17.0),
        crate::ui::theme::palette().text_1,
    );

    ui.add_space(10.0);

    let tracks = &explore_state.category_tracks;

    let box_h = (tracks.len().min(8) as f32) * 50.0 + 16.0;
    let (box_rect, _) = ui.allocate_exact_size(vec2(width, box_h), Sense::hover());

    ui.painter().rect_filled(box_rect, 12.0, Color32::from_rgba_unmultiplied(18, 18, 22, 160));
    ui.painter().rect_stroke(
        box_rect,
        12.0,
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 18)),
        egui::StrokeKind::Inside,
    );

    let content_rect = box_rect.shrink(8.0);
    let mut child_ui = ui.new_child(egui::UiBuilder::new().max_rect(content_rect));

    for (idx, track) in tracks.iter().take(8).enumerate() {
        render_hub_track_row(&mut child_ui, state, track, fallback_provider, idx + 1, icons, image_cache);
        child_ui.add_space(4.0);
    }
}

fn render_hub_track_row(
    ui: &mut Ui,
    state: &AppState,
    track: &TrackResult,
    fallback_provider: &str,
    rank: usize,
    icons: &ExploreIcons,
    image_cache: &mut RemoteImageCache,
) {
    let row_h = 46.0_f32;
    let row_w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(vec2(row_w, row_h), Sense::click());

    let is_hovered = resp.hovered();
    if is_hovered {
        ui.painter().rect_filled(rect, 8.0, Color32::from_rgba_unmultiplied(255, 255, 255, 14));
    }

    // Rank
    let rank_w = 34.0_f32;
    let rank_str = format!("{:02}", rank);
    let rank_color = if rank <= 3 {
        Color32::from_rgb(212, 168, 110)
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 90)
    };
    ui.painter().text(
        pos2(rect.left() + rank_w / 2.0 + 4.0, rect.center().y),
        Align2::CENTER_CENTER,
        &rank_str,
        FontId::proportional(13.0),
        rank_color,
    );

    // Artwork
    let art_size = 38.0_f32;
    let art_rect = Rect::from_min_size(
        pos2(rect.left() + rank_w + 8.0, rect.center().y - art_size / 2.0),
        vec2(art_size, art_size),
    );

    let mut painted_art = false;
    if let Some(url) = &track.cover_art_url {
        if let Some(tex) = image_cache.get_or_request(ui.ctx(), url) {
            ui.painter().image(
                tex.id(),
                art_rect,
                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                Color32::WHITE,
            );
            painted_art = true;
        }
    }

    if !painted_art {
        ui.painter().rect_filled(art_rect, 6.0, Color32::from_rgb(30, 30, 34));
        paint_icon(
            ui.painter(),
            icons.music_notes,
            Rect::from_center_size(art_rect.center(), vec2(16.0, 16.0)),
            Color32::from_rgba_unmultiplied(255, 255, 255, 60),
        );
    }

    ui.painter().rect_stroke(
        art_rect,
        6.0,
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 20)),
        egui::StrokeKind::Inside,
    );

    if is_hovered {
        ui.painter().rect_filled(art_rect, 6.0, Color32::from_rgba_unmultiplied(0, 0, 0, 110));
        paint_icon(
            ui.painter(),
            icons.disc,
            Rect::from_center_size(art_rect.center(), vec2(16.0, 16.0)),
            crate::ui::theme::palette().primary,
        );
    }

    // Meta
    let meta_left = art_rect.right() + 12.0;
    let _dur_w = 48.0_f32;

    let title_font = FontId::proportional(13.0);
    let title_galley = ui.painter().layout_no_wrap(track.title.clone(), title_font, crate::ui::theme::palette().text_1);
    ui.painter().galley(pos2(meta_left, rect.center().y - 10.0), title_galley, crate::ui::theme::palette().text_1);

    let artist_font = FontId::proportional(11.5);
    let artist_galley = ui.painter().layout_no_wrap(track.artist.clone(), artist_font, crate::ui::theme::palette().text_2);
    ui.painter().galley(pos2(meta_left, rect.center().y + 5.0), artist_galley, crate::ui::theme::palette().text_2);

    let dur_secs = track.duration_ms.unwrap_or(210_000) / 1000;
    let dur_str = format!("{}:{:02}", dur_secs / 60, dur_secs % 60);
    ui.painter().text(
        pos2(rect.right() - 12.0, rect.center().y),
        Align2::RIGHT_CENTER,
        dur_str,
        FontId::monospace(11.5),
        crate::ui::theme::palette().text_2,
    );

    if resp.clicked() || resp.double_clicked() {
        play_track_result_helper(state, track, fallback_provider);
    }
}

fn render_category_albums(
    ui: &mut Ui,
    state: &AppState,
    explore_state: &mut ExploreState,
    cat: &GenreItem,
    fallback_provider: &str,
    icons: &ExploreIcons,
    image_cache: &mut RemoteImageCache,
) {
    let width = ui.available_width();

    let header_h = 32.0_f32;
    let (header_rect, _) = ui.allocate_exact_size(vec2(width, header_h), Sense::hover());

    paint_icon(
        ui.painter(),
        icons.disc,
        Rect::from_center_size(pos2(header_rect.left() + 10.0, header_rect.center().y), vec2(16.0, 16.0)),
        crate::ui::theme::palette().primary,
    );
    ui.painter().text(
        pos2(header_rect.left() + 24.0, header_rect.center().y),
        Align2::LEFT_CENTER,
        format!("Featured {} Albums", cat.title),
        FontId::proportional(17.0),
        crate::ui::theme::palette().text_1,
    );

    ui.add_space(10.0);

    let albums = &explore_state.category_albums;

    let card_w = 160.0_f32;
    let card_h = 220.0_f32;
    let gap = 16.0_f32;

    ScrollArea::horizontal()
        .id_salt(format!("cat_albums_{}", cat.id))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing = vec2(gap, 0.0);
                for album in albums {
                    render_category_album_card(ui, state, album, fallback_provider, icons, image_cache, card_w, card_h);
                }
            });
        });
}

#[allow(clippy::too_many_arguments)]
fn render_category_album_card(
    ui: &mut Ui,
    state: &AppState,
    album: &AlbumItem,
    fallback_provider: &str,
    icons: &ExploreIcons,
    image_cache: &mut RemoteImageCache,
    width: f32,
    height: f32,
) {
    let (card_rect, resp) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    if !ui.is_rect_visible(card_rect) {
        return;
    }
    let is_hovered = resp.hovered();

    let bg_color = if is_hovered {
        Color32::from_rgba_unmultiplied(28, 28, 34, 210)
    } else {
        Color32::from_rgba_unmultiplied(18, 18, 22, 150)
    };

    let stroke = if is_hovered {
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(crate::ui::theme::palette().primary_dark.r(), crate::ui::theme::palette().primary_dark.g(), crate::ui::theme::palette().primary_dark.b(), 110))
    } else {
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 18))
    };

    ui.painter().rect_filled(card_rect, 10.0, bg_color);
    ui.painter().rect_stroke(card_rect, 10.0, stroke, egui::StrokeKind::Inside);

    let pad = 8.0_f32;
    let art_size = width - pad * 2.0;
    let art_rect = Rect::from_min_size(
        pos2(card_rect.left() + pad, card_rect.top() + pad),
        vec2(art_size, art_size),
    );

    let mut painted_art = false;
    if let Some(url) = &album.cover_art_url {
        if let Some(tex) = image_cache.get_or_request(ui.ctx(), url) {
            ui.painter().image(
                tex.id(),
                art_rect,
                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                Color32::WHITE,
            );
            painted_art = true;
        }
    }

    if !painted_art {
        ui.painter().rect_filled(art_rect, 6.0, crate::ui::theme::palette().surface_hover);
        paint_icon(
            ui.painter(),
            icons.disc,
            Rect::from_center_size(art_rect.center(), vec2(32.0, 32.0)),
            Color32::from_rgba_unmultiplied(255, 255, 255, 50),
        );
    }

    ui.painter().rect_stroke(
        art_rect,
        6.0,
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 20)),
        egui::StrokeKind::Inside,
    );

    let play_btn_size = 32.0_f32;
    let play_btn_rect = Rect::from_min_size(
        pos2(art_rect.right() - play_btn_size - 6.0, art_rect.bottom() - play_btn_size - 6.0),
        vec2(play_btn_size, play_btn_size),
    );

    if is_hovered {
        ui.painter().circle_filled(play_btn_rect.center(), play_btn_size / 2.0, crate::ui::theme::palette().primary);
        paint_icon(
            ui.painter(),
            icons.disc,
            Rect::from_center_size(play_btn_rect.center(), vec2(16.0, 16.0)),
            Color32::BLACK,
        );
    }

    let meta_y = art_rect.bottom() + 8.0;
    let title_font = FontId::proportional(13.0);
    let title_galley = ui.painter().layout_no_wrap(album.title.clone(), title_font, crate::ui::theme::palette().text_1);
    ui.painter().galley(pos2(card_rect.left() + pad + 2.0, meta_y), title_galley, crate::ui::theme::palette().text_1);

    let artist_font = FontId::proportional(11.0);
    let artist_galley = ui.painter().layout_no_wrap(album.artist.clone(), artist_font, crate::ui::theme::palette().text_2);
    ui.painter().galley(pos2(card_rect.left() + pad + 2.0, meta_y + 16.0), artist_galley, crate::ui::theme::palette().text_2);

    if resp.clicked() {
        play_album_item_helper(state, album, fallback_provider);
    }
}
