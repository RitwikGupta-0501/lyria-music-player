use egui::{
    pos2, vec2, Align, Align2, Color32, CornerRadius, FontId, Layout, Rect, Response, RichText, Sense,
    Stroke, Ui,
};
use lyria_core::db::queries::DownloadItemRecord;
use lyria_core::AppState;

use super::icons::DownloadsIcons;
use super::state::DownloadsViewState;


pub fn render_failed_section(
    ui: &mut Ui,
    state: &AppState,
    view_state: &mut DownloadsViewState,
    icons: &DownloadsIcons,
) {
    let failed_items: Vec<DownloadItemRecord> = view_state
        .failed_items()
        .into_iter()
        .map(|(_, item)| item.clone())
        .collect();

    if failed_items.is_empty() {
        return;
    }

    let failed_count = failed_items.len();
    let mut retry_all = false;
    let mut retry_id: Option<String> = None;
    let mut dismiss_id: Option<String> = None;

    ui.vertical(|ui| {
        // Section Heading: Crimson "Failed Downloads" + Count Pill + Optional "Retry All"
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 0.0);
            ui.label(
                RichText::new("Failed Downloads")
                    .size(19.0)
                    .strong()
                    .color(Color32::from_rgb(248, 113, 113)),
            );

            let count_badge = egui::Frame::NONE
                .fill(Color32::from_rgba_unmultiplied(248, 113, 113, 35))
                .corner_radius(CornerRadius::same(255))
                .inner_margin(egui::Margin::symmetric(8, 2));

            count_badge.show(ui, |ui| {
                ui.label(
                    RichText::new(failed_count.to_string())
                        .size(11.5)
                        .strong()
                        .color(Color32::from_rgb(248, 113, 113)),
                );
            });

            if failed_count > 1 {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if render_retry_all_btn(ui, icons.arrows_clockwise).clicked() {
                        retry_all = true;
                    }
                });
            }
        });

        ui.add_space(14.0);

        // List of failed rows
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 10.0);

            for item in &failed_items {
                let (r_click, d_click) = render_failed_row(ui, item, icons);
                if r_click {
                    retry_id = Some(item.id.clone());
                }
                if d_click {
                    dismiss_id = Some(item.id.clone());
                }
            }
        });
    });

    if retry_all {
        view_state.retry_all_failed(state);
    }
    if let Some(id) = retry_id {
        view_state.retry_item(state, &id);
    }
    if let Some(id) = dismiss_id {
        view_state.dismiss_item(state, &id);
    }
}

fn render_retry_all_btn(ui: &mut Ui, icon: &str) -> Response {
    let font_id = FontId::proportional(12.5);
    let galley = ui.painter().layout_no_wrap("Retry All".to_string(), font_id, Color32::from_rgb(248, 113, 113));
    let icon_sz = 13.0;
    let pad_x = 11.0;
    let pad_y = 5.5;
    let gap = 5.0;

    let width = pad_x * 2.0 + icon_sz + gap + galley.size().x;
    let height = pad_y * 2.0 + galley.size().y.max(icon_sz);

    let (rect, resp) = ui.allocate_exact_size(vec2(width, height), Sense::click());

    if ui.is_rect_visible(rect) {
        let is_hover = resp.hovered();
        let bg = if is_hover {
            Color32::from_rgba_unmultiplied(248, 113, 113, 50)
        } else {
            Color32::from_rgba_unmultiplied(248, 113, 113, 30)
        };
        let stroke = Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(248, 113, 113, 65));

        ui.painter().rect(rect, CornerRadius::same(6), bg, stroke, egui::StrokeKind::Inside);

        let icon_rect = Rect::from_min_size(
            pos2(rect.min.x + pad_x, rect.center().y - icon_sz * 0.5),
            vec2(icon_sz, icon_sz),
        );
        ui.painter().text(
            icon_rect.center(),
            Align2::CENTER_CENTER,
            icon,
            FontId::proportional(icon_sz),
            Color32::from_rgb(248, 113, 113),
        );

        let text_pos = pos2(icon_rect.max.x + gap, rect.center().y - galley.size().y * 0.5);
        ui.painter().galley(text_pos, galley, Color32::from_rgb(248, 113, 113));
    }

    resp
}

