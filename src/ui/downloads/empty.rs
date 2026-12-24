use egui::{
    pos2, vec2, Align2, Color32, CornerRadius, FontId, Rect, Response, RichText, Sense,
    Stroke, Ui,
};

use super::icons::DownloadsIcons;
use super::state::DownloadsViewState;


pub fn render_global_empty(ui: &mut Ui, view_state: &DownloadsViewState, icons: &DownloadsIcons) {
    ui.vertical_centered(|ui| {
        ui.add_space(80.0);

        // 54x54 Tray Icon (tinted muted with 0.6 opacity)
        let icon_sz = 54.0;
        let (rect, _) = ui.allocate_exact_size(vec2(icon_sz, icon_sz), Sense::hover());
        if ui.is_rect_visible(rect) {
            ui.painter().text(
                rect.center(),
                Align2::CENTER_CENTER,
                icons.tray,
                FontId::proportional(icon_sz),
                Color32::from_rgba_unmultiplied(110, 108, 122, 160), // crate::ui::theme::palette().text_3 with 0.6 opacity
            );
        }

        ui.add_space(16.0);

        ui.label(
            RichText::new("No downloads yet")
                .size(24.0)
                .strong()
                .color(crate::ui::theme::palette().text_1),
        );

        ui.add_space(6.0);

        ui.label(
            RichText::new("Lossless FLAC and MP3 tracks downloaded from your extensions will appear here in real-time.")
                .size(13.5)
                .color(crate::ui::theme::palette().text_2),
        );

        ui.add_space(20.0);

        if render_empty_action_btn(ui, icons.folder_open, "Open Storage Folder").clicked() {
            view_state.open_downloads_folder();
        }

        ui.add_space(80.0);
    });
}

pub fn render_sub_empty(
    ui: &mut Ui,
    icon: &str,
    icon_sz: f32,
    icon_tint: Color32,
    title: &str,
    description: &str,
) {
    ui.vertical_centered(|ui| {
        ui.add_space(60.0);

        let (rect, _) = ui.allocate_exact_size(vec2(icon_sz, icon_sz), Sense::hover());
        if ui.is_rect_visible(rect) {
            ui.painter().text(
                rect.center(),
                Align2::CENTER_CENTER,
                icon,
                FontId::proportional(icon_sz),
                icon_tint,
            );
        }

        ui.add_space(16.0);

        ui.label(
            RichText::new(title)
                .size(20.0)
                .strong()
                .color(crate::ui::theme::palette().text_1),
        );

        ui.add_space(6.0);

        ui.label(
            RichText::new(description)
                .size(13.5)
                .color(crate::ui::theme::palette().text_2),
        );

        ui.add_space(60.0);
    });
}

fn render_empty_action_btn(ui: &mut Ui, icon: &str, label: &str) -> Response {
    let font_id = FontId::proportional(13.0);
    let galley = ui.painter().layout_no_wrap(label.to_string(), font_id, crate::ui::theme::palette().text_1);
    let icon_sz = 16.0;
    let pad_x = 16.0;
    let pad_y = 8.0;
    let gap = 8.0;

    let width = pad_x * 2.0 + icon_sz + gap + galley.size().x;
    let height = pad_y * 2.0 + galley.size().y.max(icon_sz);

    let (rect, resp) = ui.allocate_exact_size(vec2(width, height), Sense::click());

    if ui.is_rect_visible(rect) {
        let is_hover = resp.hovered();
        let bg = if is_hover {
            Color32::from_rgba_unmultiplied(255, 255, 255, 24)
        } else {
            Color32::from_rgba_unmultiplied(255, 255, 255, 12)
        };
        let stroke = if is_hover {
            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 35))
        } else {
            Stroke::new(1.0_f32, crate::ui::theme::palette().border)
        };

        ui.painter().rect(rect, CornerRadius::same(6), bg, stroke, egui::StrokeKind::Inside);

        let icon_rect = Rect::from_min_size(
            pos2(rect.min.x + pad_x, rect.center().y - icon_sz * 0.5),
            vec2(icon_sz, icon_sz),
        );
        let tint = if is_hover { crate::ui::theme::palette().text_1 } else { crate::ui::theme::palette().text_2 };
        ui.painter().text(
            icon_rect.center(),
            Align2::CENTER_CENTER,
            icon,
            FontId::proportional(icon_sz),
            tint,
        );

        let text_pos = pos2(icon_rect.max.x + gap, rect.center().y - galley.size().y * 0.5);
        let text_color = if is_hover { crate::ui::theme::palette().text_1 } else { crate::ui::theme::palette().text_2 };
        ui.painter().galley(text_pos, galley, text_color);
    }

    resp
}
