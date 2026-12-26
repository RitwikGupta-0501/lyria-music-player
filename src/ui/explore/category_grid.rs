use egui::{pos2, vec2, Align2, Color32, FontId, Rect, Sense, Stroke, Ui};
use lyria_core::providers::GenreItem;
use lyria_core::AppState;

use super::state::{ExploreIcons, ExploreState};
use crate::ui::player_bar::paint_icon;


pub fn render_category_grid(
    ui: &mut Ui,
    state: &AppState,
    explore_state: &mut ExploreState,
    icons: &ExploreIcons,
) {
    let width = ui.available_width();

    // Section Header Row
    let header_h = 36.0_f32;
    let (header_rect, _) = ui.allocate_exact_size(vec2(width, header_h), Sense::hover());

    let icon_rect = Rect::from_center_size(
        pos2(header_rect.left() + 12.0, header_rect.center().y),
        vec2(20.0, 20.0),
    );
    paint_icon(ui.painter(), icons.squares_four, icon_rect, crate::ui::theme::palette().primary);

    ui.painter().text(
        pos2(header_rect.left() + 28.0, header_rect.center().y),
        Align2::LEFT_CENTER,
        "Browse Moods & Genres",
        FontId::proportional(19.0),
        crate::ui::theme::palette().text_1,
    );

    // See all / Show less ghost toggle (quiet editorial style)
    let total_cats = explore_state.category_grid.len();
    if total_cats > 8 {
        let p = crate::ui::theme::palette();
        let btn_text = if explore_state.show_all_categories {
            "Show less".to_string()
        } else {
            format!("See all ({total_cats})")
        };
        let btn_font = FontId::proportional(12.5);
        let text_w = ui.painter().layout_no_wrap(btn_text.clone(), btn_font.clone(), p.text_2).size().x;
        let btn_w = text_w + 34.0;
        let btn_h = 28.0_f32;

        let btn_rect = Rect::from_min_size(
            pos2(header_rect.right() - btn_w, header_rect.center().y - btn_h / 2.0),
            vec2(btn_w, btn_h),
        );
        let btn_resp = ui.interact(btn_rect, ui.scope_id().with("see_all_cats"), Sense::click());

        if btn_resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            ui.painter().rect_filled(btn_rect, 14.0, p.surface_hover);
        }

        let fg = if btn_resp.hovered() { p.primary } else { p.text_2 };
        ui.painter().text(
            pos2(btn_rect.left() + 12.0, btn_rect.center().y),
            Align2::LEFT_CENTER,
            btn_text,
            btn_font,
            fg,
        );

        let caret_icon = if explore_state.show_all_categories {
            icons.caret_up
        } else {
            icons.caret_down
        };
        paint_icon(
            ui.painter(),
            caret_icon,
            Rect::from_center_size(pos2(btn_rect.right() - 12.0, btn_rect.center().y), vec2(11.0, 11.0)),
            fg,
        );

        if btn_resp.clicked() {
            explore_state.show_all_categories = !explore_state.show_all_categories;
        }
    }

    ui.add_space(10.0);

    // 4-Column Grid Layout (or 2 cols on narrow width)
    let num_cols = if width < 640.0 { 2 } else { 4 };
    let gap = 14.0_f32;
    let tile_w = ((width - (gap * (num_cols - 1) as f32)) / num_cols as f32).floor();
    let tile_h = 76.0_f32;

    let display_count = if explore_state.show_all_categories {
        total_cats
    } else {
        total_cats.min(8)
    };

    let categories: Vec<GenreItem> = explore_state.category_grid.iter().take(display_count).cloned().collect();

    egui::Grid::new("moods_genres_grid")
        .spacing(vec2(gap, gap))
        .show(ui, |ui| {
            for (idx, cat) in categories.iter().enumerate() {
                ui.allocate_ui(vec2(tile_w, tile_h), |ui| {
                    if render_category_tile(ui, cat, tile_w, tile_h) {
                        explore_state.open_category(state, cat.clone(), false);
                    }
                });
                if (idx + 1) % num_cols == 0 {
                    ui.end_row();
                }
            }
        });
}

fn render_category_tile(
    ui: &mut Ui,
    cat: &GenreItem,
    width: f32,
    height: f32,
) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    let is_hovered = resp.hovered();

    let p = crate::ui::theme::palette();
    let accent_color = cat
        .color_hex
        .as_deref()
        .map(parse_hex_color)
        .unwrap_or(p.primary_dark);

    // Base background (clean opaque themed card)
    let bg_color = if is_hovered {
        p.surface_hover
    } else {
        p.surface_elevated
    };

    let border_stroke = if is_hovered {
        Stroke::new(1.0_f32, accent_color)
    } else {
        Stroke::new(1.0_f32, p.border_subtle)
    };

    ui.painter().rect_filled(rect, 10.0, bg_color);
    ui.painter().rect_stroke(rect, 10.0, border_stroke, egui::StrokeKind::Inside);

    // Left vertical accent pill (cleanly inset inside rounded corners — zero corner bleed)
    let bar_h = (height - 28.0).max(20.0);
    let bar_rect = Rect::from_min_size(
        pos2(rect.left() + 10.0, rect.center().y - bar_h * 0.5),
        vec2(4.0, bar_h),
    );
    let bar_alpha = if is_hovered { 255 } else { 200 };
    let bar_color = Color32::from_rgba_unmultiplied(
        accent_color.r(),
        accent_color.g(),
        accent_color.b(),
        bar_alpha,
    );
    ui.painter().rect_filled(bar_rect, 2.0, bar_color);

    // Category Label
    ui.painter().text(
        pos2(bar_rect.right() + 12.0, rect.center().y),
        Align2::LEFT_CENTER,
        &cat.title,
        FontId::proportional(15.0),
        p.text_1,
    );

    resp.clicked()
}

pub fn parse_hex_color(hex: &str) -> Color32 {
    let s = hex.trim_start_matches('#');
    if s.len() == 6 {
        if let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&s[0..2], 16),
            u8::from_str_radix(&s[2..4], 16),
            u8::from_str_radix(&s[4..6], 16),
        ) {
            return Color32::from_rgb(r, g, b);
        }
    }
    crate::ui::theme::palette().primary_dark
}
