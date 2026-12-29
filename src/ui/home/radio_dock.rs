use egui::{
    pos2, vec2, Align2, Color32, CornerRadius, FontId, Rect, Response, RichText, Sense, Stroke,
    Ui,
};

use lyria_core::AppState;
use lyria_core::providers::recommendations::RadioMixCard;
use crate::ui::explore::category_grid::parse_hex_color;
use crate::ui::home::icons::HomeIcons;
use crate::ui::home::state::HomeViewState;


pub fn render_radio_dock(
    ui: &mut Ui,
    state: &AppState,
    home_state: &mut HomeViewState,
    icons: &HomeIcons,
) {
    if home_state.radio_mixes.is_empty() {
        return;
    }

    let radio_cards = home_state.radio_mixes.clone();
    let card_w = 210.0_f32;
    let card_h = 175.0_f32;
    let spacing = 14.0_f32;

    let mut play_card: Option<RadioMixCard> = None;

    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing = vec2(0.0, 14.0);

        // Section Title & Chevrons Row
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 0.0);
            let icon_size = 20.0;
            let (icon_rect, _) = ui.allocate_exact_size(vec2(icon_size, icon_size), Sense::hover());
            ui.painter().text(
                icon_rect.center(),
                Align2::CENTER_CENTER,
                icons.broadcast,
                FontId::proportional(icon_size),
                crate::ui::theme::palette().primary,
            );
            ui.label(
                RichText::new("Radios")
                    .size(20.0)
                    .strong()
                    .color(crate::ui::theme::palette().text_1),
            );

            let total_width =
                radio_cards.len() as f32 * card_w + (radio_cards.len().saturating_sub(1) as f32) * spacing;
            let visible_width = ui.available_width();

            if total_width > visible_width {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing = vec2(6.0, 0.0);

                    // Right chevron
                    let can_scroll_right = home_state.radio_scroll_offset < total_width - visible_width - 5.0;
                    if render_chevron_button(ui, icons.caret_right, can_scroll_right).clicked() {
                        home_state.radio_scroll_offset =
                            (home_state.radio_scroll_offset + (card_w + spacing)).min(total_width - visible_width);
                    }

                    // Left chevron
                    let can_scroll_left = home_state.radio_scroll_offset > 5.0;
                    if render_chevron_button(ui, icons.caret_left, can_scroll_left).clicked() {
                        home_state.radio_scroll_offset =
                            (home_state.radio_scroll_offset - (card_w + spacing)).max(0.0);
                    }
                });
            }
        });

        // Horizontal Track Container with Scroll Area
        let scroll_out = egui::ScrollArea::horizontal()
            .id_salt("home_radio_dock_scroll")
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
            .auto_shrink([false, false])
            .horizontal_scroll_offset(home_state.radio_scroll_offset)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing = vec2(spacing, 0.0);

                    for (idx, card) in radio_cards.iter().enumerate() {
                        let (rect, resp) =
                            ui.allocate_exact_size(vec2(card_w, card_h), Sense::click());
                        if !ui.is_rect_visible(rect) {
                            continue;
                        }
                        let hovered = resp.hovered();

                        let start_c = parse_hex_color(&card.gradient_start);
                        let end_c = parse_hex_color(&card.gradient_end);

                        // Paint rounded gradient background
                        crate::ui::home::paint_rounded_gradient(ui.painter(), rect, start_c, end_c, 12.0);

                        // Paint vinyl rings watermark clipped strictly inside the rounded card (radius 12)
                        let center_ring = pos2(rect.right() - 25.0, rect.top() + 35.0);
                        let ring_color = Color32::from_rgba_unmultiplied(255, 255, 255, 14);
                        let ring_painter = ui.painter_at(rect.intersect(ui.clip_rect()));
                        for r in [60.0_f32, 45.0, 30.0, 15.0] {
                            let segs = 48usize;
                            let mut run: Vec<egui::Pos2> = Vec::new();
                            for i in 0..=segs {
                                let angle = (i as f32 / segs as f32) * std::f32::consts::TAU;
                                let pt = center_ring + vec2(angle.cos() * r, angle.sin() * r);
                                if point_in_rounded_rect(pt, rect, 12.0) {
                                    run.push(pt);
                                } else if run.len() >= 2 {
                                    ring_painter.line(
                                        std::mem::take(&mut run),
                                        Stroke::new(1.0_f32, ring_color),
                                    );
                                } else {
                                    run.clear();
                                }
                            }
                            if run.len() >= 2 {
                                ring_painter.line(run, Stroke::new(1.0_f32, ring_color));
                            }
                        }

                        // Border stroke
                        let border_stroke = if hovered {
                            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 60))
                        } else {
                            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 22))
                        };
                        ui.painter()
                            .rect_stroke(rect, CornerRadius::same(12), border_stroke, egui::StrokeKind::Inside);

                        // Top bar: Station badge pill
                        let pill_rect = Rect::from_min_size(
                            pos2(rect.min.x + 14.0, rect.min.y + 14.0),
                            vec2(64.0, 22.0),
                        );
                        ui.painter().rect_filled(
                            pill_rect,
                            CornerRadius::same(11),
                            Color32::from_rgba_unmultiplied(0, 0, 0, 70),
                        );
                        ui.painter().rect_stroke(
                            pill_rect,
                            CornerRadius::same(11),
                            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(212, 168, 110, 80)),
                            egui::StrokeKind::Inside,
                        );

                        let wave_icon_center = pos2(pill_rect.min.x + 12.0, pill_rect.center().y);
                        ui.painter().text(
                            wave_icon_center,
                            Align2::CENTER_CENTER,
                            icons.waves,
                            FontId::proportional(12.0),
                            crate::ui::theme::palette().primary,
                        );

                        ui.painter().text(
                            pos2(wave_icon_center.x + 10.0, pill_rect.center().y),
                            Align2::LEFT_CENTER,
                            "RADIO",
                            FontId::proportional(10.0),
                            crate::ui::theme::palette().primary_glow,
                        );

                        // Middle: Title and Subtitle
                        let title_y = rect.min.y + 62.0;
                        ui.painter().text(
                            pos2(rect.min.x + 14.0, title_y),
                            Align2::LEFT_TOP,
                            truncate(&card.title, 18),
                            FontId::proportional(15.0),
                            Color32::WHITE,
                        );

                        ui.painter().text(
                            pos2(rect.min.x + 14.0, title_y + 22.0),
                            Align2::LEFT_TOP,
                            truncate(&card.subtitle, 24),
                            FontId::proportional(11.5),
                            Color32::from_rgba_unmultiplied(255, 255, 255, 180),
                        );

                        // Bottom: "Play Radio" button
                        let btn_rect = Rect::from_min_size(
                            pos2(rect.min.x + 14.0, rect.bottom() - 40.0),
                            vec2(106.0, 28.0),
                        );
                        let btn_resp = ui.interact(
                            btn_rect,
                            ui.scope_id().with(("radio_btn", idx)),
                            Sense::click(),
                        );
                        let btn_hovered = btn_resp.hovered();

                        let btn_bg = if btn_hovered {
                            Color32::from_rgba_unmultiplied(255, 255, 255, 55)
                        } else {
                            Color32::from_rgba_unmultiplied(255, 255, 255, 30)
                        };

                        ui.painter()
                            .rect_filled(btn_rect, CornerRadius::same(14), btn_bg);
                        ui.painter().rect_stroke(
                            btn_rect,
                            CornerRadius::same(14),
                            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 40)),
                            egui::StrokeKind::Inside,
                        );

                        let play_icon_center = pos2(btn_rect.min.x + 16.0, btn_rect.center().y);
                        ui.painter().text(
                            play_icon_center,
                            Align2::CENTER_CENTER,
                            icons.play_fill,
                            FontId::proportional(12.0),
                            Color32::WHITE,
                        );

                        ui.painter().text(
                            pos2(play_icon_center.x + 8.0, btn_rect.center().y),
                            Align2::LEFT_CENTER,
                            "Play Radio",
                            FontId::proportional(11.5),
                            Color32::WHITE,
                        );

                        if btn_resp.clicked() || resp.clicked() {
                            play_card = Some(card.clone());
                        }
                    }
                });
            });
        home_state.radio_scroll_offset = scroll_out.state.clamped_offset().x;

        if let Some(card) = play_card {
            home_state.play_radio_mix(state, &card);
        }
    });
}

