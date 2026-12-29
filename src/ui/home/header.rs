use egui::{
    pos2, vec2, CornerRadius, FontId, Sense, Stroke, Ui,
};

use lyria_core::AppState;
use crate::ui::components::{refresh_icon_button, PageHeader};
use crate::ui::home::icons::HomeIcons;
use crate::ui::home::state::HomeViewState;


pub fn render_home_header(
    ui: &mut Ui,
    state: &AppState,
    home_state: &mut HomeViewState,
    icons: &HomeIcons,
) {
    let is_loading_remote = home_state.is_loading_remote;
    let current_mood = home_state.current_mood.clone();
    let mut refresh_clicked = false;
    let mut selected_mood: Option<&str> = None;

    PageHeader::new("Listen Now")
        .subtitle("Music and mixes tailored to your listening taste.")
        .show_with_secondary(
            ui,
            |ui| {
                let resp = refresh_icon_button(ui, icons.arrow_clockwise, is_loading_remote);
                if resp.clicked() && !is_loading_remote {
                    refresh_clicked = true;
                }
            },
            |ui| {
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
                        let is_active = current_mood == mood;
                        render_mood_pill(ui, mood, is_active, || {
                            selected_mood = Some(mood);
                        });
                    }
                });
            },
        );

    if refresh_clicked {
        home_state.refresh_all(state);
    }
    if let Some(mood) = selected_mood {
        home_state.select_mood(state, mood);
    }
}

fn render_mood_pill(ui: &mut Ui, mood: &str, is_active: bool, mut on_click: impl FnMut()) {
    let p = crate::ui::theme::palette();
    let text_color = if is_active {
        p.accent_on_primary
    } else {
        p.text_2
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
        p.primary
    } else if hovered {
        p.surface_hover
    } else {
        p.surface_elevated
    };

    let border_color = if is_active {
        p.primary
    } else if hovered {
        p.border_strong
    } else {
        p.border_subtle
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
