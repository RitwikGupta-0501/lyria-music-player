// Design tokens — not all are referenced yet; allow dead_code for the full file.
#![allow(dead_code)]

use egui::{Color32, Stroke, Style, Visuals};

// ── 1. Surface Hierarchy (Obsidian Canvas) ──
// Stepped mineral depths from deepest foundation to foreground floating decks.
pub const ECHO_VOID: Color32 = Color32::from_rgb(5, 5, 7);          // #050507 (foundation void / window perimeter)
pub const ECHO_BASE: Color32 = Color32::from_rgb(10, 10, 12);        // #0a0a0c (primary canvas / listening room)
pub const ECHO_SURFACE: Color32 = Color32::from_rgb(16, 16, 20);     // #101014 (neutral container / resting cards)
pub const ECHO_RAISED: Color32 = Color32::from_rgb(21, 21, 26);      // #15151a (elevated element / card hover)
pub const ECHO_OVERLAY: Color32 = Color32::from_rgb(26, 26, 33);     // #1a1a21 (foreground deck / modals / menus)

// Practical UI surface aliases
pub const BG_APP: Color32 = Color32::from_rgb(14, 14, 17);
pub const SURFACE_ELEVATED: Color32 = Color32::from_rgb(20, 20, 24);
pub const SURFACE_HOVER: Color32 = Color32::from_rgb(28, 28, 34);
pub const SURFACE_ACTIVE: Color32 = Color32::from_rgb(36, 36, 44);

// ── 2. Whisper Borders & Specular Edges ──
pub const ECHO_BORDER: Color32 = Color32::from_rgba_premultiplied(15, 15, 15, 15);        // 6% white seam
pub const ECHO_BORDER_MEDIUM: Color32 = Color32::from_rgba_premultiplied(25, 25, 25, 25); // 10% white seam
pub const ECHO_BORDER_STRONG: Color32 = Color32::from_rgba_premultiplied(41, 41, 41, 41); // 16% white highlight
pub const BORDER_SUBTLE: Color32 = Color32::from_rgb(32, 32, 38);
#[allow(dead_code)]
pub const RAIL_GROOVE: Color32 = Color32::from_rgb(30, 30, 36);

// ── 3. Typographic Hierarchy (Chalk on Slate) ──
// Warm, unbleached chalk and graphite tones ensuring high legibility without harsh glare.
pub const ECHO_TEXT_1: Color32 = Color32::from_rgb(234, 232, 227);   // #eae8e3 (primary chalk: titles, headers)
pub const ECHO_TEXT_2: Color32 = Color32::from_rgb(157, 155, 167);   // #9d9ba7 (secondary graphite: artists, bylines)
pub const ECHO_TEXT_3: Color32 = Color32::from_rgb(110, 108, 122);   // #6e6c7a (muted mineral: timestamps, metadata)

pub const TEXT_PRIMARY: Color32 = ECHO_TEXT_1;
pub const TEXT_MUTED: Color32 = ECHO_TEXT_2;
#[allow(dead_code)]
pub const TEXT_FAINT: Color32 = ECHO_TEXT_3;

// ── 4. Metallic Accents (Acoustic Brass & Burnished Copper) ──
pub const ECHO_PRIMARY: Color32 = Color32::from_rgb(226, 169, 115);      // #e2a973 (--echo-primary: Patina Brass)
pub const ECHO_PRIMARY_DARK: Color32 = Color32::from_rgb(181, 142, 98);  // #b58e62 (--echo-primary-dark: Burnished Copper)
pub const ECHO_PRIMARY_GLOW: Color32 = Color32::from_rgb(245, 203, 153);  // #f5cb99 (--liquid-accent-glow: Luminous Brass)

pub const ACCENT_AMBER: Color32 = ECHO_PRIMARY;
pub const ACCENT_AMBER_MUTED: Color32 = ECHO_PRIMARY_DARK;
pub const ACCENT_AMBER_GLOW: Color32 = ECHO_PRIMARY_GLOW;

