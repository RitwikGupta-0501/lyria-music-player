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
        crate::ui::theme::palette().text_1,
    );

    if !explore_state.is_searching && explore_state.loading_search_category.is_some() {
        let p = crate::ui::theme::palette();
        ui.painter().text(
            pos2(header_rect.right(), header_rect.center().y),
            Align2::RIGHT_CENTER,
            "Loading more...",
            FontId::proportional(12.0),
            p.text_2,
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

    // A. Top Results Row (Song left, Album right) with everything else full-width below
    if filter == SearchFilter::All {
        if let Some(top) = &results.top_result {
            render_top_results_row(
                ui,
                state,
                top,
                results.albums.first(),
                icons,
                image_cache,
                width,
            );
            ui.add_space(24.0);
        }
    }

    // B. Songs Section (full width below Top Results)
    if (filter == SearchFilter::All || filter == SearchFilter::Songs) && !results.songs.is_empty() {
        let max_songs = if filter == SearchFilter::All { 5 } else { usize::MAX };
        let show_see_all = filter == SearchFilter::All && results.songs.len() > max_songs;
        if render_search_songs_section(
            ui,
            state,
            &results.songs,
            icons,
            image_cache,
            width,
            max_songs,
            show_see_all,
        ) {
            explore_state.active_search_filter = SearchFilter::Songs;
        }
        ui.add_space(24.0);
    }

    // C. Local Library Matches
    if (filter == SearchFilter::All || filter == SearchFilter::Songs) && !results.local_tracks.is_empty() {
        let max_local = if filter == SearchFilter::All { 4 } else { usize::MAX };
        let show_see_all = filter == SearchFilter::All && results.local_tracks.len() > max_local;
        if render_search_local_tracks_section(
            ui,
            state,
            &results.local_tracks,
            icons,
            width,
            max_local,
            show_see_all,
        ) {
            explore_state.active_search_filter = SearchFilter::Songs;
        }
        ui.add_space(24.0);
    }

    // Ensure saved album/playlist IDs are loaded for heart badges
    explore_state.ensure_saved_loaded(state);

    // D. Albums Section
    if (filter == SearchFilter::All || filter == SearchFilter::Albums) && !results.albums.is_empty() {
        let max_albums = if filter == SearchFilter::All { 6 } else { usize::MAX };
        let show_see_all = filter == SearchFilter::All && results.albums.len() > max_albums;
        let mut toggled_album: Option<AlbumItem> = None;
        if render_search_albums_section(
            ui,
            state,
            &results.albums,
            &explore_state.saved_album_ids,
            &mut toggled_album,
            icons,
            image_cache,
            width,
            max_albums,
            show_see_all,
        ) {
            explore_state.active_search_filter = SearchFilter::Albums;
        }
        if let Some(album) = toggled_album {
            explore_state.toggle_save_album(state, &album);
        }
        ui.add_space(24.0);
    }

    // E. Artists Section
    if (filter == SearchFilter::All || filter == SearchFilter::Artists) && !results.artists.is_empty() {
        let max_artists = if filter == SearchFilter::All { 6 } else { usize::MAX };
        let show_see_all = filter == SearchFilter::All && results.artists.len() > max_artists;
        if render_search_artists_section(
            ui,
            &results.artists,
            icons,
            image_cache,
            width,
            max_artists,
            show_see_all,
        ) {
            explore_state.active_search_filter = SearchFilter::Artists;
        }
        ui.add_space(24.0);
    }

    // F. Playlists Section
    if (filter == SearchFilter::All || filter == SearchFilter::Playlists) && !results.playlists.is_empty() {
        let max_playlists = if filter == SearchFilter::All { 6 } else { usize::MAX };
        let show_see_all = filter == SearchFilter::All && results.playlists.len() > max_playlists;
        let mut toggled_playlist: Option<PlaylistItem> = None;
        if render_search_playlists_section(
            ui,
            state,
            &results.playlists,
            &explore_state.saved_playlist_ids,
            &mut toggled_playlist,
            icons,
            image_cache,
            width,
            max_playlists,
            show_see_all,
        ) {
            explore_state.active_search_filter = SearchFilter::Playlists;
        }
        if let Some(pl) = toggled_playlist {
            explore_state.toggle_save_playlist(state, &pl);
        }
        ui.add_space(24.0);
    }

    // G. Pagination Footer (category tabs only, when provider supplies a continuation token)
    if filter != SearchFilter::All {
        let p = crate::ui::theme::palette();
        if explore_state.loading_search_category == Some(filter) {
            ui.vertical_centered(|ui| {
                ui.horizontal(|ui| {
                    crate::ui::components::render_spinner(ui, 14.0, p.primary);
                    ui.label(
                        egui::RichText::new("Loading more...")
                            .size(12.5)
                            .color(p.text_2),
                    );
                });
            });
        } else if explore_state.category_continuation_tokens.contains_key(&filter) {
            if explore_state.search_pagination_infinite {
                let (sentinel, _) = ui.allocate_exact_size(vec2(width, 4.0), Sense::hover());
                if ui.is_rect_visible(sentinel) {
                    explore_state.requested_search_category = Some(filter);
                }
            } else {
                ui.vertical_centered(|ui| {
                    let resp = ui.add(
                        egui::Button::new(
                            egui::RichText::new("Load more")
                                .size(13.0)
                                .color(p.text_1),
                        )
                        .fill(p.surface_elevated)
                        .stroke(Stroke::new(1.0_f32, p.border_subtle))
                        .corner_radius(egui::CornerRadius::same(16))
                        .min_size(vec2(128.0, 34.0)),
                    );
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if resp.clicked() {
                        explore_state.requested_search_category = Some(filter);
                    }
                });
            }
        }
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

    let p = crate::ui::theme::palette();
    let mut chip_x = row_rect.left();
    for (filter, label) in chips {
        let is_active = explore_state.active_search_filter == filter;
        let font = FontId::proportional(12.0);
        let text_w = ui.painter().layout_no_wrap(label.to_string(), font.clone(), p.text_1).size().x;
        let chip_w = text_w + 24.0;
        let chip_h = 28.0_f32;

        let chip_rect = Rect::from_min_size(
            pos2(chip_x, row_rect.center().y - chip_h / 2.0),
            vec2(chip_w, chip_h),
        );
        let chip_resp = ui.interact(chip_rect, ui.scope_id().with(format!("chip_{}", label)), Sense::click());

        let bg_color = if is_active {
            p.primary
        } else if chip_resp.hovered() {
            p.surface_hover
        } else {
            p.surface_elevated
        };

        let stroke = if is_active {
            Stroke::new(1.0_f32, p.primary)
        } else {
            Stroke::new(1.0_f32, p.border_subtle)
        };

        ui.painter().rect_filled(chip_rect, 14.0, bg_color);
        ui.painter().rect_stroke(chip_rect, 14.0, stroke, egui::StrokeKind::Inside);

        let text_col = if is_active { p.accent_on_primary } else { p.text_2 };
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
        p.surface_hover
    } else {
        p.surface_elevated
    };
    ui.painter().rect_filled(src_rect, 6.0, src_bg);
    ui.painter().rect_stroke(
        src_rect,
        6.0,
        Stroke::new(1.0_f32, p.border_subtle),
        egui::StrokeKind::Inside,
    );

    paint_icon(
        ui.painter(),
        icons.globe,
        Rect::from_center_size(pos2(src_rect.left() + 14.0, src_rect.center().y), vec2(13.0, 13.0)),
        crate::ui::theme::palette().primary,
    );
    ui.painter().text(
        pos2(src_rect.left() + 26.0, src_rect.center().y),
        Align2::LEFT_CENTER,
        src_label,
        src_font,
        crate::ui::theme::palette().text_1,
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
        crate::ui::theme::palette().text_2,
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

        ui.painter().rect_filled(menu_rect, 8.0, crate::ui::theme::palette().surface_hover);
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
                ui.painter().rect_filled(chk_rect, 3.0, crate::ui::theme::palette().primary);
                paint_icon(ui.painter(), icons.check, chk_rect, Color32::BLACK);
            } else {
                ui.painter().rect_filled(chk_rect, 3.0, Color32::from_rgba_unmultiplied(255, 255, 255, 20));
            }

            ui.painter().text(
                pos2(item_rect.left() + 28.0, item_rect.center().y),
                Align2::LEFT_CENTER,
                src_name,
                FontId::proportional(12.0),
                crate::ui::theme::palette().text_1,
            );

            ui.painter().text(
                pos2(item_rect.right() - 8.0, item_rect.center().y),
                Align2::RIGHT_CENTER,
                badge,
                FontId::monospace(9.5),
                crate::ui::theme::palette().text_2,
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

fn render_top_results_row(
    ui: &mut Ui,
    state: &AppState,
    top: &TopResultItem,
    top_album: Option<&AlbumItem>,
    icons: &ExploreIcons,
    image_cache: &mut RemoteImageCache,
    width: f32,
) {
    let p = crate::ui::theme::palette();
    let header_h = 32.0_f32;
    let (header_rect, _) = ui.allocate_exact_size(vec2(width, header_h), Sense::hover());

    paint_icon(
        ui.painter(),
        icons.sparkle,
        Rect::from_center_size(pos2(header_rect.left() + 10.0, header_rect.center().y), vec2(16.0, 16.0)),
        p.primary,
    );
    ui.painter().text(
        pos2(header_rect.left() + 24.0, header_rect.center().y),
        Align2::LEFT_CENTER,
        if top_album.is_some() { "Top Results" } else { "Top Result" },
        FontId::proportional(17.0),
        p.text_1,
    );

    ui.add_space(8.0);

    if let Some(album) = top_album {
        if width >= 680.0 {
            let gap = 16.0_f32;
            let card_w = ((width - gap) * 0.5).floor();
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing = vec2(gap, 0.0);
                render_top_result_card(ui, state, top, icons, image_cache, card_w);
                render_top_album_card(ui, state, album, icons, image_cache, card_w);
            });
        } else {
            render_top_result_card(ui, state, top, icons, image_cache, width);
            ui.add_space(10.0);
            render_top_album_card(ui, state, album, icons, image_cache, width);
        }
    } else {
        render_top_result_card(ui, state, top, icons, image_cache, width);
    }
}

fn render_top_result_card(
    ui: &mut Ui,
    state: &AppState,
    top: &TopResultItem,
    icons: &ExploreIcons,
    image_cache: &mut RemoteImageCache,
    width: f32,
) {
    let p = crate::ui::theme::palette();
    let card_h = 98.0_f32;
    let (rect, resp) = ui.allocate_exact_size(vec2(width, card_h), Sense::click());

    let is_hovered = resp.hovered();
    if is_hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let bg_color = if is_hovered {
        p.surface_hover
    } else {
        p.surface_elevated
    };

    let stroke = if is_hovered {
        Stroke::new(1.0_f32, p.primary_tint(140))
    } else {
        Stroke::new(1.0_f32, p.border_subtle)
    };

    ui.painter().rect_filled(rect, 12.0, bg_color);
    ui.painter().rect_stroke(rect, 12.0, stroke, egui::StrokeKind::Inside);

    // Cover art square with crisp matched border
    let art_size = 70.0_f32;
    let art_rect = Rect::from_min_size(
        pos2(rect.left() + 14.0, rect.center().y - art_size / 2.0),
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
        ui.painter().rect_filled(art_rect, 0.0, p.surface);
        paint_icon(
            ui.painter(),
            icons.disc,
            Rect::from_center_size(art_rect.center(), vec2(28.0, 28.0)),
            p.text_3,
        );
    }

    ui.painter().rect_stroke(
        art_rect,
        0.0,
        Stroke::new(1.0_f32, p.border_subtle),
        egui::StrokeKind::Inside,
    );

    // Play action button on right
    let play_size = 38.0_f32;
    let play_rect = Rect::from_min_size(
        pos2(rect.right() - play_size - 16.0, rect.center().y - play_size / 2.0),
        vec2(play_size, play_size),
    );
    ui.painter().circle_filled(
        play_rect.center(),
        play_size / 2.0,
        if is_hovered { p.primary_dark } else { p.primary },
    );
    ui.painter().text(
        play_rect.center() + vec2(1.0, 0.0),
        Align2::CENTER_CENTER,
        egui_phosphor::regular::PLAY,
        FontId::proportional(16.0),
        p.accent_on_primary,
    );

    // Meta Details (clipped cleanly so text never collides with play button)
    let meta_left = art_rect.right() + 14.0;
    let meta_right = play_rect.left() - 12.0;
    let meta_w = (meta_right - meta_left).max(40.0);
    let meta_clip = Rect::from_min_max(
        pos2(meta_left, rect.top() + 8.0),
        pos2(meta_right, rect.bottom() - 8.0),
    )
    .intersect(ui.clip_rect());
    let tp = ui.painter().with_clip_rect(meta_clip);

    let eyebrow_y = rect.center().y - 24.0;
    tp.text(
        pos2(meta_left, eyebrow_y),
        Align2::LEFT_CENTER,
        top.item_type.to_uppercase(),
        FontId::proportional(10.0),
        p.primary,
    );

    let max_title = (meta_w / 8.8).floor().max(10.0) as usize;
    let max_sub = (meta_w / 6.8).floor().max(10.0) as usize;
    tp.text(
        pos2(meta_left, rect.center().y - 2.0),
        Align2::LEFT_CENTER,
        truncate_search_card_text(&top.title, max_title),
        FontId::proportional(16.5),
        p.text_1,
    );

    tp.text(
        pos2(meta_left, rect.center().y + 19.0),
        Align2::LEFT_CENTER,
        truncate_search_card_text(&top.subtitle, max_sub),
        FontId::proportional(12.0),
        p.text_2,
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

fn render_top_album_card(
    ui: &mut Ui,
    state: &AppState,
    album: &AlbumItem,
    icons: &ExploreIcons,
    image_cache: &mut RemoteImageCache,
    width: f32,
) {
    let p = crate::ui::theme::palette();
    let card_h = 98.0_f32;
    let (rect, resp) = ui.allocate_exact_size(vec2(width, card_h), Sense::click());

    let is_hovered = resp.hovered();
    if is_hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let bg_color = if is_hovered {
        p.surface_hover
    } else {
        p.surface_elevated
    };
    let stroke = if is_hovered {
        Stroke::new(1.0_f32, p.primary_tint(140))
    } else {
        Stroke::new(1.0_f32, p.border_subtle)
    };

    ui.painter().rect_filled(rect, 12.0, bg_color);
    ui.painter().rect_stroke(rect, 12.0, stroke, egui::StrokeKind::Inside);

    let art_size = 70.0_f32;
    let art_rect = Rect::from_min_size(
        pos2(rect.left() + 14.0, rect.center().y - art_size / 2.0),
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
        ui.painter().rect_filled(art_rect, 0.0, p.surface);
        paint_icon(
            ui.painter(),
            icons.disc,
            Rect::from_center_size(art_rect.center(), vec2(28.0, 28.0)),
            p.text_3,
        );
    }
    ui.painter().rect_stroke(
        art_rect,
        0.0,
        Stroke::new(1.0_f32, p.border_subtle),
        egui::StrokeKind::Inside,
    );

    let play_size = 38.0_f32;
    let play_rect = Rect::from_min_size(
        pos2(rect.right() - play_size - 16.0, rect.center().y - play_size / 2.0),
        vec2(play_size, play_size),
    );
    ui.painter().circle_filled(
        play_rect.center(),
        play_size / 2.0,
        if is_hovered { p.primary_dark } else { p.primary },
    );
    ui.painter().text(
        play_rect.center() + vec2(1.0, 0.0),
        Align2::CENTER_CENTER,
        egui_phosphor::regular::PLAY,
        FontId::proportional(16.0),
        p.accent_on_primary,
    );

    let meta_left = art_rect.right() + 14.0;
    let meta_right = play_rect.left() - 12.0;
    let meta_w = (meta_right - meta_left).max(40.0);
    let meta_clip = Rect::from_min_max(
        pos2(meta_left, rect.top() + 8.0),
        pos2(meta_right, rect.bottom() - 8.0),
    )
    .intersect(ui.clip_rect());
    let tp = ui.painter().with_clip_rect(meta_clip);

    tp.text(
        pos2(meta_left, rect.center().y - 24.0),
        Align2::LEFT_CENTER,
        "ALBUM",
        FontId::proportional(10.0),
        p.primary,
    );
    let max_title = (meta_w / 8.8).floor().max(10.0) as usize;
    let max_sub = (meta_w / 6.8).floor().max(10.0) as usize;
    tp.text(
        pos2(meta_left, rect.center().y - 2.0),
        Align2::LEFT_CENTER,
        truncate_search_card_text(&album.title, max_title),
        FontId::proportional(16.5),
        p.text_1,
    );
    tp.text(
        pos2(meta_left, rect.center().y + 19.0),
        Align2::LEFT_CENTER,
        truncate_search_card_text(&album.artist, max_sub),
        FontId::proportional(12.0),
        p.text_2,
    );

    if resp.clicked() {
        play_album_item_helper(state, album, "youtube-wasm");
    }
}

// ── Search Sections ──

fn render_see_all_button(
    ui: &mut Ui,
    header_rect: Rect,
    id: &str,
    total_count: usize,
    icons: &ExploreIcons,
) -> bool {
    let p = crate::ui::theme::palette();
    let label = format!("See all ({total_count})");
    let font = FontId::proportional(12.5);
    let text_w = ui.painter().layout_no_wrap(label.clone(), font.clone(), p.text_2).size().x;
    let btn_w = text_w + 32.0;
    let btn_h = 28.0_f32;
    let btn_rect = Rect::from_min_size(
        pos2(header_rect.right() - btn_w, header_rect.center().y - btn_h * 0.5),
        vec2(btn_w, btn_h),
    );
    let resp = ui.interact(btn_rect, ui.scope_id().with(id), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        ui.painter().rect_filled(btn_rect, 14.0, p.surface_hover);
    }
    let fg = if resp.hovered() { p.primary } else { p.text_2 };
    ui.painter().text(
        pos2(btn_rect.left() + 12.0, btn_rect.center().y),
        Align2::LEFT_CENTER,
        label,
        font,
        fg,
    );
    paint_icon(
        ui.painter(),
        icons.caret_right,
        Rect::from_center_size(pos2(btn_rect.right() - 12.0, btn_rect.center().y), vec2(11.0, 11.0)),
        fg,
    );
    resp.clicked()
}

#[allow(clippy::too_many_arguments)]
fn render_search_songs_section(
    ui: &mut Ui,
    state: &AppState,
    songs: &[TrackResult],
    icons: &ExploreIcons,
    image_cache: &mut RemoteImageCache,
    width: f32,
    max_items: usize,
    show_see_all: bool,
) -> bool {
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
        "Songs",
        FontId::proportional(17.0),
        crate::ui::theme::palette().text_1,
    );

    let see_all_clicked = if show_see_all {
        render_see_all_button(ui, header_rect, "see_all_songs", songs.len(), icons)
    } else {
        false
    };

    ui.add_space(8.0);

    for track in songs.iter().take(max_items) {
        render_search_song_row(ui, state, track, icons, image_cache);
        ui.add_space(4.0);
    }

    see_all_clicked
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
        ui.painter().rect_filled(rect, 8.0, crate::ui::theme::palette().surface_hover);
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
            crate::ui::theme::palette().primary,
        );
    }

    let meta_left = art_rect.right() + 12.0;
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
        play_track_result_helper(state, track, "youtube-wasm");
    }
}

