use std::sync::Arc;
use egui::{
    pos2, vec2, Align2, Color32, CornerRadius, FontId, Rect, Sense, Stroke, TextureHandle,
    Ui,
};

use super::glass::is_ambient_glass_enabled;


// ── AlbumCardIcons ────────────────────────────────────────────────────────────

#[derive(Clone, Copy)]
pub struct AlbumCardIcons {
    pub play_fill: &'static str,
    pub heart_bold: &'static str,
    pub heart_fill: &'static str,
    pub disc_regular: &'static str,
}

impl Default for AlbumCardIcons {
    fn default() -> Self {
        Self {
            play_fill: egui_phosphor::regular::PLAY,
            heart_bold: egui_phosphor::regular::HEART,
            heart_fill: egui_phosphor::fill::HEART,
            disc_regular: egui_phosphor::regular::DISC,
        }
    }
}

impl AlbumCardIcons {
    #[allow(dead_code)]
    pub fn new(_ctx: &egui::Context) -> Self {
        Self::default()
    }

    pub fn get(_ctx: &egui::Context) -> Arc<Self> {
        Arc::new(Self::default())
    }
}

fn paint_icon(
    painter: &egui::Painter,
    glyph: &str,
    center: egui::Pos2,
    size: f32,
    tint: Color32,
    is_fill: bool,
) {
    let font_id = if is_fill {
        FontId::new(size, egui::FontFamily::Name("phosphor-fill".into()))
    } else {
        FontId::proportional(size)
    };
    painter.text(
        center,
        Align2::CENTER_CENTER,
        glyph,
        font_id,
        tint,
    );
}

// ── AlbumCard Component ───────────────────────────────────────────────────────

pub struct AlbumCard<'a> {
    pub id_source: egui::Id,
    pub title: &'a str,
    pub artist: &'a str,
    pub cover_texture: Option<&'a TextureHandle>,
    pub selected: bool,
    pub is_saved: bool,
    pub provider_badge: Option<&'a str>,
    pub is_glassy: bool,
}

#[derive(Debug, Clone)]
pub struct AlbumCardResponse {
    pub response: egui::Response,
    pub play_clicked: bool,
    pub like_clicked: bool,
}

impl AlbumCardResponse {
    pub fn clicked(&self) -> bool {
        self.response.clicked() && !self.play_clicked && !self.like_clicked
    }
}

impl<'a> AlbumCard<'a> {
    pub fn new(id_source: impl std::hash::Hash + std::fmt::Debug, title: &'a str, artist: &'a str) -> Self {
        Self {
            id_source: egui::Id::unique(id_source),
            title,
            artist,
            cover_texture: None,
            selected: false,
            is_saved: false,
            provider_badge: None,
            is_glassy: false,
        }
    }

