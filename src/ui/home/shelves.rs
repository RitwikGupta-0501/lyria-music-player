use egui::{
    pos2, vec2, Align2, Color32, CornerRadius, FontId, Rect, Response, RichText, Sense, Stroke,
    Ui,
};

use lyria_core::AppState;
use lyria_core::db::canonical::FederatedTrack;
use lyria_core::db::queries::{HeavyRotationShelf, IncompleteSessionItem};
use crate::ui::explore::image_cache::RemoteImageCache;
use crate::ui::home::icons::HomeIcons;
use crate::ui::home::state::{HeavyRotationTab, HomeViewState};


pub fn render_deep_shelves(
    ui: &mut Ui,
    state: &AppState,
    home_state: &mut HomeViewState,
    icons: &HomeIcons,
    image_cache: &mut RemoteImageCache,
) {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing = vec2(0.0, 36.0);

        // 1. Jump Back In Shelf (if incomplete sessions exist)
        let incomplete_sessions = home_state
            .local_shelves
            .as_ref()
            .map(|s| s.jump_back_in.clone())
            .unwrap_or_default();

        if !incomplete_sessions.is_empty() {
            render_jump_back_in_shelf(
                ui,
                state,
                home_state,
                &incomplete_sessions,
                icons,
                image_cache,
            );
        }

        // 2. Daily Discover Carousel (Federated Exploration)
        if !home_state.daily_discover.is_empty() {
            render_daily_discover_carousel(ui, state, home_state, icons, image_cache);
        }

        // 3. Telemetry 2-Column Bento: Heavy Rotation + Forgotten Favorites
        render_telemetry_bento(ui, state, home_state, icons, image_cache);
    });
}

