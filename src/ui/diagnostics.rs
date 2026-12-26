use std::sync::Arc;
use std::time::{Duration, Instant};

use egui::{vec2, Align, Align2, Color32, Layout, RichText, ScrollArea, TextEdit, Ui};
use lyria_core::logger::{
    clear_debug_logs, copy_debug_log_to_clipboard, format_timestamp_ms, log_revision, LogEntry,
    LOG_BUFFER,
};

use super::theme;

pub fn diagnostics_viewport_id() -> egui::ViewportId {
    egui::ViewportId::from_hash_of("lyria_diagnostics_window")
}

pub fn diagnostics_viewport_builder(icon: Option<Arc<egui::IconData>>) -> egui::ViewportBuilder {
    let mut builder = egui::ViewportBuilder::default()
        .with_title("Lyria — Diagnostics & Logs")
        .with_inner_size([920.0, 560.0])
        .with_min_inner_size([620.0, 360.0])
        .with_decorations(true)
        .with_transparent(false);
    if let Some(icon) = icon {
        builder = builder.with_icon(icon);
    }
    builder
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CategoryFilter {
    #[default]
    All,
    System,
    Backend,
    Frontend,
    Wasm,
    Sandbox,
    Audio,
    Database,
    Network,
}

impl CategoryFilter {
    const ALL: &'static [Self] = &[
        Self::All,
        Self::System,
        Self::Backend,
        Self::Frontend,
        Self::Wasm,
        Self::Sandbox,
        Self::Audio,
        Self::Database,
        Self::Network,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::System => "System",
            Self::Backend => "Backend",
            Self::Frontend => "Frontend",
            Self::Wasm => "WASM",
            Self::Sandbox => "Sandbox",
            Self::Audio => "Audio",
            Self::Database => "Database",
            Self::Network => "Network",
        }
    }

    pub fn classify(category: &str) -> Self {
        let lower = category.to_lowercase();
        if lower.contains("frontend") {
            Self::Frontend
        } else if lower.contains("wasm") || lower.contains("plugin") {
            Self::Wasm
        } else if lower.contains("sandbox") || lower.contains("js") {
            Self::Sandbox
        } else if lower.contains("audio") {
            Self::Audio
        } else if lower.contains("database") || lower.contains("db") {
            Self::Database
        } else if lower.contains("network") || lower.contains("http") {
            Self::Network
        } else if lower.contains("system") {
            Self::System
        } else {
            Self::Backend
        }
    }
}

pub struct DiagnosticsView {
    pub search_query: String,
    pub category_filter: CategoryFilter,
    pub show_error: bool,
    pub show_warn: bool,
    pub show_info: bool,
    pub show_debug: bool,
    pub paused: bool,
    pub auto_scroll: bool,
    snapshot: Vec<LogEntry>,
    last_seen_revision: u64,
    copied_at: Option<Instant>,
}

impl Default for DiagnosticsView {
    fn default() -> Self {
        Self {
            search_query: String::new(),
            category_filter: CategoryFilter::All,
            show_error: true,
            show_warn: true,
            show_info: true,
            show_debug: true,
            paused: false,
            auto_scroll: true,
            snapshot: Vec::new(),
            last_seen_revision: 0,
            copied_at: None,
        }
    }
}

impl DiagnosticsView {
    fn refresh_snapshot_if_needed(&mut self, ctx: &egui::Context) {
        let rev = log_revision();
        if !self.paused {
            if rev != self.last_seen_revision || self.snapshot.is_empty() {
                if let Ok(buf) = LOG_BUFFER.lock() {
                    self.snapshot = buf.iter().cloned().collect();
                    self.last_seen_revision = rev;
                }
            }
            ctx.request_repaint_after(Duration::from_millis(500));
        }
    }

    pub fn entry_matches(&self, entry: &LogEntry, query_lower: &str) -> bool {
        let level_lower = entry.level.to_lowercase();
        let level_match = match level_lower.as_str() {
            "error" => self.show_error,
            "warn" | "warning" => self.show_warn,
            "info" => self.show_info,
            "debug" | "trace" => self.show_debug,
            _ => true,
        };
        if !level_match {
            return false;
        }

        if self.category_filter != CategoryFilter::All
            && CategoryFilter::classify(&entry.category) != self.category_filter
        {
            return false;
        }

        if query_lower.is_empty() {
            true
        } else {
            entry.message.to_lowercase().contains(query_lower)
                || entry.category.to_lowercase().contains(query_lower)
                || level_lower.contains(query_lower)
        }
    }

