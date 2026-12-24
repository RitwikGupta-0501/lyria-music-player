use std::time::Instant;
use egui::{vec2, Align2, Color32, CornerRadius, FontId, Id, Order, Pos2, Stroke};


pub struct ToastContainer;

impl ToastContainer {
    pub fn render(
        ctx: &egui::Context,
        toast: &mut Option<(String, Instant, bool)>,
    ) {
        let (msg, start, is_error) = match toast {
            Some(t) => t,
            None => return,
        };

        let elapsed = start.elapsed().as_secs_f32();
        if elapsed > 3.0 {
            *toast = None;
            return;
        }

        ctx.request_repaint();

        let alpha = if elapsed < 0.2 {
            elapsed / 0.2
        } else if elapsed > 2.7 {
            (3.0 - elapsed) / 0.3
        } else {
            1.0
        };

        let screen_rect = ctx.viewport_rect();
        // Position at bottom center, above the floating player bar
        let center_bottom = Pos2::new(screen_rect.center().x, screen_rect.max.y - 140.0);

        egui::Area::new(Id::unique("global_toast_area"))
            .order(Order::Tooltip)
            .fixed_pos(center_bottom)
            .pivot(Align2::CENTER_CENTER)
            .show(ctx, |ui| {
                let font_id = FontId::proportional(13.5);
                let text_color = Color32::from_rgba_unmultiplied(crate::ui::theme::palette().text_1.r(), crate::ui::theme::palette().text_1.g(), crate::ui::theme::palette().text_1.b(), (255.0 * alpha) as u8);
                let galley = ui.painter().layout_no_wrap(msg.clone(), font_id, text_color);

                let padding = vec2(16.0, 10.0);
                let size = vec2(galley.size().x + padding.x * 2.0, galley.size().y + padding.y * 2.0);

                let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
                if !ui.is_rect_visible(rect) {
                    return;
                }

                let bg_color = Color32::from_rgba_unmultiplied(crate::ui::theme::palette().overlay.r(), crate::ui::theme::palette().overlay.g(), crate::ui::theme::palette().overlay.b(), (240.0 * alpha) as u8);
                let border_color = if *is_error {
                    Color32::from_rgba_unmultiplied(crate::ui::theme::palette().error.r(), crate::ui::theme::palette().error.g(), crate::ui::theme::palette().error.b(), (160.0 * alpha) as u8)
                } else {
                    Color32::from_rgba_unmultiplied(crate::ui::theme::palette().primary.r(), crate::ui::theme::palette().primary.g(), crate::ui::theme::palette().primary.b(), (120.0 * alpha) as u8)
                };

                let painter = ui.painter();
                painter.rect(
                    rect,
                    CornerRadius::same(8),
                    bg_color,
                    Stroke::new(1.0_f32, border_color),
                    egui::StrokeKind::Inside,
                );

                let text_pos = Pos2::new(rect.min.x + padding.x, rect.center().y - galley.size().y / 2.0);
                painter.galley(text_pos, galley, Color32::TRANSPARENT);
            });
    }
}
