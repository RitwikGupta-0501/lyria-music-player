use egui::epaint::Shape;
use egui::{
    pos2, vec2, Color32, CornerRadius, Margin, Mesh, Painter, Rect, Stroke, Ui,
};

use super::theme::{
    player_amber_rim, player_pill_bg_idle, player_pill_bg_paused, player_pill_bg_playing,
    SURFACE_ELEVATED,
};

pub const AMBIENT_GLASS_ID: &str = "lyria_ambient_glass_enabled";

/// Registers whether glassmorphic surfaces are enabled in the ambient egui context for this frame.
#[inline]
pub fn set_ambient_glass_enabled(ctx: &egui::Context, enabled: bool) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique(AMBIENT_GLASS_ID), enabled));
}

/// Checks whether glassmorphic surfaces are enabled in the ambient egui context.
#[inline]
pub fn is_ambient_glass_enabled(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp(egui::Id::unique(AMBIENT_GLASS_ID))).unwrap_or(false)
}

/// Configuration and styling for pseudo-glassmorphic surfaces in Lyria.
///
/// Implements Strategy A (Analytical Mesh & Multi-Layer Lighting):
/// - Dual-tier ambient penumbra & contact umbra drop shadows
/// - Translucent base surface with optional subsurface accent tinting
/// - Analytical diagonal gradient sheen for dynamic specular bounce
/// - Crisp outer rim border stroke
/// - Fresnel top-edge specular crest highlight
#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct GlassStyle {
    /// Whether glassmorphic rendering is enabled (vs flat solid surface).
    pub is_glassy: bool,
    /// Corner rounding for the surface.
    pub rounding: CornerRadius,
    /// Base surface fill color override. If None, uses defaults.
    pub bg_fill: Option<Color32>,
    /// Outer rim / border stroke override. If None, uses defaults.
    pub border_stroke: Option<Stroke>,
    /// Optional ambient tint color for the surface (e.g. amber highlight or artwork accent).
    pub accent_tint: Option<Color32>,
    /// Whether to render soft drop shadows.
    pub show_shadow: bool,
    /// Scaling multiplier for shadow blur/offset (default 1.0).
    pub shadow_blur: f32,
    /// Whether to paint the Fresnel specular crest highlight along the top edge.
    pub show_specular_crest: bool,
    /// Specular highlight alpha/intensity (0..=255).
    pub specular_alpha: u8,
    /// Inset from left and right boundaries for the specular crest line.
    pub crest_inset: f32,
    /// Whether to paint a subtle analytical diagonal gradient sheen across the surface.
    pub gradient_sheen: bool,
}

impl Default for GlassStyle {
    fn default() -> Self {
        Self {
            is_glassy: true,
            rounding: CornerRadius::same(12),
            bg_fill: None,
            border_stroke: None,
            accent_tint: None,
            show_shadow: true,
            shadow_blur: 1.0_f32,
            show_specular_crest: true,
            specular_alpha: 80,
            crest_inset: 8.0_f32,
            gradient_sheen: true,
        }
    }
}

