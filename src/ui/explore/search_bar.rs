use egui::{vec2, Align, Align2, Key, Rect, Sense, Stroke, TextEdit, Ui};
use lyria_core::AppState;
use super::image_cache::RemoteImageCache;
use super::state::{ExploreIcons, ExploreState};
use crate::ui::player_bar::paint_icon;

pub fn render_discovery_search_bar(
    ui: &mut Ui,
    _state: &AppState,
    explore_state: &mut ExploreState,
    icons: &ExploreIcons,
    _image_cache: &mut RemoteImageCache,
) {
    let bar_height = 44.0_f32;
    let available_w = ui.available_width();
    let (rect, _response) = ui.allocate_exact_size(vec2(available_w, bar_height), Sense::hover());

    let p = crate::ui::theme::palette();
    let input_id = ui.scope_id().with("discovery_search_input");
    let is_focused = ui.memory(|m| m.has_focus(input_id));
    let bg_color = if is_focused {
        p.surface_elevated
    } else {
        p.surface
    };

    let border_color = if is_focused {
        p.primary
    } else {
        p.border_subtle
    };

    ui.painter().rect_filled(rect, 8.0, bg_color);
    ui.painter().rect_stroke(rect, 8.0, Stroke::new(1.0_f32, border_color), egui::StrokeKind::Inside);

    // Search icon with Lens Glint Sweep micro-animation on focus
    let was_focused_id = ui.scope_id().with("discovery_search_was_focused");
    let glint_start_id = ui.scope_id().with("discovery_search_glint_start");
    let was_focused = ui.ctx().data(|d| d.get_temp::<bool>(was_focused_id)).unwrap_or(false);
    let now = ui.input(|i| i.time);
    if is_focused && !was_focused {
        ui.ctx().data_mut(|d| d.insert_temp(glint_start_id, now));
    }
    ui.ctx().data_mut(|d| d.insert_temp(was_focused_id, is_focused));

    let icon_size = 18.0_f32;
    let icon_center = egui::pos2(rect.left() + 20.0, rect.center().y);
    let icon_rect = Rect::from_center_size(icon_center, vec2(icon_size, icon_size));
    let icon_tint = if is_focused { p.primary } else { p.primary_dark };
    paint_icon(ui.painter(), icons.search, icon_rect, icon_tint);

    if let Some(start_time) = ui.ctx().data(|d| d.get_temp::<f64>(glint_start_id)) {
        const GLINT_DURATION: f32 = 0.42;
        let elapsed = (now - start_time).max(0.0) as f32;
        if elapsed < GLINT_DURATION {
            let raw_t = (elapsed / GLINT_DURATION).clamp(0.0, 1.0);
            paint_lens_glint(ui.painter(), icon_center, icon_size, icon_tint, raw_t);
            ui.ctx().request_repaint();
        } else {
            ui.ctx().data_mut(|d| d.remove::<f64>(glint_start_id));
        }
    }

    // Right action button width (Clear button only when text is entered)
    let has_query = !explore_state.search_query.trim().is_empty();
    let buttons_w = if has_query { 36.0 } else { 8.0 };
    let input_h = 24.0_f32;
    let input_rect = Rect::from_min_max(
        egui::pos2(rect.left() + 39.0, rect.center().y - input_h * 0.5),
        egui::pos2(rect.right() - buttons_w - 8.0, rect.center().y + input_h * 0.5),
    );

    let mut search_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(input_rect)
            .layout(egui::Layout::left_to_right(Align::Center)),
    );
    let prev_query = explore_state.search_query.clone();

    let edit = TextEdit::singleline(&mut explore_state.search_query)
        .id(input_id)
        .hint_text("Search songs, albums, artists, or providers...")
        .text_color(p.text_1)
        .frame(egui::Frame::NONE)
        .align(Align2::LEFT_CENTER)
        .font(egui::FontId::proportional(14.0))
        .desired_width(input_rect.width());

    let edit_resp = search_ui.add_sized(vec2(input_rect.width(), input_h), edit);

    if edit_resp.changed() || explore_state.search_query != prev_query {
        explore_state.search_debounce = Some(std::time::Instant::now());
    }

    if ui.input(|i| i.key_pressed(Key::Escape)) {
        if has_query {
            explore_state.search_query.clear();
            explore_state.last_searched_query.clear();
            explore_state.search_results = None;
            explore_state.search_error = None;
            explore_state.is_searching = false;
        } else if explore_state.active_category.is_some() {
            explore_state.close_category();
        }
    }

    // Clear Button (X)
    if has_query {
        let clear_rect = Rect::from_center_size(
            egui::pos2(rect.right() - 20.0, rect.center().y),
            vec2(28.0, 28.0),
        );
        let clear_resp = ui.interact(clear_rect, ui.scope_id().with("exp_clear_btn"), Sense::click());
        if clear_resp.hovered() {
            ui.painter().circle_filled(clear_rect.center(), 14.0, p.surface_hover);
        }
        let clear_tint = if clear_resp.hovered() { p.primary } else { p.text_2 };
        paint_icon(ui.painter(), icons.close, Rect::from_center_size(clear_rect.center(), vec2(14.0, 14.0)), clear_tint);

        if clear_resp.clicked() {
            explore_state.search_query.clear();
            explore_state.last_searched_query.clear();
            explore_state.search_results = None;
            explore_state.search_error = None;
            explore_state.is_searching = false;
        }
    }
}