fn render_failed_row(
    ui: &mut Ui,
    item: &DownloadItemRecord,
    icons: &DownloadsIcons,
) -> (bool, bool) {
    let mut retry_clicked = false;
    let mut dismiss_clicked = false;

    egui::Frame::NONE
        .fill(Color32::from_rgba_unmultiplied(248, 113, 113, 10))
        .stroke(Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(248, 113, 113, 38)))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(egui::Margin::same(12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing = vec2(8.0, 0.0);

                // Right-aligned Dismiss button
                if render_dismiss_btn(ui, icons.x_bold).clicked() {
                    dismiss_clicked = true;
                }

                // Right-aligned Retry button
                if render_retry_btn(ui, icons.arrows_clockwise).clicked() {
                    retry_clicked = true;
                }

                ui.add_space(4.0);

                // Left metadata column consumes the exact remaining width
                ui.with_layout(Layout::top_down(Align::LEFT), |ui| {
                    ui.set_width(ui.available_width());
                    ui.spacing_mut().item_spacing = vec2(0.0, 2.0);

                    ui.add(
                        egui::Label::new(
                            RichText::new(&item.track_title)
                                .size(14.0)
                                .color(crate::ui::theme::palette().text_1),
                        )
                        .truncate(),
                    );
                    ui.add(
                        egui::Label::new(
                            RichText::new(format!("•  {}", item.artist))
                                .size(12.0)
                                .color(crate::ui::theme::palette().text_2),
                        )
                        .truncate(),
                    );
                    if let Some(err) = &item.error_message {
                        ui.add(
                            egui::Label::new(
                                RichText::new(err)
                                    .size(11.5)
                                    .color(Color32::from_rgb(248, 113, 113)),
                            )
                            .truncate(),
                        );
                    }
                });
            });
        });

    (retry_clicked, dismiss_clicked)
}

fn render_retry_btn(ui: &mut Ui, icon: &str) -> Response {
    let font_id = FontId::proportional(12.0);
    let galley = ui.painter().layout_no_wrap(
        "Retry".to_string(),
        font_id,
        Color32::from_rgb(248, 113, 113),
    );
    let icon_sz = 12.0;
    let width = (galley.size().x + 28.0).max(60.0);
    let height = 28.0;

    let (rect, resp) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    if ui.is_rect_visible(rect) {
        let is_h = resp.hovered();
        let r_bg = if is_h {
            Color32::from_rgba_unmultiplied(248, 113, 113, 50)
        } else {
            Color32::from_rgba_unmultiplied(248, 113, 113, 30)
        };
        ui.painter().rect(
            rect,
            CornerRadius::same(6),
            r_bg,
            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(248, 113, 113, 65)),
            egui::StrokeKind::Inside,
        );

        let icon_r = Rect::from_min_size(
            pos2(rect.min.x + 8.0, rect.center().y - icon_sz * 0.5),
            vec2(icon_sz, icon_sz),
        );
        ui.painter().text(
            icon_r.center(),
            Align2::CENTER_CENTER,
            icon,
            FontId::proportional(icon_sz),
            Color32::from_rgb(248, 113, 113),
        );

        let text_pos = pos2(icon_r.max.x + 4.0, rect.center().y - galley.size().y * 0.5);
        ui.painter().galley(text_pos, galley, Color32::from_rgb(248, 113, 113));
    }

    resp
}

fn render_dismiss_btn(ui: &mut Ui, icon: &str) -> Response {
    let size = 28.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(size, size), Sense::click());
    if ui.is_rect_visible(rect) {
        let is_h = resp.hovered();
        let c_bg = if is_h {
            Color32::from_rgba_unmultiplied(248, 113, 113, 40)
        } else {
            Color32::from_rgba_unmultiplied(255, 255, 255, 12)
        };
        ui.painter().rect(
            rect,
            CornerRadius::same(6),
            c_bg,
            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(248, 113, 113, 50)),
            egui::StrokeKind::Inside,
        );

        let icon_sz = 12.0;
        let tint = if is_h {
            Color32::from_rgb(248, 113, 113)
        } else {
            crate::ui::theme::palette().text_2
        };
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            icon,
            FontId::proportional(icon_sz),
            tint,
        );
    }

    resp
}