#[allow(dead_code)]
impl GlassStyle {
    /// Preset for standard solid surface (flat theme appearance).
    pub fn solid(corner_radius: CornerRadius) -> Self {
        Self {
            is_glassy: false,
            rounding: corner_radius,
            bg_fill: Some(SURFACE_ELEVATED),
            border_stroke: Some(Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 15))),
            accent_tint: None,
            show_shadow: true,
            shadow_blur: 1.0_f32,
            show_specular_crest: false,
            specular_alpha: 0,
            crest_inset: 0.0_f32,
            gradient_sheen: false,
        }
    }

    /// Preset matching the PlayerBar floating pill capsule specification.
    pub fn player_pill(is_glassy: bool, has_track: bool, is_playing: bool) -> Self {
        if is_glassy {
            let (bg_fill, border_stroke, accent_tint, specular_alpha) = if !has_track {
                (
                    player_pill_bg_idle(),
                    Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 20)),
                    None,
                    80,
                )
            } else if is_playing {
                (
                    player_pill_bg_playing(),
                    Stroke::new(1.0_f32, player_amber_rim()),
                    Some(Color32::from_rgb(245, 195, 140)),
                    240,
                )
            } else {
                (
                    player_pill_bg_paused(),
                    Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 22)),
                    None,
                    80,
                )
            };

            Self {
                is_glassy: true,
                rounding: CornerRadius::same(36),
                bg_fill: Some(bg_fill),
                border_stroke: Some(border_stroke),
                accent_tint,
                show_shadow: true,
                shadow_blur: 1.0_f32,
                show_specular_crest: true,
                specular_alpha,
                crest_inset: 28.0_f32,
                gradient_sheen: false,
            }
        } else {
            let (bg_fill, border_stroke) = if !has_track {
                (
                    Color32::from_rgb(16, 16, 20),
                    Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 20)),
                )
            } else if is_playing {
                (
                    Color32::from_rgb(20, 20, 24),
                    Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(226, 169, 115, 60)),
                )
            } else {
                (
                    Color32::from_rgb(20, 20, 24),
                    Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 20)),
                )
            };

            Self {
                is_glassy: false,
                rounding: CornerRadius::same(36),
                bg_fill: Some(bg_fill),
                border_stroke: Some(border_stroke),
                accent_tint: None,
                show_shadow: true,
                shadow_blur: 1.0_f32,
                show_specular_crest: false,
                specular_alpha: 0,
                crest_inset: 28.0_f32,
                gradient_sheen: false,
            }
        }
    }

    /// Preset for interactive cards (such as AlbumCard, TrackCard, ExploreCard).
    pub fn card(is_glassy: bool, is_hovered: bool) -> Self {
        let mut style = Self {
            is_glassy,
            rounding: CornerRadius::same(12),
            crest_inset: 8.0_f32,
            ..Self::default()
        };

        if !is_glassy {
            style.show_specular_crest = false;
            style.gradient_sheen = false;
            style.bg_fill = Some(if is_hovered {
                Color32::from_rgb(28, 28, 34)
            } else {
                Color32::from_rgb(20, 20, 22)
            });
            style.border_stroke = Some(Stroke::new(
                1.0_f32,
                if is_hovered {
                    Color32::from_rgba_unmultiplied(181, 142, 98, 90)
                } else {
                    Color32::from_rgba_unmultiplied(255, 255, 255, 20)
                },
            ));
        } else if is_hovered {
            style.specular_alpha = 140;
            style.border_stroke = Some(Stroke::new(
                1.0_f32,
                Color32::from_rgba_unmultiplied(245, 195, 140, 100),
            ));
            style.accent_tint = Some(Color32::from_rgb(245, 195, 140));
        }

        style
    }

    /// Preset for floating panels, flyouts, and modals.
    pub fn panel(is_glassy: bool) -> Self {
        Self {
            is_glassy,
            rounding: CornerRadius::same(10),
            crest_inset: 6.0_f32,
            specular_alpha: 70,
            gradient_sheen: is_glassy,
            ..Self::default()
        }
    }

    #[inline]
    pub fn glassy(mut self, glassy: bool) -> Self {
        self.is_glassy = glassy;
        self
    }

    #[inline]
    pub fn corner_radius(mut self, corner_radius: impl Into<CornerRadius>) -> Self {
        self.rounding = corner_radius.into();
        self
    }

    #[inline]
    pub fn rounding(self, corner_radius: impl Into<CornerRadius>) -> Self {
        self.corner_radius(corner_radius)
    }

    #[inline]
    pub fn bg_fill(mut self, fill: Color32) -> Self {
        self.bg_fill = Some(fill);
        self
    }

    #[inline]
    pub fn border_stroke(mut self, stroke: Stroke) -> Self {
        self.border_stroke = Some(stroke);
        self
    }

    #[inline]
    pub fn accent_tint(mut self, tint: Option<Color32>) -> Self {
        self.accent_tint = tint;
        self
    }

    #[inline]
    pub fn shadow(mut self, show_shadow: bool) -> Self {
        self.show_shadow = show_shadow;
        self
    }

    #[inline]
    pub fn shadow_blur(mut self, blur: f32) -> Self {
        self.shadow_blur = blur;
        self
    }

    #[inline]
    pub fn specular_crest(mut self, show: bool) -> Self {
        self.show_specular_crest = show;
        self
    }

    #[inline]
    pub fn specular_alpha(mut self, alpha: u8) -> Self {
        self.specular_alpha = alpha;
        self
    }

    #[inline]
    pub fn crest_inset(mut self, inset: f32) -> Self {
        self.crest_inset = inset;
        self
    }

    #[inline]
    pub fn gradient_sheen(mut self, enable: bool) -> Self {
        self.gradient_sheen = enable;
        self
    }
}