fn render_jump_back_in_shelf(
    ui: &mut Ui,
    state: &AppState,
    home_state: &mut HomeViewState,
    sessions: &[IncompleteSessionItem],
    icons: &HomeIcons,
    image_cache: &mut RemoteImageCache,
) {
    let card_w = 176.0_f32;
    let card_h = 236.0_f32;
    let spacing = 16.0_f32;
    let ctx = ui.ctx().clone();

    let mut play_session_item: Option<IncompleteSessionItem> = None;

    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing = vec2(0.0, 14.0);

        // Section Title & Controls
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 0.0);
            let (icon_rect, _) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::hover());
            ui.painter().text(
                icon_rect.center(),
                Align2::CENTER_CENTER,
                icons.clock_counter_clockwise,
                FontId::proportional(18.0),
                crate::ui::theme::palette().primary,
            );
            ui.label(
                RichText::new("Jump Back In")
                    .size(20.0)
                    .strong()
                    .color(crate::ui::theme::palette().text_1),
            );

            let total_w = sessions.len() as f32 * card_w + (sessions.len().saturating_sub(1) as f32) * spacing;
            let vis_w = ui.available_width();
            if total_w > vis_w {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing = vec2(6.0, 0.0);
                    if render_shelf_chevron(ui, icons.caret_right, home_state.jump_back_scroll_offset < total_w - vis_w - 5.0).clicked() {
                        home_state.jump_back_scroll_offset =
                            (home_state.jump_back_scroll_offset + (card_w + spacing)).min(total_w - vis_w);
                    }
                    if render_shelf_chevron(ui, icons.caret_left, home_state.jump_back_scroll_offset > 5.0).clicked() {
                        home_state.jump_back_scroll_offset =
                            (home_state.jump_back_scroll_offset - (card_w + spacing)).max(0.0);
                    }
                });
            }
        });

        // Horizontal Carousel
        let scroll_out = egui::ScrollArea::horizontal()
            .id_salt("home_jump_back_scroll")
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
            .auto_shrink([false, false])
            .horizontal_scroll_offset(home_state.jump_back_scroll_offset)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing = vec2(spacing, 0.0);

                    for session in sessions {
                        let (rect, resp) =
                            ui.allocate_exact_size(vec2(card_w, card_h), Sense::click());
                        if !ui.is_rect_visible(rect) {
                            continue;
                        }
                        let hovered = resp.hovered();

                        let art_rect = Rect::from_min_size(rect.min, vec2(card_w, card_w));

                        let art_tex = session
                            .cover_art_url
                            .as_deref()
                            .and_then(|url| image_cache.get_or_request(&ctx, url));

                        if let Some(tex) = art_tex {
                            crate::ui::home::paint_rounded_texture(
                                ui.painter(),
                                art_rect,
                                tex.id(),
                                8.0,
                                Color32::WHITE,
                            );
                        } else {
                            ui.painter().rect_filled(
                                art_rect,
                                CornerRadius::same(8),
                                crate::ui::theme::palette().surface_elevated,
                            );
                            ui.painter().text(
                                art_rect.center(),
                                Align2::CENTER_CENTER,
                                icons.disc,
                                FontId::proportional(32.0),
                                crate::ui::theme::palette().text_3,
                            );
                        }

                        // Progress bar rail at bottom of artwork
                        let progress_ratio = (session.progress_percent / 100.0).clamp(0.0, 1.0);
                        let bar_bg = Rect::from_min_size(
                            pos2(art_rect.min.x, art_rect.bottom() - 4.0),
                            vec2(card_w, 4.0),
                        );
                        ui.painter().rect_filled(
                            bar_bg,
                            CornerRadius::same(2),
                            Color32::from_rgba_unmultiplied(0, 0, 0, 120),
                        );
                        let bar_fill = Rect::from_min_size(
                            pos2(art_rect.min.x, art_rect.bottom() - 4.0),
                            vec2(card_w * progress_ratio, 4.0),
                        );
                        ui.painter().rect_filled(
                            bar_fill,
                            CornerRadius::same(2),
                            crate::ui::theme::palette().primary,
                        );

                        // Hover play overlay
                        if hovered {
                            ui.painter().rect_filled(
                                art_rect,
                                CornerRadius::same(8),
                                Color32::from_rgba_unmultiplied(0, 0, 0, 100),
                            );
                            let play_c = art_rect.center();
                            ui.painter().circle_filled(play_c, 22.0, crate::ui::theme::palette().primary);
                            ui.painter().text(
                                play_c,
                                Align2::CENTER_CENTER,
                                icons.play_fill,
                                FontId::proportional(16.0),
                                Color32::from_rgb(18, 19, 22),
                            );
                        }

                        // Title & Artist below art
                        let text_y = art_rect.bottom() + 8.0;
                        ui.painter().text(
                            pos2(rect.min.x, text_y),
                            Align2::LEFT_TOP,
                            truncate(&session.title, 20),
                            FontId::proportional(13.5),
                            if hovered { crate::ui::theme::palette().primary_dark } else { crate::ui::theme::palette().text_1 },
                        );

                        ui.painter().text(
                            pos2(rect.min.x, text_y + 19.0),
                            Align2::LEFT_TOP,
                            truncate(&session.subtitle, 22),
                            FontId::proportional(12.0),
                            crate::ui::theme::palette().text_2,
                        );

                        if resp.clicked() {
                            play_session_item = Some(session.clone());
                        }
                    }
                });
            });
        home_state.jump_back_scroll_offset = scroll_out.state.clamped_offset().x;

        if let Some(session) = play_session_item {
            home_state.play_incomplete_session(state, &session);
        }
    });
}

