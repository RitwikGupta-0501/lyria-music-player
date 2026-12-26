pub mod configure;
pub mod details;
pub mod icons;
pub mod list;
pub mod sandbox;
pub mod state;

pub use icons::ExtensionsIcons;
pub use state::{ExtensionTab, ExtensionsViewState};

use egui::{vec2, Color32, CornerRadius, Pos2, ScrollArea, Stroke, Ui};
use lyria_core::AppState;

use crate::ui::components::{ghost_button, ConfirmationModal, EmptyState, StatusBadge, TabBar, TabBarSize, ToastContainer};

use self::configure::render_configure_tab;
use self::details::render_details_tab;
use self::list::render_installed_list;
use self::sandbox::render_sandbox_tab;

pub fn render_extensions_view(
    ui: &mut Ui,
    state: &AppState,
    ext_state: &mut ExtensionsViewState,
    icons: &ExtensionsIcons,
) {
    // ── 1. Poll in-flight background tasks & texture cache ──
    ext_state.poll_pending_tasks(state);
    ext_state.cover_cache.poll(ui.ctx());

    // ── 2. Fixed-height layout: header + fill-to-bottom boxes ──
    // No outer scroll — boxes themselves scroll internally.
    let v_pad_top    = 32.0_f32;
    let v_pad_bottom = 160.0_f32; // clearance for floating player bar
    let h_pad        = 40.0_f32;

    let total_h  = ui.available_height();
    let avail_w  = ui.available_width();
    let content_w = (avail_w - h_pad * 2.0).max(300.0);

    ui.add_space(v_pad_top);

    // Horizontal container
    ui.horizontal_top(|ui| {
        ui.add_space(h_pad);

        ui.allocate_ui_with_layout(
            vec2(content_w, total_h - v_pad_top),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                // ── Header Top Row ──
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            egui::RichText::new("Extensions")
                                .size(36.0)
                                .strong()
                                .color(crate::ui::theme::palette().text_1),
                        );
                        ui.add_space(4.0);
                        ui.label(
                            egui::RichText::new("Manage and test your network provider plugins.")
                                .size(14.8)
                                .color(crate::ui::theme::palette().text_2),
                        );
                    });

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        // Sync Button
                        let sync_label = if ext_state.is_scanning { "Syncing..." } else { "Sync" };
                        let sync_resp = ghost_button(
                            ui,
                            if ext_state.is_scanning { None } else { Some(icons.arrows_clockwise) },
                            sync_label,
                            ext_state.is_scanning,
                            ext_state.is_scanning,
                        );
                        if sync_resp.clicked() {
                            ext_state.sync_providers(state);
                        }

                        ui.add_space(10.0);

                        // Open Folder Button
                        let open_resp = ghost_button(
                            ui,
                            Some(icons.folder_open),
                            "Open Folder",
                            false,
                            false,
                        );
                        if open_resp.clicked() {
                            let _ = lyria_core::open_extensions_folder();
                        }
                    });
                });

                ui.add_space(32.0);

                // ── Content Grid: 2 Equal Columns ──
                // Height = whatever remains above the player bar clearance.
                let box_h = ui.available_height() - v_pad_bottom;

                ui.columns(2, |cols| {
                    // Column 1: Installed Extensions List
                    render_installed_list(&mut cols[0], state, ext_state, icons, box_h);

                    // Column 2: Extension Details & Sandbox Panel
                    render_right_column(&mut cols[1], state, ext_state, icons, box_h);
                });
            },
        );
    });

    // ── 3. Uninstall Confirmation Modal ──
    let active_name = ext_state.active_provider().map(|p| p.name.clone()).unwrap_or_else(|| "Extension".to_string());
    let confirmed = ConfirmationModal::show(
        ui.ctx(),
        &mut ext_state.show_delete_modal,
        &format!("Uninstall {}?", active_name),
        "This will delete the extension binary from your system. You can re-install it later if needed.",
        Some(icons.trash),
        if ext_state.is_deleting { "Uninstalling..." } else { "Uninstall" },
        ext_state.is_deleting,
    );
    if confirmed {
        ext_state.delete_provider(state);
    }

    // ── 4. Global Toast Container ──
    ToastContainer::render(ui.ctx(), &mut ext_state.toast);
}

