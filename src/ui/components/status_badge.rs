use egui::{vec2, Color32, CornerRadius, FontId, Pos2, Stroke, Ui};
use crate::ui::theme::{ECHO_BORDER, ECHO_BORDER_MEDIUM, STATUS_SUCCESS, TEXT_MUTED, TEXT_PRIMARY};

pub const SUCCESS_GREEN: Color32 = STATUS_SUCCESS;

pub struct StatusBadge;

impl StatusBadge {
    pub fn render(ui: &mut Ui, label: &str, text_color: Color32, bg_color: Color32) {
        let font_id = FontId::proportional(11.5);
        let galley = ui.painter().layout_no_wrap(label.to_string(), font_id, text_color);
        let padding = vec2(8.0, 3.5);
        let size = vec2(galley.size().x + padding.x * 2.0, galley.size().y + padding.y * 2.0);

        let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
        if !ui.is_rect_visible(rect) {
            return;
        }

        let painter = ui.painter();
        painter.rect(
            rect,
            CornerRadius::same(10),
            bg_color,
            Stroke::NONE,
            egui::StrokeKind::Inside,
        );

        let text_pos = Pos2::new(rect.min.x + padding.x, rect.center().y - galley.size().y / 2.0);
        painter.galley(text_pos, galley, Color32::TRANSPARENT);
    }

    pub fn enabled(ui: &mut Ui, label: &str) {
        let text_color = SUCCESS_GREEN;
        let bg_color = Color32::from_rgba_unmultiplied(STATUS_SUCCESS.r(), STATUS_SUCCESS.g(), STATUS_SUCCESS.b(), 25);
        Self::render(ui, label, text_color, bg_color);
    }

    pub fn disabled(ui: &mut Ui, label: &str) {
        let text_color = TEXT_MUTED;
        let bg_color = ECHO_BORDER;
        Self::render(ui, label, text_color, bg_color);
    }

    pub fn neutral(ui: &mut Ui, label: &str) {
        let text_color = TEXT_PRIMARY;
        let bg_color = ECHO_BORDER_MEDIUM;
        Self::render(ui, label, text_color, bg_color);
    }
}