fn render_daily_discover_carousel(
    ui: &mut Ui,
    state: &AppState,
    home_state: &mut HomeViewState,
    icons: &HomeIcons,
    image_cache: &mut RemoteImageCache,
) {
    let tracks = home_state.daily_discover.clone();
    let card_w = 176.0_f32;
    let card_h = 236.0_f32;
    let spacing = 16.0_f32;
    let ctx = ui.ctx().clone();

    let mut play_track: Option<FederatedTrack> = None;
    let mut toggle_like_track: Option<FederatedTrack> = None;

    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing = vec2(0.0, 14.0);

        // Section Title & Controls
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 0.0);
            let (icon_rect, _) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::hover());
            ui.painter().text(
                icon_rect.center(),
                Align2::CENTER_CENTER,
                icons.compass,
                FontId::proportional(18.0),
                crate::ui::theme::palette().primary,
            );
            ui.label(
                RichText::new("Daily Discover")
                    .size(20.0)
                    .strong()
                    .color(crate::ui::theme::palette().text_1),
            );

            let total_w = tracks.len() as f32 * card_w + (tracks.len().saturating_sub(1) as f32) * spacing;
            let vis_w = ui.available_width();
            if total_w > vis_w {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing = vec2(6.0, 0.0);
                    if render_shelf_chevron(ui, icons.caret_right, home_state.discover_scroll_offset < total_w - vis_w - 5.0).clicked() {
                        home_state.discover_scroll_offset =
                            (home_state.discover_scroll_offset + (card_w + spacing)).min(total_w - vis_w);
                    }
                    if render_shelf_chevron(ui, icons.caret_left, home_state.discover_scroll_offset > 5.0).clicked() {
                        home_state.discover_scroll_offset =
                            (home_state.discover_scroll_offset - (card_w + spacing)).max(0.0);
                    }
                });
            }
        });

        // Horizontal Track Container
        let scroll_out = egui::ScrollArea::horizontal()
            .id_salt("home_discover_scroll")
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
            .auto_shrink([false, false])
            .horizontal_scroll_offset(home_state.discover_scroll_offset)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing = vec2(spacing, 0.0);

                    for track in &tracks {
                        let (rect, resp) =
                            ui.allocate_exact_size(vec2(card_w, card_h), Sense::click());
                        if !ui.is_rect_visible(rect) {
                            continue;
                        }
                        let hovered = resp.hovered();

                        let art_rect = Rect::from_min_size(rect.min, vec2(card_w, card_w));

                        let art_tex = track
                            .cover_art_url
                            .as_deref()
                            .and_then(|url| image_cache.get_or_request(&ctx, url));

                        if let Some(tex) = art_tex {
                            crate::ui::home::paint_rounded_texture(
                                ui.painter(),
                                art_rect,
                                tex.id(),
                                8.0,
                                Color32::WHITE,
                            );
                        } else {
                            ui.painter().rect_filled(
                                art_rect,
                                CornerRadius::same(8),
                                crate::ui::theme::palette().surface_elevated,
                            );
                            ui.painter().text(
                                art_rect.center(),
                                Align2::CENTER_CENTER,
                                icons.disc,
                                FontId::proportional(32.0),
                                crate::ui::theme::palette().text_3,
                            );
                        }

                        // Hover play overlay
                        if hovered {
                            ui.painter().rect_filled(
                                art_rect,
                                CornerRadius::same(8),
                                Color32::from_rgba_unmultiplied(0, 0, 0, 100),
                            );
                            let play_c = art_rect.center();
                            ui.painter().circle_filled(play_c, 22.0, crate::ui::theme::palette().primary);
                            ui.painter().text(
                                play_c,
                                Align2::CENTER_CENTER,
                                icons.play_fill,
                                FontId::proportional(16.0),
                                Color32::from_rgb(18, 19, 22),
                            );
                        }

                        // Hover / Liked heart badge (top-right, matching SvelteKit TrackCard)
                        let heart_clicked = render_hover_heart_badge(
                            ui,
                            art_rect,
                            ("discover_like", &track.canonical_key),
                            track.liked,
                            hovered,
                            icons,
                        );
                        if heart_clicked {
                            toggle_like_track = Some(track.clone());
                        }

                        // Title & Artist
                        let text_y = art_rect.bottom() + 8.0;
                        ui.painter().text(
                            pos2(rect.min.x, text_y),
                            Align2::LEFT_TOP,
                            truncate(&track.title, 20),
                            FontId::proportional(13.5),
                            if hovered { crate::ui::theme::palette().primary_dark } else { crate::ui::theme::palette().text_1 },
                        );

                        ui.painter().text(
                            pos2(rect.min.x, text_y + 19.0),
                            Align2::LEFT_TOP,
                            truncate(&track.artist, 22),
                            FontId::proportional(12.0),
                            crate::ui::theme::palette().text_2,
                        );

                        if resp.clicked() && !heart_clicked {
                            play_track = Some(track.clone());
                        }
                    }
                });
            });
        home_state.discover_scroll_offset = scroll_out.state.clamped_offset().x;

        if let Some(track) = toggle_like_track {
            home_state.toggle_like(state, &track);
        }
        if let Some(track) = play_track {
            home_state.play_federated_track(state, &track);
        }
    });
}

