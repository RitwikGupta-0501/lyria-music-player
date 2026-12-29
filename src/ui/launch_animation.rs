use std::time::{Duration, Instant};

use egui::{
    pos2, vec2, Align2, Color32, Context, CornerRadius, FontId, Order, Painter, Pos2, Rect, Stroke,
    TextureHandle,
};

use crate::ui::theme::{self, ThemePalette};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum LaunchAnimationPreset {
    None,
    #[default]
    Pulse,
    Waveform,
    Slide,
}

impl LaunchAnimationPreset {
    pub const ALL: [LaunchAnimationPreset; 4] = [
        Self::None,
        Self::Pulse,
        Self::Waveform,
        Self::Slide,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Pulse => "pulse",
            Self::Waveform => "waveform",
            Self::Slide => "slide",
        }
    }

    pub fn from_key(key: &str) -> Self {
        match key.trim() {
            "none" => Self::None,
            "waveform" => Self::Waveform,
            "slide" => Self::Slide,
            _ => Self::Pulse,
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::None => "None",
            Self::Pulse => "Pulse",
            Self::Waveform => "Waveform",
            Self::Slide => "Slide",
        }
    }
}

pub struct LaunchAnimationState {
    pub preset: LaunchAnimationPreset,
    pub started_at: Instant,
    pub min_duration: Duration,
    pub max_duration: Duration,
    pub fade_out_duration: Duration,
    fade_out_started_at: Option<Instant>,
    pub finished: bool,
}

impl LaunchAnimationState {
    pub fn new(preset: LaunchAnimationPreset) -> Self {
        let finished = preset == LaunchAnimationPreset::None;
        Self {
            preset,
            started_at: Instant::now(),
            min_duration: Duration::from_millis(450),
            max_duration: Duration::from_millis(1400),
            fade_out_duration: Duration::from_millis(220),
            fade_out_started_at: None,
            finished,
        }
    }

    pub fn preview(preset: LaunchAnimationPreset) -> Self {
        let effective = if preset == LaunchAnimationPreset::None {
            LaunchAnimationPreset::Pulse
        } else {
            preset
        };
        Self {
            preset: effective,
            started_at: Instant::now(),
            min_duration: Duration::from_millis(900),
            max_duration: Duration::from_millis(1100),
            fade_out_duration: Duration::from_millis(220),
            fade_out_started_at: None,
            finished: false,
        }
    }

    pub fn skip_at(&mut self, now: Instant) {
        if self.finished {
            return;
        }
        if self.fade_out_started_at.is_some() {
            self.finished = true;
        } else {
            self.fade_out_started_at = Some(now);
        }
    }

    /// Advances animation state using `now`. Returns the overlay opacity in `0.0..=1.0`.
    pub fn tick_at(&mut self, now: Instant, app_ready: bool) -> f32 {
        if self.finished || self.preset == LaunchAnimationPreset::None {
            self.finished = true;
            return 0.0;
        }

        let elapsed = now.saturating_duration_since(self.started_at);

        if self.fade_out_started_at.is_none()
            && ((elapsed >= self.min_duration && app_ready) || elapsed >= self.max_duration)
        {
            self.fade_out_started_at = Some(now);
        }

        if let Some(fade_start) = self.fade_out_started_at {
            let fade_elapsed = now.saturating_duration_since(fade_start);
            let t = (fade_elapsed.as_secs_f32() / self.fade_out_duration.as_secs_f32().max(0.001))
                .clamp(0.0, 1.0);
            if t >= 1.0 {
                self.finished = true;
                return 0.0;
            }
            // Cubic ease-out fade
            let inv = 1.0 - t;
            inv * inv * inv
        } else {
            1.0
        }
    }

    pub fn render(
        &mut self,
        ctx: &Context,
        icon: Option<&TextureHandle>,
        app_ready: bool,
    ) {
        if self.finished {
            return;
        }

        let skip_requested = ctx.input(|i| {
            i.pointer.any_pressed()
                || i.events.iter().any(|e| matches!(e, egui::Event::Key { pressed: true, .. }))
        });
        let now = Instant::now();
        if skip_requested {
            self.skip_at(now);
        }

        let alpha = self.tick_at(now, app_ready);
        if self.finished || alpha <= 0.001 {
            return;
        }

        let elapsed_secs = now.saturating_duration_since(self.started_at).as_secs_f32();
        let palette = theme::palette();
        let screen_rect = ctx.viewport_rect();

        egui::Area::new(egui::Id::unique("lyria_launch_animation_overlay"))
            .order(Order::Foreground)
            .fixed_pos(screen_rect.min)
            .interactable(true)
            .show(ctx, |ui| {
                let (rect, _) = ui.allocate_exact_size(screen_rect.size(), egui::Sense::click());
                let painter = ui.painter_at(rect);

                painter.rect_filled(rect, CornerRadius::ZERO, with_alpha(palette.bg_app, alpha));

                let center = rect.center();
                match self.preset {
                    LaunchAnimationPreset::None => {}
                    LaunchAnimationPreset::Pulse => {
                        paint_pulse_full(&painter, center, icon, elapsed_secs, alpha, palette);
                    }
                    LaunchAnimationPreset::Waveform => {
                        paint_waveform_full(&painter, center, elapsed_secs, alpha, palette);
                    }
                    LaunchAnimationPreset::Slide => {
                        paint_slide_full(&painter, center, icon, elapsed_secs, alpha, palette);
                    }
                }
            });

        if ctx.input(|i| i.focused) {
            ctx.request_repaint();
        }
    }
}

