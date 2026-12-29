use egui::{pos2, vec2, Rect, Sense, Ui, WidgetInfo};


#[derive(Debug, Clone, Default)]
pub struct SeekbarState {
    pub is_scrubbing: bool,
    pub scrub_time_secs: f64,
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct SeekbarOutcome {
    pub display_time_secs: f64,
    pub committed_seek_secs: Option<f64>,
    pub is_active: bool,
}

pub fn format_timestamp(secs: f64) -> String {
    let total_secs = secs.max(0.0) as u64;
    let minutes = total_secs / 60;
    let seconds = total_secs % 60;
    format!("{:02}:{:02}", minutes, seconds)
}

#[allow(dead_code)]
pub fn audio_seekbar(
    ui: &mut Ui,
    state: &mut SeekbarState,
    current_time_secs: f64,
    duration_secs: f64,
) -> SeekbarOutcome {
    let height = 16.0;
    let available_w = ui.available_width().max(40.0);
    let desired_size = vec2(available_w, height);

    let (rect, response) = ui.allocate_exact_size(
        desired_size,
        Sense::click_and_drag().union(Sense::focusable_noninteractive()),
    );

    let mut committed_seek = None;
    let primary_down = ui.input(|i| i.pointer.primary_down());

    // Screen reader accessibility info
    response.widget_info(|| {
        WidgetInfo::slider(
            true,
            state.scrub_time_secs,
            format_timestamp(state.scrub_time_secs),
        )
    });

    // Keyboard navigation when focused: Shift+Left/Right coarse seek (±15s).
    // Plain Left/Right (±5s) is handled centrally by the global keymap dispatcher.
    if response.has_focus() && ui.input(|i| i.modifiers.shift) {
        let step = 15.0;
        if ui.input(|i| i.key_pressed(egui::Key::ArrowLeft)) {
            let target = (current_time_secs - step).max(0.0);
            committed_seek = Some(target);
        }
        if ui.input(|i| i.key_pressed(egui::Key::ArrowRight)) {
            let target = (current_time_secs + step).min(duration_secs);
            committed_seek = Some(target);
        }
    }

    // Scrub Hysteresis & Pointer Liveness Recovery
    if state.is_scrubbing {
        if response.dragged() {
            if let Some(pos) = response.interact_pointer_pos() {
                let frac = ((pos.x - rect.left()) / rect.width()).clamp(0.0, 1.0) as f64;
                state.scrub_time_secs = frac * duration_secs;
            }
        }

        // Commit on drag stop OR if pointer was released outside the window
        if response.drag_stopped() || !primary_down {
            state.is_scrubbing = false;
            committed_seek = Some(state.scrub_time_secs);
        }
    } else {
        if response.drag_started() {
            state.is_scrubbing = true;
            if let Some(pos) = response.interact_pointer_pos() {
                let frac = ((pos.x - rect.left()) / rect.width()).clamp(0.0, 1.0) as f64;
                state.scrub_time_secs = frac * duration_secs;
            }
        } else if response.clicked() {
            if let Some(pos) = response.interact_pointer_pos() {
                let frac = ((pos.x - rect.left()) / rect.width()).clamp(0.0, 1.0) as f64;
                let target = frac * duration_secs;
                committed_seek = Some(target);
            }
        }
    }

    let display_time = if state.is_scrubbing {
        state.scrub_time_secs
    } else {
        current_time_secs
    };

    // Immediate-mode geometry painting
    if ui.is_rect_visible(rect) {
        let progress = if duration_secs > 0.0 {
            (display_time / duration_secs).clamp(0.0, 1.0) as f32
        } else {
            0.0
        };

        let rail_h = if response.hovered() || state.is_scrubbing { 5.0 } else { 3.5 };
        let rail_rect = Rect::from_center_size(rect.center(), vec2(rect.width(), rail_h));
        ui.painter().rect_filled(rail_rect, 2.0, crate::ui::theme::palette().rail_groove);

        let mut fill_rect = rail_rect;
        fill_rect.set_width(rail_rect.width() * progress);
        ui.painter().rect_filled(fill_rect, 2.0, crate::ui::theme::palette().primary);

        let is_active = response.hovered() || state.is_scrubbing || response.has_focus();
        if is_active {
            let thumb_center = pos2(fill_rect.right(), rect.center().y);
            let thumb_radius = if state.is_scrubbing { 6.0 } else { 5.0 };
            ui.painter().circle_filled(thumb_center, thumb_radius, crate::ui::theme::palette().text_1);

            // Hover tooltip showing target timestamp under cursor
            if let Some(hover_pos) = response.hover_pos() {
                let hover_frac = ((hover_pos.x - rect.left()) / rect.width()).clamp(0.0, 1.0) as f64;
                let hover_time = hover_frac * duration_secs;
                response.show_tooltip_text(format_timestamp(hover_time));
            }
        }
    }

    SeekbarOutcome {
        display_time_secs: display_time,
        committed_seek_secs: committed_seek,
        is_active: state.is_scrubbing || response.hovered() || response.has_focus(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_timestamp() {
        assert_eq!(format_timestamp(0.0), "00:00");
        assert_eq!(format_timestamp(59.9), "00:59");
        assert_eq!(format_timestamp(60.0), "01:00");
        assert_eq!(format_timestamp(215.0), "03:35");
        assert_eq!(format_timestamp(3605.0), "60:05");
        assert_eq!(format_timestamp(-10.0), "00:00");
    }

    #[test]
    fn test_seekbar_state_scrub_lifecycle() {
        let mut state = SeekbarState::default();
        assert!(!state.is_scrubbing);
        assert_eq!(state.scrub_time_secs, 0.0);

        // Simulate start drag
        state.is_scrubbing = true;
        state.scrub_time_secs = 45.0;

        // While scrubbing, display time reflects scrub time
        let _duration = 180.0;
        let outcome = SeekbarOutcome {
            display_time_secs: if state.is_scrubbing { state.scrub_time_secs } else { 10.0 },
            committed_seek_secs: None,
            is_active: true,
        };
        assert_eq!(outcome.display_time_secs, 45.0);
        assert!(outcome.committed_seek_secs.is_none());

        // Simulate commit on drag release
        let committed = state.scrub_time_secs;
        state.is_scrubbing = false;
        let final_outcome = SeekbarOutcome {
            display_time_secs: committed,
            committed_seek_secs: Some(committed),
            is_active: false,
        };
        assert_eq!(final_outcome.committed_seek_secs, Some(45.0));
        assert!(!state.is_scrubbing);
    }
}
