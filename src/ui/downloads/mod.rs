pub mod cards;
pub mod empty;
pub mod failed;
pub mod header;
pub mod icons;
pub mod ledger;
pub mod state;

use egui::{vec2, ScrollArea, Ui};
use lyria_core::AppState;

pub use icons::DownloadsIcons;
pub use state::{DownloadsTab, DownloadsViewState};

use self::cards::render_active_section;
use self::empty::{render_global_empty, render_sub_empty};
use self::failed::render_failed_section;
use self::header::render_downloads_header;
use self::ledger::render_completed_section;


pub fn render_downloads_view(
    ui: &mut Ui,
    state: &AppState,
    view_state: &mut DownloadsViewState,
    icons: &DownloadsIcons,
    track_click_behavior: &str,
) {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;

        // 1. Sticky Frosted Header
        render_downloads_header(ui, state, view_state, icons);

        // 2. Main Scrollable Content Area with bottom player bar clearance (160px)
        ScrollArea::vertical()
            .id_salt("downloads_content_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.add_space(36.0); // 36px left padding matching header

                    ui.vertical(|ui| {
                        ui.add_space(28.0);
                        ui.spacing_mut().item_spacing = vec2(0.0, 36.0);

                        let total_count = view_state.total_count();
                        let has_active = !view_state.active_items().is_empty();
                        let has_failed = !view_state.failed_items().is_empty();
                        let has_completed = !view_state.completed_items().is_empty();

                        if total_count == 0 {
                            render_global_empty(ui, view_state, icons);
                        } else {
                            // Section 1: Active Transfers
                            if view_state.active_tab == DownloadsTab::All
                                || view_state.active_tab == DownloadsTab::Active
                            {
                                if has_active {
                                    render_active_section(ui, state, view_state, icons);
                                } else if view_state.active_tab == DownloadsTab::Active {
                                    render_sub_empty(
                                        ui,
                                        icons.ghost,
                                        56.0,
                                        crate::ui::theme::palette().text_3,
                                        "No active downloads",
                                        "Active transfers and enqueued tracks will appear here.",
                                    );
                                }
                            }

                            // Section 2: Failed Downloads
                            if view_state.active_tab == DownloadsTab::All
                                || view_state.active_tab == DownloadsTab::Failed
                            {
                                if has_failed {
                                    render_failed_section(ui, state, view_state, icons);
                                } else if view_state.active_tab == DownloadsTab::Failed {
                                    render_sub_empty(
                                        ui,
                                        icons.check_circle_fill,
                                        42.0,
                                        crate::ui::theme::palette().primary,
                                        "No failed downloads",
                                        "All completed tracks have been saved successfully.",
                                    );
                                }
                            }

                            // Section 3: Completed Tracks
                            if view_state.active_tab == DownloadsTab::All
                                || view_state.active_tab == DownloadsTab::Completed
                            {
                                if has_completed {
                                    render_completed_section(
                                        ui,
                                        state,
                                        view_state,
                                        icons,
                                        track_click_behavior,
                                    );
                                } else if view_state.active_tab == DownloadsTab::Completed {
                                    render_sub_empty(
                                        ui,
                                        icons.music_notes,
                                        42.0,
                                        crate::ui::theme::palette().text_3,
                                        "No completed downloads",
                                        "Tracks that finish downloading will appear here in your offline library.",
                                    );
                                }
                            }
                        }

                        // Bottom player bar clearance padding
                        ui.add_space(160.0);
                    });

                    ui.add_space(36.0); // 36px right padding
                });
            });
    });
}
