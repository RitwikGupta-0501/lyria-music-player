use egui::{
    pos2, vec2, Align, Align2, Color32, CornerRadius, FontId, Layout, Rect, Response, RichText,
    Sense, Stroke, Ui,
};

use lyria_core::AppState;
use lyria_core::db::canonical::FederatedTrack;
use lyria_core::providers::recommendations::AdjacentHorizonPayload;
use crate::ui::explore::category_grid::parse_hex_color;
use crate::ui::explore::image_cache::RemoteImageCache;
use crate::ui::home::icons::HomeIcons;
use crate::ui::home::state::HomeViewState;


pub fn render_spotlight_stage(
    ui: &mut Ui,
    state: &AppState,
    home_state: &mut HomeViewState,
    icons: &HomeIcons,
    image_cache: &mut RemoteImageCache,
) {
    if !home_state.adjacent_horizons.is_empty() {
        render_adjacent_horizons(ui, state, home_state, icons, image_cache);
    } else {
        render_featured_daily_hero(ui, state, home_state, icons, image_cache);
    }
}

fn render_adjacent_horizons(
    ui: &mut Ui,
    state: &AppState,
    home_state: &mut HomeViewState,
    icons: &HomeIcons,
    image_cache: &mut RemoteImageCache,
) {
    let active_idx = home_state.active_horizon_index;
    let total_horizons = home_state.adjacent_horizons.len();
    let payload = match home_state.adjacent_horizons.get(active_idx).cloned() {
        Some(p) => p,
        None => return,
    };

    let mut clicked_track: Option<FederatedTrack> = None;
    let mut explore_clicked = false;

    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing = vec2(0.0, 14.0);

        // Section Title & Stepper Controls
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 0.0);
            let icon_size = vec2(20.0, 20.0);
            let (icon_rect, _) = ui.allocate_exact_size(icon_size, Sense::hover());
            ui.painter().text(
                icon_rect.center(),
                Align2::CENTER_CENTER,
                icons.compass,
                FontId::proportional(18.0),
                crate::ui::theme::palette().primary,
            );
            let palette = crate::ui::theme::palette();
            ui.label(
                RichText::new("Adjacent Horizons")
                    .size(20.0)
                    .strong()
                    .color(palette.text_1),
            );

            if total_horizons > 1 {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing = vec2(6.0, 0.0);

                    // Chevrons
                    if render_stepper_button(ui, icons.caret_right).clicked() {
                        home_state.next_horizon();
                    }
                    if render_stepper_button(ui, icons.caret_left).clicked() {
                        home_state.prev_horizon();
                    }

                    ui.add_space(8.0);

                    // Dot indicators
                    for idx in (0..total_horizons).rev() {
                        let is_active = idx == active_idx;
                        let dot_w = if is_active { 18.0 } else { 6.0 };
                        let (dot_rect, dot_resp) =
                            ui.allocate_exact_size(vec2(dot_w, 6.0), Sense::click());
                        let dot_color = if is_active {
                            palette.primary
                        } else {
                            palette.border_strong
                        };
                        ui.painter()
                            .rect_filled(dot_rect, CornerRadius::same(3), dot_color);
                        if dot_resp.clicked() {
                            home_state.active_horizon_index = idx;
                        }
                    }
                });
            }
        });

        // Double-bezel Stage Card
        let palette = crate::ui::theme::palette();
        let accent_color = parse_hex_color(&payload.accent_color);
        let ctx = ui.ctx().clone();

        egui::Frame::NONE
            .fill(palette.surface_elevated)
            .stroke(Stroke::new(
                1.0_f32,
                Color32::from_rgba_unmultiplied(accent_color.r(), accent_color.g(), accent_color.b(), 100),
            ))
            .corner_radius(CornerRadius::same(16))
            .inner_margin(egui::Margin::symmetric(28, 26))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                let avail_w = ui.available_width();
                let is_stacked = avail_w < 780.0;

                if is_stacked {
                    ui.vertical(|ui| {
                        render_horizon_left(ui, &payload, icons, &mut explore_clicked);
                        ui.add_space(18.0);
                        render_horizon_right(ui, &payload, icons, image_cache, &ctx, &mut clicked_track);
                    });
                } else {
                    ui.horizontal(|ui| {
                        let left_w = (avail_w * 0.54).max(300.0);
                        ui.allocate_ui(vec2(left_w, 0.0), |ui| {
                            render_horizon_left(ui, &payload, icons, &mut explore_clicked);
                        });

                        ui.add_space(24.0);

                        ui.allocate_ui(vec2(avail_w - left_w - 24.0, 0.0), |ui| {
                            render_horizon_right(ui, &payload, icons, image_cache, &ctx, &mut clicked_track);
                        });
                    });
                }
            });

        if explore_clicked {
            if let Some(first_preview) = payload.preview_tracks.first() {
                home_state.play_federated_track(state, first_preview);
            }
        }

        if let Some(track) = clicked_track {
            home_state.play_federated_track(state, &track);
        }
    });
}

