use egui::{vec2, Align, Align2, Color32, Layout, Response, RichText, Sense, Ui, ViewportCommand};
use super::theme::{ACCENT_AMBER, BORDER_SUBTLE, SURFACE_ACTIVE, SURFACE_ELEVATED, TEXT_MUTED, TEXT_PRIMARY};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ActiveTab {
    #[default]
    Library,
    Queue,
    Diagnostics,
}

pub fn render_window_chrome(
    ui: &mut Ui,
    active_tab: &mut ActiveTab,
    queue_len: usize,
) {
    let ctx = ui.ctx().clone();
    let is_maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing = vec2(4.0, 0.0);

        // 1. Logo Brand Glyph
        ui.add_space(8.0);
        ui.label(
            RichText::new("LYRIA")
                .size(13.0)
                .strong()
                .color(ACCENT_AMBER),
        );
        ui.add_space(12.0);

        // 2. Navigation Tab Pills
        tab_pill(ui, active_tab, ActiveTab::Library, "Library", None);
        let queue_badge = if queue_len > 0 { Some(queue_len) } else { None };
        tab_pill(ui, active_tab, ActiveTab::Queue, "Queue", queue_badge);
        tab_pill(ui, active_tab, ActiveTab::Diagnostics, "Diagnostics", None);

        // 3. Central Draggable Titlebar Region
        let remaining_w = (ui.available_width() - 100.0).max(10.0);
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

        // 4. Window Control Buttons (Right-aligned)
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.add_space(6.0);

            // Close Button
            let close_resp = window_btn(ui, "✕", Color32::from_rgb(220, 70, 70));
            if close_resp.clicked() {
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }

            // Maximize / Restore Button
            let max_symbol = if is_maximized { "❐" } else { "□" };
            let max_resp = window_btn(ui, max_symbol, TEXT_PRIMARY);
            if max_resp.clicked() {
                ctx.send_viewport_cmd(ViewportCommand::Maximized(!is_maximized));
            }

            // Minimize Button
            let min_resp = window_btn(ui, "—", TEXT_PRIMARY);
            if min_resp.clicked() {
                ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
            }
        });
    });
}

fn tab_pill(
    ui: &mut Ui,
    active_tab: &mut ActiveTab,
    tab: ActiveTab,
    label: &str,
    badge: Option<usize>,
) {
    let is_selected = *active_tab == tab;
    let bg_color = if is_selected { SURFACE_ACTIVE } else { SURFACE_ELEVATED };
    let text_color = if is_selected { ACCENT_AMBER } else { TEXT_MUTED };

    let text = if let Some(count) = badge {
        format!("{label} ({count})")
    } else {
        label.to_string()
    };

    let btn = egui::Button::new(RichText::new(text).size(12.0).color(text_color))
        .fill(bg_color)
        .stroke(egui::Stroke::new(1.0_f32, if is_selected { ACCENT_AMBER } else { BORDER_SUBTLE }))
        .rounding(egui::Rounding::same(4.0));

    if ui.add(btn).clicked() {
        *active_tab = tab;
    }
}

fn window_btn(ui: &mut Ui, symbol: &str, hover_color: Color32) -> Response {
    let desired_size = vec2(24.0, 22.0);
    let (rect, response) = ui.allocate_exact_size(desired_size, Sense::click());

    if ui.is_rect_visible(rect) {
        let is_hovered = response.hovered();
        let bg = if is_hovered {
            Color32::from_rgba_premultiplied(hover_color.r(), hover_color.g(), hover_color.b(), 40)
        } else {
            Color32::TRANSPARENT
        };
        let fg = if is_hovered { hover_color } else { TEXT_MUTED };

        ui.painter().rect_filled(rect, 3.0, bg);
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            symbol,
            egui::FontId::proportional(11.0),
            fg,
        );
    }

    response
}