fn render_telemetry_bento(
    ui: &mut Ui,
    state: &AppState,
    home_state: &mut HomeViewState,
    icons: &HomeIcons,
    image_cache: &mut RemoteImageCache,
) {
    let heavy_rot = home_state
        .local_shelves
        .as_ref()
        .map(|s| s.heavy_rotation.clone())
        .unwrap_or_else(|| HeavyRotationShelf {
            artists: Vec::new(),
            albums: Vec::new(),
        });

    let forgotten_favs = home_state
        .local_shelves
        .as_ref()
        .map(|s| s.forgotten_favorites.clone())
        .unwrap_or_default();

    let has_heavy = !heavy_rot.artists.is_empty() || !heavy_rot.albums.is_empty();
    let has_forgotten = !forgotten_favs.is_empty();

    if !has_heavy && !has_forgotten {
        return;
    }

    let avail_w = ui.available_width();
    let is_stacked = avail_w < 950.0 || !has_heavy || !has_forgotten;

    if is_stacked {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 36.0);
            if has_heavy {
                render_heavy_rotation_column(ui, home_state, &heavy_rot, icons, image_cache);
            }
            if has_forgotten {
                render_forgotten_favorites_column(ui, state, home_state, &forgotten_favs, icons, image_cache);
            }
        });
    } else {
        ui.horizontal(|ui| {
            let col_w = (avail_w - 24.0) / 2.0;
            ui.allocate_ui(vec2(col_w, 0.0), |ui| {
                render_heavy_rotation_column(ui, home_state, &heavy_rot, icons, image_cache);
            });
            ui.add_space(24.0);
            ui.allocate_ui(vec2(col_w, 0.0), |ui| {
                render_forgotten_favorites_column(ui, state, home_state, &forgotten_favs, icons, image_cache);
            });
        });
    }
}