// Calibrated accent alpha tints matching SvelteKit ProvidersView
pub const ACCENT_AMBER_TINT_05: Color32 = Color32::from_rgba_premultiplied(12,  9,  6, 13); // rgba(226,169,115, 0.05)
pub const ACCENT_AMBER_TINT_08: Color32 = Color32::from_rgba_premultiplied(18, 13,  9, 20); // rgba(226,169,115, 0.08)
pub const ACCENT_AMBER_TINT_10: Color32 = Color32::from_rgba_premultiplied(23, 17, 12, 26); // rgba(226,169,115, 0.10)
pub const ACCENT_AMBER_TINT_15: Color32 = Color32::from_rgba_premultiplied(34, 25, 17, 38); // rgba(226,169,115, 0.15)

// ── 5. Semantic Status & Destructive Tokens ──
pub const STATUS_SUCCESS: Color32 = Color32::from_rgb(34, 197, 94);  // #22c55e (emerald success)
pub const STATUS_WARNING: Color32 = Color32::from_rgb(245, 158, 11); // #f59e0b (amber warning)
pub const STATUS_ERROR: Color32 = Color32::from_rgb(239, 68, 68);    // #ef4444 (crimson error)
pub const DANGER_NORMAL: Color32 = Color32::from_rgb(255, 82, 82);   // #ff5252 (destructive button normal)
pub const DANGER_HOVER: Color32 = Color32::from_rgb(255, 107, 107);  // #ff6b6b (destructive button hover)
pub const PLAYING_CORAL: Color32 = Color32::from_rgb(242, 114, 94);  // Playing indicator coral

// ── Player Bar Theming Tokens ──
#[inline]
pub fn player_pill_bg_idle() -> Color32 {
    Color32::from_rgba_unmultiplied(16, 16, 20, 240)
}
#[inline]
pub fn player_pill_bg_playing() -> Color32 {
    Color32::from_rgba_unmultiplied(18, 17, 21, 246)
}
#[inline]
pub fn player_pill_bg_paused() -> Color32 {
    Color32::from_rgba_unmultiplied(18, 17, 21, 242)
}
#[inline]
pub fn player_amber_rim() -> Color32 {
    Color32::from_rgba_unmultiplied(245, 195, 140, 50)
}
pub const PLAYER_PLAY_BTN_PLAYING_TOP: Color32 = Color32::from_rgb(245, 203, 153);
pub const PLAYER_PLAY_BTN_PLAYING_BOTTOM: Color32 = Color32::from_rgb(181, 142, 98);
pub const PLAYER_PLAY_BTN_PAUSED_TOP: Color32 = Color32::from_rgb(168, 130, 88);
pub const PLAYER_PLAY_BTN_PAUSED_BOTTOM: Color32 = Color32::from_rgb(110, 82, 50);
pub const PLAYER_PLAY_BTN_IDLE_TOP: Color32 = Color32::from_rgb(74, 60, 43);
pub const PLAYER_PLAY_BTN_IDLE_BOTTOM: Color32 = Color32::from_rgb(50, 40, 28);
pub const PLAYER_SEEK_PLAYING: Color32 = Color32::from_rgb(245, 203, 153);
pub const PLAYER_SEEK_PAUSED: Color32 = Color32::from_rgb(168, 130, 88);

pub const FONT_PHOSPHOR_FILL: &str = "phosphor-fill";
pub const FONT_PHOSPHOR_BOLD: &str = "phosphor-bold";

