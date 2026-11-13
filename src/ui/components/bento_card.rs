use egui::{
    vec2, Color32, Pos2, Rect, Response, Rounding, Stroke, TextureHandle, Ui,
};

use crate::ui::theme::{ECHO_BORDER, TEXT_MUTED, TEXT_PRIMARY};
use super::buttons::bento_button;

pub struct BentoCard;

impl BentoCard {
    #[allow(clippy::too_many_arguments)]
    pub fn render(
        ui: &mut Ui,
        header_icon: &TextureHandle,
        header_title: &str,
        value_text: &str,
        is_monospace: bool,
        action_icon: Option<&TextureHandle>,
        action_label: &str,
        is_loading: bool,
        disabled: bool,
    ) -> Response {
        let card_w = ui.available_width();
        let min_h = 130.0;

        let frame = egui::Frame::none()
            .fill(Color32::from_rgba_unmultiplied(255, 255, 255, 5))
            .stroke(Stroke::new(1.0_f32, ECHO_BORDER))
            .rounding(Rounding::same(12.0))
            .inner_margin(16.0);

        let mut action_resp: Option<Response> = None;

        frame.show(ui, |ui| {
            ui.set_width(card_w - 32.0);
            ui.set_min_height(min_h);
            ui.vertical(|ui| {
                // Header (Icon + Title)
                ui.horizontal(|ui| {
                    let icon_size = 16.0;
                    let (rect, _) = ui.allocate_exact_size(vec2(icon_size, icon_size), egui::Sense::hover());
                    if ui.is_rect_visible(rect) {
                        ui.painter().image(
                            header_icon.id(),
                            rect,
                            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                            TEXT_MUTED,
                        );
                    }
                    ui.add_space(4.0);
                    ui.label(
                        egui::RichText::new(header_title)
                            .size(13.5)
                            .color(TEXT_MUTED),
                    );
                });

                ui.add_space(10.0);

                // Body Value
                if is_monospace {
                    let mono_frame = egui::Frame::none()
                        .fill(Color32::from_rgba_unmultiplied(0, 0, 0, 50))
                        .rounding(Rounding::same(6.0))
                        .inner_margin(egui::Margin::symmetric(8.0, 6.0));
                    mono_frame.show(ui, |ui| {
                        ui.label(
                            egui::RichText::new(value_text)
                                .size(11.5)
                                .monospace()
                                .color(TEXT_MUTED),
                        );
                    });
                } else {
                    ui.label(
                        egui::RichText::new(value_text)
                            .size(13.0)
                            .color(TEXT_PRIMARY),
                    );
                }

                ui.add_space(12.0);

                // Footer action button
                action_resp = Some(bento_button(ui, action_icon, action_label, is_loading, disabled));
            });
        });

        action_resp.unwrap_or_else(|| ui.label("").interact(egui::Sense::hover()))
    }
}