fn render_search_local_tracks_section(
    ui: &mut Ui,
    state: &AppState,
    local_tracks: &[lyria_core::LocalTrack],
    icons: &ExploreIcons,
    width: f32,
    max_items: usize,
    show_see_all: bool,
) -> bool {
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
        "Local Library Matches",
        FontId::proportional(17.0),
        crate::ui::theme::palette().text_1,
    );

    let see_all_clicked = if show_see_all {
        render_see_all_button(ui, header_rect, "see_all_local", local_tracks.len(), icons)
    } else {
        false
    };

    ui.add_space(8.0);

    for track in local_tracks.iter().take(max_items) {
        let row_h = 44.0_f32;
        let row_w = ui.available_width();
        let (rect, resp) = ui.allocate_exact_size(vec2(row_w, row_h), Sense::click());

        if resp.hovered() {
            ui.painter().rect_filled(rect, 8.0, crate::ui::theme::palette().surface_hover);
        }

        let art_size = 36.0_f32;
        let art_rect = Rect::from_min_size(
            pos2(rect.left() + 8.0, rect.center().y - art_size / 2.0),
            vec2(art_size, art_size),
        );
        ui.painter().rect_filled(art_rect, 6.0, crate::ui::theme::palette().border_subtle);
        paint_icon(
            ui.painter(),
            icons.music_notes,
            Rect::from_center_size(art_rect.center(), vec2(16.0, 16.0)),
            Color32::from_rgba_unmultiplied(255, 255, 255, 70),
        );

        let meta_left = art_rect.right() + 12.0;
        let title_font = FontId::proportional(13.0);
        let title_galley = ui.painter().layout_no_wrap(track.title.clone(), title_font, crate::ui::theme::palette().text_1);
        ui.painter().galley(pos2(meta_left, rect.center().y - 10.0), title_galley, crate::ui::theme::palette().text_1);

        let artist_str = track.artist.clone().unwrap_or_else(|| "Local Artist".to_string());
        let artist_font = FontId::proportional(11.5);
        let artist_galley = ui.painter().layout_no_wrap(artist_str, artist_font, crate::ui::theme::palette().text_2);
        ui.painter().galley(pos2(meta_left, rect.center().y + 5.0), artist_galley, crate::ui::theme::palette().text_2);

        // Badge: LOSSLESS
        ui.painter().text(
            pos2(rect.right() - 12.0, rect.center().y),
            Align2::RIGHT_CENTER,
            "LOSSLESS",
            FontId::monospace(10.5),
            crate::ui::theme::palette().primary,
        );

        if resp.clicked() || resp.double_clicked() {
            play_local_track_helper(state, track);
        }

        ui.add_space(4.0);
    }

    see_all_clicked
}

