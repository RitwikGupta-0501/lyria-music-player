use egui::{pos2, vec2, Align2, Color32, FontId, Rect, Sense, Stroke, Ui};
use lyria_core::providers::{AlbumItem, ArtistItem, PlaylistItem, TopResultItem, TrackResult};
use lyria_core::AppState;

use super::image_cache::RemoteImageCache;
use super::state::{
    play_album_item_helper, play_local_track_helper, play_track_result_helper, ExploreIcons,
    ExploreState, SearchFilter,
};
use crate::ui::components::ErrorState;
use crate::ui::player_bar::paint_icon;
use crate::ui::theme::{ACCENT_AMBER, TEXT_MUTED, TEXT_PRIMARY};

pub fn render_search_results_feed(
    ui: &mut Ui,
    state: &AppState,
    explore_state: &mut ExploreState,
    icons: &ExploreIcons,
    image_cache: &mut RemoteImageCache,
) {
    let width = ui.available_width();

    // ── 1. Search Controls Row (Filter Chips & Sources Menu) ──
    render_search_controls_row(ui, explore_state, icons, width);

    ui.add_space(16.0);

    // ── 2. Results Header ──
    let header_h = 32.0_f32;
    let (header_rect, _) = ui.allocate_exact_size(vec2(width, header_h), Sense::hover());

    let query_text = format!("Search Results for \"{}\"", explore_state.search_query.trim());
    ui.painter().text(
        pos2(header_rect.left(), header_rect.center().y),
        Align2::LEFT_CENTER,
        query_text,
        FontId::proportional(20.0),
        TEXT_PRIMARY,
    );

    if !explore_state.is_searching {
        let count = explore_state.search_results.as_ref().map(|r| r.total_count()).unwrap_or(0);
        let badge_text = format!("{} items found", count);
        let badge_font = FontId::monospace(11.0);
        let text_w = ui.painter().layout_no_wrap(badge_text.clone(), badge_font.clone(), ACCENT_AMBER).size().x;
        let badge_w = text_w + 16.0;
        let badge_h = 22.0_f32;

        let badge_rect = Rect::from_min_size(
            pos2(header_rect.right() - badge_w, header_rect.center().y - badge_h / 2.0),
            vec2(badge_w, badge_h),
        );
        ui.painter().rect_filled(badge_rect, 11.0, Color32::from_rgba_unmultiplied(181, 142, 98, 30));
        ui.painter().rect_stroke(
            badge_rect,
            11.0,
            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(181, 142, 98, 80)),
            egui::StrokeKind::Inside,
        );
        ui.painter().text(
            badge_rect.center(),
            Align2::CENTER_CENTER,
            badge_text,
            badge_font,
            ACCENT_AMBER,
        );
    }

    ui.add_space(16.0);

    // ── 3. Content Sections ──
    if explore_state.is_searching {
        render_search_loading(ui, width);
        return;
    }

    if let Some(err) = explore_state.search_error.clone() {
        if ErrorState::render(ui, "Search failed", &err, Some("Retry")) {
            explore_state.last_searched_query.clear();
            explore_state.search_debounce =
                Some(std::time::Instant::now() - std::time::Duration::from_millis(500));
        }
        return;
    }

    let results = match &explore_state.search_results {
        Some(r) => r.clone(),
        None => {
            render_empty_search(ui, width, &explore_state.search_query);
            return;
        }
    };

    if results.is_empty() {
        render_empty_search(ui, width, &explore_state.search_query);
        return;
    }

    let filter = explore_state.active_search_filter;

    // A. Top Result Hero Card (when filter is All and top_result exists)
    if filter == SearchFilter::All {
        if let Some(top) = &results.top_result {
            render_top_result_card(ui, state, top, icons, image_cache, width);
            ui.add_space(24.0);
        }
    }

    // B. Songs Section
    if (filter == SearchFilter::All || filter == SearchFilter::Songs) && !results.songs.is_empty() {
        render_search_songs_section(ui, state, &results.songs, icons, image_cache, width);
        ui.add_space(24.0);
    }

    // C. Local Library Matches
    if (filter == SearchFilter::All || filter == SearchFilter::Songs) && !results.local_tracks.is_empty() {
        render_search_local_tracks_section(ui, state, &results.local_tracks, icons, width);
        ui.add_space(24.0);
    }

    // D. Albums Section
    if (filter == SearchFilter::All || filter == SearchFilter::Albums) && !results.albums.is_empty() {
        render_search_albums_section(ui, state, &results.albums, icons, image_cache, width);
        ui.add_space(24.0);
    }

    // E. Artists Section
    if (filter == SearchFilter::All || filter == SearchFilter::Artists) && !results.artists.is_empty() {
        render_search_artists_section(ui, &results.artists, icons, image_cache, width);
        ui.add_space(24.0);
    }

    // F. Playlists Section
    if (filter == SearchFilter::All || filter == SearchFilter::Playlists) && !results.playlists.is_empty() {
        render_search_playlists_section(ui, state, &results.playlists, icons, image_cache, width);
        ui.add_space(24.0);
    }
}