    #[allow(dead_code)]
    pub fn cover_texture(mut self, texture: Option<&'a TextureHandle>) -> Self {
        self.cover_texture = texture;
        self
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    pub fn saved(mut self, saved: bool) -> Self {
        self.is_saved = saved;
        self
    }

    pub fn provider_badge(mut self, badge: Option<&'a str>) -> Self {
        self.provider_badge = badge;
        self
    }

    #[allow(dead_code)]
    pub fn glassy(mut self, ctx: &egui::Context) -> Self {
        self.is_glassy = is_ambient_glass_enabled(ctx);
        self
    }

    #[allow(dead_code)]
    pub fn set_glassy(mut self, glassy: bool) -> Self {
        self.is_glassy = glassy;
        self
    }

    pub fn show(self, ui: &mut Ui, card_w: f32) -> AlbumCardResponse {
        // Card aspect-ratio 1 for artwork + 48px info height (SvelteKit 1:1)
        let card_h = card_w + 48.0_f32;
        let (rect, response) = ui.allocate_exact_size(vec2(card_w, card_h), Sense::click());

        let mut play_clicked = false;
        let mut like_clicked = false;

        if ui.is_rect_visible(rect) {
            let icons = AlbumCardIcons::get(ui.ctx());
            let painter = ui.painter();
            let art_rect = Rect::from_min_size(rect.min, vec2(card_w, card_w));

            let card_hovered = response.hovered();
            let hover_anim = crate::ui::motion::spring_bool(
                ui.ctx(),
                self.id_source.with("hover"),
                card_hovered,
                crate::ui::motion::FAST_SPATIAL,
            );
            let hover_alpha = hover_anim.clamp(0.0, 1.0);

            // ── 1. Soft Drop Shadow & Border ──
            let is_light = crate::ui::theme::active_theme_id() == crate::ui::theme::ThemeId::PaperLight;
            if self.selected {
                let shadow_rect = art_rect.expand(1.5_f32).translate(vec2(0.0_f32, 3.0_f32));
                painter.rect_filled(
                    shadow_rect,
                    CornerRadius::same(13),
                    Color32::from_rgba_unmultiplied(0, 0, 0, if is_light { 32 } else { 80 }),
                );
            } else if hover_alpha > 0.0_f32 {
                let max_alpha = if is_light { 26.0_f32 } else { 64.0_f32 };
                let shadow_alpha = (max_alpha * hover_alpha) as u8;
                let shadow_rect = art_rect.translate(vec2(0.0_f32, 3.0_f32 * hover_anim.max(0.0)));
                painter.rect_filled(
                    shadow_rect,
                    CornerRadius::same(12),
                    Color32::from_rgba_unmultiplied(0, 0, 0, shadow_alpha),
                );
            }

            // ── 2. Squircle Container Background (#141416) ──
            painter.rect_filled(
                art_rect,
                CornerRadius::same(12),
                crate::ui::theme::palette().surface_elevated,
            );

            // ── 3. Image Artwork or SvelteKit Radial Gradient Placeholder ──
            if let Some(texture) = self.cover_texture {
                // Image artwork with 5% zoom on hover (SvelteKit: transform: scale(1.05))
                let zoom = 1.0_f32 + 0.05_f32 * hover_anim;
                let uv_margin = (1.0_f32 - 1.0_f32 / zoom) * 0.5_f32;
                painter.add(egui::epaint::RectShape::filled(
                    art_rect,
                    CornerRadius::same(12),
                    Color32::WHITE,
                ).with_texture(
                    texture.id(),
                    Rect::from_min_max(
                        pos2(uv_margin, uv_margin),
                        pos2(1.0_f32 - uv_margin, 1.0_f32 - uv_margin),
                    ),
                ));
            } else {
                // SvelteKit art-placeholder: radial-gradient(circle at center, #18181b 0%, #09090b 100%)
                // with Phosphor <Disc size={48} weight="thin" color="rgba(255, 255, 255, 0.35)" />
                let disc_size = (card_w * 0.28_f32).clamp(32.0_f32, 48.0_f32);
                paint_icon(
                    painter,
                    icons.disc_regular,
                    art_rect.center(),
                    disc_size,
                    crate::ui::theme::palette().text_3,
                    false,
                );
            }

            // ── 4. Outer Container Border Stroke ──
            let border_stroke = if self.selected {
                Stroke::new(2.0_f32, crate::ui::theme::palette().primary)
            } else if hover_alpha > 0.0_f32 {
                // SvelteKit: border-color: rgba(181, 142, 98, 0.35);
                let alpha = (90.0_f32 * hover_alpha) as u8;
                Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(crate::ui::theme::palette().primary_dark.r(), crate::ui::theme::palette().primary_dark.g(), crate::ui::theme::palette().primary_dark.b(), alpha))
            } else {
                Stroke::new(1.0_f32, crate::ui::theme::palette().border_subtle)
            };
            let stroke_inset = border_stroke.width * 0.5_f32;
            let stroke_rect = art_rect.shrink(stroke_inset);
            let stroke_rounding = CornerRadius::same(((12.0_f32 - stroke_inset).max(0.0).round()) as u8);
            painter.rect_stroke(stroke_rect, stroke_rounding, border_stroke, egui::StrokeKind::Inside);

            // ── 5. Provider Badge (e.g. YouTube) ──
            if let Some(badge) = self.provider_badge {
                let badge_h = 18.0_f32;
                let badge_w = 58.0_f32;
                let badge_rect = Rect::from_min_size(
                    pos2(art_rect.min.x + 8.0_f32, art_rect.max.y - badge_h - 8.0_f32),
                    vec2(badge_w, badge_h),
                );

                // SvelteKit: background: rgba(18, 18, 20, 0.75); border: 1px solid rgba(255, 255, 255, 0.1); color: #D4A86E;
                painter.rect_filled(
                    badge_rect,
                    CornerRadius::same(6),
                    Color32::from_rgba_unmultiplied(18, 18, 20, 190),
                );
                painter.rect_stroke(
                    badge_rect,
                    CornerRadius::same(6),
                    Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 25)),
                    egui::StrokeKind::Inside,
                );
                painter.text(
                    badge_rect.center(),
                    Align2::CENTER_CENTER,
                    badge.to_uppercase(),
                    FontId::proportional(10.0_f32),
                    Color32::from_rgb(212, 168, 110),
                );
            }

            // ── 6. Center Play Button Overlay (CardPlayButton.svelte 1:1) ──
            let play_btn_center = art_rect.center();
            let play_btn_radius = 21.0_f32; // 42px diameter (size-md)
            let play_btn_rect = Rect::from_center_size(
                play_btn_center,
                vec2(play_btn_radius * 2.0_f32, play_btn_radius * 2.0_f32),
            );
            let play_btn_hovered = ui.rect_contains_pointer(play_btn_rect) && card_hovered;

