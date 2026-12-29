//! Reusable visibility-culling helpers for immediate-mode `egui` cards and lists.
//!
//! Because `egui` lays out widgets sequentially during each frame, a parent
//! `ScrollArea` cannot know a child's bounds until it allocates space. Centralizing
//! `ui.is_rect_visible(rect)` inside these helpers ensures off-screen cards never
//! shape text, request textures, or build painter meshes.

use egui::{Rect, Response, Sense, Ui, Vec2};

/// Allocates a fixed-size interactive card slot and invokes `paint` only when the
/// card intersects the active clip rect (viewport).
pub fn culled_card(
    ui: &mut Ui,
    size: Vec2,
    sense: Sense,
    paint: impl FnOnce(&mut Ui, Rect, &Response),
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(size, sense);
    if ui.is_rect_visible(rect) {
        paint(ui, rect, &resp);
    }
    resp
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_culled_card_skips_offscreen_paint() {
        let ctx = egui::Context::default();
        let mut painted_visible = false;
        let mut painted_offscreen = false;

        let mut output = ctx.run_ui(Default::default(), |ui| {
            let clip = Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(200.0, 200.0));
            ui.set_clip_rect(clip);

            culled_card(ui, egui::vec2(100.0, 100.0), Sense::click(), |_, _, _| {
                painted_visible = true;
            });

            // Advance far past the clip rect
            ui.add_space(500.0);
            culled_card(ui, egui::vec2(100.0, 100.0), Sense::click(), |_, _, _| {
                painted_offscreen = true;
            });
        });
        output.textures_delta.clear();

        assert!(painted_visible, "visible card must invoke paint");
        assert!(!painted_offscreen, "off-screen card must be culled");
    }
}