fn render_heavy_rotation_column(
    ui: &mut Ui,
    home_state: &mut HomeViewState,
    heavy_rot: &HeavyRotationShelf,
    icons: &HomeIcons,
    image_cache: &mut RemoteImageCache,
) {
    let ctx = ui.ctx().clone();

    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing = vec2(0.0, 14.0);

        // Header with Tab Pills
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 0.0);
            let (icon_rect, _) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::hover());
            ui.painter().text(
                icon_rect.center(),
                Align2::CENTER_CENTER,
                icons.flame,
                FontId::proportional(18.0),
                crate::ui::theme::palette().primary,
            );
            ui.label(
                RichText::new("Heavy Rotation")
                    .size(20.0)
                    .strong()
                    .color(crate::ui::theme::palette().text_1),
            );

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing = vec2(6.0, 0.0);

                // Albums tab pill
                let is_albums = home_state.heavy_rotation_tab == HeavyRotationTab::Albums;
                if render_rot_tab(ui, "Top Albums", icons.disc, is_albums).clicked() {
                    home_state.heavy_rotation_tab = HeavyRotationTab::Albums;
                }

                // Artists tab pill
                let is_artists = home_state.heavy_rotation_tab == HeavyRotationTab::Artists;
                if render_rot_tab(ui, "Top Artists", icons.user, is_artists).clicked() {
                    home_state.heavy_rotation_tab = HeavyRotationTab::Artists;
                }
            });
        });

        // Content Carousel
        match home_state.heavy_rotation_tab {
            HeavyRotationTab::Artists => {
                let card_w = 120.0_f32;
                let card_h = 160.0_f32;
                let spacing = 14.0_f32;

                let scroll_out = egui::ScrollArea::horizontal()
                    .id_salt("home_artists_scroll")
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                    .auto_shrink([false, false])
                    .horizontal_scroll_offset(home_state.artists_scroll_offset)
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing = vec2(spacing, 0.0);

                            for artist in &heavy_rot.artists {
                                let (rect, resp) =
                                    ui.allocate_exact_size(vec2(card_w, card_h), Sense::click());
                                if !ui.is_rect_visible(rect) {
                                    continue;
                                }
                                let hovered = resp.hovered();

                                // Circular avatar
                                let avatar_radius = card_w / 2.0 - 4.0;
                                let avatar_center = pos2(rect.center().x, rect.min.y + avatar_radius + 4.0);

                                let art_tex = artist
                                    .avatar_url
                                    .as_deref()
                                    .and_then(|url| image_cache.get_or_request(&ctx, url));

                                if let Some(tex) = art_tex {
                                    crate::ui::home::paint_circle_texture(
                                        ui.painter(),
                                        avatar_center,
                                        avatar_radius,
                                        tex.id(),
                                        Color32::WHITE,
                                    );
                                } else {
                                    ui.painter().circle_filled(
                                        avatar_center,
                                        avatar_radius,
                                        crate::ui::theme::palette().surface_elevated,
                                    );
                                    ui.painter().text(
                                        avatar_center,
                                        Align2::CENTER_CENTER,
                                        icons.user,
                                        FontId::proportional(28.0),
                                        crate::ui::theme::palette().text_3,
                                    );
                                }

                                if hovered {
                                    ui.painter().circle_stroke(
                                        avatar_center,
                                        avatar_radius,
                                        Stroke::new(2.0_f32, crate::ui::theme::palette().primary),
                                    );
                                }

                                // Artist name centered
                                let name_y = rect.min.y + avatar_radius * 2.0 + 12.0;
                                ui.painter().text(
                                    pos2(rect.center().x, name_y),
                                    Align2::CENTER_TOP,
                                    truncate(&artist.artist, 14),
                                    FontId::proportional(12.5),
                                    if hovered { crate::ui::theme::palette().primary_dark } else { crate::ui::theme::palette().text_1 },
                                );
                            }
                        });
                    });
                home_state.artists_scroll_offset = scroll_out.state.clamped_offset().x;
            }
            HeavyRotationTab::Albums => {
                let card_w = 140.0_f32;
                let card_h = 196.0_f32;
                let spacing = 14.0_f32;

                let scroll_out = egui::ScrollArea::horizontal()
                    .id_salt("home_albums_scroll")
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                    .auto_shrink([false, false])
                    .horizontal_scroll_offset(home_state.albums_scroll_offset)
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing = vec2(spacing, 0.0);

                            for album in &heavy_rot.albums {
                                let (rect, resp) =
                                    ui.allocate_exact_size(vec2(card_w, card_h), Sense::click());
                                if !ui.is_rect_visible(rect) {
                                    continue;
                                }
                                let hovered = resp.hovered();

                                let art_rect = Rect::from_min_size(rect.min, vec2(card_w, card_w));

                                let art_tex = album
                                    .cover_art_url
                                    .as_deref()
                                    .and_then(|url| image_cache.get_or_request(&ctx, url));

                                if let Some(tex) = art_tex {
                                    crate::ui::home::paint_rounded_texture(
                                        ui.painter(),
                                        art_rect,
                                        tex.id(),
                                        8.0,
                                        Color32::WHITE,
                                    );
                                } else {
                                    ui.painter().rect_filled(
                                        art_rect,
                                        CornerRadius::same(8),
                                        crate::ui::theme::palette().surface_elevated,
                                    );
                                }

                                if hovered {
                                    ui.painter().rect_stroke(
                                        art_rect,
                                        CornerRadius::same(8),
                                        Stroke::new(1.5_f32, crate::ui::theme::palette().primary),
                                        egui::StrokeKind::Inside,
                                    );
                                }

                                let text_y = art_rect.bottom() + 6.0;
                                ui.painter().text(
                                    pos2(rect.min.x, text_y),
                                    Align2::LEFT_TOP,
                                    truncate(&album.album_title, 16),
                                    FontId::proportional(12.5),
                                    if hovered { crate::ui::theme::palette().primary_dark } else { crate::ui::theme::palette().text_1 },
                                );

                                if !album.artist.is_empty() {
                                    ui.painter().text(
                                        pos2(rect.min.x, text_y + 17.0),
                                        Align2::LEFT_TOP,
                                        truncate(&album.artist, 18),
                                        FontId::proportional(11.5),
                                        crate::ui::theme::palette().text_2,
                                    );
                                }
                            }
                        });
                    });
                home_state.albums_scroll_offset = scroll_out.state.clamped_offset().x;
            }
        }
    });
}

