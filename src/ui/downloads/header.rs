use egui::Ui;
use lyria_core::AppState;

use super::icons::DownloadsIcons;
use super::state::{DownloadsTab, DownloadsViewState};
use crate::ui::components::{ghost_button, PageHeader, TabBar, TabBarSize};


pub fn render_downloads_header(
    ui: &mut Ui,
    state: &AppState,
    view_state: &mut DownloadsViewState,
    icons: &DownloadsIcons,
) {
    let active_count = view_state.active_items().len();
    let completed_count = view_state.completed_items().len();
    let failed_count = view_state.failed_items().len();
    let total_count = view_state.total_count();
    let active_tab = view_state.active_tab;

    let mut clear_clicked = false;
    let mut open_folder_clicked = false;
    let mut next_tab = None;

    PageHeader::new("Downloads").show_with_secondary(
        ui,
        |ui| {
            if completed_count > 0
                && ghost_button(ui, Some(icons.trash), "Clear History", false, false).clicked()
            {
                clear_clicked = true;
            }

            if ghost_button(ui, Some(icons.folder_open), "Open Folder", false, false).clicked() {
                open_folder_clicked = true;
            }
        },
        |ui| {
            let mut tabs: Vec<(&str, &str)> = vec![
                ("all", "ALL"),
                ("active", "IN PROGRESS"),
                ("completed", "COMPLETED"),
            ];
            let mut counts: Vec<Option<usize>> = vec![
                (total_count > 0).then_some(total_count),
                (active_count > 0).then_some(active_count),
                (completed_count > 0).then_some(completed_count),
            ];
            if failed_count > 0 {
                tabs.push(("failed", "FAILED"));
                counts.push(Some(failed_count));
            }
            let active_id = match active_tab {
                DownloadsTab::All => "all",
                DownloadsTab::Active => "active",
                DownloadsTab::Completed => "completed",
                DownloadsTab::Failed => "failed",
            };
            if let Some(clicked) = TabBar::new(&tabs, active_id)
                .size(TabBarSize::Md)
                .counts(&counts)
                .show(ui)
            {
                next_tab = Some(match clicked {
                    "active" => DownloadsTab::Active,
                    "completed" => DownloadsTab::Completed,
                    "failed" => DownloadsTab::Failed,
                    _ => DownloadsTab::All,
                });
            }
        },
    );

    if clear_clicked {
        view_state.clear_completed(state);
    }
    if open_folder_clicked {
        view_state.open_downloads_folder();
    }
    if let Some(tab) = next_tab {
        view_state.active_tab = tab;
    }
}