fn with_alpha(color: Color32, factor: f32) -> Color32 {
    let a = ((color.a() as f32) * factor.clamp(0.0, 1.0)).round() as u8;
    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), a)
}

fn ease_out_cubic(t: f32) -> f32 {
    let c = t.clamp(0.0, 1.0);
    let inv = 1.0 - c;
    1.0 - inv * inv * inv
}

fn paint_icon(painter: &Painter, center: Pos2, size: f32, icon: Option<&TextureHandle>, alpha: f32, palette: &ThemePalette) {
    let icon_rect = Rect::from_center_size(center, vec2(size, size));
    if let Some(tex) = icon {
        painter.image(
            tex.id(),
            icon_rect,
            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
            with_alpha(Color32::WHITE, alpha),
        );
    } else {
        painter.circle_filled(center, size * 0.45, with_alpha(palette.primary, alpha));
        painter.text(
            center,
            Align2::CENTER_CENTER,
            "L",
            FontId::proportional(size * 0.5),
            with_alpha(palette.accent_on_primary, alpha),
        );
    }
}

fn paint_pulse_full(
    painter: &Painter,
    center: Pos2,
    icon: Option<&TextureHandle>,
    t: f32,
    alpha: f32,
    palette: &ThemePalette,
) {
    let intro = ease_out_cubic(t / 0.45);
    let ring1_p = ((t * 1.15) % 1.0).clamp(0.0, 1.0);
    let ring2_p = (((t * 1.15) + 0.5) % 1.0).clamp(0.0, 1.0);

    for rp in [ring1_p, ring2_p] {
        let radius = 34.0 + rp * 54.0;
        let ring_alpha = (1.0 - rp) * 0.42 * alpha;
        painter.circle_stroke(
            center - vec2(0.0, 14.0),
            radius,
            Stroke::new(1.5, with_alpha(palette.primary, ring_alpha)),
        );
    }

    let icon_size = 56.0 * (0.90 + 0.10 * intro);
    paint_icon(painter, center - vec2(0.0, 14.0), icon_size, icon, alpha * intro, palette);

    let text_alpha = ease_out_cubic((t - 0.10) / 0.35) * alpha;
    painter.text(
        center + vec2(0.0, 44.0),
        Align2::CENTER_CENTER,
        "Lyria",
        FontId::proportional(20.0),
        with_alpha(palette.text_1, text_alpha),
    );
}

fn paint_waveform_full(
    painter: &Painter,
    center: Pos2,
    t: f32,
    alpha: f32,
    palette: &ThemePalette,
) {
    let bar_count = 7;
    let bar_w = 5.5_f32;
    let gap = 7.0_f32;
    let total_w = bar_count as f32 * bar_w + (bar_count - 1) as f32 * gap;
    let start_x = center.x - total_w * 0.5;
    let cy = center.y - 12.0;

    let env = ease_out_cubic(t / 0.30);
    let weights = [0.42_f32, 0.72, 0.96, 1.0, 0.88, 0.65, 0.40];

    for (i, weight) in weights.iter().enumerate() {
        let phase = t * 5.8 + i as f32 * 0.62;
        let h = (14.0 + (phase.sin() * 0.5 + 0.5) * 44.0 * weight) * env;
        let x = start_x + i as f32 * (bar_w + gap);
        let rect = Rect::from_min_size(pos2(x, cy - h * 0.5), vec2(bar_w, h.max(4.0)));
        let color = if i == 3 { palette.primary_glow } else { palette.primary };
        painter.rect_filled(rect, CornerRadius::same(3), with_alpha(color, alpha * (0.75 + 0.25 * weight)));
    }

    let text_alpha = ease_out_cubic((t - 0.12) / 0.32) * alpha;
    painter.text(
        center + vec2(0.0, 42.0),
        Align2::CENTER_CENTER,
        "Lyria",
        FontId::proportional(20.0),
        with_alpha(palette.text_1, text_alpha),
    );
}