/// Appends the shapes for rendering a glass surface to an output shape list.
#[allow(dead_code)]
pub fn collect_glass_surface_shapes(shapes: &mut Vec<Shape>, rect: Rect, style: &GlassStyle) {
    if rect.width() <= 0.0 || rect.height() <= 0.0 {
        return;
    }

    // 1. Dual-tier Drop Shadows (Deep ambient penumbra + Near contact umbra)
    if style.show_shadow {
        let blur = style.shadow_blur.max(0.1_f32);
        if style.is_glassy {
            let shadow_1 = rect
                .expand2(vec2(8.0_f32 * blur, 10.0_f32 * blur))
                .translate(vec2(0.0_f32, 8.0_f32 * blur));
            let r1 = CornerRadius {
                nw: (style.rounding.nw as f32 + 2.0_f32 * blur).round().clamp(0.0, 255.0) as u8,
                ne: (style.rounding.ne as f32 + 2.0_f32 * blur).round().clamp(0.0, 255.0) as u8,
                se: (style.rounding.se as f32 + 2.0_f32 * blur).round().clamp(0.0, 255.0) as u8,
                sw: (style.rounding.sw as f32 + 2.0_f32 * blur).round().clamp(0.0, 255.0) as u8,
            };
            shapes.push(Shape::rect_filled(
                shadow_1,
                r1,
                Color32::from_rgba_unmultiplied(0, 0, 0, 70),
            ));

            let shadow_2 = rect
                .expand2(vec2(3.0_f32 * blur, 4.0_f32 * blur))
                .translate(vec2(0.0_f32, 4.0_f32 * blur));
            shapes.push(Shape::rect_filled(
                shadow_2,
                style.rounding,
                Color32::from_rgba_unmultiplied(0, 0, 0, 110),
            ));
        } else {
            let shadow = rect
                .expand2(vec2(2.0_f32 * blur, 3.0_f32 * blur))
                .translate(vec2(0.0_f32, 4.0_f32 * blur));
            shapes.push(Shape::rect_filled(
                shadow,
                style.rounding,
                Color32::from_rgba_unmultiplied(0, 0, 0, 90),
            ));
        }
    }

    // 2. Base Surface Fill
    let bg_color = style.bg_fill.unwrap_or_else(|| {
        if style.is_glassy {
            Color32::from_rgba_unmultiplied(18, 17, 21, 240)
        } else {
            Color32::from_rgb(20, 20, 24)
        }
    });

    let final_fill = if let Some(tint) = style.accent_tint {
        blend_tint(bg_color, tint, 0.08_f32)
    } else {
        bg_color
    };

    shapes.push(Shape::rect_filled(rect, style.rounding, final_fill));

    // 3. Analytical Diagonal Gradient Sheen Mesh
    if style.is_glassy && style.gradient_sheen && rect.width() > 10.0_f32 && rect.height() > 10.0_f32 {
        let mut mesh = Mesh::default();
        mesh.vertices.reserve(4);
        mesh.indices.reserve(6);

        let tl_color = Color32::from_rgba_unmultiplied(255, 255, 255, 14);
        let tr_color = Color32::from_rgba_unmultiplied(255, 255, 255, 4);
        let bl_color = Color32::from_rgba_unmultiplied(255, 255, 255, 4);
        let br_color = Color32::from_rgba_unmultiplied(0, 0, 0, 16);

        let idx = mesh.vertices.len() as u32;
        mesh.vertices.push(egui::epaint::Vertex {
            pos: rect.left_top(),
            uv: egui::epaint::WHITE_UV,
            color: tl_color,
        });
        mesh.vertices.push(egui::epaint::Vertex {
            pos: rect.right_top(),
            uv: egui::epaint::WHITE_UV,
            color: tr_color,
        });
        mesh.vertices.push(egui::epaint::Vertex {
            pos: rect.right_bottom(),
            uv: egui::epaint::WHITE_UV,
            color: br_color,
        });
        mesh.vertices.push(egui::epaint::Vertex {
            pos: rect.left_bottom(),
            uv: egui::epaint::WHITE_UV,
            color: bl_color,
        });

        mesh.indices.extend_from_slice(&[idx, idx + 1, idx + 2, idx, idx + 2, idx + 3]);
        shapes.push(Shape::Mesh(mesh.into()));
    }

    // 4. Outer Rim Border Stroke
    let border_stroke = style.border_stroke.unwrap_or_else(|| {
        if style.is_glassy {
            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 20))
        } else {
            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 15))
        }
    });
    shapes.push(Shape::rect_stroke(rect, style.rounding, border_stroke, egui::StrokeKind::Inside));

    // 5. Fresnel Top Crest Specular Highlight Line
    if style.is_glassy && style.show_specular_crest {
        let crest_y = rect.top() + 1.2_f32;
        let crest_left = rect.left() + style.crest_inset;
        let crest_right = rect.right() - style.crest_inset;

        if crest_right > crest_left {
            if let Some(tint) = style.accent_tint {
                let crest_w = crest_right - crest_left;
                let q1 = crest_left + crest_w * 0.22_f32;
                let q3 = crest_right - crest_w * 0.22_f32;

                let flank_alpha = ((style.specular_alpha as f32) * 0.5_f32) as u8;
                let peak_alpha = style.specular_alpha;

                let flank_color = Color32::from_rgba_unmultiplied(tint.r(), tint.g(), tint.b(), flank_alpha);
                let peak_color = Color32::from_rgba_unmultiplied(255, 235, 205, peak_alpha);

                shapes.push(Shape::line_segment(
                    [pos2(crest_left, crest_y), pos2(q1, crest_y)],
                    Stroke::new(1.5_f32, flank_color),
                ));
                shapes.push(Shape::line_segment(
                    [pos2(q1, crest_y), pos2(q3, crest_y)],
                    Stroke::new(1.8_f32, peak_color),
                ));
                shapes.push(Shape::line_segment(
                    [pos2(q3, crest_y), pos2(crest_right, crest_y)],
                    Stroke::new(1.5_f32, flank_color),
                ));
            } else {
                let stroke_color = Color32::from_rgba_unmultiplied(255, 255, 255, style.specular_alpha);
                shapes.push(Shape::line_segment(
                    [pos2(crest_left, crest_y), pos2(crest_right, crest_y)],
                    Stroke::new(1.2_f32, stroke_color),
                ));
            }
        }
    }
}

