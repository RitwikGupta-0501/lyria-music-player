use std::time::{Duration, Instant};

use egui::{vec2, Align2, Color32, CornerRadius, FontId, Id, Order, Pos2, Rect, Sense, Stroke};

const ENTER_DURATION_SECS: f32 = 0.40;
const EXIT_DURATION_SECS: f32 = 0.22;
const REFLOW_TAU_SECS: f32 = 0.085;
const FLY_ENTER_OFFSET_Y: f32 = 20.0;
const FLY_EXIT_OFFSET_Y: f32 = 12.0;
const STACK_GAP_Y: f32 = 8.0;
const RIGHT_MARGIN: f32 = 24.0;
const BOTTOM_MARGIN: f32 = 120.0;
const MAX_TOAST_WIDTH: f32 = 400.0;
const MIN_TOAST_WIDTH: f32 = 250.0;
const MAX_TOAST_CHARS: usize = 140;

pub const DEFAULT_MAX_VISIBLE_TOASTS: usize = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    Info,
    Success,
    Warning,
    Error,
}

impl ToastKind {
    pub fn default_duration(self) -> Duration {
        match self {
            ToastKind::Info | ToastKind::Success => Duration::from_millis(2800),
            ToastKind::Warning => Duration::from_millis(3500),
            ToastKind::Error => Duration::from_millis(4500),
        }
    }

    fn icon(self) -> &'static str {
        match self {
            ToastKind::Info => egui_phosphor::fill::INFO,
            ToastKind::Success => egui_phosphor::fill::CHECK_CIRCLE,
            ToastKind::Warning => egui_phosphor::fill::WARNING,
            ToastKind::Error => egui_phosphor::fill::WARNING_CIRCLE,
        }
    }

    fn tint(self) -> Color32 {
        let palette = crate::ui::theme::palette();
        match self {
            ToastKind::Info => palette.primary,
            ToastKind::Success => Color32::from_rgb(0x10, 0xB9, 0x81), // emerald-500
            ToastKind::Warning => Color32::from_rgb(0xF5, 0x9E, 0x0B), // amber-500
            ToastKind::Error => palette.error,
        }
    }
}

/// Controls visibility of the hairline bottom countdown bar on toasts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[allow(dead_code)]
pub enum ToastProgressBarMode {
    #[default]
    Always,
    OnHoverOrError,
    Hidden,
}

/// Optional inline action button rendered on a toast.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ToastAction {
    Copy,
    UndoClearQueue,
}

