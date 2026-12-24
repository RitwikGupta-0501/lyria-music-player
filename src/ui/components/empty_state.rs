use egui::{vec2, FontId, Ui};


pub struct EmptyState;

impl EmptyState {
    pub fn render(
        ui: &mut Ui,
        icon: Option<&str>,
        icon_size: f32,
        title: &str,
        description: Option<&str>,
    ) {
        ui.vertical_centered(|ui| {
            ui.add_space(32.0);

            if let Some(glyph) = icon {
                let (rect, _) = ui.allocate_exact_size(vec2(icon_size, icon_size), egui::Sense::hover());
                if ui.is_rect_visible(rect) {
                    ui.painter().text(
                        rect.center(),
                        egui::Align2::CENTER_CENTER,
                        glyph,
                        FontId::proportional(icon_size),
                        crate::ui::theme::palette().text_3,
                    );
                }
                ui.add_space(12.0);
            }

            if !title.is_empty() {
                ui.label(
                    egui::RichText::new(title)
                        .size(15.0)
                        .strong()
                        .color(crate::ui::theme::palette().text_1),
                );
            }

            if let Some(desc) = description {
                ui.add_space(4.0);
                ui.label(
                    egui::RichText::new(desc)
                        .size(13.0)
                        .color(crate::ui::theme::palette().text_2),
                );
            }

            ui.add_space(32.0);
        });
    }

    pub fn render_large(
        ui: &mut Ui,
        icon: Option<&str>,
        title: &str,
        description: &str,
    ) {
        ui.vertical_centered(|ui| {
            ui.add_space(60.0);

            if let Some(glyph) = icon {
                let icon_size = 48.0;
                let (rect, _) = ui.allocate_exact_size(vec2(icon_size, icon_size), egui::Sense::hover());
                if ui.is_rect_visible(rect) {
                    ui.painter().text(
                        rect.center(),
                        egui::Align2::CENTER_CENTER,
                        glyph,
                        FontId::proportional(icon_size),
                        crate::ui::theme::palette().text_3,
                    );
                }
                ui.add_space(16.0);
            }

            ui.label(
                egui::RichText::new(title)
                    .size(24.0)
                    .strong()
                    .color(crate::ui::theme::palette().text_1),
            );

            ui.add_space(8.0);
            ui.label(
                egui::RichText::new(description)
                    .size(14.0)
                    .color(crate::ui::theme::palette().text_2),
            );

            ui.add_space(60.0);
        });
    }
}