// ── Search Controls (Filter Chips + Sources Dropdown) ──

fn render_search_controls_row(
    ui: &mut Ui,
    explore_state: &mut ExploreState,
    icons: &ExploreIcons,
    width: f32,
) {
    let row_h = 32.0_f32;
    let (row_rect, _) = ui.allocate_exact_size(vec2(width, row_h), Sense::hover());

    let chips = [
        (SearchFilter::All, "All"),
        (SearchFilter::Songs, "Songs"),
        (SearchFilter::Albums, "Albums"),
        (SearchFilter::Artists, "Artists"),
        (SearchFilter::Playlists, "Playlists"),
    ];

    let mut chip_x = row_rect.left();
    for (filter, label) in chips {
        let is_active = explore_state.active_search_filter == filter;
        let font = FontId::proportional(12.0);
        let text_w = ui.painter().layout_no_wrap(label.to_string(), font.clone(), Color32::WHITE).size().x;
        let chip_w = text_w + 24.0;
        let chip_h = 28.0_f32;

        let chip_rect = Rect::from_min_size(
            pos2(chip_x, row_rect.center().y - chip_h / 2.0),
            vec2(chip_w, chip_h),
        );
        let chip_resp = ui.interact(chip_rect, ui.scope_id().with(format!("chip_{}", label)), Sense::click());

        let bg_color = if is_active {
            Color32::from_rgba_unmultiplied(181, 142, 98, 45)
        } else if chip_resp.hovered() {
            Color32::from_rgba_unmultiplied(255, 255, 255, 20)
        } else {
            Color32::from_rgba_unmultiplied(255, 255, 255, 10)
        };

        let stroke = if is_active {
            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(181, 142, 98, 140))
        } else {
            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 20))
        };

        ui.painter().rect_filled(chip_rect, 14.0, bg_color);
        ui.painter().rect_stroke(chip_rect, 14.0, stroke, egui::StrokeKind::Inside);

        let text_col = if is_active { ACCENT_AMBER } else { TEXT_PRIMARY };
        ui.painter().text(
            chip_rect.center(),
            Align2::CENTER_CENTER,
            label,
            font,
            text_col,
        );

        if chip_resp.clicked() {
            explore_state.active_search_filter = filter;
        }

        chip_x += chip_w + 8.0;
    }

    // Sources Dropdown Button on right
    let src_count = explore_state.active_sources.len();
    let src_label = format!("Sources ({})", src_count);
    let src_font = FontId::proportional(12.0);
    let src_btn_w = 120.0_f32;
    let src_btn_h = 28.0_f32;

    let src_rect = Rect::from_min_size(
        pos2(row_rect.right() - src_btn_w, row_rect.center().y - src_btn_h / 2.0),
        vec2(src_btn_w, src_btn_h),
    );
    let src_resp = ui.interact(src_rect, ui.scope_id().with("sources_menu_btn"), Sense::click());

    let src_bg = if src_resp.hovered() || explore_state.is_source_menu_open {
        Color32::from_rgba_unmultiplied(255, 255, 255, 20)
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 10)
    };
    ui.painter().rect_filled(src_rect, 6.0, src_bg);
    ui.painter().rect_stroke(
        src_rect,
        6.0,
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 20)),
        egui::StrokeKind::Inside,
    );

    paint_icon(
        ui.painter(),
        icons.globe,
        Rect::from_center_size(pos2(src_rect.left() + 14.0, src_rect.center().y), vec2(13.0, 13.0)),
        ACCENT_AMBER,
    );
    ui.painter().text(
        pos2(src_rect.left() + 26.0, src_rect.center().y),
        Align2::LEFT_CENTER,
        src_label,
        src_font,
        TEXT_PRIMARY,
    );

    let caret_icon = if explore_state.is_source_menu_open {
        icons.caret_up
    } else {
        icons.caret_down
    };
    paint_icon(
        ui.painter(),
        caret_icon,
        Rect::from_center_size(pos2(src_rect.right() - 12.0, src_rect.center().y), vec2(10.0, 10.0)),
        TEXT_MUTED,
    );

    if src_resp.clicked() {
        explore_state.is_source_menu_open = !explore_state.is_source_menu_open;
    }

    // Sources Dropdown Popup
    if explore_state.is_source_menu_open {
        let menu_w = 210.0_f32;
        let menu_h = 90.0_f32;
        let menu_rect = Rect::from_min_size(
            pos2(src_rect.right() - menu_w, src_rect.bottom() + 4.0),
            vec2(menu_w, menu_h),
        );

        ui.painter().rect_filled(menu_rect, 8.0, Color32::from_rgb(26, 26, 30));
        ui.painter().rect_stroke(
            menu_rect,
            8.0,
            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 30)),
            egui::StrokeKind::Inside,
        );

        let sources = [
            ("local", "Local Library", "LOSSLESS"),
            ("youtube-wasm", "YouTube Music", "WASM"),
        ];

        let mut item_y = menu_rect.top() + 8.0;
        for (src_id, src_name, badge) in sources {
            let item_rect = Rect::from_min_size(pos2(menu_rect.left() + 6.0, item_y), vec2(menu_w - 12.0, 32.0));
            let item_resp = ui.interact(item_rect, ui.scope_id().with(format!("src_opt_{}", src_id)), Sense::click());

            let is_selected = explore_state.active_sources.contains(src_id);
            if item_resp.hovered() {
                ui.painter().rect_filled(item_rect, 6.0, Color32::from_rgba_unmultiplied(255, 255, 255, 15));
            }

            // Checkbox squircle
            let chk_rect = Rect::from_center_size(pos2(item_rect.left() + 14.0, item_rect.center().y), vec2(14.0, 14.0));
            if is_selected {
                ui.painter().rect_filled(chk_rect, 3.0, ACCENT_AMBER);
                paint_icon(ui.painter(), icons.check, chk_rect, Color32::BLACK);
            } else {
                ui.painter().rect_filled(chk_rect, 3.0, Color32::from_rgba_unmultiplied(255, 255, 255, 20));
            }

            ui.painter().text(
                pos2(item_rect.left() + 28.0, item_rect.center().y),
                Align2::LEFT_CENTER,
                src_name,
                FontId::proportional(12.0),
                TEXT_PRIMARY,
            );

            ui.painter().text(
                pos2(item_rect.right() - 8.0, item_rect.center().y),
                Align2::RIGHT_CENTER,
                badge,
                FontId::monospace(9.5),
                TEXT_MUTED,
            );

            if item_resp.clicked() {
                if is_selected {
                    explore_state.active_sources.remove(src_id);
                } else {
                    explore_state.active_sources.insert(src_id.to_string());
                }
            }

            item_y += 36.0;
        }
    }
}

