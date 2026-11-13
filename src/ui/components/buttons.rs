use egui::{
    vec2, Color32, FontId, Pos2, Rect, Response, Rounding, Sense, Stroke, TextureHandle, Ui,
};

use crate::ui::theme::{
    ACCENT_AMBER, ACCENT_AMBER_MUTED, BORDER_SUBTLE, DANGER_HOVER, DANGER_NORMAL, ECHO_BORDER,
    ECHO_BORDER_MEDIUM, ECHO_BORDER_STRONG, ECHO_TEXT_3, ECHO_VOID, TEXT_MUTED, TEXT_PRIMARY,
};
use super::spinner::paint_spinner;

pub const DANGER_CORAL: Color32 = DANGER_NORMAL;
pub const DANGER_CORAL_HOVER: Color32 = DANGER_HOVER;

pub fn ghost_button(
    ui: &mut Ui,
    icon: Option<&TextureHandle>,
    label: &str,
    is_loading: bool,
    disabled: bool,
) -> Response {
    ghost_button_with_trailing(ui, icon, label, None, is_loading, disabled)
}

pub fn ghost_button_with_trailing(
    ui: &mut Ui,
    icon: Option<&TextureHandle>,
    label: &str,
    trailing_icon: Option<&TextureHandle>,
    is_loading: bool,
    disabled: bool,
) -> Response {
    let font_id = FontId::proportional(13.0);
    let galley = ui.painter().layout_no_wrap(label.to_string(), font_id, TEXT_MUTED);
    let icon_size = 14.0;
    let icon_spacing = if icon.is_some() || is_loading { 6.0 } else { 0.0 };
    let trailing_size = 11.0;
    let trailing_spacing = if trailing_icon.is_some() { 6.0 } else { 0.0 };
    let has_icon_or_loader = icon.is_some() || is_loading;
    let mut content_w = galley.size().x;
    if has_icon_or_loader {
        content_w += icon_size + icon_spacing;
    }
    if trailing_icon.is_some() {
        content_w += trailing_size + trailing_spacing;
    }
    let padding = vec2(12.0, 7.0);
    let size = vec2(content_w + padding.x * 2.0, galley.size().y + padding.y * 2.0);

    let sense = if disabled || is_loading { Sense::hover() } else { Sense::click() };
    let (rect, resp) = ui.allocate_exact_size(size, sense);

    if !ui.is_rect_visible(rect) {
        return resp;
    }

    let is_hovered = resp.hovered() && !disabled && !is_loading;
    let bg_fill = if is_hovered {
        ECHO_BORDER_MEDIUM
    } else {
        Color32::TRANSPARENT
    };
    let border_color = if is_hovered {
        TEXT_MUTED
    } else {
        BORDER_SUBTLE
    };
    let text_color = if disabled {
        ECHO_TEXT_3
    } else if is_hovered {
        TEXT_PRIMARY
    } else {
        TEXT_MUTED
    };

    let painter = ui.painter();
    painter.rect(
        rect,
        Rounding::same(6.0),
        bg_fill,
        Stroke::new(1.0_f32, border_color),
    );

    let mut cur_x = rect.min.x + padding.x;
    let center_y = rect.center().y;

    if is_loading {
        let time = ui.input(|i| i.time);
        ui.ctx().request_repaint();
        paint_spinner(painter, Pos2::new(cur_x + icon_size / 2.0, center_y), icon_size, text_color, time);
        cur_x += icon_size + icon_spacing;
    } else if let Some(tex) = icon {
        let icon_rect = Rect::from_center_size(Pos2::new(cur_x + icon_size / 2.0, center_y), vec2(icon_size, icon_size));
        painter.image(
            tex.id(),
            icon_rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            text_color,
        );
        cur_x += icon_size + icon_spacing;
    }

    let text_pos = Pos2::new(cur_x, center_y - galley.size().y / 2.0);
    painter.galley(text_pos, ui.painter().layout_no_wrap(label.to_string(), FontId::proportional(13.0), text_color), Color32::TRANSPARENT);
    cur_x += galley.size().x;

    if let Some(tex) = trailing_icon {
        cur_x += trailing_spacing;
        let icon_rect = Rect::from_center_size(Pos2::new(cur_x + trailing_size / 2.0, center_y), vec2(trailing_size, trailing_size));
        painter.image(
            tex.id(),
            icon_rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            text_color,
        );
    }

    resp
}