/// Direct painter function to render pseudo-glass surfaces onto any egui::Painter.
#[allow(dead_code)]
pub fn paint_glass_surface(painter: &Painter, rect: Rect, style: &GlassStyle) {
    let mut shapes = Vec::with_capacity(8);
    collect_glass_surface_shapes(&mut shapes, rect, style);
    for shape in shapes {
        painter.add(shape);
    }
}

/// Generic container widget that paints a pseudo-glass surface behind child widgets.
#[allow(dead_code)]
pub struct GlassFrame {
    pub style: GlassStyle,
    pub inner_margin: Margin,
}

#[allow(dead_code)]
impl GlassFrame {
    pub fn new(style: GlassStyle) -> Self {
        Self {
            style,
            inner_margin: Margin::same(8),
        }
    }

    /// Creates a card glass frame that automatically samples the ambient context.
    pub fn card_ambient(ctx: &egui::Context, is_hovered: bool) -> Self {
        let is_glassy = is_ambient_glass_enabled(ctx);
        Self::new(GlassStyle::card(is_glassy, is_hovered)).inner_margin(Margin::same(8))
    }

    /// Creates a panel glass frame that automatically samples the ambient context.
    pub fn panel_ambient(ctx: &egui::Context) -> Self {
        let is_glassy = is_ambient_glass_enabled(ctx);
        Self::new(GlassStyle::panel(is_glassy)).inner_margin(Margin::same(12))
    }