fn render_forgotten_favorites_column(
    ui: &mut Ui,
    state: &AppState,
    home_state: &mut HomeViewState,
    tracks: &[FederatedTrack],
    icons: &HomeIcons,
    image_cache: &mut RemoteImageCache,
) {
    let card_w = 140.0_f32;
    let card_h = 196.0_f32;
    let spacing = 14.0_f32;
    let ctx = ui.ctx().clone();

    let mut play_track: Option<FederatedTrack> = None;
    let mut toggle_like_track: Option<FederatedTrack> = None;

    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing = vec2(0.0, 14.0);

        // Section Title
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 0.0);
            let (icon_rect, _) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::hover());
            ui.painter().text(
                icon_rect.center(),
                Align2::CENTER_CENTER,
                icons.clock_counter_clockwise,
                FontId::proportional(18.0),
                crate::ui::theme::palette().primary,
            );
            ui.label(
                RichText::new("Forgotten Favorites")
                    .size(20.0)
                    .strong()
                    .color(crate::ui::theme::palette().text_1),
            );

            let total_w = tracks.len() as f32 * card_w + (tracks.len().saturating_sub(1) as f32) * spacing;
            let vis_w = ui.available_width();
            if total_w > vis_w {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing = vec2(6.0, 0.0);
                    if render_shelf_chevron(ui, icons.caret_right, home_state.forgotten_scroll_offset < total_w - vis_w - 5.0).clicked() {
                        home_state.forgotten_scroll_offset =
                            (home_state.forgotten_scroll_offset + (card_w + spacing)).min(total_w - vis_w);
                    }
                    if render_shelf_chevron(ui, icons.caret_left, home_state.forgotten_scroll_offset > 5.0).clicked() {
                        home_state.forgotten_scroll_offset =
                            (home_state.forgotten_scroll_offset - (card_w + spacing)).max(0.0);
                    }
                });
            }
        });

        // Horizontal Track Container
        let scroll_out = egui::ScrollArea::horizontal()
            .id_salt("home_forgotten_scroll")
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
            .auto_shrink([false, false])
            .horizontal_scroll_offset(home_state.forgotten_scroll_offset)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing = vec2(spacing, 0.0);

                    for track in tracks {
                        let (rect, resp) =
                            ui.allocate_exact_size(vec2(card_w, card_h), Sense::click());
                        if !ui.is_rect_visible(rect) {
                            continue;
                        }
                        let hovered = resp.hovered();

                        let art_rect = Rect::from_min_size(rect.min, vec2(card_w, card_w));

                        let art_tex = track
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
                                CornerRadius::same(8),
                                crate::ui::theme::palette().surface_elevated,
                            );
                        }

                        if hovered {
                            ui.painter().rect_filled(
                                art_rect,
                                CornerRadius::same(8),
                                Color32::from_rgba_unmultiplied(0, 0, 0, 100),
                            );
                            let play_c = art_rect.center();
                            ui.painter().circle_filled(play_c, 20.0, crate::ui::theme::palette().primary);
                            ui.painter().text(
                                play_c,
                                Align2::CENTER_CENTER,
                                icons.play_fill,
                                FontId::proportional(14.0),
                                Color32::from_rgb(18, 19, 22),
                            );
                        }

                        let heart_clicked = render_hover_heart_badge(
                            ui,
                            art_rect,
                            ("forgotten_like", &track.canonical_key),
                            track.liked,
                            hovered,
                            icons,
                        );
                        if heart_clicked {
                            toggle_like_track = Some(track.clone());
                        }

                        let text_y = art_rect.bottom() + 6.0;
                        ui.painter().text(
                            pos2(rect.min.x, text_y),
                            Align2::LEFT_TOP,
                            truncate(&track.title, 16),
                            FontId::proportional(12.5),
                            if hovered { crate::ui::theme::palette().primary_dark } else { crate::ui::theme::palette().text_1 },
                        );

                        ui.painter().text(
                            pos2(rect.min.x, text_y + 17.0),
                            Align2::LEFT_TOP,
                            truncate(&track.artist, 18),
                            FontId::proportional(11.5),
                            crate::ui::theme::palette().text_2,
                        );

                        if resp.clicked() && !heart_clicked {
                            play_track = Some(track.clone());
                        }
                    }
                });
            });
        home_state.forgotten_scroll_offset = scroll_out.state.clamped_offset().x;

        if let Some(track) = toggle_like_track {
            home_state.toggle_like(state, &track);
        }
        if let Some(track) = play_track {
            home_state.play_federated_track(state, &track);
        }
    });
}