pub fn primary_button(
    ui: &mut Ui,
    icon: Option<&TextureHandle>,
    label: &str,
    is_loading: bool,
    disabled: bool,
) -> Response {
    let font_id = FontId::proportional(13.5);
    let galley = ui.painter().layout_no_wrap(label.to_string(), font_id, Color32::BLACK);
    let icon_size = 14.0;
    let icon_spacing = if icon.is_some() || is_loading { 6.0 } else { 0.0 };
    let has_icon_or_loader = icon.is_some() || is_loading;
    let content_w = galley.size().x + if has_icon_or_loader { icon_size + icon_spacing } else { 0.0 };
    let padding = vec2(16.0, 8.5);
    let size = vec2(content_w + padding.x * 2.0, galley.size().y + padding.y * 2.0);

    let sense = if disabled || is_loading { Sense::hover() } else { Sense::click() };
    let (rect, resp) = ui.allocate_exact_size(size, sense);

    if !ui.is_rect_visible(rect) {
        return resp;
    }

    let is_hovered = resp.hovered() && !disabled && !is_loading;
    let bg_color = if disabled {
        Color32::from_rgba_unmultiplied(226, 169, 115, 90)
    } else if is_hovered {
        ACCENT_AMBER_MUTED
    } else {
        ACCENT_AMBER
    };

    let text_color = ECHO_VOID;
    let painter = ui.painter();
    painter.rect(
        rect,
        Rounding::same(7.0),
        bg_color,
        Stroke::NONE,
    );

    let mut cur_x = rect.min.x + padding.x;
    let center_y = rect.center().y;

    if is_loading {
        let time = ui.input(|i| i.time);
        ui.ctx().request_repaint();
        paint_spinner(painter, Pos2::new(cur_x + icon_size / 2.0, center_y), icon_size, text_color, time);
        cur_x += icon_size + icon_spacing;
    } else if let Some(tex) = icon {
        let icon_rect = Rect::from_center_size(Pos2::new(cur_x + icon_size / 2.0, center_y), vec2(icon_size, icon_size));
        painter.image(
            tex.id(),
            icon_rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            text_color,
        );
        cur_x += icon_size + icon_spacing;
    }

    let text_pos = Pos2::new(cur_x, center_y - galley.size().y / 2.0);
    painter.galley(text_pos, ui.painter().layout_no_wrap(label.to_string(), FontId::proportional(13.5), text_color), Color32::TRANSPARENT);

    resp
}

pub fn danger_button(
    ui: &mut Ui,
    icon: Option<&TextureHandle>,
    label: &str,
    is_loading: bool,
    disabled: bool,
) -> Response {
    let font_id = FontId::proportional(13.5);
    let galley = ui.painter().layout_no_wrap(label.to_string(), font_id, Color32::BLACK);
    let icon_size = 14.0;
    let icon_spacing = if icon.is_some() || is_loading { 6.0 } else { 0.0 };
    let has_icon_or_loader = icon.is_some() || is_loading;
    let content_w = galley.size().x + if has_icon_or_loader { icon_size + icon_spacing } else { 0.0 };
    let padding = vec2(16.0, 8.5);
    let size = vec2(content_w + padding.x * 2.0, galley.size().y + padding.y * 2.0);

    let sense = if disabled || is_loading { Sense::hover() } else { Sense::click() };
    let (rect, resp) = ui.allocate_exact_size(size, sense);

    if !ui.is_rect_visible(rect) {
        return resp;
    }

    let is_hovered = resp.hovered() && !disabled && !is_loading;
    let bg_color = if disabled {
        Color32::from_rgba_unmultiplied(255, 82, 82, 100)
    } else if is_hovered {
        DANGER_CORAL_HOVER
    } else {
        DANGER_CORAL
    };

    let text_color = ECHO_VOID;
    let painter = ui.painter();
    painter.rect(
        rect,
        Rounding::same(7.0),
        bg_color,
        Stroke::NONE,
    );

    let mut cur_x = rect.min.x + padding.x;
    let center_y = rect.center().y;

    if is_loading {
        let time = ui.input(|i| i.time);
        ui.ctx().request_repaint();
        paint_spinner(painter, Pos2::new(cur_x + icon_size / 2.0, center_y), icon_size, text_color, time);
        cur_x += icon_size + icon_spacing;
    } else if let Some(tex) = icon {
        let icon_rect = Rect::from_center_size(Pos2::new(cur_x + icon_size / 2.0, center_y), vec2(icon_size, icon_size));
        painter.image(
            tex.id(),
            icon_rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            text_color,
        );
        cur_x += icon_size + icon_spacing;
    }

    let text_pos = Pos2::new(cur_x, center_y - galley.size().y / 2.0);
    painter.galley(text_pos, ui.painter().layout_no_wrap(label.to_string(), FontId::proportional(13.5), text_color), Color32::TRANSPARENT);

    resp
}

