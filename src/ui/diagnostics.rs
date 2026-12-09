use egui::{vec2, Align, Align2, Color32, Layout, RichText, ScrollArea, TextEdit, Ui};
use lyria_core::logger::{LogEntry, LOG_BUFFER};
use super::theme::{
    ACCENT_AMBER, BORDER_SUBTLE, PLAYING_CORAL, SURFACE_ACTIVE, SURFACE_ELEVATED,
    TEXT_MUTED, TEXT_PRIMARY,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LevelFilter {
    #[default]
    All,
    Error,
    Warn,
    Info,
}

#[derive(Default)]
pub struct DiagnosticsView {
    pub search_query: String,
    pub level_filter: LevelFilter,
}

impl DiagnosticsView {
    pub fn render(&mut self, ui: &mut Ui) {
        let logs: Vec<LogEntry> = {
            if let Ok(buf) = LOG_BUFFER.lock() {
                buf.iter().cloned().collect()
            } else {
                Vec::new()
            }
        };

        ui.vertical(|ui| {
            // Diagnostics Header Bar
            ui.horizontal(|ui| {
                ui.add_space(8.0);
                ui.label(
                    RichText::new(format!("Diagnostics & Logs ({} events)", logs.len()))
                        .size(14.0)
                        .strong()
                        .color(TEXT_PRIMARY),
                );

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.add_space(8.0);

                    // Clear Logs Button
                    if ui.button(RichText::new("Clear Logs").size(11.0).color(TEXT_MUTED)).clicked() {
                        if let Ok(mut buf) = LOG_BUFFER.lock() {
                            buf.clear();
                        }
                    }

                    // Level Filter Chips
                    ui.add_space(8.0);
                    filter_chip(ui, &mut self.level_filter, LevelFilter::All, "All");
                    filter_chip(ui, &mut self.level_filter, LevelFilter::Info, "Info");
                    filter_chip(ui, &mut self.level_filter, LevelFilter::Warn, "Warn");
                    filter_chip(ui, &mut self.level_filter, LevelFilter::Error, "Error");

                    // Search Input
                    ui.add_space(8.0);
                    ui.add(
                        TextEdit::singleline(&mut self.search_query)
                            .hint_text("Filter logs...")
                            .desired_width(180.0),
                    );
                });
            });

            ui.add_space(6.0);
            ui.separator();

            let q = self.search_query.trim().to_lowercase();
            let filtered_logs: Vec<&LogEntry> = logs
                .iter()
                .filter(|entry| {
                    // Level filter match
                    let level_match = match self.level_filter {
                        LevelFilter::All => true,
                        LevelFilter::Error => entry.level.eq_ignore_ascii_case("error"),
                        LevelFilter::Warn => entry.level.eq_ignore_ascii_case("warn") || entry.level.eq_ignore_ascii_case("warning"),
                        LevelFilter::Info => entry.level.eq_ignore_ascii_case("info"),
                    };

                    if !level_match {
                        return false;
                    }

                    // Query match
                    if q.is_empty() {
                        true
                    } else {
                        entry.message.to_lowercase().contains(&q)
                            || entry.category.to_lowercase().contains(&q)
                    }
                })
                .collect();

            if filtered_logs.is_empty() {
                ui.add_space(30.0);
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new("No matching log events.").size(13.0).color(TEXT_MUTED));
                });
                return;
            }

            ScrollArea::vertical()
                .auto_shrink([false, false])
                .stick_to_bottom(true)
                .show_rows(ui, 24.0, filtered_logs.len(), |ui, row_range| {
                    for row_idx in row_range {
                        let entry = filtered_logs[row_idx];
                        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), egui::Sense::hover());

                        if ui.is_rect_visible(rect) {
                            let bg_color = if row_idx % 2 == 1 { SURFACE_ELEVATED } else { Color32::TRANSPARENT };
                            ui.painter().rect_filled(rect, 2.0, bg_color);

                            let level_color = match entry.level.to_lowercase().as_str() {
                                "error" => PLAYING_CORAL,
                                "warn" | "warning" => ACCENT_AMBER,
                                "info" => Color32::from_rgb(136, 192, 208),
                                _ => TEXT_MUTED,
                            };

                            let mut x = rect.left() + 8.0;
                            let y = rect.center().y;

                            // Timestamp
                            ui.painter().text(
                                egui::pos2(x, y),
                                Align2::LEFT_CENTER,
                                format!("#{}", entry.id),
                                egui::FontId::monospace(10.0),
                                TEXT_MUTED,
                            );
                            x += 45.0;

                            // Category Badge
                            ui.painter().text(
                                egui::pos2(x, y),
                                Align2::LEFT_CENTER,
                                format!("[{}]", entry.category),
                                egui::FontId::monospace(10.0),
                                ACCENT_AMBER,
                            );
                            x += 90.0;

                            // Level Badge
                            ui.painter().text(
                                egui::pos2(x, y),
                                Align2::LEFT_CENTER,
                                entry.level.to_uppercase(),
                                egui::FontId::monospace(10.0),
                                level_color,
                            );
                            x += 55.0;

                            // Message
                            let msg_w = (rect.right() - x - 8.0).max(10.0);
                            let msg_clip = egui::Rect::from_min_size(egui::pos2(x, rect.top()), vec2(msg_w, 24.0));
                            ui.set_clip_rect(msg_clip);
                            ui.painter().text(
                                egui::pos2(x, y),
                                Align2::LEFT_CENTER,
                                &entry.message,
                                egui::FontId::monospace(11.0),
                                TEXT_PRIMARY,
                            );
                        }
                    }
                });
        });
    }
}

fn filter_chip(ui: &mut Ui, current: &mut LevelFilter, target: LevelFilter, label: &str) {
    let is_active = *current == target;
    let bg = if is_active { SURFACE_ACTIVE } else { SURFACE_ELEVATED };
    let fg = if is_active { ACCENT_AMBER } else { TEXT_MUTED };

    let btn = egui::Button::new(RichText::new(label).size(11.0).color(fg))
        .fill(bg)
        .stroke(egui::Stroke::new(1.0_f32, if is_active { ACCENT_AMBER } else { BORDER_SUBTLE }))
        .corner_radius(egui::CornerRadius::same(3));

    if ui.add(btn).clicked() {
        *current = target;
    }
}
