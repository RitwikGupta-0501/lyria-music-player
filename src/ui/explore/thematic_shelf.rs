use egui::{pos2, vec2, Align2, Color32, FontId, Rect, ScrollArea, Sense, Stroke, Ui};
use lyria_core::providers::AlbumItem;
use lyria_core::AppState;

use super::image_cache::RemoteImageCache;
use super::state::{play_album_item_helper, ExploreIcons, ExploreState};
use crate::ui::player_bar::paint_icon;
use crate::ui::theme::{ACCENT_AMBER, TEXT_MUTED, TEXT_PRIMARY};

pub fn render_thematic_shelf(
    ui: &mut Ui,
    state: &AppState,
    explore_state: &mut ExploreState,
    icons: &ExploreIcons,
    image_cache: &mut RemoteImageCache,
) {
    let width = ui.available_width();

    // Section Header Row
    let header_h = 36.0_f32;
    let (header_rect, _) = ui.allocate_exact_size(vec2(width, header_h), Sense::hover());

    let icon_rect = Rect::from_center_size(
        pos2(header_rect.left() + 12.0, header_rect.center().y),
        vec2(20.0, 20.0),
    );
    paint_icon(ui.painter(), icons.disc, icon_rect, ACCENT_AMBER);

    ui.painter().text(
        pos2(header_rect.left() + 28.0, header_rect.center().y),
        Align2::LEFT_CENTER,
        "Trending Albums",
        FontId::proportional(19.0),
        TEXT_PRIMARY,
    );

    ui.add_space(10.0);

    let card_w = 176.0_f32;
    let card_h = 240.0_f32;
    let gap = 16.0_f32;

    let albums: Vec<AlbumItem> = explore_state.trending_albums.clone();
    if albums.is_empty() {
        return;
    }
    let fallback_provider = explore_state.fallback_provider().to_string();

    ScrollArea::horizontal()
        .id_salt("trending_albums_horizontal_shelf")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing = vec2(gap, 0.0);
                for album in albums.iter() {
                    ui.allocate_ui(vec2(card_w, card_h), |ui| {
                        render_shelf_album_card(
                            ui,
                            state,
                            album,
                            &fallback_provider,
                            icons,
                            image_cache,
                            card_w,
                            card_h,
                        );
                    });
                }
            });
        });
}

#[allow(clippy::too_many_arguments)]
fn render_shelf_album_card(
    ui: &mut Ui,
    state: &AppState,
    album: &AlbumItem,
    fallback_provider: &str,
    icons: &ExploreIcons,
    image_cache: &mut RemoteImageCache,
    width: f32,
    height: f32,
) {
    let (card_rect, resp) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    let is_hovered = resp.hovered();

    let bg_color = if is_hovered {
        Color32::from_rgba_unmultiplied(28, 28, 34, 210)
    } else {
        Color32::from_rgba_unmultiplied(18, 18, 22, 150)
    };

    let stroke = if is_hovered {
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(181, 142, 98, 110))
    } else {
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 18))
    };

    ui.painter().rect_filled(card_rect, 10.0, bg_color);
    ui.painter().rect_stroke(card_rect, 10.0, stroke, egui::StrokeKind::Inside);

    // Square Artwork Container
    let pad = 8.0_f32;
    let art_size = width - pad * 2.0;
    let art_rect = Rect::from_min_size(
        pos2(card_rect.left() + pad, card_rect.top() + pad),
        vec2(art_size, art_size),
    );

    let mut painted_art = false;
    if let Some(url) = &album.cover_art_url {
        if let Some(tex) = image_cache.get_or_request(ui.ctx(), url) {
            ui.painter().image(
                tex.id(),
                art_rect,
                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                Color32::WHITE,
            );
            painted_art = true;
        }
    }

    if !painted_art {
        ui.painter().rect_filled(art_rect, 6.0, Color32::from_rgb(26, 26, 30));
        paint_icon(
            ui.painter(),
            icons.disc,
            Rect::from_center_size(art_rect.center(), vec2(36.0, 36.0)),
            Color32::from_rgba_unmultiplied(255, 255, 255, 50),
        );
    }

    ui.painter().rect_stroke(
        art_rect,
        6.0,
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 20)),
        egui::StrokeKind::Inside,
    );

    // Hover Play Action Button on Art
    let play_btn_size = 36.0_f32;
    let play_btn_rect = Rect::from_min_size(
        pos2(art_rect.right() - play_btn_size - 8.0, art_rect.bottom() - play_btn_size - 8.0),
        vec2(play_btn_size, play_btn_size),
    );

    if is_hovered {
        ui.painter().circle_filled(play_btn_rect.center(), play_btn_size / 2.0, ACCENT_AMBER);
        paint_icon(
            ui.painter(),
            icons.disc,
            Rect::from_center_size(play_btn_rect.center(), vec2(18.0, 18.0)),
            Color32::BLACK,
        );
    }

    // Title & Artist
    let meta_y = art_rect.bottom() + 10.0;
    let title_font = FontId::proportional(13.5);
    let title_galley = ui.painter().layout_no_wrap(
        album.title.clone(),
        title_font.clone(),
        TEXT_PRIMARY,
    );
    ui.painter().galley(pos2(card_rect.left() + pad + 2.0, meta_y), title_galley, TEXT_PRIMARY);

    let artist_font = FontId::proportional(11.5);
    let artist_galley = ui.painter().layout_no_wrap(
        album.artist.clone(),
        artist_font.clone(),
        TEXT_MUTED,
    );
    ui.painter().galley(pos2(card_rect.left() + pad + 2.0, meta_y + 18.0), artist_galley, TEXT_MUTED);

    if resp.clicked() {
        play_album_item_helper(state, album, fallback_provider);
    }
}
