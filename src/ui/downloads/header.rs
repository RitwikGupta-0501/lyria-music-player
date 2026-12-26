use egui::{
    pos2, vec2, Align, Align2, Color32, CornerRadius, FontId, Layout, Rect, Response, RichText, Sense,
    Stroke, Ui,
};
use lyria_core::AppState;

use super::icons::DownloadsIcons;
use super::state::{DownloadsTab, DownloadsViewState};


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

    let window_bg = ui.visuals().panel_fill;

    // Header container with padding matching window background
    egui::Frame::NONE
        .fill(window_bg)
        .stroke(Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 13)))
        .inner_margin(egui::Margin {
            left: 36,
            right: 36,
            top: 28,
            bottom: 18,
        })
        .show(ui, |ui| {
            ui.vertical(|ui| {
                // 1. Top row: Title + Subtitle on Left, Action Buttons on Right
                ui.horizontal(|ui| {
                    // Left Title & Path
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing = vec2(0.0, 4.0);
                        ui.label(
                            RichText::new("Downloads")
                                .size(32.0)
                                .strong()
                                .color(crate::ui::theme::palette().text_1),
                        );

                        if let Some(dir) = &view_state.downloads_dir {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing = vec2(6.0, 0.0);
                                ui.label(
                                    RichText::new("Storage:")
                                        .size(13.0)
                                        .color(crate::ui::theme::palette().text_2),
                                );

                                let dir_str = dir.to_string_lossy().to_string();
                                let display_str = if dir_str.len() > 45 {
                                    format!("{}…{}", &dir_str[..20], &dir_str[dir_str.len() - 22..])
                                } else {
                                    dir_str.clone()
                                };

                                let code_badge = egui::Frame::NONE
                                    .fill(Color32::from_rgba_unmultiplied(255, 255, 255, 13))
                                    .stroke(Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 18)))
                                    .corner_radius(CornerRadius::same(4))
                                    .inner_margin(egui::Margin::symmetric(7, 2));

                                code_badge.show(ui, |ui| {
                                    ui.label(
                                        RichText::new(&display_str)
                                            .font(FontId::monospace(11.5))
                                            .color(crate::ui::theme::palette().text_1),
                                    )
                                    .on_hover_text(&dir_str);
                                });
                            });
                        }
                    });

                    // Right Actions
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing = vec2(10.0, 0.0);

                        if completed_count > 0
                            && render_header_action_btn(ui, icons.trash, "Clear History").clicked()
                        {
                            view_state.clear_completed(state);
                        }

                        if render_header_action_btn(ui, icons.folder_open, "Open Folder").clicked() {
                            view_state.open_downloads_folder();
                        }
                    });
                });

                ui.add_space(18.0);

                // 2. Segmented Tab Navigation
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing = vec2(6.0, 0.0);

                    // All Tab
                    let count_opt = if total_count > 0 { Some(total_count) } else { None };
                    if render_pill_tab(
                        ui,
                        "ALL",
                        count_opt,
                        false,
                        view_state.active_tab == DownloadsTab::All,
                        false,
                    )
                    .clicked()
                    {
                        view_state.active_tab = DownloadsTab::All;
                    }

                    // In Progress Tab
                    let active_opt = if active_count > 0 { Some(active_count) } else { None };
                    if render_pill_tab(
                        ui,
                        "IN PROGRESS",
                        active_opt,
                        true,
                        view_state.active_tab == DownloadsTab::Active,
                        false,
                    )
                    .clicked()
                    {
                        view_state.active_tab = DownloadsTab::Active;
                    }

                    // Completed Tab
                    let completed_opt = if completed_count > 0 { Some(completed_count) } else { None };
                    if render_pill_tab(
                        ui,
                        "COMPLETED",
                        completed_opt,
                        false,
                        view_state.active_tab == DownloadsTab::Completed,
                        false,
                    )
                    .clicked()
                    {
                        view_state.active_tab = DownloadsTab::Completed;
                    }

                    // Failed Tab (only visible if failed_count > 0)
                    if failed_count > 0
                        && render_pill_tab(
                            ui,
                            "FAILED",
                            Some(failed_count),
                            true,
                            view_state.active_tab == DownloadsTab::Failed,
                            true,
                        )
                        .clicked()
                    {
                        view_state.active_tab = DownloadsTab::Failed;
                    }
                });
            });
        });
}