pub fn apply_theme(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "inter_tight".to_owned(),
        egui::FontData::from_static(include_bytes!("../../assets/fonts/InterTight-Regular.ttf")).into(),
    );
    fonts
        .families
        .entry(egui::FontFamily::Proportional)
        .or_default()
        .insert(0, "inter_tight".to_owned());

    egui_phosphor::add_to_fonts(&mut fonts, egui_phosphor::Variant::Regular);
    egui_phosphor::add_font_bytes_as_family(
        &mut fonts,
        FONT_PHOSPHOR_FILL,
        egui_phosphor::Variant::Fill.font_bytes(),
    );
    egui_phosphor::add_font_bytes_as_family(
        &mut fonts,
        FONT_PHOSPHOR_BOLD,
        egui_phosphor::Variant::Bold.font_bytes(),
    );

    ctx.set_fonts(fonts);

    let mut style = Style::default();

    let mut visuals = Visuals::dark();
    visuals.panel_fill = BG_APP;
    visuals.window_fill = SURFACE_ELEVATED;
    visuals.window_stroke = Stroke::new(1.0_f32, BORDER_SUBTLE);
    visuals.window_corner_radius = egui::CornerRadius::same(6);

    visuals.widgets.noninteractive.bg_fill = SURFACE_ELEVATED;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER_SUBTLE);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.noninteractive.corner_radius = egui::CornerRadius::same(4);

    visuals.widgets.inactive.bg_fill = SURFACE_ELEVATED;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER_SUBTLE);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT_MUTED);
    visuals.widgets.inactive.corner_radius = egui::CornerRadius::same(4);

    visuals.widgets.hovered.bg_fill = SURFACE_HOVER;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, ACCENT_AMBER_MUTED);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.hovered.corner_radius = egui::CornerRadius::same(4);

    visuals.widgets.active.bg_fill = SURFACE_ACTIVE;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, ACCENT_AMBER);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.active.corner_radius = egui::CornerRadius::same(4);

    visuals.widgets.open.bg_fill = SURFACE_ACTIVE;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0_f32, ACCENT_AMBER);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.open.corner_radius = egui::CornerRadius::same(4);

    visuals.selection.bg_fill = Color32::from_rgba_premultiplied(226, 169, 115, 60);
    visuals.selection.stroke = Stroke::new(1.0_f32, ACCENT_AMBER);

    style.visuals = visuals;
    style.spacing.item_spacing = egui::vec2(6.0, 6.0);
    style.spacing.button_padding = egui::vec2(8.0, 4.0);
    style.spacing.window_margin = egui::Margin::same(0);

    let style = std::sync::Arc::new(style);
    ctx.set_style_of(egui::Theme::Dark, style.clone());
    ctx.set_style_of(egui::Theme::Light, style);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_font_registration_and_fallback_order() {
        let ctx = egui::Context::default();
        apply_theme(&ctx);
        let mut output = ctx.run_ui(Default::default(), |_| {});
        output.textures_delta.clear();

        let fonts = ctx.fonts(|f| f.definitions().clone());

        // Verify proportional fallback list:
        // Index 0 MUST be "inter_tight"
        // Index 1 MUST be "phosphor"
        let proportional = fonts
            .families
            .get(&egui::FontFamily::Proportional)
            .expect("Proportional font family must exist");
        assert!(
            proportional.len() >= 2,
            "Proportional family must have at least 2 entries, found {}",
            proportional.len()
        );
        assert_eq!(
            proportional[0], "inter_tight",
            "Index 0 must be inter_tight for primary Latin typography"
        );
        assert_eq!(
            proportional[1], "phosphor",
            "Index 1 must be phosphor for vector icon glyph fallback"
        );

        // Verify custom font families exist
        assert!(
            fonts
                .families
                .contains_key(&egui::FontFamily::Name(FONT_PHOSPHOR_FILL.into())),
            "phosphor-fill custom family must be registered"
        );
        assert!(
            fonts
                .families
                .contains_key(&egui::FontFamily::Name(FONT_PHOSPHOR_BOLD.into())),
            "phosphor-bold custom family must be registered"
        );

        // Verify font data contains the registered fonts
        assert!(fonts.font_data.contains_key("inter_tight"));
        assert!(fonts.font_data.contains_key("phosphor"));
        assert!(fonts.font_data.contains_key(FONT_PHOSPHOR_FILL));
        assert!(fonts.font_data.contains_key(FONT_PHOSPHOR_BOLD));
    }
}