/// Paints a diagonal highlight glint clipped strictly inside the magnifying glass lens.
fn paint_lens_glint(
    painter: &egui::Painter,
    icon_center: egui::Pos2,
    icon_size: f32,
    tint: egui::Color32,
    t: f32,
) {
    // Phosphor MAGNIFYING_GLASS lens sits slightly up-left of the full glyph box center.
    let lens_center = icon_center + vec2(-icon_size * 0.08, -icon_size * 0.08);
    let lens_radius = icon_size * 0.29;

    // Ease-in-out sweep across the lens along the diagonal (top-left -> bottom-right).
    let eased = if t < 0.5 {
        2.0 * t * t
    } else {
        1.0 - (-2.0 * t + 2.0).powi(2) * 0.5
    };
    let alpha = ((1.0 - (t * 2.0 - 1.0).abs()).clamp(0.0, 1.0) * 190.0) as u8;
    if alpha == 0 {
        return;
    }

    let sweep_offset = -lens_radius * 1.4 + eased * (lens_radius * 2.8);
    let half_band = lens_radius * 0.36;

    // Sample points along the lens disk in a compact strip clipped to `x + y` band.
    // Using exact circle intersection avoids any square clip bleed outside the glass.
    let glint_color = egui::Color32::from_rgba_unmultiplied(tint.r(), tint.g(), tint.b(), alpha);
    let mut mesh = egui::epaint::Mesh::default();
    let steps = 10_usize;
    for i in 0..=steps {
        let u = -lens_radius + (i as f32 / steps as f32) * (lens_radius * 2.0);
        let chord_sq = (lens_radius * lens_radius - u * u).max(0.0);
        let chord = chord_sq.sqrt();
        // Diagonal direction (1/√2, 1/√2) and perpendicular (-1/√2, 1/√2)
        let diag = std::f32::consts::FRAC_1_SQRT_2;
        let band_lo = (sweep_offset - half_band).clamp(-chord, chord);
        let band_hi = (sweep_offset + half_band).clamp(-chord, chord);
        if band_hi <= band_lo {
            continue;
        }
        let p_lo = lens_center + vec2((u + band_lo) * diag, (u - band_lo) * diag);
        let p_hi = lens_center + vec2((u + band_hi) * diag, (u - band_hi) * diag);
        let idx = mesh.vertices.len() as u32;
        mesh.vertices.push(egui::epaint::Vertex {
            pos: p_lo,
            uv: egui::epaint::WHITE_UV,
            color: glint_color,
        });
        mesh.vertices.push(egui::epaint::Vertex {
            pos: p_hi,
            uv: egui::epaint::WHITE_UV,
            color: glint_color,
        });
        if idx >= 2 {
            mesh.indices.extend_from_slice(&[idx - 2, idx - 1, idx, idx - 1, idx + 1, idx]);
        }
    }
    if !mesh.indices.is_empty() {
        painter.add(egui::epaint::Shape::Mesh(mesh.into()));
    }
}