fn render_header_action_btn(ui: &mut Ui, icon: &str, label: &str) -> Response {
    let font_id = FontId::proportional(12.5);
    let galley = ui.painter().layout_no_wrap(label.to_string(), font_id, crate::ui::theme::palette().text_1);
    let icon_size = 15.0;
    let pad_x = 12.0;
    let pad_y = 7.0;
    let gap = 6.0;

    let width = pad_x * 2.0 + icon_size + gap + galley.size().x;
    let height = pad_y * 2.0 + galley.size().y.max(icon_size);

    let (rect, resp) = ui.allocate_exact_size(vec2(width, height), Sense::click());

    if ui.is_rect_visible(rect) {
        let is_hover = resp.hovered();
        let bg = if is_hover {
            Color32::from_rgba_unmultiplied(255, 255, 255, 22)
        } else {
            Color32::from_rgba_unmultiplied(255, 255, 255, 12)
        };
        let stroke_color = if is_hover {
            Color32::from_rgba_unmultiplied(255, 255, 255, 30)
        } else {
            Color32::from_rgba_unmultiplied(255, 255, 255, 16)
        };

        ui.painter().rect(
            rect,
            CornerRadius::same(6),
            bg,
            Stroke::new(1.0_f32, stroke_color),
            egui::StrokeKind::Inside,
        );

        let icon_rect = Rect::from_min_size(
            pos2(rect.min.x + pad_x, rect.center().y - icon_size * 0.5),
            vec2(icon_size, icon_size),
        );
        let icon_tint = if is_hover { crate::ui::theme::palette().text_1 } else { crate::ui::theme::palette().text_2 };
        ui.painter().text(
            icon_rect.center(),
            Align2::CENTER_CENTER,
            icon,
            FontId::proportional(icon_size),
            icon_tint,
        );

        let text_pos = pos2(
            icon_rect.max.x + gap,
            rect.center().y - galley.size().y * 0.5,
        );
        let text_color = if is_hover { crate::ui::theme::palette().text_1 } else { crate::ui::theme::palette().text_2 };
        ui.painter().galley(text_pos, galley, text_color);
    }

    resp
}

fn render_pill_tab(
    ui: &mut Ui,
    title: &str,
    count: Option<usize>,
    is_badge: bool,
    is_active: bool,
    is_error: bool,
) -> Response {
    let font_id = FontId::proportional(12.0);
    let title_galley = ui.painter().layout_no_wrap(title.to_string(), font_id, crate::ui::theme::palette().text_1);

    let count_galley = count.map(|c| {
        let c_str = c.to_string();
        let c_font = FontId::proportional(10.5);
        ui.painter().layout_no_wrap(c_str, c_font, crate::ui::theme::palette().text_1)
    });

    let pad_x = 13.0;
    let pad_y = 6.5;
    let gap = 6.0;

    let mut width = pad_x * 2.0 + title_galley.size().x;
    if let Some(ref cg) = count_galley {
        width += gap + cg.size().x;
        if is_badge {
            width += 8.0; // badge internal padding
        }
    }
    let height = pad_y * 2.0 + title_galley.size().y;

    let (rect, resp) = ui.allocate_exact_size(vec2(width, height), Sense::click());

    if ui.is_rect_visible(rect) {
        let is_hover = resp.hovered();

        let (bg, text_color) = if is_active {
            if is_error {
                (Color32::from_rgba_unmultiplied(248, 113, 113, 30), Color32::from_rgb(248, 113, 113))
            } else {
                (Color32::from_rgba_unmultiplied(crate::ui::theme::palette().primary.r(), crate::ui::theme::palette().primary.g(), crate::ui::theme::palette().primary.b(), 26), crate::ui::theme::palette().primary)
            }
        } else if is_hover {
            (Color32::from_rgba_unmultiplied(255, 255, 255, 10), crate::ui::theme::palette().text_1)
        } else {
            (Color32::TRANSPARENT, crate::ui::theme::palette().text_2)
        };

        if bg != Color32::TRANSPARENT {
            ui.painter().rect_filled(rect, CornerRadius::same(8), bg);
        }

        let title_pos = pos2(rect.min.x + pad_x, rect.center().y - title_galley.size().y * 0.5);
        ui.painter().galley(title_pos, title_galley, text_color);

        if let Some(cg) = count_galley {
            if is_badge {
                let badge_w = cg.size().x + 8.0;
                let badge_h = cg.size().y + 2.0;
                let badge_rect = Rect::from_min_size(
                    pos2(rect.max.x - pad_x - badge_w, rect.center().y - badge_h * 0.5),
                    vec2(badge_w, badge_h),
                );
                let badge_bg = if is_error {
                    Color32::from_rgba_unmultiplied(248, 113, 113, 50)
                } else {
                    Color32::from_rgba_unmultiplied(crate::ui::theme::palette().primary.r(), crate::ui::theme::palette().primary.g(), crate::ui::theme::palette().primary.b(), 55)
                };
                let badge_fg = if is_error {
                    Color32::from_rgb(248, 113, 113)
                } else {
                    crate::ui::theme::palette().primary
                };
                ui.painter().rect_filled(badge_rect, CornerRadius::same(255), badge_bg);
                let c_pos = pos2(
                    badge_rect.center().x - cg.size().x * 0.5,
                    badge_rect.center().y - cg.size().y * 0.5,
                );
                ui.painter().galley(c_pos, cg, badge_fg);
            } else {
                let c_pos = pos2(rect.max.x - pad_x - cg.size().x, rect.center().y - cg.size().y * 0.5);
                let c_fg = text_color.linear_multiply(0.7);
                ui.painter().galley(c_pos, cg, c_fg);
            }
        }
    }

    resp
}
