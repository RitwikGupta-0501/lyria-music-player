use std::f32::consts::TAU;
use egui::{vec2, Color32, Pos2, Stroke, Ui};

pub fn paint_spinner(painter: &egui::Painter, center: Pos2, size: f32, color: Color32, time: f64) {
    let radius = (size / 2.0) - 1.5;

    // Draw background faint track
    let track_color = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 40);
    painter.circle_stroke(center, radius, Stroke::new(2.0_f32, track_color));

    // Draw rotating active arc (approx 100 degrees)
    let start_angle = (time * 6.0) as f32 % TAU;
    let arc_length = TAU * 0.28;
    let points: Vec<Pos2> = (0..=16)
        .map(|i| {
            let angle = start_angle + (i as f32 / 16.0) * arc_length;
            center + vec2(angle.cos(), angle.sin()) * radius
        })
        .collect();

    for w in points.windows(2) {
        painter.line_segment([w[0], w[1]], Stroke::new(2.0_f32, color));
    }
}

#[allow(dead_code)]
pub fn render_spinner(ui: &mut Ui, size: f32, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(vec2(size, size), egui::Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }

    let time = ui.input(|i| i.time);
    if ui.ctx().input(|i| i.focused) {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
    }

    paint_spinner(ui.painter(), rect.center(), size, color, time);
}