fn render_horizon_left(
    ui: &mut Ui,
    payload: &AdjacentHorizonPayload,
    icons: &HomeIcons,
    explore_clicked: &mut bool,
) {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing = vec2(0.0, 12.0);

        // Eyebrow badge pill
        egui::Frame::NONE
            .fill(Color32::from_rgba_unmultiplied(crate::ui::theme::palette().primary_dark.r(), crate::ui::theme::palette().primary_dark.g(), crate::ui::theme::palette().primary_dark.b(), 28))
            .stroke(Stroke::new(
                1.0_f32,
                Color32::from_rgba_unmultiplied(crate::ui::theme::palette().primary_dark.r(), crate::ui::theme::palette().primary_dark.g(), crate::ui::theme::palette().primary_dark.b(), 80),
            ))
            .corner_radius(CornerRadius::same(4))
            .inner_margin(egui::Margin::symmetric(8, 3))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing = vec2(6.0, 0.0);
                    let (icon_rect, _) = ui.allocate_exact_size(vec2(12.0, 12.0), Sense::hover());
                    ui.painter().text(
                        icon_rect.center(),
                        Align2::CENTER_CENTER,
                        icons.compass,
                        FontId::proportional(12.0),
                        crate::ui::theme::palette().primary,
                    );
                    ui.label(
                        RichText::new("ADJACENT HORIZON • MARKOV BRIDGE")
                            .size(10.5)
                            .strong()
                            .color(crate::ui::theme::palette().primary_glow),
                    );
                });
            });

        // Tagline
        let palette = crate::ui::theme::palette();
        ui.label(
            RichText::new(&payload.tagline)
                .size(22.0)
                .strong()
                .color(palette.text_1),
        );

        // Description
        ui.label(
            RichText::new(&payload.description)
                .size(13.5)
                .color(crate::ui::theme::palette().text_2),
        );

        ui.add_space(8.0);

        // "Explore Horizon" Button-in-Button
        let btn_size = vec2(170.0, 38.0);
        let (btn_rect, btn_resp) = ui.allocate_exact_size(btn_size, Sense::click());
        let hovered = btn_resp.hovered();

        let btn_bg = if hovered {
            Color32::from_rgb(250, 218, 178)
        } else {
            crate::ui::theme::palette().primary
        };
        ui.painter().rect_filled(btn_rect, CornerRadius::same(19), btn_bg);

        let text_pos = pos2(btn_rect.min.x + 18.0, btn_rect.center().y);
        ui.painter().text(
            text_pos,
            Align2::LEFT_CENTER,
            "Explore Horizon",
            FontId::proportional(13.0),
            Color32::from_rgb(18, 19, 22),
        );

        // Circular trailing play glyph badge
        let bubble_center = pos2(btn_rect.right() - 19.0, btn_rect.center().y);
        ui.painter().circle_filled(
            bubble_center,
            12.0,
            Color32::from_rgba_unmultiplied(18, 19, 22, 40),
        );
        ui.painter().text(
            bubble_center,
            Align2::CENTER_CENTER,
            icons.play_fill,
            FontId::proportional(10.0),
            Color32::from_rgb(18, 19, 22),
        );

        if btn_resp.clicked() {
            *explore_clicked = true;
        }
    });
}

