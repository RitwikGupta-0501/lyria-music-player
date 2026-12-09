use egui::{pos2, vec2, Align2, Color32, FontId, Rect, Sense, Stroke, Ui};
use lyria_core::providers::GenreItem;

use super::state::{ExploreIcons, ExploreState};
use crate::ui::player_bar::paint_icon;
use crate::ui::theme::{ACCENT_AMBER, TEXT_PRIMARY};

pub fn render_category_grid(
    ui: &mut Ui,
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
    paint_icon(ui.painter(), icons.squares_four, icon_rect, ACCENT_AMBER);

    ui.painter().text(
        pos2(header_rect.left() + 28.0, header_rect.center().y),
        Align2::LEFT_CENTER,
        "Browse Moods & Genres",
        FontId::proportional(19.0),
        TEXT_PRIMARY,
    );

    // See All / See Less Toggle Button
    let total_cats = explore_state.category_grid.len();
    if total_cats > 8 {
        let btn_label = if explore_state.show_all_categories {
            "See Less"
        } else {
            "See All"
        };
        let btn_font = FontId::monospace(11.0);
        let btn_text = format!("{} ({})", btn_label, total_cats);
        let text_w = ui.painter().layout_no_wrap(btn_text.clone(), btn_font.clone(), Color32::WHITE).size().x;
        let btn_w = text_w + 28.0;
        let btn_h = 26.0_f32;

        let btn_rect = Rect::from_min_size(
            pos2(header_rect.right() - btn_w, header_rect.center().y - btn_h / 2.0),
            vec2(btn_w, btn_h),
        );
        let btn_resp = ui.interact(btn_rect, ui.scope_id().with("see_all_cats"), Sense::click());

        let bg_col = if btn_resp.hovered() {
            Color32::from_rgba_unmultiplied(255, 255, 255, 20)
        } else {
            Color32::from_rgba_unmultiplied(255, 255, 255, 10)
        };
        ui.painter().rect_filled(btn_rect, 6.0, bg_col);
        ui.painter().rect_stroke(
            btn_rect,
            6.0,
            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 20)),
            egui::StrokeKind::Inside,
        );

        ui.painter().text(
            pos2(btn_rect.left() + 10.0, btn_rect.center().y),
            Align2::LEFT_CENTER,
            btn_text,
            btn_font,
            ACCENT_AMBER,
        );

        let caret_icon = if explore_state.show_all_categories {
            icons.caret_up
        } else {
            icons.caret_down
        };
        paint_icon(
            ui.painter(),
            caret_icon,
            Rect::from_center_size(pos2(btn_rect.right() - 10.0, btn_rect.center().y), vec2(10.0, 10.0)),
            ACCENT_AMBER,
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
                        explore_state.active_category = Some(cat.clone());
                        explore_state.is_category_loading = true;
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

    let accent_color = cat
        .color_hex
        .as_deref()
        .map(parse_hex_color)
        .unwrap_or(Color32::from_rgb(181, 142, 98));

    // Base background
    let bg_color = if is_hovered {
        Color32::from_rgba_unmultiplied(26, 26, 32, 230)
    } else {
        Color32::from_rgba_unmultiplied(18, 18, 22, 170)
    };

    let border_stroke = if is_hovered {
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(accent_color.r(), accent_color.g(), accent_color.b(), 120))
    } else {
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 18))
    };

    ui.painter().rect_filled(rect, 8.0, bg_color);
    ui.painter().rect_stroke(rect, 8.0, border_stroke, egui::StrokeKind::Inside);

    // Subtle radial ambient glow on hover
    if is_hovered {
        let glow_center = pos2(rect.right() - 20.0, rect.top() + 20.0);
        let glow_color = Color32::from_rgba_unmultiplied(accent_color.r(), accent_color.g(), accent_color.b(), 35);
        ui.painter().circle_filled(glow_center, 40.0, glow_color);
    }

    // Category Label
    ui.painter().text(
        pos2(rect.left() + 18.0, rect.center().y),
        Align2::LEFT_CENTER,
        &cat.title,
        FontId::proportional(15.0),
        TEXT_PRIMARY,
    );

    // Bottom colored accent strip (2.5px height)
    let strip_h = 2.5_f32;
    let strip_rect = Rect::from_min_max(
        pos2(rect.left(), rect.bottom() - strip_h),
        pos2(rect.right(), rect.bottom()),
    );
    let strip_opacity = if is_hovered { 255 } else { 180 };
    let strip_color = Color32::from_rgba_unmultiplied(
        accent_color.r(),
        accent_color.g(),
        accent_color.b(),
        strip_opacity,
    );
    ui.painter().rect_filled(strip_rect, 0.0, strip_color);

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
    Color32::from_rgb(181, 142, 98)
}
