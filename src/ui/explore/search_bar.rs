use egui::{vec2, Color32, Key, Rect, Sense, Stroke, TextEdit, Ui};
use lyria_core::AppState;
use super::image_cache::RemoteImageCache;
use super::state::{ExploreIcons, ExploreState};
use crate::ui::player_bar::paint_icon;

pub fn render_discovery_search_bar(
    ui: &mut Ui,
    state: &AppState,
    explore_state: &mut ExploreState,
    icons: &ExploreIcons,
    _image_cache: &mut RemoteImageCache,
) {
    let bar_height = 44.0_f32;
    let available_w = ui.available_width();
    let (rect, _response) = ui.allocate_exact_size(vec2(available_w, bar_height), Sense::hover());

    let is_focused = ui.memory(|m| m.has_focus(ui.scope_id().with("discovery_search_input")));
    let bg_color = if is_focused {
        Color32::from_rgb(25, 25, 28)
    } else {
        Color32::from_rgb(22, 22, 24)
    };

    let border_color = if is_focused {
        Color32::from_rgba_unmultiplied(181, 142, 98, 115)
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 20)
    };

    ui.painter().rect_filled(rect, 8.0, bg_color);
    ui.painter().rect_stroke(rect, 8.0, Stroke::new(1.0_f32, border_color), egui::StrokeKind::Inside);

    let icon_size = 18.0_f32;
    let icon_rect = Rect::from_center_size(
        egui::pos2(rect.left() + 20.0, rect.center().y),
        vec2(icon_size, icon_size),
    );
    paint_icon(ui.painter(), icons.search, icon_rect, Color32::from_rgb(181, 142, 98));

    // Right action buttons width (Clear + Refresh)
    let has_query = !explore_state.search_query.trim().is_empty();
    let buttons_w = if has_query { 64.0 } else { 32.0 };
    let input_rect = Rect::from_min_max(
        egui::pos2(icon_rect.right() + 10.0, rect.top() + 6.0),
        egui::pos2(rect.right() - buttons_w - 8.0, rect.bottom() - 6.0),
    );

    let mut search_ui = ui.new_child(egui::UiBuilder::new().max_rect(input_rect));
    let prev_query = explore_state.search_query.clone();

    let edit = TextEdit::singleline(&mut explore_state.search_query)
        .id(ui.scope_id().with("discovery_search_input"))
        .hint_text("Search songs, albums, artists, or providers...")
        .text_color(Color32::from_rgb(240, 240, 245))
        .frame(egui::Frame::NONE)
        .font(egui::FontId::proportional(14.0));

    let edit_resp = search_ui.add_sized(input_rect.size(), edit);

    if edit_resp.changed() || explore_state.search_query != prev_query {
        explore_state.search_debounce = Some(std::time::Instant::now());
    }

    if ui.input(|i| i.key_pressed(Key::Escape)) {
        if has_query {
            explore_state.search_query.clear();
            explore_state.search_results = None;
            explore_state.is_searching = false;
        } else if explore_state.active_category.is_some() {
            explore_state.active_category = None;
        }
    }

    // Right Buttons: Clear Button (if text entered) + Refresh Button
    let mut right_cursor_x = rect.right() - 20.0;

    // Refresh Button
    let refresh_rect = Rect::from_center_size(
        egui::pos2(right_cursor_x, rect.center().y),
        vec2(28.0, 28.0),
    );
    let refresh_resp = ui.interact(refresh_rect, ui.scope_id().with("exp_refresh_btn"), Sense::click());
    if refresh_resp.hovered() {
        ui.painter().circle_filled(refresh_rect.center(), 14.0, Color32::from_rgba_unmultiplied(255, 255, 255, 18));
    }
    let refresh_tint = if explore_state.is_loading || explore_state.is_searching {
        Color32::from_rgb(181, 142, 98)
    } else if refresh_resp.hovered() {
        Color32::WHITE
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 160)
    };
    paint_icon(ui.painter(), icons.refresh, Rect::from_center_size(refresh_rect.center(), vec2(16.0, 16.0)), refresh_tint);

    if refresh_resp.clicked() {
        if has_query {
            explore_state.search_debounce = Some(std::time::Instant::now() - std::time::Duration::from_millis(500));
        } else {
            // Re-fetch explore feed
            explore_state.is_loading = true;
            let (tx, rx) = tokio::sync::oneshot::channel();
            let state_clone = state.clone();
            if let Ok(handle) = tokio::runtime::Handle::try_current() {
                handle.spawn(async move {
                    let res = lyria_core::get_explore_feed(&state_clone).await;
                    let _ = tx.send(res);
                });
            }
            drop(rx); // Pending result handled by coordinator
        }
    }
    right_cursor_x -= 30.0;

    // Clear Button (X)
    if has_query {
        let clear_rect = Rect::from_center_size(
            egui::pos2(right_cursor_x, rect.center().y),
            vec2(28.0, 28.0),
        );
        let clear_resp = ui.interact(clear_rect, ui.scope_id().with("exp_clear_btn"), Sense::click());
        if clear_resp.hovered() {
            ui.painter().circle_filled(clear_rect.center(), 14.0, Color32::from_rgba_unmultiplied(255, 255, 255, 18));
        }
        let clear_tint = if clear_resp.hovered() { Color32::from_rgb(181, 142, 98) } else { Color32::from_rgba_unmultiplied(255, 255, 255, 160) };
        paint_icon(ui.painter(), icons.close, Rect::from_center_size(clear_rect.center(), vec2(14.0, 14.0)), clear_tint);

        if clear_resp.clicked() {
            explore_state.search_query.clear();
            explore_state.search_results = None;
            explore_state.is_searching = false;
        }
    }
}