fn render_chevron_button(
    ui: &mut Ui,
    icon: &str,
    enabled: bool,
) -> Response {
    let palette = crate::ui::theme::palette();
    let size = vec2(28.0, 28.0);
    let (rect, resp) = ui.allocate_exact_size(
        size,
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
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
        CornerRadius::same(14),
        bg,
        Stroke::new(1.0_f32, palette.border_subtle),
        egui::StrokeKind::Inside,
    );

    let tint = if enabled {
        if hovered {
            palette.text_1
        } else {
            palette.text_2
        }
    } else {
        Color32::from_rgba_unmultiplied(palette.text_3.r(), palette.text_3.g(), palette.text_3.b(), 120)
    };

    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        icon,
        FontId::proportional(14.0),
        tint,
    );

    resp
}

fn point_in_rounded_rect(pt: egui::Pos2, rect: Rect, radius: f32) -> bool {
    if !rect.contains(pt) {
        return false;
    }
    let r = radius.min(rect.width() * 0.5).min(rect.height() * 0.5).max(0.0);
    let inner = rect.shrink(r);
    let dx = (pt.x - pt.x.clamp(inner.left(), inner.right())).abs();
    let dy = (pt.y - pt.y.clamp(inner.top(), inner.bottom())).abs();
    dx * dx + dy * dy <= r * r
}

fn truncate(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        s.to_string()
    } else {
        let truncated: String = s.chars().take(max_chars.saturating_sub(1)).collect();
        format!("{}…", truncated)
    }
}