    /// Creates a pill glass frame that automatically samples the ambient context.
    pub fn pill_ambient(ctx: &egui::Context, has_track: bool, is_playing: bool) -> Self {
        let is_glassy = is_ambient_glass_enabled(ctx);
        Self::new(GlassStyle::player_pill(is_glassy, has_track, is_playing))
            .inner_margin(Margin::symmetric(16, 8))
    }

    pub fn inner_margin(mut self, margin: impl Into<Margin>) -> Self {
        self.inner_margin = margin.into();
        self
    }

    pub fn show<R>(
        self,
        ui: &mut Ui,
        add_contents: impl FnOnce(&mut Ui) -> R,
    ) -> egui::InnerResponse<R> {
        // Reserve z-index slot in the painter before painting contents
        let bg_slot = ui.painter().add(Shape::Noop);

        let response = egui::Frame::NONE
            .inner_margin(self.inner_margin)
            .show(ui, add_contents);

        let rect = response.response.rect;
        let mut shapes = Vec::with_capacity(8);
        collect_glass_surface_shapes(&mut shapes, rect, &self.style);
        ui.painter().set(bg_slot, Shape::Vec(shapes));

        response
    }
}

/// Extension trait on `egui::Ui` providing ergonomic, single-line glassmorphic containers.
#[allow(dead_code)]
pub trait UiGlassExt {
    /// Checks whether glassmorphism is enabled in the ambient context.
    fn is_glass_enabled(&self) -> bool;

    /// Renders a glass card container (12px rounding, subtle sheen, drop shadow) around `add_contents`.
    fn glass_card<R>(&mut self, add_contents: impl FnOnce(&mut Ui) -> R) -> egui::InnerResponse<R>;

    /// Renders a glass panel / flyout / modal container (10px rounding, 12px inner margin).
    fn glass_panel<R>(&mut self, add_contents: impl FnOnce(&mut Ui) -> R) -> egui::InnerResponse<R>;

    /// Renders a glass pill / capsule container (36px rounding).
    fn glass_pill<R>(&mut self, add_contents: impl FnOnce(&mut Ui) -> R) -> egui::InnerResponse<R>;

    /// Custom configurable glass container with a specified `GlassStyle` and `Margin`.
    fn glass<R>(
        &mut self,
        style: GlassStyle,
        inner_margin: Margin,
        add_contents: impl FnOnce(&mut Ui) -> R,
    ) -> egui::InnerResponse<R>;
}

impl UiGlassExt for Ui {
    #[inline]
    fn is_glass_enabled(&self) -> bool {
        is_ambient_glass_enabled(self.ctx())
    }

    fn glass_card<R>(&mut self, add_contents: impl FnOnce(&mut Ui) -> R) -> egui::InnerResponse<R> {
        let is_glassy = self.is_glass_enabled();
        let style = GlassStyle::card(is_glassy, false);
        GlassFrame::new(style)
            .inner_margin(Margin::same(8))
            .show(self, add_contents)
    }

    fn glass_panel<R>(&mut self, add_contents: impl FnOnce(&mut Ui) -> R) -> egui::InnerResponse<R> {
        let is_glassy = self.is_glass_enabled();
        let style = GlassStyle::panel(is_glassy);
        GlassFrame::new(style)
            .inner_margin(Margin::same(12))
            .show(self, add_contents)
    }

