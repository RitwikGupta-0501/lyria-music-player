//! Standardized platform-wide `PlaylistCard` widget.
//!
//! Uses the Search Results playlist card design (`10px` outer card frame, `8px` inner padding,
//! responsive square artwork with rounded corners, hover/saved heart badge, and clipped
//! title/subtitle) themed dynamically via `crate::ui::theme::palette()`.

use egui::{
    pos2, vec2, Align2, Color32, CornerRadius, FontId, Rect, Sense, Stroke, TextureHandle, Ui,
};

use crate::ui::home::paint_rounded_texture;
use crate::ui::home::shelves::render_hover_heart_badge_glyphs;
use crate::ui::theme;

#[derive(Default, Clone, Copy)]
pub struct PlaylistCardResponse {
    pub card_clicked: bool,
    pub play_clicked: bool,
    pub heart_clicked: bool,
}

pub struct PlaylistCard<'a> {
    id_salt: String,
    title: &'a str,
    subtitle: &'a str,
    cover_texture: Option<&'a TextureHandle>,
    is_saved: bool,
    show_heart: bool,
    selected: bool,
}

impl<'a> PlaylistCard<'a> {
    pub fn new(id_salt: impl Into<String>, title: &'a str, subtitle: &'a str) -> Self {
        Self {
            id_salt: id_salt.into(),
            title,
            subtitle,
            cover_texture: None,
            is_saved: false,
            show_heart: false,
            selected: false,
        }
    }

    pub fn cover_texture(mut self, texture: Option<&'a TextureHandle>) -> Self {
        self.cover_texture = texture;
        self
    }

    pub fn saved(mut self, is_saved: bool) -> Self {
        self.is_saved = is_saved;
        self
    }

    pub fn show_heart(mut self, show: bool) -> Self {
        self.show_heart = show;
        self
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    pub fn card_height(width: f32) -> f32 {
        let pad = 8.0_f32;
        let art_size = (width - pad * 2.0).max(60.0);
        pad + art_size + 48.0
    }

    pub fn show(self, ui: &mut Ui, width: f32) -> PlaylistCardResponse {
        let p = theme::palette();
        let pad = 8.0_f32;
        let art_size = (width - pad * 2.0).max(60.0);
        let height = pad + art_size + 48.0;

        let (card_rect, resp) = ui.allocate_exact_size(vec2(width, height), Sense::click());
        if !ui.is_rect_visible(card_rect) {
            return PlaylistCardResponse {
                card_clicked: resp.clicked(),
                play_clicked: false,
                heart_clicked: false,
            };
        }
        let is_hovered = resp.hovered();
        if is_hovered {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }

        let bg = if is_hovered {
            p.surface_hover
        } else {
            p.surface_elevated
        };
        let stroke = if self.selected {
            Stroke::new(1.5_f32, p.primary)
        } else if is_hovered {
            Stroke::new(1.0_f32, p.primary_tint(120))
        } else {
            Stroke::new(1.0_f32, p.border_subtle)
        };

        ui.painter().rect_filled(card_rect, 10.0, bg);
        ui.painter()
            .rect_stroke(card_rect, 10.0, stroke, egui::StrokeKind::Inside);

        let art_rect = Rect::from_min_size(
            pos2(card_rect.left() + pad, card_rect.top() + pad),
            vec2(art_size, art_size),
        );

        if let Some(tex) = self.cover_texture {
            paint_rounded_texture(ui.painter(), art_rect, tex.id(), 6.0, Color32::WHITE);
        } else {
            ui.painter()
                .rect_filled(art_rect, CornerRadius::same(6), p.surface);
            ui.painter().text(
                art_rect.center(),
                Align2::CENTER_CENTER,
                egui_phosphor::regular::PLAYLIST,
                FontId::proportional((art_size * 0.24).clamp(24.0, 38.0)),
                p.text_3,
            );
        }
        ui.painter().rect_stroke(
            art_rect,
            CornerRadius::same(6),
            Stroke::new(1.0_f32, p.border_subtle),
            egui::StrokeKind::Inside,
        );

        // Hover play circle button (bottom-left/center)
        let mut play_clicked = false;
        if is_hovered {
            let play_center = art_rect.center();
            let play_radius = 20.0_f32;
            let play_rect =
                Rect::from_center_size(play_center, vec2(play_radius * 2.0, play_radius * 2.0));
            ui.painter()
                .circle_filled(play_center, play_radius, p.primary);
            ui.painter().text(
                play_center,
                Align2::CENTER_CENTER,
                egui_phosphor::fill::PLAY,
                FontId::new(15.0, egui::FontFamily::Name("phosphor-fill".into())),
                p.bg_app,
            );
            if ui.rect_contains_pointer(play_rect) && ui.input(|i| i.pointer.primary_clicked()) {
                play_clicked = true;
            }
        }

        let heart_clicked = if self.show_heart {
            render_hover_heart_badge_glyphs(
                ui,
                art_rect,
                ("pl_card_heart", &self.id_salt),
                self.is_saved,
                is_hovered,
                egui_phosphor::regular::HEART,
                egui_phosphor::fill::HEART,
                "Save playlist to library",
                "Remove playlist from library",
            )
        } else {
            false
        };

        // Typography (clipped inside card bounds)
        let meta_y = art_rect.bottom() + 8.0;
        let meta_clip = Rect::from_min_max(
            pos2(card_rect.left() + pad, meta_y - 2.0),
            pos2(card_rect.right() - pad, card_rect.bottom() - 4.0),
        )
        .intersect(ui.clip_rect());
        let tp = ui.painter().with_clip_rect(meta_clip);

        let max_title = ((width - pad * 2.0) / 7.2).floor().max(8.0) as usize;
        let max_sub = ((width - pad * 2.0) / 6.4).floor().max(8.0) as usize;
        let title_galley =
            tp.layout_no_wrap(truncate_chars(self.title, max_title), FontId::proportional(13.0), p.text_1);
        tp.galley(pos2(card_rect.left() + pad, meta_y), title_galley, p.text_1);

        let sub_galley =
            tp.layout_no_wrap(truncate_chars(self.subtitle, max_sub), FontId::proportional(11.0), p.text_2);
        tp.galley(pos2(card_rect.left() + pad, meta_y + 17.0), sub_galley, p.text_2);

        PlaylistCardResponse {
            card_clicked: resp.clicked() && !play_clicked && !heart_clicked,
            play_clicked,
            heart_clicked,
        }
    }
}

fn truncate_chars(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(max_chars.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}