// ── Top Result Hero Card ──

fn render_top_result_card(
    ui: &mut Ui,
    state: &AppState,
    top: &TopResultItem,
    icons: &ExploreIcons,
    image_cache: &mut RemoteImageCache,
    width: f32,
) {
    let card_h = 130.0_f32;
    let (rect, resp) = ui.allocate_exact_size(vec2(width, card_h), Sense::click());

    let is_hovered = resp.hovered();
    let bg_color = if is_hovered {
        Color32::from_rgba_unmultiplied(28, 28, 34, 210)
    } else {
        Color32::from_rgba_unmultiplied(18, 18, 22, 170)
    };

    let stroke = if is_hovered {
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(181, 142, 98, 120))
    } else {
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 20))
    };

    ui.painter().rect_filled(rect, 12.0, bg_color);
    ui.painter().rect_stroke(rect, 12.0, stroke, egui::StrokeKind::Inside);

    // Cover art squircle
    let art_size = 98.0_f32;
    let art_rect = Rect::from_min_size(
        pos2(rect.left() + 16.0, rect.center().y - art_size / 2.0),
        vec2(art_size, art_size),
    );

    let mut painted_art = false;
    if let Some(url) = &top.cover_art_url {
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
        ui.painter().rect_filled(art_rect, 8.0, Color32::from_rgb(28, 28, 32));
        paint_icon(
            ui.painter(),
            icons.disc,
            Rect::from_center_size(art_rect.center(), vec2(36.0, 36.0)),
            Color32::from_rgba_unmultiplied(255, 255, 255, 60),
        );
    }

    ui.painter().rect_stroke(
        art_rect,
        8.0,
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 20)),
        egui::StrokeKind::Inside,
    );

    // Meta Details
    let meta_left = art_rect.right() + 20.0;
    let badge_y = rect.top() + 20.0;

    // Eyebrow badge: TOP RESULT
    paint_icon(
        ui.painter(),
        icons.sparkle,
        Rect::from_center_size(pos2(meta_left + 6.0, badge_y + 6.0), vec2(12.0, 12.0)),
        ACCENT_AMBER,
    );
    ui.painter().text(
        pos2(meta_left + 16.0, badge_y + 6.0),
        Align2::LEFT_CENTER,
        format!("TOP RESULT • {}", top.item_type.to_uppercase()),
        FontId::monospace(10.5),
        ACCENT_AMBER,
    );

    // Title
    ui.painter().text(
        pos2(meta_left, badge_y + 28.0),
        Align2::LEFT_CENTER,
        &top.title,
        FontId::proportional(22.0),
        TEXT_PRIMARY,
    );

    // Subtitle
    ui.painter().text(
        pos2(meta_left, badge_y + 52.0),
        Align2::LEFT_CENTER,
        &top.subtitle,
        FontId::proportional(14.0),
        TEXT_MUTED,
    );

    // Play action button on right
    let play_size = 44.0_f32;
    let play_rect = Rect::from_min_size(
        pos2(rect.right() - play_size - 24.0, rect.center().y - play_size / 2.0),
        vec2(play_size, play_size),
    );
    ui.painter().circle_filled(play_rect.center(), play_size / 2.0, ACCENT_AMBER);
    paint_icon(
        ui.painter(),
        icons.disc,
        Rect::from_center_size(play_rect.center(), vec2(20.0, 20.0)),
        Color32::BLACK,
    );

    if resp.clicked() {
        let p_id = top.provider_id.clone().unwrap_or_else(|| "youtube-wasm".to_string());
        let track = TrackResult {
            id: top.id.clone(),
            title: top.title.clone(),
            artist: top.subtitle.clone(),
            album: None,
            cover_art_url: top.cover_art_url.clone(),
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

// ── Search Sections ──

fn render_search_songs_section(
    ui: &mut Ui,
    state: &AppState,
    songs: &[TrackResult],
    icons: &ExploreIcons,
    image_cache: &mut RemoteImageCache,
    width: f32,
) {
    let header_h = 32.0_f32;
    let (header_rect, _) = ui.allocate_exact_size(vec2(width, header_h), Sense::hover());

    paint_icon(
        ui.painter(),
        icons.music_notes,
        Rect::from_center_size(pos2(header_rect.left() + 10.0, header_rect.center().y), vec2(16.0, 16.0)),
        ACCENT_AMBER,
    );
    ui.painter().text(
        pos2(header_rect.left() + 24.0, header_rect.center().y),
        Align2::LEFT_CENTER,
        "Songs",
        FontId::proportional(17.0),
        TEXT_PRIMARY,
    );

    ui.add_space(8.0);

    for track in songs.iter().take(10) {
        render_search_song_row(ui, state, track, icons, image_cache);
        ui.add_space(4.0);
    }
}

fn render_search_song_row(
    ui: &mut Ui,
    state: &AppState,
    track: &TrackResult,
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

    let art_size = 38.0_f32;
    let art_rect = Rect::from_min_size(
        pos2(rect.left() + 8.0, rect.center().y - art_size / 2.0),
        vec2(art_size, art_size),
    );

    let mut painted = false;
    if let Some(url) = &track.cover_art_url {
        if let Some(tex) = image_cache.get_or_request(ui.ctx(), url) {
            ui.painter().image(
                tex.id(),
                art_rect,
                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                Color32::WHITE,
            );
            painted = true;
        }
    }

    if !painted {
        ui.painter().rect_filled(art_rect, 6.0, Color32::from_rgb(30, 30, 34));
        paint_icon(
            ui.painter(),
            icons.music_notes,
            Rect::from_center_size(art_rect.center(), vec2(16.0, 16.0)),
            Color32::from_rgba_unmultiplied(255, 255, 255, 60),
        );
    }

    if is_hovered {
        ui.painter().rect_filled(art_rect, 6.0, Color32::from_rgba_unmultiplied(0, 0, 0, 110));
        paint_icon(
            ui.painter(),
            icons.disc,
            Rect::from_center_size(art_rect.center(), vec2(16.0, 16.0)),
            ACCENT_AMBER,
        );
    }

    let meta_left = art_rect.right() + 12.0;
    let title_font = FontId::proportional(13.0);
    let title_galley = ui.painter().layout_no_wrap(track.title.clone(), title_font, TEXT_PRIMARY);
    ui.painter().galley(pos2(meta_left, rect.center().y - 10.0), title_galley, TEXT_PRIMARY);

    let artist_font = FontId::proportional(11.5);
    let artist_galley = ui.painter().layout_no_wrap(track.artist.clone(), artist_font, TEXT_MUTED);
    ui.painter().galley(pos2(meta_left, rect.center().y + 5.0), artist_galley, TEXT_MUTED);

    let dur_secs = track.duration_ms.unwrap_or(210_000) / 1000;
    let dur_str = format!("{}:{:02}", dur_secs / 60, dur_secs % 60);
    ui.painter().text(
        pos2(rect.right() - 12.0, rect.center().y),
        Align2::RIGHT_CENTER,
        dur_str,
        FontId::monospace(11.5),
        TEXT_MUTED,
    );

    if resp.clicked() || resp.double_clicked() {
        play_track_result_helper(state, track, "youtube-wasm");
    }
}

fn render_search_local_tracks_section(
    ui: &mut Ui,
    state: &AppState,
    local_tracks: &[lyria_core::LocalTrack],
    icons: &ExploreIcons,
    width: f32,
) {
    let header_h = 32.0_f32;
    let (header_rect, _) = ui.allocate_exact_size(vec2(width, header_h), Sense::hover());

    paint_icon(
        ui.painter(),
        icons.disc,
        Rect::from_center_size(pos2(header_rect.left() + 10.0, header_rect.center().y), vec2(16.0, 16.0)),
        ACCENT_AMBER,
    );
    ui.painter().text(
        pos2(header_rect.left() + 24.0, header_rect.center().y),
        Align2::LEFT_CENTER,
        "Local Library Matches",
        FontId::proportional(17.0),
        TEXT_PRIMARY,
    );

    ui.add_space(8.0);

    for track in local_tracks.iter().take(6) {
        let row_h = 44.0_f32;
        let row_w = ui.available_width();
        let (rect, resp) = ui.allocate_exact_size(vec2(row_w, row_h), Sense::click());

        if resp.hovered() {
            ui.painter().rect_filled(rect, 8.0, Color32::from_rgba_unmultiplied(255, 255, 255, 14));
        }

        let art_size = 36.0_f32;
        let art_rect = Rect::from_min_size(
            pos2(rect.left() + 8.0, rect.center().y - art_size / 2.0),
            vec2(art_size, art_size),
        );
        ui.painter().rect_filled(art_rect, 6.0, Color32::from_rgb(32, 32, 38));
        paint_icon(
            ui.painter(),
            icons.music_notes,
            Rect::from_center_size(art_rect.center(), vec2(16.0, 16.0)),
            Color32::from_rgba_unmultiplied(255, 255, 255, 70),
        );

        let meta_left = art_rect.right() + 12.0;
        let title_font = FontId::proportional(13.0);
        let title_galley = ui.painter().layout_no_wrap(track.title.clone(), title_font, TEXT_PRIMARY);
        ui.painter().galley(pos2(meta_left, rect.center().y - 10.0), title_galley, TEXT_PRIMARY);

        let artist_str = track.artist.clone().unwrap_or_else(|| "Local Artist".to_string());
        let artist_font = FontId::proportional(11.5);
        let artist_galley = ui.painter().layout_no_wrap(artist_str, artist_font, TEXT_MUTED);
        ui.painter().galley(pos2(meta_left, rect.center().y + 5.0), artist_galley, TEXT_MUTED);

        // Badge: LOSSLESS
        ui.painter().text(
            pos2(rect.right() - 12.0, rect.center().y),
            Align2::RIGHT_CENTER,
            "LOSSLESS",
            FontId::monospace(10.5),
            ACCENT_AMBER,
        );

        if resp.clicked() || resp.double_clicked() {
            play_local_track_helper(state, track);
        }

        ui.add_space(4.0);
    }
}

fn render_search_albums_section(
    ui: &mut Ui,
    state: &AppState,
    albums: &[AlbumItem],
    icons: &ExploreIcons,
    image_cache: &mut RemoteImageCache,
    width: f32,
) {
    let header_h = 32.0_f32;
    let (header_rect, _) = ui.allocate_exact_size(vec2(width, header_h), Sense::hover());

    paint_icon(
        ui.painter(),
        icons.disc,
        Rect::from_center_size(pos2(header_rect.left() + 10.0, header_rect.center().y), vec2(16.0, 16.0)),
        ACCENT_AMBER,
    );
    ui.painter().text(
        pos2(header_rect.left() + 24.0, header_rect.center().y),
        Align2::LEFT_CENTER,
        "Albums",
        FontId::proportional(17.0),
        TEXT_PRIMARY,
    );

    ui.add_space(10.0);

    let num_cols = if width < 640.0 { 2 } else { 4 };
    let gap = 14.0_f32;
    let col_w = ((width - (gap * (num_cols - 1) as f32)) / num_cols as f32).floor();
    let card_h = 210.0_f32;

    egui::Grid::new("search_albums_grid")
        .spacing(vec2(gap, gap))
        .show(ui, |ui| {
            for (idx, album) in albums.iter().take(8).enumerate() {
                ui.allocate_ui(vec2(col_w, card_h), |ui| {
                    render_search_album_card(ui, state, album, icons, image_cache, col_w, card_h);
                });
                if (idx + 1) % num_cols == 0 {
                    ui.end_row();
                }
            }
        });
}

fn render_search_album_card(
    ui: &mut Ui,
    state: &AppState,
    album: &AlbumItem,
    icons: &ExploreIcons,
    image_cache: &mut RemoteImageCache,
    width: f32,
    height: f32,
) {
    let (card_rect, resp) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    let is_hovered = resp.hovered();

    let bg = if is_hovered {
        Color32::from_rgba_unmultiplied(28, 28, 34, 210)
    } else {
        Color32::from_rgba_unmultiplied(18, 18, 22, 150)
    };

    let stroke = if is_hovered {
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(181, 142, 98, 110))
    } else {
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 18))
    };

    ui.painter().rect_filled(card_rect, 10.0, bg);
    ui.painter().rect_stroke(card_rect, 10.0, stroke, egui::StrokeKind::Inside);

    let pad = 8.0_f32;
    let art_size = width - pad * 2.0;
    let art_rect = Rect::from_min_size(
        pos2(card_rect.left() + pad, card_rect.top() + pad),
        vec2(art_size, art_size),
    );

    let mut painted = false;
    if let Some(url) = &album.cover_art_url {
        if let Some(tex) = image_cache.get_or_request(ui.ctx(), url) {
            ui.painter().image(
                tex.id(),
                art_rect,
                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                Color32::WHITE,
            );
            painted = true;
        }
    }

    if !painted {
        ui.painter().rect_filled(art_rect, 6.0, Color32::from_rgb(26, 26, 30));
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
    let title_galley = ui.painter().layout_no_wrap(album.title.clone(), title_font, TEXT_PRIMARY);
    ui.painter().galley(pos2(card_rect.left() + pad + 2.0, meta_y), title_galley, TEXT_PRIMARY);

    let artist_font = FontId::proportional(11.0);
    let artist_galley = ui.painter().layout_no_wrap(album.artist.clone(), artist_font, TEXT_MUTED);
    ui.painter().galley(pos2(card_rect.left() + pad + 2.0, meta_y + 16.0), artist_galley, TEXT_MUTED);

    if resp.clicked() {
        play_album_item_helper(state, album, "youtube-wasm");
    }
}