fn responsive_card_grid(width: f32, target_w: f32, gap: f32) -> (usize, f32) {
    let num_cols = ((width + gap) / (target_w + gap)).floor().clamp(2.0, 6.0) as usize;
    let col_w = ((width - gap * (num_cols - 1) as f32) / num_cols as f32).floor().max(120.0);
    (num_cols, col_w)
}

fn paint_circle_texture(
    painter: &egui::Painter,
    center: egui::Pos2,
    radius: f32,
    tex_id: egui::TextureId,
) {
    const SEGMENTS: usize = 64;
    let mut mesh = egui::Mesh::with_texture(tex_id);
    mesh.vertices.push(egui::epaint::Vertex {
        pos: center,
        uv: pos2(0.5, 0.5),
        color: Color32::WHITE,
    });
    for i in 0..=SEGMENTS {
        let angle = (i as f32 / SEGMENTS as f32) * std::f32::consts::TAU;
        let (sin, cos) = angle.sin_cos();
        mesh.vertices.push(egui::epaint::Vertex {
            pos: pos2(center.x + cos * radius, center.y + sin * radius),
            uv: pos2(0.5 + 0.5 * cos, 0.5 + 0.5 * sin),
            color: Color32::WHITE,
        });
    }
    for i in 1..=SEGMENTS {
        mesh.add_triangle(0, i as u32, (i + 1) as u32);
    }
    painter.add(egui::Shape::mesh(mesh));
}