fn paint_slide_full(
    painter: &Painter,
    center: Pos2,
    icon: Option<&TextureHandle>,
    t: f32,
    alpha: f32,
    palette: &ThemePalette,
) {
    let p = ease_out_cubic(t / 0.42);
    let y_off = (1.0 - p) * 14.0;

    paint_icon(painter, center - vec2(0.0, 18.0 - y_off), 52.0, icon, alpha * p, palette);

    let line_half = 72.0 * p;
    let line_y = center.y + 22.0;
    painter.line_segment(
        [pos2(center.x - line_half, line_y), pos2(center.x + line_half, line_y)],
        Stroke::new(2.0, with_alpha(palette.primary, alpha * p)),
    );

    let text_alpha = ease_out_cubic((t - 0.12) / 0.30) * alpha;
    painter.text(
        center + vec2(0.0, 44.0 + y_off * 0.6),
        Align2::CENTER_CENTER,
        "Lyria",
        FontId::proportional(20.0),
        with_alpha(palette.text_1, text_alpha),
    );
}

/// Renders a compact animated preview suitable for Settings and Onboarding cards.
pub fn paint_mini_preview(
    painter: &Painter,
    rect: Rect,
    preset: LaunchAnimationPreset,
    t: f32,
    palette: &ThemePalette,
) {
    painter.rect_filled(rect, CornerRadius::same(6), palette.bg_app);
    painter.rect_stroke(
        rect,
        CornerRadius::same(6),
        Stroke::new(1.0, palette.border_subtle),
        egui::StrokeKind::Inside,
    );

    let c = rect.center();
    match preset {
        LaunchAnimationPreset::None => {
            painter.circle_filled(c, 7.0, palette.border_strong);
        }
        LaunchAnimationPreset::Pulse => {
            let rp = (t * 0.85) % 1.0;
            painter.circle_stroke(
                c,
                8.0 + rp * 14.0,
                Stroke::new(1.2, with_alpha(palette.primary, (1.0 - rp) * 0.8)),
            );
            painter.circle_filled(c, 7.0, palette.primary);
        }
        LaunchAnimationPreset::Waveform => {
            let bars = 5;
            let bw = 3.0;
            let gap = 3.5;
            let total_w = bars as f32 * bw + (bars - 1) as f32 * gap;
            let sx = c.x - total_w * 0.5;
            for i in 0..bars {
                let phase = t * 5.0 + i as f32 * 0.7;
                let h = 6.0 + (phase.sin() * 0.5 + 0.5) * 18.0;
                let r = Rect::from_min_size(pos2(sx + i as f32 * (bw + gap), c.y - h * 0.5), vec2(bw, h));
                painter.rect_filled(r, CornerRadius::same(2), palette.primary);
            }
        }
        LaunchAnimationPreset::Slide => {
            let p = ease_out_cubic((t * 0.85) % 1.0);
            let hw = 18.0 * p;
            painter.line_segment(
                [pos2(c.x - hw, c.y + 7.0), pos2(c.x + hw, c.y + 7.0)],
                Stroke::new(1.8, palette.primary),
            );
            painter.circle_filled(pos2(c.x, c.y - 3.0 - (1.0 - p) * 5.0), 5.0, palette.text_1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_preset_from_key_round_trip_and_fallback() {
        for preset in LaunchAnimationPreset::ALL {
            assert_eq!(LaunchAnimationPreset::from_key(preset.key()), preset);
        }
        assert_eq!(LaunchAnimationPreset::from_key("unknown"), LaunchAnimationPreset::Pulse);
        assert_eq!(LaunchAnimationPreset::from_key(""), LaunchAnimationPreset::Pulse);
    }

    #[test]
    fn test_none_preset_finishes_immediately() {
        let mut anim = LaunchAnimationState::new(LaunchAnimationPreset::None);
        assert!(anim.finished);
        assert_eq!(anim.tick_at(Instant::now(), true), 0.0);
    }

    #[test]
    fn test_smart_dismissal_respects_min_and_max_durations() {
        let start = Instant::now();
        let mut anim = LaunchAnimationState::new(LaunchAnimationPreset::Pulse);
        anim.started_at = start;

        // Before min_duration, stays opaque even if app is ready
        assert_eq!(anim.tick_at(start + Duration::from_millis(100), true), 1.0);
        assert!(!anim.finished);

        // After min_duration with app_ready == false, stays opaque
        assert_eq!(anim.tick_at(start + Duration::from_millis(600), false), 1.0);
        assert!(!anim.finished);

        // After max_duration even with app_ready == false, begins fade-out
        let _ = anim.tick_at(start + Duration::from_millis(1450), false);
        assert!(anim.fade_out_started_at.is_some());

        // Completes after fade_out_duration
        let _ = anim.tick_at(start + Duration::from_millis(1700), false);
        assert!(anim.finished);
    }

    #[test]
    fn test_skip_triggers_fade_out_then_finish() {
        let start = Instant::now();
        let mut anim = LaunchAnimationState::new(LaunchAnimationPreset::Waveform);
        anim.started_at = start;

        anim.skip_at(start + Duration::from_millis(50));
        assert!(anim.fade_out_started_at.is_some());
        assert!(!anim.finished);

        // Second skip finishes instantly
        anim.skip_at(start + Duration::from_millis(60));
        assert!(anim.finished);
    }
}
