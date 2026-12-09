use egui::{
    pos2, vec2, Align2, Color32, CornerRadius, FontId, Rect, Response, RichText,
    Sense, Stroke, Ui,
};

use lyria_core::AppState;
use crate::ui::explore::image_cache::RemoteImageCache;
use crate::ui::home::icons::HomeIcons;
use crate::ui::home::state::HomeViewState;
use crate::ui::sidebar::ActiveTab;
use crate::ui::theme::{ECHO_PRIMARY, ECHO_TEXT_2};

pub fn render_cold_start(
    ui: &mut Ui,
    state: &AppState,
    home_state: &mut HomeViewState,
    icons: &HomeIcons,
    image_cache: &mut RemoteImageCache,
    active_tab: &mut ActiveTab,
) {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing = vec2(0.0, 36.0);

        // 1. Welcome Hero Card
        egui::Frame::NONE
            .fill(Color32::from_rgba_unmultiplied(20, 20, 24, 255))
            .stroke(Stroke::new(
                1.0_f32,
                Color32::from_rgba_unmultiplied(255, 255, 255, 18),
            ))
            .corner_radius(CornerRadius::same(14))
            .inner_margin(egui::Margin::symmetric(36, 32))
            .show(ui, |ui| {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing = vec2(0.0, 14.0);

                    // Badge: LOCAL & FEDERATED AUDIO
                    egui::Frame::NONE
                        .fill(Color32::from_rgba_unmultiplied(181, 142, 98, 30))
                        .stroke(Stroke::new(
                            1.0_f32,
                            Color32::from_rgba_unmultiplied(181, 142, 98, 80),
                        ))
                        .corner_radius(CornerRadius::same(4))
                        .inner_margin(egui::Margin::symmetric(8, 3))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new("LOCAL & FEDERATED AUDIO")
                                    .size(11.0)
                                    .strong()
                                    .color(Color32::from_rgb(245, 203, 153)),
                            );
                        });

                    ui.label(
                        RichText::new("Welcome to Lyria")
                            .size(26.0)
                            .strong()
                            .color(Color32::WHITE),
                    );

                    ui.label(
                        RichText::new("Start playing music from your local library or explore global releases. Lyria learns from your unique listening telemetry and generates dynamic daily mixes automatically.")
                            .size(14.0)
                            .color(ECHO_TEXT_2),
                    );

                    ui.add_space(8.0);

                    // Action buttons
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing = vec2(16.0, 0.0);

                        // Primary: Explore Charts
                        let explore_btn = render_action_button(
                            ui,
                            "Explore Charts & Releases",
                            icons.compass,
                            true,
                        );
                        if explore_btn.clicked() {
                            *active_tab = ActiveTab::Explore;
                        }

                        // Secondary: Browse Local Library
                        let library_btn = render_action_button(
                            ui,
                            "Browse Local Library",
                            icons.folder_open,
                            false,
                        );
                        if library_btn.clicked() {
                            *active_tab = ActiveTab::Library;
                        }
                    });
                });
            });

        // 2. Cold-Start Shelf: Discover from Your Library
        let cold_seeds = home_state
            .local_shelves
            .as_ref()
            .map(|s| s.cold_start_seeds.clone())
            .unwrap_or_default();

        if !cold_seeds.is_empty() {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing = vec2(0.0, 16.0);

                // Section header
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing = vec2(8.0, 0.0);
                    let icon_size = 20.0;
                    let (icon_rect, _) = ui.allocate_exact_size(vec2(icon_size, icon_size), Sense::hover());
                    ui.painter().text(
                        icon_rect.center(),
                        Align2::CENTER_CENTER,
                        icons.folder_open,
                        FontId::proportional(icon_size),
                        ECHO_PRIMARY,
                    );
                    ui.label(
                        RichText::new("Discover from Your Library")
                            .size(19.0)
                            .strong()
                            .color(Color32::WHITE),
                    );
                });

                // Seeds grid
                let avail_width = ui.available_width();
                let card_w = 160.0_f32;
                let spacing = 16.0_f32;
                let cols = ((avail_width + spacing) / (card_w + spacing))
                    .floor()
                    .max(1.0) as usize;

                let ctx = ui.ctx().clone();

                egui::Grid::new("cold_seeds_grid")
                    .spacing(vec2(spacing, 24.0))
                    .show(ui, |ui| {
                        for (idx, seed) in cold_seeds.iter().enumerate() {
                            let card_rect = ui
                                .allocate_exact_size(vec2(card_w, card_w + 58.0), Sense::click());
                            let hovered = card_rect.1.hovered();

                            let art_rect = Rect::from_min_size(card_rect.0.min, vec2(card_w, card_w));

                            // Draw art
                            let art_tex = seed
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
                                    Color32::from_rgb(26, 26, 32),
                                );
                                let icon_size = 36.0;
                                ui.painter().text(
                                    art_rect.center(),
                                    Align2::CENTER_CENTER,
                                    icons.disc,
                                    FontId::proportional(icon_size),
                                    Color32::from_rgba_unmultiplied(255, 255, 255, 60),
                                );
                            }

                            // Hover overlay & play button
                            if hovered {
                                ui.painter().rect_filled(
                                    art_rect,
                                    CornerRadius::same(8),
                                    Color32::from_rgba_unmultiplied(0, 0, 0, 110),
                                );
                                let play_center = art_rect.center();
                                ui.painter().circle_filled(play_center, 22.0, ECHO_PRIMARY);
                                let p_icon_size = 16.0;
                                ui.painter().text(
                                    play_center,
                                    Align2::CENTER_CENTER,
                                    icons.play_fill,
                                    FontId::proportional(p_icon_size),
                                    Color32::from_rgb(18, 19, 22),
                                );
                            }

                            // Metadata text
                            let text_y = art_rect.bottom() + 6.0;
                            let title_rect = Rect::from_min_size(
                                pos2(card_rect.0.min.x, text_y),
                                vec2(card_w, 18.0),
                            );
                            let artist_rect = Rect::from_min_size(
                                pos2(card_rect.0.min.x, text_y + 19.0),
                                vec2(card_w, 16.0),
                            );

                            ui.painter().text(
                                title_rect.min,
                                Align2::LEFT_TOP,
                                truncate(&seed.track_title, 20),
                                FontId::proportional(13.5),
                                if hovered { ECHO_PRIMARY } else { Color32::WHITE },
                            );

                            ui.painter().text(
                                artist_rect.min,
                                Align2::LEFT_TOP,
                                truncate(&seed.artist, 22),
                                FontId::proportional(12.0),
                                ECHO_TEXT_2,
                            );

                            if card_rect.1.clicked() {
                                home_state.play_cold_start_seed(state, seed);
                            }

                            if (idx + 1) % cols == 0 {
                                ui.end_row();
                            }
                        }
                    });
            });
        }
    });
}