            if hover_alpha > 0.0_f32 {
                // SvelteKit play-overlay: background: rgba(0, 0, 0, 0.35); backdrop-filter: blur(2px);
                let overlay_alpha = (60.0_f32 * hover_alpha) as u8;
                painter.rect_filled(
                    art_rect,
                    CornerRadius::same(12),
                    Color32::from_rgba_unmultiplied(0, 0, 0, overlay_alpha),
                );

                // Button Scale: spring bounce-in from hover_anim, 1.08x on direct hover
                let btn_scale = (if play_btn_hovered { 1.08_f32 } else { 1.0_f32 })
                    * (0.85_f32 + 0.15_f32 * hover_anim).max(0.5);
                let r = play_btn_radius * btn_scale;

                // Play Button Drop Shadow: 0 4px 16px rgba(0, 0, 0, 0.5)
                let shadow_center = pos2(play_btn_center.x, play_btn_center.y + 3.0_f32);
                let shadow_alpha = (130.0_f32 * hover_alpha) as u8;
                painter.circle_filled(
                    shadow_center,
                    r + 2.0_f32,
                    Color32::from_rgba_unmultiplied(0, 0, 0, shadow_alpha),
                );

                // Button Fill: #B58E62 normal, #f3c292 on hover
                let btn_fill = if play_btn_hovered {
                    Color32::from_rgb(243, 194, 146)
                } else {
                    crate::ui::theme::palette().primary_dark
                };

                painter.circle_filled(play_btn_center, r, btn_fill);

                // Phosphor Play Icon with +1px optical centering offset (SvelteKit: .icon-optical-wrap)
                paint_icon(
                    painter,
                    icons.play_fill,
                    pos2(play_btn_center.x + 1.0_f32, play_btn_center.y),
                    18.0_f32 * btn_scale,
                    Color32::from_rgb(14, 14, 16),
                    true,
                );

                if play_btn_hovered && ui.input(|i| i.pointer.primary_clicked()) {
                    play_clicked = true;
                }
            }

            // ── 7. Liquid Like / Save Button (.liquid-like-btn 1:1) ──
            let like_btn_center = pos2(art_rect.max.x - 24.0_f32, art_rect.min.y + 24.0_f32);
            let like_btn_radius = 16.0_f32; // 32px diameter
            let like_btn_rect = Rect::from_center_size(
                like_btn_center,
                vec2(like_btn_radius * 2.0_f32, like_btn_radius * 2.0_f32),
            );
            let like_btn_hovered = ui.rect_contains_pointer(like_btn_rect) && card_hovered;

            if self.is_saved || hover_alpha > 0.0_f32 {
                // Button Scale: 1.12 on button hover, 1.0 when saved, lerp when card hovered
                let like_scale = if like_btn_hovered {
                    1.12_f32
                } else if self.is_saved {
                    1.0_f32
                } else {
                    0.85_f32 + 0.15_f32 * hover_anim
                };

                let lr = like_btn_radius * like_scale;

                // Button Fill & Border:
                // SvelteKit unliked: background: rgba(18, 20, 26, 0.85); border: 1px solid rgba(255, 255, 255, 0.12);
                // SvelteKit liked: background: rgba(45, 35, 25, 0.9); border-color: rgba(224, 184, 143, 0.35); color: #ffd285;
                let (like_fill, like_stroke) = if self.is_saved {
                    (
                        Color32::from_rgba_unmultiplied(45, 35, 25, 230),
                        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(224, 184, 143, 90)),
                    )
                } else if self.is_glassy {
                    (
                        Color32::from_rgba_unmultiplied(255, 255, 255, 20),
                        Stroke::new(1.5_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 36)),
                    )
                } else if like_btn_hovered {
                    (
                        Color32::from_rgba_unmultiplied(30, 32, 40, 242),
                        Stroke::new(1.0_f32, crate::ui::theme::palette().primary_dark),
                    )
                } else {
                    (
                        Color32::from_rgba_unmultiplied(18, 20, 26, 216),
                        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 30)),
                    )
                };

                // Drop shadow
                painter.circle_filled(
                    pos2(like_btn_center.x, like_btn_center.y + 2.0_f32),
                    lr + 1.0_f32,
                    Color32::from_rgba_unmultiplied(0, 0, 0, 110),
                );

                painter.circle_filled(like_btn_center, lr, like_fill);
                painter.circle_stroke(like_btn_center, lr, like_stroke);

                // Genuine Phosphor Heart Icon: filled #ffd285 when liked, bold white when unliked
                let (heart_glyph, heart_fill) = if self.is_saved { (icons.heart_fill, true) } else { (icons.heart_bold, false) };
                let heart_tint = if self.is_saved { crate::ui::theme::palette().primary_glow } else { Color32::WHITE };
                paint_icon(
                    painter,
                    heart_glyph,
                    like_btn_center,
                    16.0_f32 * like_scale,
                    heart_tint,
                    heart_fill,
                );

                if like_btn_hovered && ui.input(|i| i.pointer.primary_clicked()) {
                    like_clicked = true;
                }
            }

            // ── 8. Typography (SvelteKit .card-info 1:1) ──
            let text_top = art_rect.bottom() + 8.0_f32;

            // Title: font-size: 0.88rem (~14px), font-weight: 600, color: #fff
            let title_trunc = truncate_to_width(self.title, card_w, 14.0_f32);
            painter.text(
                pos2(rect.min.x, text_top),
                Align2::LEFT_TOP,
                title_trunc,
                FontId::proportional(14.0_f32),
                crate::ui::theme::palette().text_1,
            );

            // Artist: font-size: 0.78rem (~12.5px), color: rgba(255, 255, 255, 0.55), gap: 3.5px
            let artist_trunc = truncate_to_width(self.artist, card_w, 12.5_f32);
            painter.text(
                pos2(rect.min.x, text_top + 18.0_f32),
                Align2::LEFT_TOP,
                artist_trunc,
                FontId::proportional(12.5_f32),
                crate::ui::theme::palette().text_2,
            );
        }

        AlbumCardResponse {
            response,
            play_clicked,
            like_clicked,
        }
    }
}

