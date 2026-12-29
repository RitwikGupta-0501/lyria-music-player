use egui::{vec2, Color32, CornerRadius, Pos2, Response, Sense, Stroke, Ui};


pub fn toggle_switch(ui: &mut Ui, checked: &mut bool) -> Response {
    let size = vec2(40.0, 24.0);
    let (rect, mut resp) = ui.allocate_exact_size(size, Sense::click());

    if resp.clicked() {
        *checked = !*checked;
        resp.mark_changed();
    }

    if !ui.is_rect_visible(rect) {
        return resp;
    }

    let t_pos = crate::ui::motion::spring_bool(
        ui.ctx(),
        resp.id.with("toggle_anim_pos"),
        *checked,
        crate::ui::motion::FAST_SPATIAL,
    );
    let t_col = crate::ui::motion::spring_bool(
        ui.ctx(),
        resp.id.with("toggle_anim_col"),
        *checked,
        crate::ui::motion::FAST_EFFECTS,
    )
    .clamp(0.0, 1.0);

    let inactive_bg = crate::ui::theme::palette().overlay;
    let active_bg = crate::ui::theme::palette().primary;
    let bg_color = Color32::from_rgb(
        (inactive_bg.r() as f32 + (active_bg.r() as f32 - inactive_bg.r() as f32) * t_col) as u8,
        (inactive_bg.g() as f32 + (active_bg.g() as f32 - inactive_bg.g() as f32) * t_col) as u8,
        (inactive_bg.b() as f32 + (active_bg.b() as f32 - inactive_bg.b() as f32) * t_col) as u8,
    );

    let painter = ui.painter();
    painter.rect(
        rect,
        CornerRadius::same(12),
        bg_color,
        Stroke::NONE,
        egui::StrokeKind::Inside,
    );

    // Knob: 20x20 circle, top/bottom margin 2px, left margin lerping with M3 spring overshoot
    let knob_radius = 10.0;
    let left_x = rect.min.x + 2.0 + knob_radius;
    let right_x = rect.max.x - 2.0 - knob_radius;
    let knob_center_x = egui::lerp(left_x..=right_x, t_pos);
    let knob_center = Pos2::new(knob_center_x, rect.center().y);

    let knob_color = crate::ui::theme::palette().void;
    painter.circle_filled(knob_center, knob_radius, knob_color);

    resp
}