fn truncate_search_card_text(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        s.to_string()
    } else {
        let cut: String = s.chars().take(max_chars.saturating_sub(1)).collect();
        format!("{cut}…")
    }
}

#[allow(clippy::too_many_arguments)]
fn render_search_albums_section(
    ui: &mut Ui,
    state: &AppState,
    albums: &[AlbumItem],
    saved_album_ids: &std::collections::HashSet<String>,
    toggled_album: &mut Option<AlbumItem>,
    icons: &ExploreIcons,
    image_cache: &mut RemoteImageCache,
    width: f32,
    max_items: usize,
    show_see_all: bool,
) -> bool {
    let p = crate::ui::theme::palette();
    let header_h = 32.0_f32;
    let (header_rect, _) = ui.allocate_exact_size(vec2(width, header_h), Sense::hover());

    paint_icon(
        ui.painter(),
        icons.disc,
        Rect::from_center_size(pos2(header_rect.left() + 10.0, header_rect.center().y), vec2(16.0, 16.0)),
        p.primary,
    );
    ui.painter().text(
        pos2(header_rect.left() + 24.0, header_rect.center().y),
        Align2::LEFT_CENTER,
        "Albums",
        FontId::proportional(17.0),
        p.text_1,
    );

    let see_all_clicked = if show_see_all {
        render_see_all_button(ui, header_rect, "see_all_albums", albums.len(), icons)
    } else {
        false
    };

    ui.add_space(10.0);

    let gap = 14.0_f32;
    let pad = 8.0_f32;
    let (num_cols, col_w) = responsive_card_grid(width, 184.0, gap);
    let art_size = (col_w - pad * 2.0).max(80.0);
    let card_h = pad + art_size + 48.0;

    egui::Grid::new("search_albums_grid")
        .spacing(vec2(gap, gap))
        .show(ui, |ui| {
            for (idx, album) in albums.iter().take(max_items).enumerate() {
                ui.allocate_ui(vec2(col_w, card_h), |ui| {
                    let is_saved = saved_album_ids.contains(&album.id);
                    if render_search_album_card(ui, state, album, is_saved, icons, image_cache, col_w, card_h) {
                        *toggled_album = Some(album.clone());
                    }
                });
                if (idx + 1) % num_cols == 0 {
                    ui.end_row();
                }
            }
        });

    see_all_clicked
}