impl ToastAction {
    pub fn label(&self) -> &'static str {
        match self {
            ToastAction::Copy => "Copy",
            ToastAction::UndoClearQueue => "Undo",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TriggeredToastAction {
    Copy(String),
    UndoClearQueue,
}

#[derive(Debug, Clone)]
pub struct ToastItem {
    pub id: u64,
    pub message: String,
    pub kind: ToastKind,
    pub duration: Duration,
    pub count: usize,
    pub action: Option<ToastAction>,
    pub created_at: Instant,
    pub display_since: Instant,
    pub paused_remaining: Option<Duration>,
    pub dismissed_at: Option<Instant>,
    current_y: Option<f32>,
    last_frame_at: Option<Instant>,
}

impl ToastItem {
    /// Returns remaining visible duration (respecting hover pause).
    pub fn remaining(&self, now: Instant) -> Duration {
        if let Some(rem) = self.paused_remaining {
            return rem;
        }
        self.duration
            .saturating_sub(now.saturating_duration_since(self.display_since))
    }

    pub fn set_hovered(&mut self, hovered: bool, now: Instant) {
        if self.dismissed_at.is_some() {
            return;
        }
        if hovered {
            if self.paused_remaining.is_none() {
                self.paused_remaining = Some(self.remaining(now));
            }
        } else if let Some(rem) = self.paused_remaining.take() {
            let elapsed = self.duration.saturating_sub(rem);
            self.display_since = now.checked_sub(elapsed).unwrap_or(now);
        }
    }
}

/// Centralized notification queue with configurable stack limit, configurable
/// countdown bar mode, deduplication counter badges, hover-to-pause, inline
/// `Copy`/`Undo` actions, text sanitization, and smooth enter/exit/reflow state.
#[derive(Debug)]
pub struct ToastManager {
    next_id: u64,
    max_visible: usize,
    progress_bar_mode: ToastProgressBarMode,
    items: Vec<ToastItem>,
}

impl Default for ToastManager {
    fn default() -> Self {
        Self::new(DEFAULT_MAX_VISIBLE_TOASTS)
    }
}

#[allow(dead_code)]
impl ToastManager {
    pub fn new(max_visible: usize) -> Self {
        Self {
            next_id: 1,
            max_visible: max_visible.max(1),
            progress_bar_mode: ToastProgressBarMode::default(),
            items: Vec::new(),
        }
    }

    pub fn max_visible(&self) -> usize {
        self.max_visible
    }

    pub fn set_max_visible(&mut self, max_visible: usize) {
        self.max_visible = max_visible.max(1);
        self.enforce_limit(Instant::now());
    }

    pub fn progress_bar_mode(&self) -> ToastProgressBarMode {
        self.progress_bar_mode
    }

    pub fn set_progress_bar_mode(&mut self, mode: ToastProgressBarMode) {
        self.progress_bar_mode = mode;
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn items(&self) -> &[ToastItem] {
        &self.items
    }

    pub fn sanitize_text(raw: &str, max_chars: usize) -> String {
        let cleaned: String = raw
            .chars()
            .map(|c| if c.is_control() { ' ' } else { c })
            .collect();
        let collapsed = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
        let char_count = collapsed.chars().count();
        if char_count <= max_chars {
            collapsed
        } else if max_chars <= 3 {
            collapsed.chars().take(max_chars).collect()
        } else {
            let prefix: String = collapsed.chars().take(max_chars - 3).collect();
            format!("{prefix}...")
        }
    }

    pub fn show(&mut self, kind: ToastKind, message: impl Into<String>) {
        self.show_with_action(kind, message, None);
    }

    pub fn show_with_action(
        &mut self,
        kind: ToastKind,
        message: impl Into<String>,
        action: Option<ToastAction>,
    ) {
        // Error toasts always include a Copy button unless an explicit action was provided.
        let resolved_action = action.or(if kind == ToastKind::Error {
            Some(ToastAction::Copy)
        } else {
            None
        });
        self.show_internal(kind, message.into(), kind.default_duration(), resolved_action);
    }

    pub fn show_internal(
        &mut self,
        kind: ToastKind,
        message: String,
        duration: Duration,
        action: Option<ToastAction>,
    ) {
        let sanitized = Self::sanitize_text(&message, MAX_TOAST_CHARS);
        if sanitized.is_empty() {
            return;
        }
        let now = Instant::now();

        // Deduplicate against any active (non-dismissed) identical toast.
        if let Some(existing) = self
            .items
            .iter_mut()
            .find(|t| t.dismissed_at.is_none() && t.kind == kind && t.message == sanitized)
        {
            existing.count = existing.count.saturating_add(1);
            existing.display_since = now;
            existing.paused_remaining = None;
            existing.duration = duration;
            if action.is_some() {
                existing.action = action;
            }
            return;
        }

        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        // Newest toast lives at index 0 (rendered at the bottom of the stack).
        self.items.insert(
            0,
            ToastItem {
                id,
                message: sanitized,
                kind,
                duration,
                count: 1,
                action,
                created_at: now,
                display_since: now,
                paused_remaining: None,
                dismissed_at: None,
                current_y: None,
                last_frame_at: None,
            },
        );
        self.enforce_limit(now);
    }

    pub fn info(&mut self, message: impl Into<String>) {
        self.show(ToastKind::Info, message);
    }

    pub fn success(&mut self, message: impl Into<String>) {
        self.show(ToastKind::Success, message);
    }

    pub fn warning(&mut self, message: impl Into<String>) {
        self.show(ToastKind::Warning, message);
    }

    pub fn error(&mut self, message: impl Into<String>) {
        self.show(ToastKind::Error, message);
    }

    pub fn dismiss(&mut self, id: u64) {
        let now = Instant::now();
        if let Some(item) = self.items.iter_mut().find(|t| t.id == id) {
            item.paused_remaining = None;
            item.dismissed_at.get_or_insert(now);
        }
    }

    pub fn prune(&mut self, now: Instant) {
        for item in &mut self.items {
            if item.dismissed_at.is_none()
                && item.paused_remaining.is_none()
                && now.saturating_duration_since(item.display_since) >= item.duration
            {
                item.dismissed_at = Some(now);
            }
        }
        self.items.retain(|item| match item.dismissed_at {
            Some(d) => now.saturating_duration_since(d).as_secs_f32() < EXIT_DURATION_SECS,
            None => true,
        });
    }

    fn enforce_limit(&mut self, now: Instant) {
        let mut active_seen = 0usize;
        for item in &mut self.items {
            if item.dismissed_at.is_none() {
                active_seen += 1;
                if active_seen > self.max_visible {
                    item.paused_remaining = None;
                    item.dismissed_at = Some(now);
                }
            }
        }
    }
}

/// Quintic ease-out curve matching Svelte's `quintOut` easing.
#[inline]
pub fn quint_out(t: f32) -> f32 {
    let clamped = t.clamp(0.0, 1.0);
    1.0 - (1.0 - clamped).powi(5)
}

pub struct ToastContainer;

impl ToastContainer {
    pub fn render(ctx: &egui::Context, manager: &mut ToastManager) -> Vec<TriggeredToastAction> {
        let mut triggered = Vec::new();
        if manager.is_empty() {
            return triggered;
        }

        let now = Instant::now();
        manager.prune(now);
        if manager.is_empty() {
            return triggered;
        }

        let progress_mode = manager.progress_bar_mode;
        let screen_rect = ctx.viewport_rect();
        let palette = crate::ui::theme::palette();
        let is_light = palette.base.r() > 180;
        let pad_x = 14.0_f32;
        let pad_y = 12.0_f32;
        let icon_w = 20.0_f32;
        let dismiss_w = 22.0_f32;
        let inner_gap = 8.0_f32;
        let max_text_base = (MAX_TOAST_WIDTH - pad_x * 2.0 - icon_w - dismiss_w - inner_gap * 2.0)
            .max(120.0);

        let mut stack_bottom_y = screen_rect.max.y - BOTTOM_MARGIN;
        let mut needs_anim_repaint = false;
        let mut next_wake = Duration::from_secs(60);
        let mut dismiss_id: Option<u64> = None;

        for item in manager.items.iter_mut() {
            let enter_elapsed = now.saturating_duration_since(item.created_at).as_secs_f32();
            let enter_t = (enter_elapsed / ENTER_DURATION_SECS).clamp(0.0, 1.0);
            let enter_eased = quint_out(enter_t);
            if enter_t < 1.0 {
                needs_anim_repaint = true;
            }

            let is_paused = item.paused_remaining.is_some();
            let remaining = item.remaining(now);
            let progress = if item.duration.as_secs_f32() > 0.0 {
                (remaining.as_secs_f32() / item.duration.as_secs_f32()).clamp(0.0, 1.0)
            } else {
                0.0
            };

            let (alpha, fly_offset) = if let Some(dismissed_at) = item.dismissed_at {
                let exit_elapsed = now.saturating_duration_since(dismissed_at).as_secs_f32();
                let exit_t = (exit_elapsed / EXIT_DURATION_SECS).clamp(0.0, 1.0);
                needs_anim_repaint = true;
                (1.0 - exit_t, FLY_EXIT_OFFSET_Y * exit_t)
            } else {
                if !is_paused && remaining < next_wake {
                    next_wake = remaining;
                }
                (enter_eased, FLY_ENTER_OFFSET_Y * (1.0 - enter_eased))
            };

            let count_suffix = if item.count > 1 {
                format!("×{}", item.count)
            } else {
                String::new()
            };
            let count_badge_w = if item.count > 1 {
                ctx.fonts_mut(|f| {
                    f.layout_no_wrap(
                        count_suffix.clone(),
                        FontId::proportional(11.0),
                        palette.text_1,
                    )
                    .size()
                    .x
                }) + 12.0
            } else {
                0.0
            };

            let action_label = item.action.as_ref().map(|a| a.label());
            let action_btn_w = if let Some(lbl) = action_label {
                ctx.fonts_mut(|f| {
                    f.layout_no_wrap(lbl.to_string(), FontId::proportional(11.5), palette.text_1)
                        .size()
                        .x
                }) + 16.0
            } else {
                0.0
            };

            let extra_w = (if item.count > 1 {
                count_badge_w + 6.0
            } else {
                0.0
            }) + (if action_btn_w > 0.0 {
                action_btn_w + 6.0
            } else {
                0.0
            });
            let available_text_w = (max_text_base - extra_w).max(100.0);

            let text_galley = ctx.fonts_mut(|f| {
                f.layout(
                    item.message.clone(),
                    FontId::proportional(13.0),
                    palette.text_1.gamma_multiply(alpha),
                    available_text_w,
                )
            });

            let content_w = text_galley.size().x + icon_w + dismiss_w + inner_gap * 2.0 + extra_w;
            let toast_w = (content_w + pad_x * 2.0).clamp(MIN_TOAST_WIDTH, MAX_TOAST_WIDTH);
            let toast_h = (text_galley.size().y + pad_y * 2.0).max(46.0);

            let target_y = stack_bottom_y - toast_h;
            stack_bottom_y = target_y - STACK_GAP_Y;

            let current_y = match (item.current_y, item.last_frame_at) {
                (Some(prev_y), Some(prev_at)) => {
                    let dt = now.saturating_duration_since(prev_at).as_secs_f32().min(0.1);
                    let factor = 1.0 - (-dt / REFLOW_TAU_SECS).exp();
                    let next_y = prev_y + (target_y - prev_y) * factor;
                    if (next_y - target_y).abs() > 0.35 {
                        needs_anim_repaint = true;
                        next_y
                    } else {
                        target_y
                    }
                }
                _ => target_y,
            };
            item.current_y = Some(current_y);
            item.last_frame_at = Some(now);

            let pos = Pos2::new(screen_rect.max.x - RIGHT_MARGIN - toast_w, current_y + fly_offset);
            let toast_id = Id::unique(format!("global_toast_item_{}", item.id));
            let item_id = item.id;
            let kind = item.kind;
            let count = item.count;
            let action = item.action.clone();
            let message_for_copy = item.message.clone();
            let mut hovered_this_frame = false;

            egui::Area::new(toast_id)
                .order(Order::Tooltip)
                .fixed_pos(pos)
                .pivot(Align2::LEFT_TOP)
                .show(ctx, |ui| {
                    let (rect, card_resp) =
                        ui.allocate_exact_size(vec2(toast_w, toast_h), Sense::hover());
                    if !ui.is_rect_visible(rect) {
                        return;
                    }
                    hovered_this_frame = card_resp.hovered()
                        || ui.rect_contains_pointer(rect);
                    let painter = ui.painter();

                    // Soft elevation shadow
                    let shadow_alpha = if is_light { 34.0 } else { 115.0 };
                    painter.rect_filled(
                        rect.translate(vec2(0.0, 6.0)),
                        CornerRadius::same(12),
                        Color32::from_rgba_unmultiplied(0, 0, 0, (shadow_alpha * alpha) as u8),
                    );

                    // Translucent frosted card matching Tauri's ToastContainer
                    let base_bg = palette.overlay;
                    let bg_alpha = if is_light { 244.0 } else { 224.0 };
                    let bg_color = Color32::from_rgba_unmultiplied(
                        base_bg.r(),
                        base_bg.g(),
                        base_bg.b(),
                        (bg_alpha * alpha) as u8,
                    );
                    let border_color = if is_light {
                        palette.border_subtle.gamma_multiply(alpha)
                    } else {
                        Color32::from_rgba_unmultiplied(255, 255, 255, (24.0 * alpha) as u8)
                    };

                    painter.rect(
                        rect,
                        CornerRadius::same(12),
                        bg_color,
                        Stroke::new(1.0_f32, border_color),
                        egui::StrokeKind::Inside,
                    );

                    // Hairline bottom progress bar (configurable)
                    let show_progress = item.dismissed_at.is_none()
                        && match progress_mode {
                            ToastProgressBarMode::Always => true,
                            ToastProgressBarMode::OnHoverOrError => {
                                hovered_this_frame || kind == ToastKind::Error
                            }
                            ToastProgressBarMode::Hidden => false,
                        };
                    if show_progress {
                        if !hovered_this_frame {
                            needs_anim_repaint = true;
                        }
                        let bar_inset = 10.0_f32;
                        let bar_max_w = (rect.width() - bar_inset * 2.0).max(0.0);
                        let bar_rect = Rect::from_min_size(
                            Pos2::new(rect.min.x + bar_inset, rect.max.y - 3.5),
                            vec2(bar_max_w * progress, 2.0),
                        );
                        painter.rect_filled(
                            bar_rect,
                            CornerRadius::same(1),
                            kind.tint().gamma_multiply(0.42 * alpha),
                        );
                    }

                    // Leading filled Phosphor icon
                    let icon_center = Pos2::new(rect.min.x + pad_x + icon_w * 0.5, rect.center().y);
                    painter.text(
                        icon_center,
                        Align2::CENTER_CENTER,
                        kind.icon(),
                        FontId::proportional(19.0),
                        kind.tint().gamma_multiply(alpha),
                    );

                    // Wrapping message text
                    let text_x = rect.min.x + pad_x + icon_w + inner_gap;
                    let text_y = rect.center().y - text_galley.size().y * 0.5;
                    painter.galley(Pos2::new(text_x, text_y), text_galley, Color32::TRANSPARENT);

                    // Trailing dismiss button
                    let dismiss_rect = Rect::from_center_size(
                        Pos2::new(rect.max.x - pad_x - dismiss_w * 0.5, rect.center().y),
                        vec2(dismiss_w, dismiss_w),
                    );
                    let dismiss_resp =
                        ui.interact(dismiss_rect, toast_id.with("dismiss"), Sense::click());
                    if dismiss_resp.hovered() {
                        hovered_this_frame = true;
                        let hover_bg = if is_light {
                            Color32::from_rgba_unmultiplied(0, 0, 0, (18.0 * alpha) as u8)
                        } else {
                            Color32::from_rgba_unmultiplied(255, 255, 255, (28.0 * alpha) as u8)
                        };
                        painter.rect_filled(dismiss_rect, CornerRadius::same(6), hover_bg);
                    }
                    let dismiss_color = if dismiss_resp.hovered() {
                        palette.text_1.gamma_multiply(alpha)
                    } else {
                        palette.text_2.gamma_multiply(alpha)
                    };
                    painter.text(
                        dismiss_rect.center(),
                        Align2::CENTER_CENTER,
                        egui_phosphor::bold::X,
                        FontId::proportional(13.0),
                        dismiss_color,
                    );
                    if dismiss_resp.clicked() {
                        dismiss_id = Some(item_id);
                    }

                    let mut right_cursor = dismiss_rect.min.x;

                    // Optional deduplication count badge (e.g. ×3)
                    if count > 1 {
                        let badge_rect = Rect::from_center_size(
                            Pos2::new(right_cursor - 6.0 - count_badge_w * 0.5, rect.center().y),
                            vec2(count_badge_w, 20.0),
                        );
                        painter.rect_filled(
                            badge_rect,
                            CornerRadius::same(10),
                            kind.tint().gamma_multiply(0.18 * alpha),
                        );
                        painter.text(
                            badge_rect.center(),
                            Align2::CENTER_CENTER,
                            &count_suffix,
                            FontId::proportional(11.0),
                            kind.tint().gamma_multiply(alpha),
                        );
                        right_cursor = badge_rect.min.x;
                    }

                    // Optional inline action pill (Copy / Undo)
                    if let Some(act) = action {
                        let btn_rect = Rect::from_center_size(
                            Pos2::new(right_cursor - 6.0 - action_btn_w * 0.5, rect.center().y),
                            vec2(action_btn_w, 22.0),
                        );
                        let btn_resp =
                            ui.interact(btn_rect, toast_id.with("action"), Sense::click());
                        if btn_resp.hovered() {
                            hovered_this_frame = true;
                        }
                        let btn_bg = if btn_resp.hovered() {
                            kind.tint().gamma_multiply(0.30 * alpha)
                        } else {
                            kind.tint().gamma_multiply(0.16 * alpha)
                        };
                        painter.rect_filled(btn_rect, CornerRadius::same(6), btn_bg);
                        painter.text(
                            btn_rect.center(),
                            Align2::CENTER_CENTER,
                            act.label(),
                            FontId::proportional(11.5),
                            kind.tint().gamma_multiply(alpha),
                        );
                        if btn_resp.clicked() {
                            match act {
                                ToastAction::Copy => {
                                    triggered.push(TriggeredToastAction::Copy(message_for_copy));
                                }
                                ToastAction::UndoClearQueue => {
                                    triggered.push(TriggeredToastAction::UndoClearQueue);
                                    dismiss_id = Some(item_id);
                                }
                            }
                        }
                    }
                });

            item.set_hovered(hovered_this_frame, now);
        }

        if let Some(id) = dismiss_id {
            manager.dismiss(id);
            ctx.request_repaint();
        } else if needs_anim_repaint {
            ctx.request_repaint();
        } else {
            ctx.request_repaint_after(next_wake.max(Duration::from_millis(16)));
        }

        triggered
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_quint_out_bounds_and_monotonic() {
        assert!((quint_out(0.0) - 0.0).abs() < 1e-6);
        assert!((quint_out(1.0) - 1.0).abs() < 1e-6);
        assert!(quint_out(0.2) < quint_out(0.5));
        assert!(quint_out(0.5) < quint_out(0.9));
        assert!(quint_out(0.5) > 0.9);
    }

    #[test]
    fn test_sanitize_text_collapses_and_truncates() {
        assert_eq!(
            ToastManager::sanitize_text("  line1\n\tline2\r\n  line3  ", 120),
            "line1 line2 line3"
        );
        let raw = "a😀b😀c😀d😀e😀f😀g😀h😀i😀j😀k😀l";
        let truncated = ToastManager::sanitize_text(raw, 20);
        assert!(truncated.ends_with("..."));
        assert!(truncated.chars().count() <= 20);
        assert_eq!(ToastManager::sanitize_text("abcdef", 3), "abc");
    }

    #[test]
    fn test_deduplication_increments_count_and_refreshes() {
        let mut mgr = ToastManager::new(5);
        mgr.error("Stream failed");
        mgr.error("Stream failed");
        mgr.error("Stream failed");
        assert_eq!(mgr.len(), 1);
        assert_eq!(mgr.items()[0].count, 3);
        assert_eq!(mgr.items()[0].kind, ToastKind::Error);
        assert_eq!(mgr.items()[0].action, Some(ToastAction::Copy));

        // Different kind is tracked separately
        mgr.warning("Stream failed");
        assert_eq!(mgr.len(), 2);
        assert_eq!(mgr.items()[0].kind, ToastKind::Warning);
        assert_eq!(mgr.items()[0].action, None);
    }

    #[test]
    fn test_hover_pause_freezes_and_resumes_remaining_time() {
        let mut mgr = ToastManager::new(5);
        mgr.info("Readable toast");
        let start = mgr.items[0].display_since;
        let t1 = start + Duration::from_millis(1000);
        mgr.items[0].set_hovered(true, t1);
        let paused_rem = mgr.items[0].paused_remaining.expect("should pause");
        assert!(paused_rem <= Duration::from_millis(1800));

        // While hovered, pruning far in the future must NOT dismiss the toast.
        let t_later = start + Duration::from_secs(10);
        mgr.prune(t_later);
        assert_eq!(mgr.len(), 1);
        assert!(mgr.items[0].dismissed_at.is_none());

        // Unhovering resumes from the frozen remaining time.
        mgr.items[0].set_hovered(false, t_later);
        assert!(mgr.items[0].paused_remaining.is_none());
        let resumed_rem = mgr.items[0].remaining(t_later);
        assert!((resumed_rem.as_millis() as i64 - paused_rem.as_millis() as i64).abs() < 5);
    }

    #[test]
    fn test_configurable_max_visible_and_progress_bar_mode() {
        let mut mgr = ToastManager::new(2);
        mgr.set_progress_bar_mode(ToastProgressBarMode::OnHoverOrError);
        assert_eq!(mgr.progress_bar_mode(), ToastProgressBarMode::OnHoverOrError);

        mgr.info("one");
        mgr.info("two");
        mgr.info("three");
        let active: Vec<&str> = mgr
            .items()
            .iter()
            .filter(|t| t.dismissed_at.is_none())
            .map(|t| t.message.as_str())
            .collect();
        assert_eq!(active, vec!["three", "two"]);

        mgr.set_max_visible(1);
        let active_after: Vec<&str> = mgr
            .items()
            .iter()
            .filter(|t| t.dismissed_at.is_none())
            .map(|t| t.message.as_str())
            .collect();
        assert_eq!(active_after, vec!["three"]);
    }

    #[test]
    fn test_dismiss_and_prune_lifecycle() {
        let mut mgr = ToastManager::new(5);
        mgr.success("Saved");
        let id = mgr.items()[0].id;
        mgr.dismiss(id);
        assert!(mgr.items()[0].dismissed_at.is_some());
        let later = Instant::now() + Duration::from_millis(EXIT_DURATION_SECS as u64 * 1000 + 300);
        mgr.prune(later);
        assert!(mgr.is_empty());
    }
}
