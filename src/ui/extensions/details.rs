use std::time::Instant;
use egui::{vec2, Align2, Color32, CornerRadius, FontId, Pos2, ScrollArea, Stroke, Ui};

use lyria_core::{AppState, ProviderInfo};

use crate::ui::components::{danger_button, BentoCard, StatusBadge};
use super::icons::ExtensionsIcons;
use super::state::{ExtensionsViewState, IntegrityStatus};

pub fn render_details_tab(
    ui: &mut Ui,
    _state: &AppState,
    ext_state: &mut ExtensionsViewState,
    icons: &ExtensionsIcons,
    provider: &ProviderInfo,
) {
    ScrollArea::vertical()
        .id_salt("extension_details_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 20.0);

            // ── 1. Details Header ──
            ui.horizontal(|ui| {
                // Large 48x48 icon in rounded container
                let box_size = 76.0;
                let (box_rect, _) = ui.allocate_exact_size(vec2(box_size, box_size), egui::Sense::hover());
                if ui.is_rect_visible(box_rect) {
                    let painter = ui.painter();
                    painter.rect(
                        box_rect,
                        CornerRadius::same(16),
                        crate::ui::theme::palette().primary_tint(13),
                        Stroke::new(1.0_f32, crate::ui::theme::palette().primary_tint(38)),
                        egui::StrokeKind::Inside,
                    );

                    let icon_glyph = icons.get_provider_icon(provider.icon.as_deref());
                    let icon_size = 44.0;
                    painter.text(
                        box_rect.center(),
                        Align2::CENTER_CENTER,
                        icon_glyph,
                        FontId::proportional(icon_size),
                        crate::ui::theme::palette().primary,
                    );
                }

                ui.add_space(16.0);

                // Title + Version + Author + Homepage
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(&provider.name)
                                .size(24.0)
                                .strong()
                                .color(crate::ui::theme::palette().text_1),
                        );
                        ui.add_space(8.0);
                        StatusBadge::neutral(ui, &format!("v{}", provider.version));
                    });

                    ui.add_space(4.0);

                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new("by")
                                .size(13.5)
                                .color(crate::ui::theme::palette().text_2),
                        );
                        ui.label(
                            egui::RichText::new(&provider.author)
                                .size(13.5)
                                .strong()
                                .color(crate::ui::theme::palette().text_1),
                        );

                        if let Some(ref hp) = provider.homepage {
                            ui.label(
                                egui::RichText::new("•")
                                    .size(13.5)
                                    .color(crate::ui::theme::palette().text_2),
                            );

                            if ui
                                .link(
                                    egui::RichText::new(format!(
                                        "Website {}",
                                        egui_phosphor::regular::ARROW_SQUARE_OUT
                                    ))
                                    .size(13.0)
                                    .color(crate::ui::theme::palette().primary),
                                )
                                .clicked()
                            {
                                ui.ctx().open_url(egui::OpenUrl::new_tab(hp));
                            }
                        }
                    });
                });
            });

            // ── 2. Description ──
            if let Some(ref desc) = provider.description {
                ui.add_space(4.0);
                ui.label(
                    egui::RichText::new(desc)
                        .size(14.0)
                        .color(crate::ui::theme::palette().text_2),
                );
            }

            // ── 3. Capabilities Section ──
            ui.add_space(6.0);
            ui.vertical(|ui| {
                ui.label(
                    egui::RichText::new("Capabilities")
                        .size(15.0)
                        .strong()
                        .color(crate::ui::theme::palette().text_1),
                );
                ui.add_space(10.0);

                let caps = provider.capabilities.as_deref().unwrap_or(&[]);
                if caps.is_empty() {
                    ui.label(
                        egui::RichText::new("None declared")
                            .size(13.0)
                            .color(crate::ui::theme::palette().text_2),
                    );
                } else {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                        for cap in caps {
                            render_capability_tag(ui, icons, cap);
                        }
                    });
                }
            });

            // ── 4. System Info Bento Grid (2 Cards) ──
            ui.add_space(6.0);
            ui.vertical(|ui| {
                ui.label(
                    egui::RichText::new("System Info")
                        .size(15.0)
                        .strong()
                        .color(crate::ui::theme::palette().text_1),
                );
                ui.add_space(12.0);

                ui.columns(2, |cols| {
                    // Card 1: Local Path
                    let path_str = provider.file_path.clone();
                    let open_resp = BentoCard::render(
                        &mut cols[0],
                        icons.map_pin,
                        "Local Path",
                        &path_str,
                        false,
                        Some(icons.folder_open),
                        "Open in Explorer",
                        false,
                        false,
                    );
                    if open_resp.clicked() {
                        let _ = lyria_core::open_in_file_explorer(path_str);
                    }

                    // Card 2: Security Hash
                    let hash_str = provider.checksum.as_deref().unwrap_or("N/A");
                    let (act_label, act_icon, is_verifying, is_disabled) = match ext_state.integrity_status {
                        IntegrityStatus::Verifying(_) => ("Verifying...", None, true, true),
                        IntegrityStatus::Verified(_) => ("Verified", Some(icons.check_circle), false, false),
                        IntegrityStatus::Idle => ("Run Integrity Test", Some(icons.puzzle_regular), false, provider.checksum.is_none()),
                    };

                    let integrity_resp = BentoCard::render(
                        &mut cols[1],
                        icons.shield_check,
                        "Security Hash",
                        hash_str,
                        true,
                        act_icon,
                        act_label,
                        is_verifying,
                        is_disabled,
                    );
                    if integrity_resp.clicked() && ext_state.integrity_status == IntegrityStatus::Idle {
                        ext_state.integrity_status = IntegrityStatus::Verifying(Instant::now());
                    }
                });
            });

            // ── 5. Danger Zone / Uninstall Extension Button ──
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                let uninstall_resp = danger_button(
                    ui,
                    Some(icons.trash),
                    "Uninstall Extension",
                    false,
                    ext_state.is_deleting,
                );
                if uninstall_resp.clicked() {
                    ext_state.show_delete_modal = true;
                }
            });

            ui.add_space(20.0);
        });
}

fn render_capability_tag(ui: &mut Ui, icons: &ExtensionsIcons, cap: &str) {
    let icon = match cap {
        "search" => icons.magnifying_glass,
        "stream" => icons.play_circle,
        _ => icons.puzzle_regular,
    };

    let font_id = FontId::proportional(12.5);
    let capitalized = {
        let mut c = cap.chars();
        match c.next() {
            None => String::new(),
            Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        }
    };

    let galley = ui.painter().layout_no_wrap(capitalized, font_id, crate::ui::theme::palette().text_1);
    let icon_size = 14.0;
    let padding = vec2(10.0, 6.0);
    let size = vec2(icon_size + 6.0 + galley.size().x + padding.x * 2.0, galley.size().y + padding.y * 2.0);

    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }

    let painter = ui.painter();
    painter.rect(
        rect,
        CornerRadius::same(8),
        crate::ui::theme::palette().border,
        Stroke::new(1.0_f32, crate::ui::theme::palette().border_medium),
        egui::StrokeKind::Inside,
    );

    let icon_center = Pos2::new(rect.min.x + padding.x + icon_size / 2.0, rect.center().y);
    painter.text(
        icon_center,
        Align2::CENTER_CENTER,
        icon,
        FontId::proportional(icon_size),
        crate::ui::theme::palette().text_2,
    );

    let text_pos = Pos2::new(rect.min.x + padding.x + icon_size + 6.0, rect.center().y - galley.size().y / 2.0);
    painter.galley(text_pos, galley, Color32::TRANSPARENT);
}