#[allow(clippy::too_many_arguments)]
fn render_search_album_card(
    ui: &mut Ui,
    state: &AppState,
    album: &AlbumItem,
    is_saved: bool,
    icons: &ExploreIcons,
    image_cache: &mut RemoteImageCache,
    width: f32,
    height: f32,
) -> bool {
    let p = crate::ui::theme::palette();
    let (card_rect, resp) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    let is_hovered = resp.hovered();

    let bg = if is_hovered {
        p.surface_hover
    } else {
        p.surface_elevated
    };

    let stroke = if is_hovered {
        Stroke::new(1.0_f32, p.primary_tint(120))
    } else {
        Stroke::new(1.0_f32, p.border_subtle)
    };

    ui.painter().rect_filled(card_rect, 10.0, bg);
    ui.painter().rect_stroke(card_rect, 10.0, stroke, egui::StrokeKind::Inside);

    let pad = 8.0_f32;
    let art_size = (width - pad * 2.0).min(height - 56.0).max(60.0);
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
        ui.painter().rect_filled(art_rect, 0.0, p.surface);
        paint_icon(
            ui.painter(),
            icons.disc,
            Rect::from_center_size(art_rect.center(), vec2(32.0, 32.0)),
            p.text_3,
        );
    }

    ui.painter().rect_stroke(
        art_rect,
        0.0,
        Stroke::new(1.0_f32, p.border_subtle),
        egui::StrokeKind::Inside,
    );

    let meta_y = art_rect.bottom() + 8.0;
    let meta_clip = Rect::from_min_max(
        pos2(card_rect.left() + pad, meta_y - 2.0),
        pos2(card_rect.right() - pad, card_rect.bottom() - 4.0),
    )
    .intersect(ui.clip_rect());
    let tp = ui.painter().with_clip_rect(meta_clip);

    let max_title = ((width - pad * 2.0) / 7.2).floor().max(8.0) as usize;
    let max_artist = ((width - pad * 2.0) / 6.4).floor().max(8.0) as usize;
    let title_galley = tp.layout_no_wrap(truncate_search_card_text(&album.title, max_title), FontId::proportional(13.0), p.text_1);
    tp.galley(pos2(card_rect.left() + pad, meta_y), title_galley, p.text_1);

    let artist_galley = tp.layout_no_wrap(truncate_search_card_text(&album.artist, max_artist), FontId::proportional(11.0), p.text_2);
    tp.galley(pos2(card_rect.left() + pad, meta_y + 17.0), artist_galley, p.text_2);

    let heart_clicked = crate::ui::home::shelves::render_hover_heart_badge_glyphs(
        ui,
        art_rect,
        ("search_album_save", &album.id),
        is_saved,
        is_hovered,
        egui_phosphor::regular::HEART,
        egui_phosphor::fill::HEART,
        "Save album to library",
        "Remove album from library",
    );

    if resp.clicked() && !heart_clicked {
        play_album_item_helper(state, album, "youtube-wasm");
    }
    heart_clicked
}

