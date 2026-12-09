use egui::{
    pos2, vec2, Align, Align2, Color32, CornerRadius, FontId, Layout, RichText, Sense, Stroke, Ui,
};

use lyria_core::AppState;
use crate::ui::home::icons::HomeIcons;
use crate::ui::home::state::HomeViewState;
use crate::ui::theme::{ECHO_PRIMARY, ECHO_TEXT_1, ECHO_TEXT_2};

pub fn render_home_header(
    ui: &mut Ui,
    state: &AppState,
    home_state: &mut HomeViewState,
    icons: &HomeIcons,
) {
    let window_bg = ui.visuals().panel_fill;

    egui::Frame::NONE
        .fill(window_bg)
        .stroke(Stroke::new(
            1.0_f32,
            Color32::from_rgba_unmultiplied(255, 255, 255, 13),
        ))
        .inner_margin(egui::Margin {
            left: 36,
            right: 36,
            top: 28,
            bottom: 18,
        })
        .show(ui, |ui| {
            ui.vertical(|ui| {
                // 1. Top row: Header title & subtitle on left, refresh button on right
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing = vec2(0.0, 4.0);
                        ui.label(
                            RichText::new("Listen Now")
                                .size(34.0)
                                .strong()
                                .color(ECHO_TEXT_1),
                        );
                        ui.label(
                            RichText::new("Music and mixes tailored to your listening taste.")
                                .size(13.5)
                                .color(ECHO_TEXT_2),
                        );
                    });

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let btn_size = vec2(36.0, 36.0);
                        let (rect, resp) = ui.allocate_exact_size(btn_size, Sense::click());
                        let hovered = resp.hovered();

                        let bg_color = if hovered {
                            Color32::from_rgba_unmultiplied(255, 255, 255, 25)
                        } else {
                            Color32::from_rgba_unmultiplied(255, 255, 255, 14)
                        };
                        let border_color = if hovered {
                            Color32::from_rgba_unmultiplied(255, 255, 255, 45)
                        } else {
                            Color32::from_rgba_unmultiplied(255, 255, 255, 20)
                        };

                        ui.painter()
                            .rect_filled(rect, CornerRadius::same(18), bg_color);
                        ui.painter().rect_stroke(
                            rect,
                            CornerRadius::same(18),
                            Stroke::new(1.0_f32, border_color),
                            egui::StrokeKind::Inside,
                        );

                        // Icon in center
                        let icon_size = 18.0;

                        let icon_tint = if home_state.is_loading_remote {
                            ECHO_PRIMARY
                        } else if hovered {
                            ECHO_TEXT_1
                        } else {
                            ECHO_TEXT_2
                        };

                        ui.painter().text(
                            rect.center(),
                            Align2::CENTER_CENTER,
                            icons.arrow_clockwise,
                            FontId::proportional(icon_size),
                            icon_tint,
                        );

                        if resp.clicked() && !home_state.is_loading_remote {
                            home_state.refresh_all(state);
                        }
                    });
                });

                ui.add_space(18.0);

                // 2. Tactile Quick-Filter Mood Bar
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(10.0, 8.0);

                    let moods = [
                        "All",
                        "Deep Focus",
                        "Relax & Chill",
                        "Energy & Drive",
                        "Commute",
                        "Late Night Drift",
                    ];

                    for &mood in &moods {
                        let is_active = home_state.current_mood == mood;
                        render_mood_pill(ui, mood, is_active, || {
                            home_state.select_mood(state, mood);
                        });
                    }
                });
            });
        });
}

fn render_mood_pill(ui: &mut Ui, mood: &str, is_active: bool, mut on_click: impl FnMut()) {
    let text_color = if is_active {
        Color32::from_rgb(255, 245, 230)
    } else {
        ECHO_TEXT_2
    };

    let padding = vec2(16.0, 7.0);
    let galley = ui.painter().layout_no_wrap(
        mood.to_string(),
        FontId::proportional(13.0),
        text_color,
    );

    let content_size = galley.size();
    let pill_size = vec2(content_size.x + padding.x * 2.0, 32.0);

    let (rect, resp) = ui.allocate_exact_size(pill_size, Sense::click());
    let hovered = resp.hovered();

    let bg_color = if is_active {
        Color32::from_rgba_unmultiplied(181, 142, 98, 48)
    } else if hovered {
        Color32::from_rgba_unmultiplied(255, 255, 255, 22)
    } else {
        Color32::from_rgba_unmultiplied(20, 20, 22, 220)
    };

    let border_color = if is_active {
        Color32::from_rgba_unmultiplied(212, 168, 110, 160)
    } else if hovered {
        Color32::from_rgba_unmultiplied(255, 255, 255, 45)
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 18)
    };

    ui.painter().rect_filled(rect, CornerRadius::same(16), bg_color);
    ui.painter()
        .rect_stroke(rect, CornerRadius::same(16), Stroke::new(1.0_f32, border_color), egui::StrokeKind::Inside);

    let text_pos = pos2(
        rect.min.x + (rect.width() - content_size.x) / 2.0,
        rect.min.y + (rect.height() - content_size.y) / 2.0,
    );
    ui.painter().galley(text_pos, galley, text_color);

    if resp.clicked() {
        on_click();
    }
}