fn render_right_column(
    ui: &mut Ui,
    state: &AppState,
    ext_state: &mut ExtensionsViewState,
    icons: &ExtensionsIcons,
    box_h: f32,
) {
    let panel_frame = egui::Frame::NONE
        .fill(Color32::TRANSPARENT)
        .stroke(Stroke::new(1.0_f32, crate::ui::theme::palette().border_subtle))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(24);

    panel_frame.show(ui, |ui| {
        let avail_w = ui.available_width();
        // Clamp to our target height minus the frame's own vertical margin (24*2).
        let inner_h = (box_h - 48.0).max(100.0);
        ui.set_width(avail_w);
        ui.set_height(inner_h);

        let active_opt = ext_state.active_provider().cloned();

        match active_opt {
            None => {
                ui.vertical(|ui| {
                    ui.label(
                        egui::RichText::new("Extension Details")
                            .size(20.0)
                            .strong()
                            .color(crate::ui::theme::palette().text_1),
                    );
                    ui.add_space(120.0);
                    EmptyState::render(
                        ui,
                        None,
                        0.0,
                        "Select a provider to view details.",
                        None,
                    );
                });
            }
            Some(provider) => {
                ui.vertical(|ui| {
                    // ── Tab Bar + Status Badge Header ──
                    ui.horizontal(|ui| {
                        // Tabs via reusable TabBar component
                        let tab_entries: &[(&str, &str)] = &[
                            ("details",   ExtensionTab::Details.label()),
                            ("configure", ExtensionTab::Configure.label()),
                            ("sandbox",   ExtensionTab::TestSandbox.label()),
                        ];
                        let active_id = match ext_state.active_tab {
                            ExtensionTab::Details      => "details",
                            ExtensionTab::Configure    => "configure",
                            ExtensionTab::TestSandbox  => "sandbox",
                        };

                        if let Some(clicked_id) =
                            TabBar::new(tab_entries, active_id).size(TabBarSize::Md).show(ui)
                        {
                            let new_tab = match clicked_id {
                                "configure" => ExtensionTab::Configure,
                                "sandbox"   => ExtensionTab::TestSandbox,
                                _           => ExtensionTab::Details,
                            };
                            if new_tab == ExtensionTab::Configure {
                                ext_state.sync_draft_settings();
                            }
                            ext_state.active_tab = new_tab;
                        }

                        // Right-aligned Status Badge
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if provider.status == "enabled" {
                                StatusBadge::enabled(ui, "ENABLED");
                            } else {
                                StatusBadge::disabled(ui, "DISABLED");
                            }
                        });
                    });

                    ui.add_space(8.0);
                    // Separator line
                    let sep_w = ui.available_width();
                    let (sep_rect, _) = ui.allocate_exact_size(vec2(sep_w, 1.0), egui::Sense::hover());
                    ui.painter().line_segment(
                        [sep_rect.min, Pos2::new(sep_rect.max.x, sep_rect.min.y)],
                        Stroke::new(1.0_f32, crate::ui::theme::palette().border_subtle),
                    );

                    ui.add_space(16.0);

                    // ── Active Tab Content (scrollable) ──
                    ScrollArea::vertical()
                        .id_salt("ext_detail_scroll")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            match ext_state.active_tab {
                                ExtensionTab::Details => {
                                    render_details_tab(ui, state, ext_state, icons, &provider);
                                }
                                ExtensionTab::Configure => {
                                    render_configure_tab(ui, state, ext_state, icons, &provider);
                                }
                                ExtensionTab::TestSandbox => {
                                    render_sandbox_tab(ui, state, ext_state, icons, &provider);
                                }
                            }
                        });
                });
            }
        }
    });
}