fn render_action_button(
    ui: &mut Ui,
    label: &str,
    icon: &str,
    is_primary: bool,
) -> Response {
    let padding = vec2(18.0, 10.0);
    let galley = ui.painter().layout_no_wrap(
        label.to_string(),
        FontId::proportional(13.5),
        if is_primary {
            Color32::from_rgb(18, 19, 22)
        } else {
            Color32::WHITE
        },
    );

    let content_w = 18.0 + 8.0 + galley.size().x;
    let btn_size = vec2(content_w + padding.x * 2.0, 38.0);

    let (rect, resp) = ui.allocate_exact_size(btn_size, Sense::click());
    let hovered = resp.hovered();

    let bg_color = if is_primary {
        if hovered {
            Color32::from_rgb(250, 215, 170)
        } else {
            ECHO_PRIMARY
        }
    } else {
        if hovered {
            Color32::from_rgba_unmultiplied(255, 255, 255, 25)
        } else {
            Color32::from_rgba_unmultiplied(255, 255, 255, 14)
        }
    };

    let border_color = if is_primary {
        Color32::TRANSPARENT
    } else if hovered {
        Color32::from_rgba_unmultiplied(255, 255, 255, 50)
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 25)
    };

    ui.painter().rect_filled(rect, CornerRadius::same(8), bg_color);
    if border_color != Color32::TRANSPARENT {
        ui.painter()
            .rect_stroke(rect, CornerRadius::same(8), Stroke::new(1.0_f32, border_color), egui::StrokeKind::Inside);
    }

    let icon_tint = if is_primary {
        Color32::from_rgb(18, 19, 22)
    } else {
        Color32::WHITE
    };

    let icon_center = pos2(rect.min.x + padding.x + 9.0, rect.center().y);
    ui.painter().text(
        icon_center,
        Align2::CENTER_CENTER,
        icon,
        FontId::proportional(18.0),
        icon_tint,
    );

    let text_pos = pos2(rect.min.x + padding.x + 18.0 + 8.0, rect.center().y - galley.size().y / 2.0);
    ui.painter().galley(
        text_pos,
        galley,
        if is_primary {
            Color32::from_rgb(18, 19, 22)
        } else {
            Color32::WHITE
        },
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