pub fn bento_button(
    ui: &mut Ui,
    icon: Option<&TextureHandle>,
    label: &str,
    is_loading: bool,
    disabled: bool,
) -> Response {
    let font_id = FontId::proportional(13.0);
    let galley = ui.painter().layout_no_wrap(label.to_string(), font_id, TEXT_PRIMARY);
    let icon_size = 14.0;
    let icon_spacing = if icon.is_some() || is_loading { 6.0 } else { 0.0 };
    let has_icon_or_loader = icon.is_some() || is_loading;
    let content_w = galley.size().x + if has_icon_or_loader { icon_size + icon_spacing } else { 0.0 };
    let padding = vec2(12.0, 8.0);
    let width = ui.available_width().max(content_w + padding.x * 2.0);
    let size = vec2(width, galley.size().y + padding.y * 2.0);

    let sense = if disabled || is_loading { Sense::hover() } else { Sense::click() };
    let (rect, resp) = ui.allocate_exact_size(size, sense);

    if !ui.is_rect_visible(rect) {
        return resp;
    }

    let is_hovered = resp.hovered() && !disabled && !is_loading;
    let bg_color = if disabled {
        ECHO_BORDER
    } else if is_hovered {
        ECHO_BORDER_MEDIUM
    } else {
        ECHO_BORDER
    };

    let border_color = if is_hovered {
        ECHO_BORDER_STRONG
    } else {
        Color32::TRANSPARENT
    };

    let text_color = if disabled {
        Color32::from_rgba_unmultiplied(TEXT_PRIMARY.r(), TEXT_PRIMARY.g(), TEXT_PRIMARY.b(), 100)
    } else {
        TEXT_PRIMARY
    };

    let painter = ui.painter();
    painter.rect(
        rect,
        Rounding::same(6.0),
        bg_color,
        Stroke::new(1.0_f32, border_color),
    );

    let total_w = content_w;
    let mut cur_x = rect.center().x - total_w / 2.0;
    let center_y = rect.center().y;

    if is_loading {
        let time = ui.input(|i| i.time);
        ui.ctx().request_repaint();
        paint_spinner(painter, Pos2::new(cur_x + icon_size / 2.0, center_y), icon_size, text_color, time);
        cur_x += icon_size + icon_spacing;
    } else if let Some(tex) = icon {
        let icon_rect = Rect::from_center_size(Pos2::new(cur_x + icon_size / 2.0, center_y), vec2(icon_size, icon_size));
        painter.image(
            tex.id(),
            icon_rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            text_color,
        );
        cur_x += icon_size + icon_spacing;
    }

    let text_pos = Pos2::new(cur_x, center_y - galley.size().y / 2.0);
    painter.galley(text_pos, ui.painter().layout_no_wrap(label.to_string(), FontId::proportional(13.0), text_color), Color32::TRANSPARENT);

    resp
}