fn render_horizon_right(
    ui: &mut Ui,
    payload: &AdjacentHorizonPayload,
    icons: &HomeIcons,
    image_cache: &mut RemoteImageCache,
    ctx: &egui::Context,
    clicked_track: &mut Option<FederatedTrack>,
) {
    if payload.preview_tracks.is_empty() {
        return;
    }

    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing = vec2(0.0, 8.0);

        ui.label(
            RichText::new("PREVIEW SOUNDSCAPE")
                .size(11.0)
                .strong()
                .color(crate::ui::theme::palette().text_3),
        );

        for track in payload.preview_tracks.iter().take(3) {
            let row_h = 44.0_f32;
            let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), row_h), Sense::click());
            let hovered = resp.hovered();

            if hovered {
                ui.painter().rect_filled(
                    rect,
                    CornerRadius::same(8),
                    crate::ui::theme::palette().surface_hover,
                );
            }

            // Art (36x36)
            let art_rect = Rect::from_min_size(
                pos2(rect.min.x + 4.0, rect.center().y - 18.0),
                vec2(36.0, 36.0),
            );

            let art_tex = track
                .cover_art_url
                .as_deref()
                .and_then(|url| image_cache.get_or_request(ctx, url));

            if let Some(tex) = art_tex {
                crate::ui::home::paint_rounded_texture(
                    ui.painter(),
                    art_rect,
                    tex.id(),
                    6.0,
                    Color32::WHITE,
                );
            } else {
                ui.painter().rect_filled(
                    art_rect,
                    CornerRadius::same(4),
                    crate::ui::theme::palette().surface_hover,
                );
            }

            if hovered {
                ui.painter().rect_filled(
                    art_rect,
                    CornerRadius::same(4),
                    Color32::from_rgba_unmultiplied(0, 0, 0, 100),
                );
                ui.painter().text(
                    art_rect.center(),
                    Align2::CENTER_CENTER,
                    icons.play_fill,
                    FontId::proportional(12.0),
                    Color32::WHITE,
                );
            }

            // Track info
            let text_left = art_rect.right() + 10.0;
            ui.painter().text(
                pos2(text_left, rect.center().y - 12.0),
                Align2::LEFT_TOP,
                truncate(&track.title, 26),
                FontId::proportional(13.0),
                if hovered { crate::ui::theme::palette().primary_dark } else { crate::ui::theme::palette().text_1 },
            );

            ui.painter().text(
                pos2(text_left, rect.center().y + 2.0),
                Align2::LEFT_TOP,
                truncate(&track.artist, 28),
                FontId::proportional(11.5),
                crate::ui::theme::palette().text_2,
            );

            if resp.clicked() {
                *clicked_track = Some(track.clone());
            }
        }
    });
}