#[allow(clippy::too_many_arguments)]
fn render_search_artists_section(
    ui: &mut Ui,
    artists: &[ArtistItem],
    icons: &ExploreIcons,
    image_cache: &mut RemoteImageCache,
    width: f32,
    max_items: usize,
    show_see_all: bool,
) -> bool {
    let p = crate::ui::theme::palette();
    let header_h = 32.0_f32;
    let (header_rect, _) = ui.allocate_exact_size(vec2(width, header_h), Sense::hover());

    paint_icon(
        ui.painter(),
        icons.disc,
        Rect::from_center_size(pos2(header_rect.left() + 10.0, header_rect.center().y), vec2(16.0, 16.0)),
        p.primary,
    );
    ui.painter().text(
        pos2(header_rect.left() + 24.0, header_rect.center().y),
        Align2::LEFT_CENTER,
        "Artists",
        FontId::proportional(17.0),
        p.text_1,
    );

    let see_all_clicked = if show_see_all {
        render_see_all_button(ui, header_rect, "see_all_artists", artists.len(), icons)
    } else {
        false
    };

    ui.add_space(10.0);

    let gap = 14.0_f32;
    let (num_cols, col_w) = responsive_card_grid(width, 168.0, gap);
    let avatar_size = 88.0_f32;
    let card_h = 166.0_f32;

    egui::Grid::new("search_artists_grid")
        .spacing(vec2(gap, gap))
        .show(ui, |ui| {
            for (idx, artist) in artists.iter().take(max_items).enumerate() {
                ui.allocate_ui(vec2(col_w, card_h), |ui| {
                    let (card_rect, resp) = ui.allocate_exact_size(vec2(col_w, card_h), Sense::click());
                    let is_hovered = resp.hovered();

                    let bg = if is_hovered {
                        p.surface_hover
                    } else {
                        p.surface_elevated
                    };
                    let stroke = if is_hovered {
                        p.primary_tint(120)
                    } else {
                        p.border_subtle
                    };
                    ui.painter().rect_filled(card_rect, 10.0, bg);
                    ui.painter().rect_stroke(
                        card_rect,
                        10.0,
                        Stroke::new(1.0_f32, stroke),
                        egui::StrokeKind::Inside,
                    );

                    // Circular Avatar (UV-mapped circle mesh for clean shape coding)
                    let center = pos2(card_rect.center().x, card_rect.top() + 58.0);
                    let radius = avatar_size * 0.5;

                    let mut painted = false;
                    if let Some(url) = &artist.avatar_url {
                        if let Some(tex) = image_cache.get_or_request(ui.ctx(), url) {
                            paint_circle_texture(ui.painter(), center, radius, tex.id());
                            painted = true;
                        }
                    }

                    if !painted {
                        ui.painter().circle_filled(center, radius, p.surface);
                    }
                    ui.painter().circle_stroke(center, radius, Stroke::new(1.0_f32, p.border_subtle));

                    let max_chars = ((col_w - 16.0) / 7.5).floor().max(8.0) as usize;
                    let text_clip = card_rect.shrink(6.0).intersect(ui.clip_rect());
                    let tp = ui.painter().with_clip_rect(text_clip);

                    // Artist name
                    tp.text(
                        pos2(card_rect.center().x, center.y + radius + 18.0),
                        Align2::CENTER_CENTER,
                        truncate_search_card_text(&artist.name, max_chars),
                        FontId::proportional(13.5),
                        p.text_1,
                    );

                    let sub_text = artist.subscribers.as_deref().unwrap_or("Artist");
                    tp.text(
                        pos2(card_rect.center().x, center.y + radius + 36.0),
                        Align2::CENTER_CENTER,
                        truncate_search_card_text(sub_text, max_chars),
                        FontId::proportional(11.0),
                        p.text_2,
                    );
                });
                if (idx + 1) % num_cols == 0 {
                    ui.end_row();
                }
            }
        });

    see_all_clicked
}