    pub fn render(&mut self, ui: &mut Ui) {
        self.refresh_snapshot_if_needed(ui.ctx());

        let copied_recently = self
            .copied_at
            .map(|t| t.elapsed() < Duration::from_millis(1500))
            .unwrap_or(false);
        if copied_recently {
            ui.ctx().request_repaint_after(Duration::from_millis(250));
        }

        let p = theme::palette();
        let info_color = if p.is_dark {
            Color32::from_rgb(136, 192, 208)
        } else {
            Color32::from_rgb(38, 108, 140)
        };

        ui.vertical(|ui| {
            // Top Bar: Title, Action Buttons
            ui.horizontal(|ui| {
                ui.add_space(8.0);
                ui.label(
                    RichText::new(format!("Diagnostics & Logs ({} events)", self.snapshot.len()))
                        .size(14.0)
                        .strong()
                        .color(p.text_1),
                );
                if self.paused {
                    ui.label(RichText::new("PAUSED").size(10.5).strong().color(p.primary));
                }

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.add_space(8.0);
                    ui.spacing_mut().item_spacing = vec2(6.0, 0.0);

                    if ui
                        .button(RichText::new("Clear Logs").size(11.0).color(p.text_2))
                        .clicked()
                    {
                        clear_debug_logs();
                        self.last_seen_revision = 0;
                        if self.paused {
                            self.snapshot.clear();
                        }
                    }

                    if ui
                        .button(RichText::new("Open Folder").size(11.0).color(p.text_1))
                        .clicked()
                    {
                        open_log_directory();
                    }

                    let copy_label = if copied_recently {
                        format!("{} Copied", egui_phosphor::regular::CHECK)
                    } else {
                        "Copy Logs".to_string()
                    };
                    if ui
                        .button(RichText::new(copy_label).size(11.0).color(p.text_1))
                        .clicked()
                    {
                        ui.ctx().copy_text(copy_debug_log_to_clipboard());
                        self.copied_at = Some(Instant::now());
                    }

                    let pause_label = if self.paused { "Resume" } else { "Pause" };
                    if toggle_chip(ui, &mut self.paused, pause_label, p.primary) && !self.paused {
                        self.last_seen_revision = 0;
                    }

                    ui.checkbox(
                        &mut self.auto_scroll,
                        RichText::new("Auto-Scroll").size(11.0).color(p.text_2),
                    );
                });
            });

            ui.add_space(6.0);

            // Filter Bar: Severity toggles + Search
            ui.horizontal_wrapped(|ui| {
                ui.add_space(8.0);
                ui.spacing_mut().item_spacing = vec2(6.0, 4.0);

                ui.add(
                    TextEdit::singleline(&mut self.search_query)
                        .hint_text("Filter logs...")
                        .desired_width(200.0),
                );

                ui.add_space(6.0);
                toggle_chip(ui, &mut self.show_error, "Error", p.playing_coral);
                toggle_chip(ui, &mut self.show_warn, "Warn", p.warning);
                toggle_chip(ui, &mut self.show_info, "Info", info_color);
                toggle_chip(ui, &mut self.show_debug, "Debug", p.text_2);
            });

            ui.add_space(4.0);

            // Category Filter Pills
            ui.horizontal_wrapped(|ui| {
                ui.add_space(8.0);
                ui.spacing_mut().item_spacing = vec2(6.0, 4.0);
                for &cat in CategoryFilter::ALL {
                    category_chip(ui, &mut self.category_filter, cat);
                }
            });

            ui.add_space(6.0);
            ui.separator();

            let q = self.search_query.trim().to_lowercase();
            let filtered_logs: Vec<&LogEntry> = self
                .snapshot
                .iter()
                .filter(|entry| self.entry_matches(entry, &q))
                .collect();

            if filtered_logs.is_empty() {
                ui.add_space(30.0);
                ui.vertical_centered(|ui| {
                    ui.label(
                        RichText::new("No matching log events.")
                            .size(13.0)
                            .color(p.text_2),
                    );
                });
                return;
            }

            ScrollArea::vertical()
                .auto_shrink([false, false])
                .stick_to_bottom(self.auto_scroll)
                .show_rows(ui, 24.0, filtered_logs.len(), |ui, row_range| {
                    for row_idx in row_range {
                        let entry = filtered_logs[row_idx];
                        let (rect, _) = ui.allocate_exact_size(
                            vec2(ui.available_width(), 24.0),
                            egui::Sense::hover(),
                        );

                        if ui.is_rect_visible(rect) {
                            let bg_color = if row_idx % 2 == 1 {
                                p.surface_elevated
                            } else {
                                Color32::TRANSPARENT
                            };
                            ui.painter().rect_filled(rect, 2.0, bg_color);

                            let level_color = match entry.level.to_lowercase().as_str() {
                                "error" => p.playing_coral,
                                "warn" | "warning" => p.warning,
                                "info" => info_color,
                                _ => p.text_2,
                            };

                            let mut x = rect.left() + 8.0;
                            let y = rect.center().y;

                            // Timestamp (HH:MM:SS.mmm UTC)
                            ui.painter().text(
                                egui::pos2(x, y),
                                Align2::LEFT_CENTER,
                                format_timestamp_ms(entry.timestamp),
                                egui::FontId::monospace(10.0),
                                p.text_2,
                            );
                            x += 92.0;

                            // Category Badge (scoped clip)
                            let cat_clip = egui::Rect::from_min_size(
                                egui::pos2(x, rect.top()),
                                vec2(96.0, 24.0),
                            )
                            .intersect(ui.clip_rect());
                            ui.painter().with_clip_rect(cat_clip).text(
                                egui::pos2(x, y),
                                Align2::LEFT_CENTER,
                                format!("[{}]", entry.category),
                                egui::FontId::monospace(10.0),
                                p.primary,
                            );
                            x += 102.0;

                            // Level Badge
                            ui.painter().text(
                                egui::pos2(x, y),
                                Align2::LEFT_CENTER,
                                entry.level.to_uppercase(),
                                egui::FontId::monospace(10.0),
                                level_color,
                            );
                            x += 52.0;

                            // Message (scoped painter so rows 1..N are never clipped out)
                            let msg_w = (rect.right() - x - 8.0).max(10.0);
                            let msg_clip = egui::Rect::from_min_size(
                                egui::pos2(x, rect.top()),
                                vec2(msg_w, 24.0),
                            )
                            .intersect(ui.clip_rect());
                            ui.painter().with_clip_rect(msg_clip).text(
                                egui::pos2(x, y),
                                Align2::LEFT_CENTER,
                                &entry.message,
                                egui::FontId::monospace(11.0),
                                p.text_1,
                            );
                        }
                    }
                });
        });
    }
}