fn render_featured_daily_hero(
    ui: &mut Ui,
    state: &AppState,
    home_state: &mut HomeViewState,
    icons: &HomeIcons,
    image_cache: &mut RemoteImageCache,
) {
    let featured_track = home_state
        .daily_discover
        .first()
        .or_else(|| {
            home_state
                .local_shelves
                .as_ref()
                .and_then(|s| s.quick_picks.first())
        })
        .cloned();

    let featured = match featured_track {
        Some(f) => f,
        None => return,
    };

    let ctx = ui.ctx().clone();
    let mut play_clicked = false;

    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing = vec2(0.0, 14.0);

        // Section Title
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 0.0);
            let icon_size = vec2(20.0, 20.0);
            let (icon_rect, _) = ui.allocate_exact_size(icon_size, Sense::hover());
            ui.painter().text(
                icon_rect.center(),
                Align2::CENTER_CENTER,
                icons.waves,
                FontId::proportional(18.0),
                crate::ui::theme::palette().primary,
            );
            ui.label(
                RichText::new("Spotlight")
                    .size(20.0)
                    .strong()
                    .color(crate::ui::theme::palette().text_1),
            );
        });

        // Spotlight Card
        let palette = crate::ui::theme::palette();
        egui::Frame::NONE
            .fill(palette.surface_elevated)
            .stroke(Stroke::new(1.0_f32, palette.border_subtle))
            .corner_radius(CornerRadius::same(16))
            .inner_margin(egui::Margin::symmetric(28, 26))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let art_size = 110.0_f32;
                    let (art_rect, _) = ui.allocate_exact_size(vec2(art_size, art_size), Sense::hover());

                    let art_tex = featured
                        .cover_art_url
                        .as_deref()
                        .and_then(|url| image_cache.get_or_request(&ctx, url));

                    if let Some(tex) = art_tex {
                        crate::ui::home::paint_rounded_texture(
                            ui.painter(),
                            art_rect,
                            tex.id(),
                            10.0,
                            Color32::WHITE,
                        );
                    } else {
                        ui.painter().rect_filled(
                            art_rect,
                            CornerRadius::same(8),
                            crate::ui::theme::palette().surface_hover,
                        );
                    }

                    ui.add_space(20.0);

                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing = vec2(0.0, 6.0);

                        ui.label(
                            RichText::new("DAILY SPOTLIGHT • SEED FREQUENCY")
                                .size(10.5)
                                .strong()
                                .color(crate::ui::theme::palette().primary),
                        );

                        ui.label(
                            RichText::new(&featured.title)
                                .size(22.0)
                                .strong()
                                .color(crate::ui::theme::palette().text_1),
                        );

                        ui.label(
                            RichText::new(format!(
                                "{}{}",
                                featured.artist,
                                featured.album.as_deref().map(|a| format!(" • {}", a)).unwrap_or_default()
                            ))
                            .size(13.5)
                            .color(crate::ui::theme::palette().text_2),
                        );

                        ui.add_space(10.0);

                        let (btn_rect, btn_resp) =
                            ui.allocate_exact_size(vec2(150.0, 36.0), Sense::click());
                        let hovered = btn_resp.hovered();

                        ui.painter().rect_filled(
                            btn_rect,
                            CornerRadius::same(18),
                            if hovered { Color32::from_rgb(250, 218, 178) } else { crate::ui::theme::palette().primary },
                        );

                        ui.painter().text(
                            pos2(btn_rect.min.x + 20.0, btn_rect.center().y),
                            Align2::LEFT_CENTER,
                            "Play Spotlight",
                            FontId::proportional(12.5),
                            Color32::from_rgb(18, 19, 22),
                        );

                        let p_icon_center = pos2(btn_rect.right() - 20.0, btn_rect.center().y);
                        ui.painter().text(
                            p_icon_center,
                            Align2::CENTER_CENTER,
                            icons.play_fill,
                            FontId::proportional(12.0),
                            Color32::from_rgb(18, 19, 22),
                        );

                        if btn_resp.clicked() {
                            play_clicked = true;
                        }
                    });
                });
            });

        if play_clicked {
            home_state.play_federated_track(state, &featured);
        }
    });
}

fn render_stepper_button(ui: &mut Ui, icon: &str) -> Response {
    let palette = crate::ui::theme::palette();
    let size = vec2(28.0, 28.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let hovered = resp.hovered();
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
        CornerRadius::same(14),
        bg,
        Stroke::new(1.0_f32, palette.border_subtle),
        egui::StrokeKind::Inside,
    );

    let tint = if hovered { palette.text_1 } else { palette.text_2 };
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        icon,
        FontId::proportional(14.0),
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