#[allow(clippy::too_many_arguments)]
fn render_search_playlists_section(
    ui: &mut Ui,
    state: &AppState,
    playlists: &[PlaylistItem],
    saved_playlist_ids: &std::collections::HashSet<String>,
    toggled_playlist: &mut Option<PlaylistItem>,
    icons: &ExploreIcons,
    image_cache: &mut RemoteImageCache,
    width: f32,
    max_items: usize,
    show_see_all: bool,
) -> bool {
    let p = crate::ui::theme::palette();
    let header_h = 32.0_f32;
    let (header_rect, _) = ui.allocate_exact_size(vec2(width, header_h), Sense::hover());

    paint_icon(
        ui.painter(),
        icons.disc,
        Rect::from_center_size(pos2(header_rect.left() + 10.0, header_rect.center().y), vec2(16.0, 16.0)),
        p.primary,
    );
    ui.painter().text(
        pos2(header_rect.left() + 24.0, header_rect.center().y),
        Align2::LEFT_CENTER,
        "Playlists",
        FontId::proportional(17.0),
        p.text_1,
    );

    let see_all_clicked = if show_see_all {
        render_see_all_button(ui, header_rect, "see_all_playlists", playlists.len(), icons)
    } else {
        false
    };

    ui.add_space(10.0);

    let gap = 14.0_f32;
    let pad = 8.0_f32;
    let (num_cols, col_w) = responsive_card_grid(width, 184.0, gap);
    let art_size = (col_w - pad * 2.0).max(80.0);
    let card_h = pad + art_size + 48.0;

    egui::Grid::new("search_playlists_grid")
        .spacing(vec2(gap, gap))
        .show(ui, |ui| {
            for (idx, pl) in playlists.iter().take(max_items).enumerate() {
                ui.allocate_ui(vec2(col_w, card_h), |ui| {
                    let (card_rect, resp) = ui.allocate_exact_size(vec2(col_w, card_h), Sense::click());
                    let is_hovered = resp.hovered();

                    let bg = if is_hovered {
                        p.surface_hover
                    } else {
                        p.surface_elevated
                    };
                    let stroke = if is_hovered {
                        p.primary_tint(120)
                    } else {
                        p.border_subtle
                    };
                    ui.painter().rect_filled(card_rect, 10.0, bg);
                    ui.painter().rect_stroke(
                        card_rect,
                        10.0,
                        Stroke::new(1.0_f32, stroke),
                        egui::StrokeKind::Inside,
                    );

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
                        ui.painter().rect_filled(art_rect, 0.0, p.surface);
                        paint_icon(
                            ui.painter(),
                            icons.disc,
                            Rect::from_center_size(art_rect.center(), vec2(32.0, 32.0)),
                            p.text_3,
                        );
                    }
                    ui.painter().rect_stroke(
                        art_rect,
                        0.0,
                        Stroke::new(1.0_f32, p.border_subtle),
                        egui::StrokeKind::Inside,
                    );

                    let meta_y = art_rect.bottom() + 8.0;
                    let meta_clip = Rect::from_min_max(
                        pos2(card_rect.left() + pad, meta_y - 2.0),
                        pos2(card_rect.right() - pad, card_rect.bottom() - 4.0),
                    )
                    .intersect(ui.clip_rect());
                    let tp = ui.painter().with_clip_rect(meta_clip);

                    let max_title = ((col_w - pad * 2.0) / 7.2).floor().max(8.0) as usize;
                    let max_sub = ((col_w - pad * 2.0) / 6.4).floor().max(8.0) as usize;
                    let title_galley = tp.layout_no_wrap(truncate_search_card_text(&pl.title, max_title), FontId::proportional(13.0), p.text_1);
                    tp.galley(pos2(card_rect.left() + pad, meta_y), title_galley, p.text_1);

                    let sub = pl
                        .author
                        .clone()
                        .or_else(|| pl.item_count.map(|c| format!("{} tracks", c)))
                        .unwrap_or_else(|| "Playlist".to_string());
                    let sub_galley = tp.layout_no_wrap(truncate_search_card_text(&sub, max_sub), FontId::proportional(11.0), p.text_2);
                    tp.galley(pos2(card_rect.left() + pad, meta_y + 17.0), sub_galley, p.text_2);

                    let is_saved = saved_playlist_ids.contains(&pl.id);
                    let heart_clicked = crate::ui::home::shelves::render_hover_heart_badge_glyphs(
                        ui,
                        art_rect,
                        ("search_playlist_save", &pl.id),
                        is_saved,
                        is_hovered,
                        egui_phosphor::regular::HEART,
                        egui_phosphor::fill::HEART,
                        "Save playlist to library",
                        "Remove playlist from library",
                    );
                    if heart_clicked {
                        *toggled_playlist = Some(pl.clone());
                    }

                    if resp.clicked() && !heart_clicked {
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

    see_all_clicked
}

fn render_search_loading(ui: &mut Ui, width: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(width, 160.0), Sense::hover());
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        "Searching across local and remote sources...",
        FontId::proportional(15.0),
        crate::ui::theme::palette().text_2,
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
        crate::ui::theme::palette().text_2,
    );
}
