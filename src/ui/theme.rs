use egui::{Color32, Stroke, Style, Visuals};

pub const BG_APP: Color32 = Color32::from_rgb(14, 14, 17);
pub const SURFACE_ELEVATED: Color32 = Color32::from_rgb(20, 20, 24);
pub const SURFACE_HOVER: Color32 = Color32::from_rgb(28, 28, 34);
pub const SURFACE_ACTIVE: Color32 = Color32::from_rgb(36, 36, 44);
pub const BORDER_SUBTLE: Color32 = Color32::from_rgb(32, 32, 38);
pub const ACCENT_AMBER: Color32 = Color32::from_rgb(226, 169, 115);
pub const ACCENT_AMBER_MUTED: Color32 = Color32::from_rgb(160, 115, 75);
pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(240, 240, 245);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(140, 140, 150);
#[allow(dead_code)]
pub const TEXT_FAINT: Color32 = Color32::from_rgb(90, 90, 100);
pub const PLAYING_CORAL: Color32 = Color32::from_rgb(242, 114, 94);
pub const RAIL_GROOVE: Color32 = Color32::from_rgb(30, 30, 36);

pub fn apply_theme(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "inter_tight".to_owned(),
        egui::FontData::from_static(include_bytes!("../../assets/fonts/InterTight-Regular.ttf")),
    );
    fonts
        .families
        .entry(egui::FontFamily::Proportional)
        .or_default()
        .insert(0, "inter_tight".to_owned());
    ctx.set_fonts(fonts);

    let mut style = Style::default();

    let mut visuals = Visuals::dark();
    visuals.panel_fill = BG_APP;
    visuals.window_fill = SURFACE_ELEVATED;
    visuals.window_stroke = Stroke::new(1.0_f32, BORDER_SUBTLE);
    visuals.window_rounding = egui::Rounding::same(6.0);

    visuals.widgets.noninteractive.bg_fill = SURFACE_ELEVATED;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER_SUBTLE);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.noninteractive.rounding = egui::Rounding::same(4.0);

    visuals.widgets.inactive.bg_fill = SURFACE_ELEVATED;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER_SUBTLE);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT_MUTED);
    visuals.widgets.inactive.rounding = egui::Rounding::same(4.0);

    visuals.widgets.hovered.bg_fill = SURFACE_HOVER;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, ACCENT_AMBER_MUTED);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.hovered.rounding = egui::Rounding::same(4.0);

    visuals.widgets.active.bg_fill = SURFACE_ACTIVE;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, ACCENT_AMBER);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.active.rounding = egui::Rounding::same(4.0);

    visuals.widgets.open.bg_fill = SURFACE_ACTIVE;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0_f32, ACCENT_AMBER);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.open.rounding = egui::Rounding::same(4.0);

    visuals.selection.bg_fill = Color32::from_rgba_premultiplied(226, 169, 115, 60);
    visuals.selection.stroke = Stroke::new(1.0_f32, ACCENT_AMBER);

    style.visuals = visuals;
    style.spacing.item_spacing = egui::vec2(6.0, 6.0);
    style.spacing.button_padding = egui::vec2(8.0, 4.0);
    style.spacing.window_margin = egui::Margin::same(0.0);

    ctx.set_style(style);
}