fn render_hover_heart_badge(
    ui: &mut Ui,
    art_rect: Rect,
    id_salt: impl std::hash::Hash + std::fmt::Debug,
    is_liked: bool,
    card_hovered: bool,
    icons: &HomeIcons,
) -> bool {
    render_hover_heart_badge_glyphs(
        ui,
        art_rect,
        id_salt,
        is_liked,
        card_hovered,
        icons.heart_regular,
        icons.heart_fill,
        "Save to favorites",
        "Remove from favorites",
    )
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn render_hover_heart_badge_glyphs(
    ui: &mut Ui,
    art_rect: Rect,
    id_salt: impl std::hash::Hash + std::fmt::Debug,
    is_liked: bool,
    card_hovered: bool,
    heart_regular: &str,
    heart_fill: &str,
    tooltip_add: &str,
    tooltip_remove: &str,
) -> bool {
    if !is_liked && !card_hovered {
        return false;
    }

    let palette = crate::ui::theme::palette();
    let center = pos2(art_rect.right() - 18.0, art_rect.top() + 18.0);
    let hit_rect = Rect::from_center_size(center, vec2(28.0, 28.0));
    let resp = ui.interact(hit_rect, ui.scope_id().with(id_salt), Sense::click());
    let hovered = resp.hovered();
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    let (bg, border) = if is_liked {
        (
            Color32::from_rgba_unmultiplied(45, 35, 25, 230),
            Stroke::new(1.0_f32, palette.primary),
        )
    } else if hovered {
        (
            Color32::from_rgba_unmultiplied(30, 32, 40, 240),
            Stroke::new(1.0_f32, palette.primary),
        )
    } else {
        (
            Color32::from_rgba_unmultiplied(18, 20, 26, 215),
            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 45)),
        )
    };

    ui.painter().circle_filled(center, 13.0, bg);
    ui.painter().circle_stroke(center, 13.0, border);

    let (glyph, family, tint) = if is_liked {
        (
            heart_fill,
            egui::FontFamily::Name("phosphor-fill".into()),
            palette.primary_glow,
        )
    } else {
        (
            heart_regular,
            egui::FontFamily::Proportional,
            Color32::WHITE,
        )
    };

    ui.painter().text(
        center,
        Align2::CENTER_CENTER,
        glyph,
        FontId::new(14.0, family),
        tint,
    );

    resp.on_hover_text(if is_liked { tooltip_remove } else { tooltip_add })
        .clicked()
}

fn render_rot_tab(
    ui: &mut Ui,
    label: &str,
    icon: &str,
    is_active: bool,
) -> Response {
    let palette = crate::ui::theme::palette();
    let padding = vec2(10.0, 5.0);
    let text_color = if is_active {
        palette.primary_dark
    } else {
        palette.text_2
    };
    let galley = ui.painter().layout_no_wrap(
        label.to_string(),
        FontId::proportional(11.5),
        text_color,
    );

    let btn_size = vec2(14.0 + 6.0 + galley.size().x + padding.x * 2.0, 26.0);
    let (rect, resp) = ui.allocate_exact_size(btn_size, Sense::click());
    let hovered = resp.hovered();
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    let bg = if is_active {
        Color32::from_rgba_unmultiplied(
            palette.primary_dark.r(),
            palette.primary_dark.g(),
            palette.primary_dark.b(),
            32,
        )
    } else if hovered {
        palette.surface_hover
    } else {
        palette.surface_elevated
    };

    let stroke = if is_active {
        Stroke::new(1.0_f32, palette.primary)
    } else {
        Stroke::new(1.0_f32, palette.border_subtle)
    };
    ui.painter()
        .rect(rect, CornerRadius::same(13), bg, stroke, egui::StrokeKind::Inside);

    let icon_center = pos2(rect.min.x + padding.x + 6.0, rect.center().y);
    ui.painter().text(
        icon_center,
        Align2::CENTER_CENTER,
        icon,
        FontId::proportional(12.0),
        text_color,
    );

    let text_pos = pos2(rect.min.x + padding.x + 16.0, rect.center().y - galley.size().y / 2.0);
    ui.painter().galley(text_pos, galley, text_color);

    resp
}

fn render_shelf_chevron(ui: &mut Ui, icon: &str, enabled: bool) -> Response {
    let palette = crate::ui::theme::palette();
    let size = vec2(26.0, 26.0);
    let (rect, resp) = ui.allocate_exact_size(
        size,
        if enabled { Sense::click() } else { Sense::hover() },
    );
    let hovered = resp.hovered() && enabled;
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    let bg = if hovered {
        palette.surface_hover
    } else {
        palette.surface_elevated
    };
    ui.painter().rect(
        rect,
        CornerRadius::same(13),
        bg,
        Stroke::new(1.0_f32, palette.border_subtle),
        egui::StrokeKind::Inside,
    );

    let tint = if enabled {
        if hovered { palette.text_1 } else { palette.text_2 }
    } else {
        Color32::from_rgba_unmultiplied(palette.text_3.r(), palette.text_3.g(), palette.text_3.b(), 120)
    };

    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        icon,
        FontId::proportional(13.0),
        tint,
    );

    resp
}

fn truncate(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        s.to_string()
    } else {
        let truncated: String = s.chars().take(max_chars.saturating_sub(1)).collect();
        format!("{}…", truncated)
    }
}