    fn glass_pill<R>(&mut self, add_contents: impl FnOnce(&mut Ui) -> R) -> egui::InnerResponse<R> {
        let is_glassy = self.is_glass_enabled();
        let style = GlassStyle::player_pill(is_glassy, false, false);
        GlassFrame::new(style)
            .inner_margin(Margin::symmetric(16, 8))
            .show(self, add_contents)
    }

    fn glass<R>(
        &mut self,
        mut style: GlassStyle,
        inner_margin: Margin,
        add_contents: impl FnOnce(&mut Ui) -> R,
    ) -> egui::InnerResponse<R> {
        if style.is_glassy && !self.is_glass_enabled() {
            style.is_glassy = false;
        }
        GlassFrame::new(style)
            .inner_margin(inner_margin)
            .show(self, add_contents)
    }
}

#[inline]
fn blend_tint(base: Color32, tint: Color32, factor: f32) -> Color32 {
    let factor = factor.clamp(0.0_f32, 1.0_f32);
    let inv = 1.0_f32 - factor;
    Color32::from_rgba_unmultiplied(
        ((base.r() as f32 * inv) + (tint.r() as f32 * factor)) as u8,
        ((base.g() as f32 * inv) + (tint.g() as f32 * factor)) as u8,
        ((base.b() as f32 * inv) + (tint.b() as f32 * factor)) as u8,
        base.a(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ambient_glass_context_get_set() {
        let ctx = egui::Context::default();
        // Default when not set is false
        assert!(!is_ambient_glass_enabled(&ctx));

        set_ambient_glass_enabled(&ctx, true);
        assert!(is_ambient_glass_enabled(&ctx));

        set_ambient_glass_enabled(&ctx, false);
        assert!(!is_ambient_glass_enabled(&ctx));
    }

    #[test]
    fn test_glass_style_pill_presets() {
        let idle_glass = GlassStyle::player_pill(true, false, false);
        assert!(idle_glass.is_glassy);
        assert_eq!(idle_glass.rounding, CornerRadius::same(36));
        assert!(idle_glass.accent_tint.is_none());

        let playing_glass = GlassStyle::player_pill(true, true, true);
        assert!(playing_glass.is_glassy);
        assert!(playing_glass.accent_tint.is_some());
        assert_eq!(playing_glass.specular_alpha, 240);

        let paused_solid = GlassStyle::player_pill(false, true, false);
        assert!(!paused_solid.is_glassy);
        assert!(!paused_solid.show_specular_crest);
    }

    #[test]
    fn test_collect_glass_surface_shapes() {
        let mut shapes = Vec::new();
        let rect = Rect::from_min_size(egui::Pos2::ZERO, vec2(200.0_f32, 100.0_f32));
        let style = GlassStyle::default();

        collect_glass_surface_shapes(&mut shapes, rect, &style);
        assert!(!shapes.is_empty());
    }

    #[test]
    fn test_blend_tint_preserves_alpha() {
        let base = Color32::from_rgba_unmultiplied(10, 10, 10, 240);
        let tint = Color32::from_rgb(200, 100, 50);
        let blended = blend_tint(base, tint, 0.1_f32);
        assert_eq!(blended.a(), 240);
    }

    #[test]
    fn test_ui_glass_ext_container_runs_content() {
        let ctx = egui::Context::default();
        let mut output = ctx.run_ui(Default::default(), |ui| {
            set_ambient_glass_enabled(ui.ctx(), true);
            assert!(ui.is_glass_enabled());
            let resp = ui.glass_card(|ui| {
                ui.label("Inside glass card");
                42
            });
            assert_eq!(resp.inner, 42);

            let resp_pill = ui.glass_pill(|ui| {
                ui.label("Inside glass pill");
                "pill"
            });
            assert_eq!(resp_pill.inner, "pill");
        });
        output.textures_delta.clear();
    }
}
