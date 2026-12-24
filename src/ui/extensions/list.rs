use egui::{
    vec2, Align2, Color32, CornerRadius, FontId, Id, Order, Pos2, Rect, Response, ScrollArea, Sense, Stroke, Ui,
};

use lyria_core::AppState;

use crate::ui::components::{ghost_button_with_trailing, EmptyState};
use super::icons::ExtensionsIcons;
use super::state::ExtensionsViewState;

pub fn render_installed_list(
    ui: &mut Ui,
    state: &AppState,
    ext_state: &mut ExtensionsViewState,
    icons: &ExtensionsIcons,
    box_h: f32,
) {
    // ── Drag and Drop Detection ──
    let is_hovering_files = ui.ctx().input(|i| !i.raw.hovered_files.is_empty());
    ext_state.is_dragging_over = is_hovering_files;
    let dropped_files = ui.ctx().input(|i| i.raw.dropped_files.clone());
    if !dropped_files.is_empty() {
        for file in dropped_files {
            let path = file.path();
            if !path.as_os_str().is_empty() {
                ext_state.import_path(state, path.to_string_lossy().to_string());
            }
        }
    }

    let panel_frame = egui::Frame::NONE
        .fill(Color32::TRANSPARENT)
        .stroke(Stroke::new(
            if is_hovering_files { 2.0_f32 } else { 1.0_f32 },
            if is_hovering_files { crate::ui::theme::palette().primary } else { crate::ui::theme::palette().border_subtle },
        ))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(24);

    panel_frame.show(ui, |ui| {
        let avail_w = ui.available_width();
        // inner_margin 24 top + 24 bottom = 48
        let inner_h = (box_h - 48.0).max(100.0);
        ui.set_width(avail_w);
        ui.set_height(inner_h);
        let panel_rect = ui.max_rect();

        if is_hovering_files {
            // Render Drag and Drop overlay
            ui.vertical_centered(|ui| {
                ui.add_space(panel_rect.height() * 0.35);
                let icon_size = 48.0;
                let (rect, _) = ui.allocate_exact_size(vec2(icon_size, icon_size), Sense::hover());
                if ui.is_rect_visible(rect) {
                    ui.painter().text(
                        rect.center(),
                        Align2::CENTER_CENTER,
                        icons.upload_simple,
                        FontId::proportional(icon_size),
                        crate::ui::theme::palette().primary,
                    );
                }
                ui.add_space(14.0);
                ui.label(
                    egui::RichText::new("Drop to import extension")
                        .size(17.0)
                        .strong()
                        .color(crate::ui::theme::palette().text_1),
                );
                ui.add_space(4.0);
                ui.label(
                    egui::RichText::new("Supports .zip archives and extension folders")
                        .size(13.0)
                        .color(crate::ui::theme::palette().text_2),
                );
            });
            return;
        }

        ui.vertical(|ui| {
            // ── Section Title Row ──
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        egui::RichText::new("Installed")
                            .size(20.0)
                            .strong()
                            .color(crate::ui::theme::palette().text_1),
                    );
                    ui.add_space(2.0);
                    ui.label(
                        egui::RichText::new("Drag and drop or use the import button to add extensions")
                            .size(13.0)
                            .color(crate::ui::theme::palette().text_2),
                    );
                });

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                    // Import button with dropdown
                    let import_label = if ext_state.is_importing { "Importing..." } else { "Import" };
                    let import_resp = ghost_button_with_trailing(
                        ui,
                        if ext_state.is_importing { None } else { Some(icons.upload_simple) },
                        import_label,
                        if ext_state.is_importing { None } else { Some(icons.caret_down) },
                        ext_state.is_importing,
                        ext_state.is_importing,
                    );

                    if import_resp.clicked() {
                        ext_state.show_import_dropdown = !ext_state.show_import_dropdown;
                    }

                    // Popup Dropdown Menu
                    if ext_state.show_import_dropdown {
                        let dropdown_pos = Pos2::new(import_resp.rect.min.x - 30.0, import_resp.rect.max.y + 6.0);
                        egui::Area::new(Id::unique("import_dropdown_area"))
                            .order(Order::Foreground)
                            .fixed_pos(dropdown_pos)
                            .show(ui.ctx(), |ui| {
                                let menu_frame = egui::Frame::NONE
                                    .fill(crate::ui::theme::palette().overlay)
                                    .stroke(Stroke::new(1.0_f32, crate::ui::theme::palette().border_subtle))
                                    .corner_radius(CornerRadius::same(8))
                                    .inner_margin(6);

                                menu_frame.show(ui, |ui| {
                                    ui.set_width(190.0);
                                    ui.vertical(|ui| {
                                        // Item 1: Archive (.zip, .wasm)
                                        if render_dropdown_item(ui, icons.file_archive, "Archive (.zip, .wasm)").clicked() {
                                            ext_state.show_import_dropdown = false;
                                            let state_clone = state.clone();
                                            tokio::spawn(async move {
                                                if let Some(file) = rfd::AsyncFileDialog::new()
                                                    .add_filter("Extensions", &["zip", "wasm"])
                                                    .set_title("Import Extension Archive (.zip, .wasm)")
                                                    .pick_file()
                                                    .await
                                                {
                                                    let path = file.path().to_string_lossy().to_string();
                                                    let _ = lyria_core::import_extension(&state_clone, path).await;
                                                    let _ = lyria_core::sync_providers(&state_clone).await;
                                                }
                                            });
                                        }

                                        ui.add_space(2.0);

                                        // Item 2: Folder
                                        if render_dropdown_item(ui, icons.folder_plus, "Folder").clicked() {
                                            ext_state.show_import_dropdown = false;
                                            let state_clone = state.clone();
                                            tokio::spawn(async move {
                                                if let Some(folder) = rfd::AsyncFileDialog::new()
                                                    .set_title("Import Extension Folder")
                                                    .pick_folder()
                                                    .await
                                                {
                                                    let path = folder.path().to_string_lossy().to_string();
                                                    let _ = lyria_core::import_extension(&state_clone, path).await;
                                                    let _ = lyria_core::sync_providers(&state_clone).await;
                                                }
                                            });
                                        }
                                    });
                                });

                                // Click outside to close dropdown
                                if ui.input(|i| i.pointer.any_click()) {
                                    let mouse_pos = ui.input(|i| i.pointer.interact_pos());
                                    if let Some(pos) = mouse_pos {
                                        let menu_rect = ui.max_rect();
                                        if !menu_rect.contains(pos) && !import_resp.rect.contains(pos) {
                                            ext_state.show_import_dropdown = false;
                                        }
                                    }
                                }
                            });
                    }
                });
            });

            ui.add_space(16.0);

            // ── Import Error Banner ──
            if let Some(ref err) = ext_state.import_error {
                let err_frame = egui::Frame::NONE
                    .fill(Color32::from_rgba_unmultiplied(crate::ui::theme::palette().error.r(), crate::ui::theme::palette().error.g(), crate::ui::theme::palette().error.b(), 25))
                    .stroke(Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(crate::ui::theme::palette().error.r(), crate::ui::theme::palette().error.g(), crate::ui::theme::palette().error.b(), 80)))
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(egui::Margin::symmetric(12, 8));

                let mut dismiss = false;
                err_frame.show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(err)
                                .size(13.0)
                                .color(crate::ui::theme::palette().error),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button(egui_phosphor::regular::X).clicked() {
                                dismiss = true;
                            }
                        });
                    });
                });
                if dismiss {
                    ext_state.import_error = None;
                }
                ui.add_space(12.0);
            }

            // ── Extensions Stack / Cards Container ──
            if ext_state.providers.is_empty() && !ext_state.is_scanning {
                EmptyState::render(
                    ui,
                    Some(icons.puzzle_regular),
                    32.0,
                    "No extensions installed",
                    Some("Drag and drop or use the import button to add extensions."),
                );
            } else {
                ScrollArea::vertical()
                    .id_salt("installed_extensions_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing = vec2(0.0, 12.0);

                        let providers_clone = ext_state.providers.clone();
                        for provider in providers_clone {
                            let is_active = ext_state.active_provider_path.as_deref() == Some(&provider.file_path);
                            let is_enabled = provider.status == "enabled";

                            let card_w = ui.available_width();
                            let card_h = 70.0;
                            let (card_rect, card_resp) = ui.allocate_exact_size(vec2(card_w, card_h), Sense::click());

                            // Pre-allocate power toggle button hit area via ui.interact (does not alter cursor layout)
                            let toggle_size = 32.0;
                            let toggle_rect = Rect::from_center_size(
                                Pos2::new(card_rect.max.x - 24.0, card_rect.center().y),
                                vec2(toggle_size, toggle_size),
                            );
                            let toggle_id = ui.scope_id().with(("power_toggle", &provider.id));
                            let toggle_resp = ui.interact(toggle_rect, toggle_id, Sense::click());

                            if ui.is_rect_visible(card_rect) {
                                let is_hovered = card_resp.hovered();

                                let bg_color = if is_active {
                                    crate::ui::theme::palette().primary_tint(20)
                                } else if is_hovered {
                                    crate::ui::theme::palette().primary_tint(13)
                                } else {
                                    Color32::TRANSPARENT
                                };

                                let painter = ui.painter();
                                painter.rect(
                                    card_rect,
                                    CornerRadius::same(8),
                                    bg_color,
                                    Stroke::NONE,
                                    egui::StrokeKind::Inside,
                                );

                                // Active left vertical indicator bar
                                if is_active {
                                    let bar_top = card_rect.min.y + card_rect.height() * 0.2;
                                    let bar_bottom = card_rect.max.y - card_rect.height() * 0.2;
                                    let bar_rect = Rect::from_min_max(
                                        Pos2::new(card_rect.min.x, bar_top),
                                        Pos2::new(card_rect.min.x + 3.0, bar_bottom),
                                    );
                                    painter.rect(
                                        bar_rect,
                                        CornerRadius { nw: 0, sw: 0, ne: 4, se: 4 },
                                        crate::ui::theme::palette().primary,
                                        Stroke::NONE,
                                        egui::StrokeKind::Inside,
                                    );
                                }

                                // Extension Icon (24x24)
                                let icon_size = 24.0;
                                let icon_glyph = if is_active { icons.puzzle_fill } else { icons.puzzle_regular };
                                let icon_color = if is_active {
                                    crate::ui::theme::palette().primary
                                } else if is_enabled {
                                    crate::ui::theme::palette().text_2
                                } else {
                                    crate::ui::theme::palette().text_3
                                };
                                painter.text(
                                    Pos2::new(card_rect.min.x + 16.0 + icon_size / 2.0, card_rect.center().y),
                                    Align2::CENTER_CENTER,
                                    icon_glyph,
                                    FontId::proportional(icon_size),
                                    icon_color,
                                );

                                // Text details (Title + Author/Version)
                                let text_x = card_rect.min.x + 16.0 + icon_size + 14.0;
                                let title_font = FontId::proportional(15.0);
                                let title_color = if is_enabled { crate::ui::theme::palette().text_1 } else { crate::ui::theme::palette().text_2 };
                                let title_galley = painter.layout_no_wrap(provider.name.clone(), title_font, title_color);
                                painter.galley(Pos2::new(text_x, card_rect.center().y - 18.0), title_galley, Color32::TRANSPARENT);

                                let sub_font = FontId::proportional(12.5);
                                let sub_text = format!("by {} • v{}", provider.author, provider.version);
                                let sub_galley = painter.layout_no_wrap(sub_text, sub_font, crate::ui::theme::palette().text_2);
                                painter.galley(Pos2::new(text_x, card_rect.center().y + 3.0), sub_galley, Color32::TRANSPARENT);

                                // Paint power toggle button
                                if toggle_resp.hovered() {
                                    painter.circle_filled(
                                        toggle_rect.center(),
                                        toggle_size / 2.0,
                                        crate::ui::theme::palette().border_medium,
                                    );
                                }

                                let toggle_icon = if is_enabled { icons.check_circle } else { icons.x_circle };
                                let toggle_color = if is_enabled {
                                    crate::ui::theme::palette().primary
                                } else {
                                    crate::ui::theme::palette().text_3
                                };

                                painter.text(
                                    toggle_rect.center(),
                                    Align2::CENTER_CENTER,
                                    toggle_icon,
                                    FontId::proportional(22.0),
                                    toggle_color,
                                );

                                if toggle_resp.clicked() {
                                    ext_state.toggle_provider(state, provider.id.clone(), !is_enabled);
                                } else if card_resp.clicked() {
                                    ext_state.set_active_provider(provider.file_path.clone());
                                }
                            }
                        }
                    });
            }
        });
    });
}

fn render_dropdown_item(ui: &mut Ui, icon: &str, label: &str) -> Response {
    let item_h = 32.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), item_h), Sense::click());
    if !ui.is_rect_visible(rect) {
        return resp;
    }

    let is_hovered = resp.hovered();
    let bg_color = if is_hovered {
        crate::ui::theme::palette().border_medium
    } else {
        Color32::TRANSPARENT
    };
    let text_color = if is_hovered { crate::ui::theme::palette().primary } else { crate::ui::theme::palette().text_1 };

    let painter = ui.painter();
    painter.rect(rect, CornerRadius::same(6), bg_color, Stroke::NONE, egui::StrokeKind::Inside);

    let icon_size = 14.0;
    let icon_center = Pos2::new(rect.min.x + 14.0, rect.center().y);
    painter.text(
        icon_center,
        Align2::CENTER_CENTER,
        icon,
        FontId::proportional(icon_size),
        text_color,
    );

    let font_id = FontId::proportional(12.5);
    let galley = painter.layout_no_wrap(label.to_string(), font_id, text_color);
    painter.galley(Pos2::new(rect.min.x + 28.0, rect.center().y - galley.size().y / 2.0), galley, Color32::TRANSPARENT);

    resp
}
