use egui::{vec2, Color32, CornerRadius, FontId, Margin, Sense, Stroke, Ui};

use crate::ui::components::buttons::ghost_button;


pub struct ErrorState;

impl ErrorState {
    /// Renders an inline/section error box with an optional Retry button.
    /// Returns `true` when the Retry button is clicked.
    pub fn render(
        ui: &mut Ui,
        title: &str,
        message: &str,
        retry_label: Option<&str>,
    ) -> bool {
        let err_border = Color32::from_rgba_unmultiplied(
            crate::ui::theme::palette().error.r(),
            crate::ui::theme::palette().error.g(),
            crate::ui::theme::palette().error.b(),
            95,
        );
        let mut retry_clicked = false;
        egui::Frame::NONE
            .fill(crate::ui::theme::palette().surface)
            .stroke(Stroke::new(1.0, err_border))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::symmetric(18, 16))
            .show(ui, |ui| {
                retry_clicked = Self::render_body(ui, 26.0, 15.0, 12.5, 6.0, title, message, retry_label);
            });
        retry_clicked
    }

    /// Renders a centered full-canvas error screen with an optional Retry button.
    /// Returns `true` when the Retry button is clicked.
    pub fn render_large(
        ui: &mut Ui,
        title: &str,
        message: &str,
        retry_label: Option<&str>,
    ) -> bool {
        let mut retry_clicked = false;
        let card_max_w = ui.available_width().min(520.0);

        ui.vertical_centered(|ui| {
            ui.add_space(48.0);
            ui.allocate_ui(vec2(card_max_w, 0.0), |ui| {
                egui::Frame::NONE
                    .fill(crate::ui::theme::palette().surface)
                    .stroke(Stroke::new(1.0, crate::ui::theme::palette().border_subtle))
                    .corner_radius(CornerRadius::same(14))
                    .inner_margin(Margin::symmetric(28, 28))
                    .show(ui, |ui| {
                        retry_clicked = Self::render_body(
                            ui,
                            44.0,
                            20.0,
                            13.5,
                            14.0,
                            title,
                            message,
                            retry_label,
                        );
                    });
            });
            ui.add_space(48.0);
        });

        retry_clicked
    }

    #[allow(clippy::too_many_arguments)]
    fn render_body(
        ui: &mut Ui,
        icon_size: f32,
        title_size: f32,
        msg_size: f32,
        top_gap: f32,
        title: &str,
        message: &str,
        retry_label: Option<&str>,
    ) -> bool {
        let mut retry_clicked = false;

        ui.vertical_centered(|ui| {
            ui.add_space(4.0);
            let (rect, _) = ui.allocate_exact_size(vec2(icon_size, icon_size), Sense::hover());
            if ui.is_rect_visible(rect) {
                ui.painter().text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    egui_phosphor::regular::WARNING_CIRCLE,
                    FontId::proportional(icon_size),
                    crate::ui::theme::palette().error,
                );
            }

            if !title.is_empty() {
                ui.add_space(top_gap);
                ui.label(
                    egui::RichText::new(title)
                        .size(title_size)
                        .strong()
                        .color(crate::ui::theme::palette().text_1),
                );
            }

            if !message.trim().is_empty() {
                ui.add_space(6.0);
                ui.label(
                    egui::RichText::new(message)
                        .size(msg_size)
                        .color(crate::ui::theme::palette().text_2),
                );
            }

            if let Some(label) = retry_label {
                ui.add_space(14.0);
                if ghost_button(
                    ui,
                    Some(egui_phosphor::regular::ARROW_CLOCKWISE),
                    label,
                    false,
                    false,
                )
                .clicked()
                {
                    retry_clicked = true;
                }
            }
            ui.add_space(4.0);
        });

        retry_clicked
    }
}