fn render_search_artists_section(
    ui: &mut Ui,
    artists: &[ArtistItem],
    icons: &ExploreIcons,
    image_cache: &mut RemoteImageCache,
    width: f32,
) {
    let header_h = 32.0_f32;
    let (header_rect, _) = ui.allocate_exact_size(vec2(width, header_h), Sense::hover());

    paint_icon(
        ui.painter(),
        icons.disc,
        Rect::from_center_size(pos2(header_rect.left() + 10.0, header_rect.center().y), vec2(16.0, 16.0)),
        ACCENT_AMBER,
    );
    ui.painter().text(
        pos2(header_rect.left() + 24.0, header_rect.center().y),
        Align2::LEFT_CENTER,
        "Artists",
        FontId::proportional(17.0),
        TEXT_PRIMARY,
    );

    ui.add_space(10.0);

    let num_cols = if width < 640.0 { 2 } else { 4 };
    let gap = 14.0_f32;
    let col_w = ((width - (gap * (num_cols - 1) as f32)) / num_cols as f32).floor();
    let card_h = 160.0_f32;

    egui::Grid::new("search_artists_grid")
        .spacing(vec2(gap, gap))
        .show(ui, |ui| {
            for (idx, artist) in artists.iter().take(4).enumerate() {
                ui.allocate_ui(vec2(col_w, card_h), |ui| {
                    let (card_rect, resp) = ui.allocate_exact_size(vec2(col_w, card_h), Sense::click());
                    let is_hovered = resp.hovered();

                    let bg = if is_hovered {
                        Color32::from_rgba_unmultiplied(28, 28, 34, 210)
                    } else {
                        Color32::from_rgba_unmultiplied(18, 18, 22, 150)
                    };
                    ui.painter().rect_filled(card_rect, 10.0, bg);
                    ui.painter().rect_stroke(
                        card_rect,
                        10.0,
                        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 18)),
                        egui::StrokeKind::Inside,
                    );

                    // Circular Avatar
                    let avatar_size = 72.0_f32;
                    let avatar_rect = Rect::from_center_size(
                        pos2(card_rect.center().x, card_rect.top() + 50.0),
                        vec2(avatar_size, avatar_size),
                    );

                    let mut painted = false;
                    if let Some(url) = &artist.avatar_url {
                        if let Some(tex) = image_cache.get_or_request(ui.ctx(), url) {
                            ui.painter().image(
                                tex.id(),
                                avatar_rect,
                                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                                Color32::WHITE,
                            );
                            painted = true;
                        }
                    }

                    if !painted {
                        ui.painter().circle_filled(avatar_rect.center(), avatar_size / 2.0, Color32::from_rgb(32, 32, 38));
                    }

                    // Artist name
                    ui.painter().text(
                        pos2(card_rect.center().x, avatar_rect.bottom() + 16.0),
                        Align2::CENTER_CENTER,
                        &artist.name,
                        FontId::proportional(14.0),
                        TEXT_PRIMARY,
                    );

                    if let Some(subs) = &artist.subscribers {
                        ui.painter().text(
                            pos2(card_rect.center().x, avatar_rect.bottom() + 32.0),
                            Align2::CENTER_CENTER,
                            subs,
                            FontId::proportional(11.0),
                            TEXT_MUTED,
                        );
                    }
                });
                if (idx + 1) % num_cols == 0 {
                    ui.end_row();
                }
            }
        });
}

