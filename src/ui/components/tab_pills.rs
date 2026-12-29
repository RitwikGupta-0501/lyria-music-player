//! Reusable tab-switcher / pill-bar widget.
//!
//! # Design reference
//! - SvelteKit `TabPills.svelte` (from git history `fc256ae`)
//! - Extensions page `render_tab_button` (truth implementation)
//!
//! ## Visual spec
//! | State    | Text                        | Background                        | Rounding |
//! |----------|-----------------------------|-----------------------------------|----------|
//! | Inactive | `TEXT_MUTED`                | transparent                       | 8px      |
//! | Hovered  | `TEXT_MUTED`                | `rgba(255,255,255, 0.04)`         | 8px      |
//! | Active   | `ACCENT_AMBER` (amber)      | `ACCENT_AMBER_TINT_10` (~10% tint)| 8px      |
//!
//! Sizes map to `Sm` (font 11.5, pad 10×5) and `Md` (font 14, pad 14×7).

use egui::{vec2, Color32, CornerRadius, FontId, Pos2, Sense, Stroke, Ui};


// ── Size variants ─────────────────────────────────────────────────────────────

/// Controls the font size and button padding of each pill.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum TabBarSize {
    /// Small variant: `font 11.5`, padding `(10, 5)`, rounding `8`.
    #[default]
    Sm,
    /// Medium variant: `font 14`, padding `(14, 7)`, rounding `8`.
    Md,
}

impl TabBarSize {
    fn font_size(self) -> f32 {
        match self {
            Self::Sm => 11.5,
            Self::Md => 14.0,
        }
    }

    fn padding(self) -> egui::Vec2 {
        match self {
            Self::Sm => vec2(10.0, 5.0),
            Self::Md => vec2(14.0, 7.0),
        }
    }

    fn corner_radius(self) -> u8 {
        8
    }
}

// ── TabBar ────────────────────────────────────────────────────────────────────

/// A horizontal row of pill-shaped tab buttons.
///
/// Each tab is identified by a `&str` id; the display label can differ
/// (useful for uppercase rendering).
///
/// Returns the **id** of the clicked tab on each frame, or `None` if no tab
/// was clicked.
///
/// # Example
/// ```ignore
/// let tabs = &[("albums", "ALBUMS"), ("playlists", "PLAYLISTS")];
/// if let Some(id) = TabBar::new(tabs, "albums").show(ui) {
///     active = id.to_string();
/// }
/// ```
pub struct TabBar<'a> {
    /// `(id, display_label)` pairs.
    tabs: &'a [(&'a str, &'a str)],
    active_id: &'a str,
    size: TabBarSize,
    /// Gap between individual pill buttons (points).
    item_gap: f32,
    /// Optional trailing count badge per tab (parallel to `tabs`).
    counts: Option<&'a [Option<usize>]>,
}

impl<'a> TabBar<'a> {
    /// Create a new `TabBar`.
    ///
    /// * `tabs`      – slice of `(id, display_label)` pairs.
    /// * `active_id` – the `id` of the currently active tab.
    pub fn new(tabs: &'a [(&'a str, &'a str)], active_id: &'a str) -> Self {
        Self {
            tabs,
            active_id,
            size: TabBarSize::default(),
            item_gap: 4.0,
            counts: None,
        }
    }

    /// Set the size variant (defaults to `Sm`).
    #[must_use]
    pub fn size(mut self, size: TabBarSize) -> Self {
        self.size = size;
        self
    }

    /// Override the gap between pills (default `4.0` points).
    #[allow(dead_code)]
    #[must_use]
    pub fn item_gap(mut self, gap: f32) -> Self {
        self.item_gap = gap;
        self
    }

    /// Attach optional trailing count badges (parallel slice to `tabs`).
    #[must_use]
    pub fn counts(mut self, counts: &'a [Option<usize>]) -> Self {
        self.counts = Some(counts);
        self
    }

    /// Render the tab bar and return the **id** of a clicked tab, if any.
    pub fn show(self, ui: &mut Ui) -> Option<&'a str> {
        let mut clicked = None;

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing = vec2(self.item_gap, 0.0);

            for (idx, (id, label)) in self.tabs.iter().enumerate() {
                let is_active = *id == self.active_id;
                let count = self.counts.and_then(|c| c.get(idx).copied().flatten());
                if render_pill(ui, label, count, is_active, self.size) {
                    clicked = Some(*id);
                }
            }
        });

        clicked
    }
}

