use egui::{
    vec2, Color32, Id, Key, Order, Rect, Rounding, Sense, Stroke, TextureHandle,
};

use crate::ui::theme::{ECHO_BORDER_STRONG, ECHO_OVERLAY, TEXT_MUTED, TEXT_PRIMARY};
use super::buttons::{danger_button, ghost_button};

pub struct ConfirmationModal;

impl ConfirmationModal {
    pub fn show(
        ctx: &egui::Context,
        is_open: &mut bool,
        title: &str,
        message: &str,
        confirm_icon: Option<&TextureHandle>,
        confirm_label: &str,
        is_loading: bool,
    ) -> bool {
        if !*is_open {
            return false;
        }

        // Close on Escape
        if ctx.input(|i| i.key_pressed(Key::Escape)) && !is_loading {
            *is_open = false;
            return false;
        }

        let screen_rect = ctx.screen_rect();
        let mut confirmed = false;

        egui::Area::new(Id::new("confirmation_modal_area"))
            .order(Order::Foreground)
            .fixed_pos(screen_rect.min)
            .show(ctx, |ui| {
                ui.set_width(screen_rect.width());
                ui.set_height(screen_rect.height());

                // Paint dark backdrop
                let painter = ui.painter();
                painter.rect_filled(
                    screen_rect,
                    Rounding::ZERO,
                    Color32::from_rgba_unmultiplied(0, 0, 0, 180),
                );

                // Backdrop click detection
                let backdrop_resp = ui.allocate_rect(screen_rect, Sense::click());
                if backdrop_resp.clicked() && !is_loading {
                    *is_open = false;
                }

                // Centered modal card
                let card_w = 420.0_f32;
                let center = screen_rect.center();

                let card_frame = egui::Frame::none()
                    .fill(ECHO_OVERLAY)
                    .stroke(Stroke::new(1.0_f32, ECHO_BORDER_STRONG))
                    .rounding(Rounding::same(14.0))
                    .inner_margin(24.0);

                let card_rect = Rect::from_center_size(center, vec2(card_w, 200.0_f32));

                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(card_rect), |ui| {
                    card_frame.show(ui, |ui| {
                        ui.vertical(|ui| {
                            // Title
                            ui.label(
                                egui::RichText::new(title)
                                    .size(19.0)
                                    .strong()
                                    .color(TEXT_PRIMARY),
                            );
                            ui.add_space(8.0);

                            // Message
                            ui.label(
                                egui::RichText::new(message)
                                    .size(14.0)
                                    .color(TEXT_MUTED),
                            );
                            ui.add_space(20.0);

                            // Actions Row (Right-aligned)
                            ui.horizontal(|ui| {
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    let confirm_resp = danger_button(
                                        ui,
                                        confirm_icon,
                                        confirm_label,
                                        is_loading,
                                        is_loading,
                                    );
                                    if confirm_resp.clicked() {
                                        confirmed = true;
                                    }

                                    ui.add_space(8.0);

                                    let cancel_resp = ghost_button(
                                        ui,
                                        None,
                                        "Cancel",
                                        false,
                                        is_loading,
                                    );
                                    if cancel_resp.clicked() {
                                        *is_open = false;
                                    }
                                });
                            });
                        });
                    });
                });
            });

        confirmed
    }
}
