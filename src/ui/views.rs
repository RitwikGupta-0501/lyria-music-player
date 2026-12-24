use egui::{vec2, RichText, Stroke, Ui};
use lyria_core::AppState;


// Legacy home stub removed in favor of `crate::ui::home::render_home_view`
// Legacy explore stub removed in favor of `crate::ui::explore::render_explore_view`
// Legacy downloads stub removed in favor of `crate::ui::downloads::render_downloads_view`


#[allow(dead_code)]
pub fn render_settings_view(ui: &mut Ui, _state: &AppState) {
    ui.vertical(|ui| {
        ui.add_space(16.0);
        ui.horizontal(|ui| {
            ui.add_space(20.0);
            ui.vertical(|ui| {
                ui.label(
                    RichText::new("Settings")
                        .size(22.0)
                        .strong()
                        .color(crate::ui::theme::palette().text_1),
                );
                ui.label(
                    RichText::new("Audio hardware, telemetry, and system configuration")
                        .size(12.0)
                        .color(crate::ui::theme::palette().text_2),
                );
            });
        });

        ui.add_space(20.0);

        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.add_space(20.0);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing = vec2(0.0, 16.0);

                    section_card(ui, "Audio Subsystem", |ui| {
                        info_row(ui, "Sink Driver", "Rodio (dedicated non-blocking OS thread)");
                        info_row(ui, "Decoders", "Symphonia (lock-free mpsc message passing)");
                        info_row(ui, "OS Media Controls", "Souvlaki MPRIS/SMTC integration");
                    });

                    section_card(ui, "Database & Storage", |ui| {
                        info_row(ui, "Engine", "Embedded SQLite with WAL Mode");
                        info_row(ui, "Concurrency", "Dedicated writer actor channel (state.db_tx)");
                    });

                    section_card(ui, "Interface & Aesthetics", |ui| {
                        info_row(ui, "UI Framework", "Pure-Rust egui 0.37 + eframe");
                        info_row(ui, "Design System", "Studio Dark liquid glass aesthetic");
                    });
                });
                ui.add_space(20.0);
            });
        });
    });
}

fn section_card<R>(ui: &mut Ui, title: &str, add_contents: impl FnOnce(&mut Ui) -> R) -> R {
    let card_w = ui.available_width().min(760.0);
    let corner_radius = 8;

    let response = ui.allocate_ui(vec2(card_w, 0.0), |ui| {
        egui::Frame::NONE
            .fill(crate::ui::theme::palette().surface_elevated)
            .stroke(Stroke::new(1.0_f32, crate::ui::theme::palette().border_subtle))
            .corner_radius(corner_radius)
            .inner_margin(16)
            .show(ui, |ui| {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(title)
                            .size(14.0)
                            .strong()
                            .color(crate::ui::theme::palette().primary),
                    );
                    ui.add_space(10.0);
                    add_contents(ui)
                })
                .inner
            })
            .inner
    });

    response.inner
}

fn info_row(ui: &mut Ui, label: &str, value: &str) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).size(12.0).color(crate::ui::theme::palette().text_2));
        ui.add_space(12.0);
        ui.label(RichText::new(value).size(12.0).color(crate::ui::theme::palette().text_1));
    });
}