fn render_search_playlists_section(
    ui: &mut Ui,
    state: &AppState,
    playlists: &[PlaylistItem],
    icons: &ExploreIcons,
    image_cache: &mut RemoteImageCache,
    width: f32,
) {
    let header_h = 32.0_f32;
    let (header_rect, _) = ui.allocate_exact_size(vec2(width, header_h), Sense::hover());

    paint_icon(
        ui.painter(),
        icons.disc,
        Rect::from_center_size(pos2(header_rect.left() + 10.0, header_rect.center().y), vec2(16.0, 16.0)),
        ACCENT_AMBER,
    );
    ui.painter().text(
        pos2(header_rect.left() + 24.0, header_rect.center().y),
        Align2::LEFT_CENTER,
        "Playlists",
        FontId::proportional(17.0),
        TEXT_PRIMARY,
    );

    ui.add_space(10.0);

    let num_cols = if width < 640.0 { 2 } else { 4 };
    let gap = 14.0_f32;
    let col_w = ((width - (gap * (num_cols - 1) as f32)) / num_cols as f32).floor();
    let card_h = 210.0_f32;

    egui::Grid::new("search_playlists_grid")
        .spacing(vec2(gap, gap))
        .show(ui, |ui| {
            for (idx, pl) in playlists.iter().take(4).enumerate() {
                ui.allocate_ui(vec2(col_w, card_h), |ui| {
                    let (card_rect, resp) = ui.allocate_exact_size(vec2(col_w, card_h), Sense::click());
                    let is_hovered = resp.hovered();

                    let bg = if is_hovered {
                        Color32::from_rgba_unmultiplied(28, 28, 34, 210)
                    } else {
                        Color32::from_rgba_unmultiplied(18, 18, 22, 150)
                    };
                    ui.painter().rect_filled(card_rect, 10.0, bg);
                    ui.painter().rect_stroke(
                        card_rect,
                        10.0,
                        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 18)),
                        egui::StrokeKind::Inside,
                    );

                    let pad = 8.0_f32;
                    let art_size = col_w - pad * 2.0;
                    let art_rect = Rect::from_min_size(
                        pos2(card_rect.left() + pad, card_rect.top() + pad),
                        vec2(art_size, art_size),
                    );

                    let mut painted = false;
                    if let Some(url) = &pl.cover_art_url {
                        if let Some(tex) = image_cache.get_or_request(ui.ctx(), url) {
                            ui.painter().image(
                                tex.id(),
                                art_rect,
                                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                                Color32::WHITE,
                            );
                            painted = true;
                        }
                    }

                    if !painted {
                        ui.painter().rect_filled(art_rect, 6.0, Color32::from_rgb(26, 26, 30));
                        paint_icon(
                            ui.painter(),
                            icons.disc,
                            Rect::from_center_size(art_rect.center(), vec2(32.0, 32.0)),
                            Color32::from_rgba_unmultiplied(255, 255, 255, 50),
                        );
                    }

                    let meta_y = art_rect.bottom() + 8.0;
                    let title_font = FontId::proportional(13.0);
                    let title_galley = ui.painter().layout_no_wrap(pl.title.clone(), title_font, TEXT_PRIMARY);
                    ui.painter().galley(pos2(card_rect.left() + pad + 2.0, meta_y), title_galley, TEXT_PRIMARY);

                    let sub = pl.author.clone().or_else(|| pl.item_count.map(|c| format!("{} tracks", c))).unwrap_or_default();
                    let sub_font = FontId::proportional(11.0);
                    let sub_galley = ui.painter().layout_no_wrap(sub, sub_font, TEXT_MUTED);
                    ui.painter().galley(pos2(card_rect.left() + pad + 2.0, meta_y + 16.0), sub_galley, TEXT_MUTED);

                    if resp.clicked() {
                        let p_id = "youtube-wasm".to_string();
                        let track = TrackResult {
                            id: pl.id.clone(),
                            title: pl.title.clone(),
                            artist: pl.author.clone().unwrap_or_else(|| "Playlist".to_string()),
                            album: None,
                            cover_art_url: pl.cover_art_url.clone(),
                            stream_url: None,
                            quality_hint: Some("lossless".to_string()),
                            duration_ms: Some(210_000),
                            isrc: None,
                            plays: None,
                            provider_id: Some(p_id.clone()),
                        };
                        play_track_result_helper(state, &track, &p_id);
                    }
                });
                if (idx + 1) % num_cols == 0 {
                    ui.end_row();
                }
            }
        });
}

fn render_search_loading(ui: &mut Ui, width: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(width, 160.0), Sense::hover());
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        "Searching across local and remote sources...",
        FontId::proportional(15.0),
        TEXT_MUTED,
    );
}

fn render_empty_search(ui: &mut Ui, width: f32, query: &str) {
    let (rect, _) = ui.allocate_exact_size(vec2(width, 160.0), Sense::hover());
    let msg = format!("No results found for \"{}\"", query);
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        msg,
        FontId::proportional(15.0),
        TEXT_MUTED,
    );
}
