use egui::{pos2, vec2, Align, Color32, Layout, Rect, Response, RichText, Sense, Stroke, Ui, ViewportCommand};
use super::sidebar::ActiveTab;
use super::theme::{ACCENT_AMBER, SURFACE_ACTIVE, TEXT_MUTED, TEXT_PRIMARY};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowControlAction {
    Minimize,
    Maximize,
    Close,
}

pub fn render_window_chrome(
    ui: &mut Ui,
    active_tab: ActiveTab,
) {
    let ctx = ui.ctx().clone();
    let is_maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 0.0);

        // 1. Logo Brand Glyph & Breadcrumb
        ui.add_space(8.0);
        ui.label(
            RichText::new("LYRIA")
                .size(12.5)
                .strong()
                .color(ACCENT_AMBER),
        );
        ui.label(RichText::new("•").size(11.0).color(Color32::from_rgb(60, 60, 70)));
        ui.label(RichText::new(active_tab.label()).size(11.5).color(TEXT_MUTED));
        ui.add_space(8.0);

        // 2. Central Draggable Titlebar Region
        let remaining_w = (ui.available_width() - 96.0).max(10.0);
        let (_drag_rect, drag_resp) = ui.allocate_exact_size(
            vec2(remaining_w, 30.0),
            Sense::click_and_drag(),
        );

        if drag_resp.drag_started() {
            ctx.send_viewport_cmd(ViewportCommand::StartDrag);
        }
        if drag_resp.double_clicked() {
            ctx.send_viewport_cmd(ViewportCommand::Maximized(!is_maximized));
        }

        // 3. Window Control Buttons (Right-aligned)
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.add_space(6.0);

            // Close Button
            let close_resp = window_control_btn(ui, WindowControlAction::Close, is_maximized);
            if close_resp.clicked() {
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }

            // Maximize / Restore Button
            let max_resp = window_control_btn(ui, WindowControlAction::Maximize, is_maximized);
            if max_resp.clicked() {
                ctx.send_viewport_cmd(ViewportCommand::Maximized(!is_maximized));
            }

            // Minimize Button
            let min_resp = window_control_btn(ui, WindowControlAction::Minimize, is_maximized);
            if min_resp.clicked() {
                ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
            }
        });
    });
}

fn window_control_btn(
    ui: &mut Ui,
    action: WindowControlAction,
    is_maximized: bool,
) -> Response {
    let desired_size = vec2(28.0, 24.0);
    let (rect, response) = ui.allocate_exact_size(desired_size, Sense::click());

    if ui.is_rect_visible(rect) {
        let is_hovered = response.hovered();
        let center = rect.center();

        let (bg, stroke_color) = match action {
            WindowControlAction::Close => {
                if is_hovered {
                    (Color32::from_rgb(220, 50, 50), Color32::WHITE)
                } else {
                    (Color32::TRANSPARENT, TEXT_MUTED)
                }
            }
            WindowControlAction::Minimize | WindowControlAction::Maximize => {
                if is_hovered {
                    (SURFACE_ACTIVE, TEXT_PRIMARY)
                } else {
                    (Color32::TRANSPARENT, TEXT_MUTED)
                }
            }
        };

        if bg != Color32::TRANSPARENT {
            ui.painter().rect_filled(rect, 4.0, bg);
        }

        let stroke = Stroke::new(1.3_f32, stroke_color);

        match action {
            WindowControlAction::Minimize => {
                // Horizontal line
                let y = (center.y + 1.0).round();
                ui.painter().line_segment(
                    [pos2(center.x - 4.5, y), pos2(center.x + 4.5, y)],
                    stroke,
                );
            }
            WindowControlAction::Maximize => {
                if is_maximized {
                    // Restore: dual overlapping rectangles
                    let size = 6.5;
                    // Back rectangle (top-right)
                    let back_min = pos2(center.x - 1.5, center.y - 4.5);
                    let back_max = pos2(center.x + 4.5, center.y + 1.5);
                    // Draw top and right borders of back rectangle
                    ui.painter().line_segment(
                        [pos2(back_min.x, back_min.y), pos2(back_max.x, back_min.y)],
                        stroke,
                    );
                    ui.painter().line_segment(
                        [pos2(back_max.x, back_min.y), pos2(back_max.x, back_max.y)],
                        stroke,
                    );

                    // Front rectangle (bottom-left)
                    let front_rect = Rect::from_min_size(
                        pos2(center.x - 4.5, center.y - 1.5),
                        vec2(size, size),
                    );
                    // Clear background behind front rectangle
                    let fill = if is_hovered { SURFACE_ACTIVE } else { Color32::from_rgb(14, 14, 17) };
                    ui.painter().rect_filled(front_rect, 0.0, fill);
                    ui.painter().rect_stroke(front_rect, 0.0, stroke);
                } else {
                    // Maximize: single square outline
                    let size = 8.5;
                    let square = Rect::from_center_size(center, vec2(size, size));
                    ui.painter().rect_stroke(square, 0.0, stroke);
                }
            }
            WindowControlAction::Close => {
                // Diagonal cross 'X'
                let r = 4.0;
                ui.painter().line_segment(
                    [center + vec2(-r, -r), center + vec2(r, r)],
                    stroke,
                );
                ui.painter().line_segment(
                    [center + vec2(-r, r), center + vec2(r, -r)],
                    stroke,
                );
            }
        }
    }

    response
}
