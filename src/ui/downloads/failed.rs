use egui::{
    pos2, vec2, Align, Align2, Color32, CornerRadius, FontId, Layout, Rect, Response, RichText, Sense,
    Stroke, Ui,
};
use lyria_core::db::queries::DownloadItemRecord;
use lyria_core::AppState;

use super::icons::DownloadsIcons;
use super::state::DownloadsViewState;
use crate::ui::theme::{ECHO_TEXT_1, ECHO_TEXT_2};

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
    let avail_w = ui.available_width();
    let row_h = 62.0;

    let (rect, _resp) = ui.allocate_exact_size(vec2(avail_w, row_h), Sense::hover());
    let mut retry_clicked = false;
    let mut dismiss_clicked = false;

    if ui.is_rect_visible(rect) {
        // Red-tinted container background
        ui.painter().rect(
            rect,
            CornerRadius::same(8),
            Color32::from_rgba_unmultiplied(248, 113, 113, 10),
            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(248, 113, 113, 38)),
            egui::StrokeKind::Inside,
        );

        let inner = rect.shrink(12.0);

        // Actions on right (Retry button + Cancel button)
        let btn_h = 28.0;
        let cancel_size = 28.0;
        let retry_font = FontId::proportional(12.0);
        let retry_galley = ui.painter().layout_no_wrap("Retry".to_string(), retry_font, Color32::from_rgb(248, 113, 113));
        let retry_w = retry_galley.size().x + 28.0;

        let cancel_rect = Rect::from_min_size(
            pos2(inner.max.x - cancel_size, inner.center().y - cancel_size * 0.5),
            vec2(cancel_size, cancel_size),
        );
        let retry_rect = Rect::from_min_size(
            pos2(cancel_rect.min.x - 8.0 - retry_w, inner.center().y - btn_h * 0.5),
            vec2(retry_w, btn_h),
        );

        // Left Meta (Title, Artist, Error message)
        let max_meta_w = retry_rect.min.x - inner.min.x - 12.0;

        let meta_rect = Rect::from_min_size(inner.min, vec2(max_meta_w, inner.height()));
        let meta_clip_rect = meta_rect.intersect(ui.clip_rect());
        let meta_painter = ui.painter().with_clip_rect(meta_clip_rect);

        let title_g = meta_painter.layout_no_wrap(item.track_title.clone(), FontId::proportional(14.0), ECHO_TEXT_1);
        meta_painter.galley(inner.min, title_g, ECHO_TEXT_1);

        let artist_g = meta_painter.layout_no_wrap(format!("•  {}", item.artist), FontId::proportional(12.0), ECHO_TEXT_2);
        meta_painter.galley(pos2(inner.min.x + 4.0, inner.min.y + 19.0), artist_g, ECHO_TEXT_2);

        if let Some(err) = &item.error_message {
            let err_g = meta_painter.layout_no_wrap(err.clone(), FontId::proportional(11.5), Color32::from_rgb(248, 113, 113));
            meta_painter.galley(pos2(inner.min.x, inner.min.y + 36.0), err_g, Color32::from_rgb(248, 113, 113));
        }

        // Render Retry button
        let (r_alloc, r_resp) = ui.allocate_exact_size(retry_rect.size(), Sense::click());
        if ui.is_rect_visible(r_alloc) {
            let is_h = r_resp.hovered();
            let r_bg = if is_h {
                Color32::from_rgba_unmultiplied(248, 113, 113, 50)
            } else {
                Color32::from_rgba_unmultiplied(248, 113, 113, 30)
            };
            ui.painter().rect(
                retry_rect,
                CornerRadius::same(6),
                r_bg,
                Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(248, 113, 113, 65)),
                egui::StrokeKind::Inside,
            );

            let icon_sz = 12.0;
            let icon_r = Rect::from_min_size(
                pos2(retry_rect.min.x + 8.0, retry_rect.center().y - icon_sz * 0.5),
                vec2(icon_sz, icon_sz),
            );
            ui.painter().text(
                icon_r.center(),
                Align2::CENTER_CENTER,
                icons.arrows_clockwise,
                FontId::proportional(icon_sz),
                Color32::from_rgb(248, 113, 113),
            );

            let text_pos = pos2(icon_r.max.x + 4.0, retry_rect.center().y - retry_galley.size().y * 0.5);
            ui.painter().galley(text_pos, retry_galley, Color32::from_rgb(248, 113, 113));
        }
        if r_resp.clicked() {
            retry_clicked = true;
        }

        // Render Dismiss button
        let (c_alloc, c_resp) = ui.allocate_exact_size(cancel_rect.size(), Sense::click());
        if ui.is_rect_visible(c_alloc) {
            let is_h = c_resp.hovered();
            let c_bg = if is_h {
                Color32::from_rgba_unmultiplied(248, 113, 113, 40)
            } else {
                Color32::from_rgba_unmultiplied(255, 255, 255, 12)
            };
            ui.painter().rect(
                cancel_rect,
                CornerRadius::same(6),
                c_bg,
                Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(248, 113, 113, 50)),
                egui::StrokeKind::Inside,
            );

            let icon_sz = 12.0;
            let icon_r = Rect::from_center_size(cancel_rect.center(), vec2(icon_sz, icon_sz));
            let tint = if is_h { Color32::from_rgb(248, 113, 113) } else { ECHO_TEXT_2 };
            ui.painter().text(
                icon_r.center(),
                Align2::CENTER_CENTER,
                icons.x_bold,
                FontId::proportional(icon_sz),
                tint,
            );
        }
        if c_resp.clicked() {
            dismiss_clicked = true;
        }
    }

    (retry_clicked, dismiss_clicked)
}