fn toggle_chip(ui: &mut Ui, value: &mut bool, label: &str, accent: Color32) -> bool {
    let p = theme::palette();
    let is_active = *value;
    let bg = if is_active {
        p.surface_active
    } else {
        p.surface_elevated
    };
    let fg = if is_active { accent } else { p.text_2 };
    let btn = egui::Button::new(RichText::new(label).size(11.0).color(fg))
        .fill(bg)
        .stroke(egui::Stroke::new(
            1.0_f32,
            if is_active { accent } else { p.border_subtle },
        ))
        .corner_radius(egui::CornerRadius::same(3));

    if ui.add(btn).clicked() {
        *value = !*value;
        true
    } else {
        false
    }
}

fn category_chip(ui: &mut Ui, current: &mut CategoryFilter, target: CategoryFilter) {
    let p = theme::palette();
    let is_active = *current == target;
    let bg = if is_active {
        p.surface_active
    } else {
        p.surface_elevated
    };
    let fg = if is_active { p.primary } else { p.text_2 };
    let btn = egui::Button::new(RichText::new(target.label()).size(10.5).color(fg))
        .fill(bg)
        .stroke(egui::Stroke::new(
            1.0_f32,
            if is_active {
                p.primary
            } else {
                p.border_subtle
            },
        ))
        .corner_radius(egui::CornerRadius::same(3));

    if ui.add(btn).clicked() {
        *current = target;
    }
}

fn open_log_directory() {
    if let Ok(app_dir) = lyria_core::get_lyria_data_dir() {
        let log_dir = app_dir.join("logs");
        let _ = std::fs::create_dir_all(&log_dir);
        let path_str = log_dir.to_string_lossy().to_string();
        #[cfg(target_os = "linux")]
        let _ = std::process::Command::new("xdg-open").arg(&path_str).spawn();
        #[cfg(target_os = "windows")]
        let _ = std::process::Command::new("explorer").arg(&path_str).spawn();
        #[cfg(target_os = "macos")]
        let _ = std::process::Command::new("open").arg(&path_str).spawn();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_entry(category: &str, level: &str, message: &str) -> LogEntry {
        LogEntry {
            id: 1,
            timestamp: 1_700_000_000_123,
            category: category.to_string(),
            level: level.to_string(),
            message: message.to_string(),
        }
    }

    #[test]
    fn test_category_classification_and_filters() {
        assert_eq!(CategoryFilter::classify("Frontend"), CategoryFilter::Frontend);
        assert_eq!(CategoryFilter::classify("wasm_plugin"), CategoryFilter::Wasm);
        assert_eq!(CategoryFilter::classify("JS Sandbox"), CategoryFilter::Sandbox);
        assert_eq!(CategoryFilter::classify("audio::engine"), CategoryFilter::Audio);
        assert_eq!(CategoryFilter::classify("db::queries"), CategoryFilter::Database);
        assert_eq!(CategoryFilter::classify("http_client"), CategoryFilter::Network);
        assert_eq!(CategoryFilter::classify("System"), CategoryFilter::System);
        assert_eq!(CategoryFilter::classify("lyria_core::queue"), CategoryFilter::Backend);

        let mut view = DiagnosticsView::default();
        let debug_entry = make_entry("audio::sink", "DEBUG", "Buffer underrun check");
        assert!(view.entry_matches(&debug_entry, ""));
        view.show_debug = false;
        assert!(!view.entry_matches(&debug_entry, ""));
        view.show_debug = true;
        view.category_filter = CategoryFilter::Network;
        assert!(!view.entry_matches(&debug_entry, ""));
        view.category_filter = CategoryFilter::Audio;
        assert!(view.entry_matches(&debug_entry, "underrun"));
        assert!(!view.entry_matches(&debug_entry, "timeout"));
    }
}