// ── Width-Based Dynamic Ellipsis Truncation ───────────────────────────────────

fn truncate_to_width(text: &str, max_width: f32, font_size: f32) -> String {
    let approx_char_w = font_size * 0.53_f32;
    let max_chars = (max_width / approx_char_w).max(4.0_f32) as usize;
    if text.chars().count() > max_chars {
        let truncated: String = text.chars().take(max_chars.saturating_sub(1)).collect();
        format!("{truncated}…")
    } else {
        text.to_string()
    }
}

// ── Unit Tests ────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_album_card_builder() {
        let card = AlbumCard::new("test_album_1", "Abbey Road", "The Beatles")
            .selected(true)
            .saved(true)
            .provider_badge(Some("YouTube"));

        assert_eq!(card.title, "Abbey Road");
        assert_eq!(card.artist, "The Beatles");
        assert!(card.selected);
        assert!(card.is_saved);
        assert_eq!(card.provider_badge, Some("YouTube"));
    }

    #[test]
    fn test_truncate_to_width() {
        assert_eq!(truncate_to_width("Abbey Road", 200.0, 14.0), "Abbey Road");
        let long_title = "The Dark Side of the Moon 50th Anniversary Collector's Edition";
        let truncated = truncate_to_width(long_title, 100.0, 14.0);
        assert!(truncated.ends_with('…'));
    }

    #[test]
    fn test_album_card_glassy_builder() {
        let ctx = egui::Context::default();
        crate::ui::glass::set_ambient_glass_enabled(&ctx, false);
        let card = AlbumCard::new("test", "Title", "Artist").glassy(&ctx);
        assert!(!card.is_glassy);

        crate::ui::glass::set_ambient_glass_enabled(&ctx, true);
        let card_glassy = AlbumCard::new("test", "Title", "Artist").glassy(&ctx);
        assert!(card_glassy.is_glassy);

        let card_explicit = AlbumCard::new("test", "Title", "Artist").set_glassy(true);
        assert!(card_explicit.is_glassy);
    }

    #[test]
    fn test_album_card_stroke_inset_bounds() {
        let card_w = 200.0_f32;
        let card_h = card_w + 48.0_f32;
        let rect = Rect::from_min_size(pos2(10.0, 20.0), vec2(card_w, card_h));
        let art_rect = Rect::from_min_size(rect.min, vec2(card_w, card_w));

        let border_stroke = Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 20));
        let stroke_inset = border_stroke.width * 0.5_f32;
        let stroke_rect = art_rect.shrink(stroke_inset);

        // Outside edge of stroke tessellated by epaint expands by stroke_inset:
        let outer_stroke_bounds = stroke_rect.expand(stroke_inset);
        assert_eq!(outer_stroke_bounds.min, art_rect.min);
        assert_eq!(outer_stroke_bounds.max, art_rect.max);

        // Crucial: outer stroke bounds must never exceed rect boundaries, preventing clip_rect clipping
        assert!(rect.contains_rect(outer_stroke_bounds));
    }
}