// ── Internal pill renderer ────────────────────────────────────────────────────

/// Renders a single pill button with an optional trailing count badge. Returns `true` if clicked.
fn render_pill(
    ui: &mut Ui,
    label: &str,
    count: Option<usize>,
    is_active: bool,
    size: TabBarSize,
) -> bool {
    let p = crate::ui::theme::palette();
    let font_id = FontId::proportional(size.font_size());
    let text_color = if is_active { p.primary } else { p.text_2 };

    // Measure text first so we can size the button precisely.
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), font_id, text_color);

    let count_galley = count.map(|c| {
        ui.painter().layout_no_wrap(
            c.to_string(),
            FontId::proportional((size.font_size() - 2.0).max(10.0)),
            text_color,
        )
    });
    let badge_gap = 6.0_f32;
    let badge_pad_x = 6.0_f32;
    let badge_w = count_galley
        .as_ref()
        .map(|cg| cg.size().x + badge_pad_x * 2.0)
        .unwrap_or(0.0);

    let padding = size.padding();
    let desired = vec2(
        galley.size().x + padding.x * 2.0 + if badge_w > 0.0 { badge_gap + badge_w } else { 0.0 },
        galley.size().y + padding.y * 2.0,
    );

    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());
    if !ui.is_rect_visible(rect) {
        return resp.clicked();
    }

    let is_hovered = resp.hovered();

    // ── Animate hover opacity (M3 Fast Effects, critically damped) ───────────
    let hover_t = crate::ui::motion::spring_bool(
        ui.ctx(),
        resp.id.with("hover"),
        is_hovered && !is_active,
        crate::ui::motion::FAST_EFFECTS,
    )
    .clamp(0.0, 1.0);

    let bg_color = if is_active {
        p.primary_tint(26)
    } else {
        p.surface_hover.gamma_multiply(hover_t)
    };

    let painter = ui.painter();
    painter.rect(rect, CornerRadius::same(size.corner_radius()), bg_color, Stroke::NONE, egui::StrokeKind::Inside);

    // Vertically centre the text inside the pill.
    let text_pos = Pos2::new(
        rect.min.x + padding.x,
        rect.center().y - galley.size().y / 2.0,
    );
    painter.galley(text_pos, galley, Color32::TRANSPARENT);

    if let Some(cg) = count_galley {
        let badge_h = (cg.size().y + 2.0).max(16.0);
        let badge_rect = egui::Rect::from_min_size(
            Pos2::new(rect.max.x - padding.x - badge_w, rect.center().y - badge_h * 0.5),
            vec2(badge_w, badge_h),
        );
        let badge_bg = if is_active {
            p.primary_tint(46)
        } else {
            p.surface_elevated
        };
        painter.rect_filled(badge_rect, CornerRadius::same(9), badge_bg);
        let c_pos = Pos2::new(
            badge_rect.center().x - cg.size().x * 0.5,
            badge_rect.center().y - cg.size().y * 0.5,
        );
        painter.galley(c_pos, cg, Color32::TRANSPARENT);
    }

    resp.clicked()
}

// ── Tests ─────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tab_bar_size_sm_font() {
        assert_eq!(TabBarSize::Sm.font_size(), 11.5);
    }

    #[test]
    fn tab_bar_size_md_font() {
        assert_eq!(TabBarSize::Md.font_size(), 14.0);
    }

    #[test]
    fn tab_bar_size_padding_non_zero() {
        let p = TabBarSize::Sm.padding();
        assert!(p.x > 0.0 && p.y > 0.0);
        let p = TabBarSize::Md.padding();
        assert!(p.x > 0.0 && p.y > 0.0);
    }

    #[test]
    fn tab_bar_builder_fluent_api() {
        // Verify that the builder compiles and returns the right size.
        let tabs: &[(&str, &str)] = &[("a", "A"), ("b", "B")];
        let bar = TabBar::new(tabs, "a").size(TabBarSize::Md).item_gap(6.0);
        assert_eq!(bar.size, TabBarSize::Md);
        assert_eq!(bar.active_id, "a");
        assert!((bar.item_gap - 6.0).abs() < f32::EPSILON);
    }
}
