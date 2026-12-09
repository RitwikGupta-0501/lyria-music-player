pub mod cold_start;
pub mod header;
pub mod icons;
pub mod quick_picks;
pub mod radio_dock;
pub mod shelves;
pub mod spotlight;
pub mod state;

pub use icons::HomeIcons;
#[allow(unused_imports)]
pub use state::{HeavyRotationTab, HomeViewState};

use egui::{vec2, Ui};

use lyria_core::AppState;
use crate::ui::explore::image_cache::RemoteImageCache;
use crate::ui::sidebar::ActiveTab;

pub fn render_home_view(
    ui: &mut Ui,
    state: &AppState,
    home_state: &mut HomeViewState,
    icons: &HomeIcons,
    image_cache: &mut RemoteImageCache,
    active_tab: &mut ActiveTab,
) {
    // 1. Process asynchronous recommendation updates
    home_state.poll(ui.ctx());

    // 2. Master View Layout
    ui.vertical(|ui| {
        // Sticky/Top Header with window background matching
        header::render_home_header(ui, state, home_state, icons);

        // Scrollable Body
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.add_space(20.0);

                egui::Frame::NONE
                    .inner_margin(egui::Margin {
                        left: 36,
                        right: 36,
                        top: 0,
                        bottom: 0,
                    })
                    .show(ui, |ui| {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing = vec2(0.0, 40.0);

                            // Check cold-start condition
                            if home_state.phase1_loaded && !home_state.has_telemetry {
                                cold_start::render_cold_start(
                                    ui,
                                    state,
                                    home_state,
                                    icons,
                                    image_cache,
                                    active_tab,
                                );
                            } else {
                                // ═══════════════════════════════════════════════════
                                // ACTIVE 3-ZONE ALGORITHMIC COCKPIT
                                // ═══════════════════════════════════════════════════

                                // ZONE 1: Quick Picks + Radio Tuner Dock
                                let avail_w = ui.available_width();
                                if avail_w < 900.0 {
                                    // Stacked vertically on narrow screens
                                    ui.vertical(|ui| {
                                        ui.spacing_mut().item_spacing = vec2(0.0, 36.0);
                                        quick_picks::render_quick_picks(
                                            ui,
                                            state,
                                            home_state,
                                            icons,
                                            image_cache,
                                        );
                                        radio_dock::render_radio_dock(ui, state, home_state, icons);
                                    });
                                } else {
                                    // Side-by-side cockpit bento
                                    let spacing = 28.0_f32;
                                    let left_w = ((avail_w - spacing) * 0.64).max(400.0);
                                    let right_w = (avail_w - spacing - left_w).max(240.0);

                                    ui.horizontal_top(|ui| {
                                        ui.allocate_ui(vec2(left_w, 0.0), |ui| {
                                            quick_picks::render_quick_picks(
                                                ui,
                                                state,
                                                home_state,
                                                icons,
                                                image_cache,
                                            );
                                        });

                                        ui.add_space(spacing);

                                        ui.allocate_ui(vec2(right_w, 0.0), |ui| {
                                            radio_dock::render_radio_dock(ui, state, home_state, icons);
                                        });
                                    });
                                }

                                // ZONE 2: Spotlight Stage
                                spotlight::render_spotlight_stage(
                                    ui,
                                    state,
                                    home_state,
                                    icons,
                                    image_cache,
                                );

                                // ZONE 3: Deep Shelves (Daily Discover, Heavy Rotation, Forgotten Favorites, Jump Back In)
                                shelves::render_deep_shelves(
                                    ui,
                                    state,
                                    home_state,
                                    icons,
                                    image_cache,
                                );
                            }

                            // Clearance padding for floating player bar
                            ui.add_space(120.0);
                        });
                    });
            });
    });
}
