use egui::{pos2, vec2, Align2, FontId, Rect, ScrollArea, Sense, Ui};
use lyria_core::providers::AlbumItem;
use lyria_core::AppState;

use super::image_cache::RemoteImageCache;
use super::state::{play_album_item_helper, ExploreIcons, ExploreState};
use crate::ui::player_bar::paint_icon;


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
    paint_icon(ui.painter(), icons.disc, icon_rect, crate::ui::theme::palette().primary);

    ui.painter().text(
        pos2(header_rect.left() + 28.0, header_rect.center().y),
        Align2::LEFT_CENTER,
        "Trending Albums",
        FontId::proportional(19.0),
        crate::ui::theme::palette().text_1,
    );

    ui.add_space(10.0);

    let card_w = 176.0_f32;
    let card_h = card_w + 48.0_f32;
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
                    crate::ui::components::culled_card(
                        ui,
                        vec2(card_w, card_h),
                        Sense::hover(),
                        |ui, rect, _| {
                            let tex = album
                                .cover_art_url
                                .as_deref()
                                .and_then(|url| image_cache.get_or_request(ui.ctx(), url));
                            let mut card_resp = None;
                            ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
                                let resp = crate::ui::album_card::AlbumCard::new(
                                    format!("trending_album_{}", album.id),
                                    &album.title,
                                    &album.artist,
                                )
                                .cover_texture(tex)
                                .glassy(ui.ctx())
                                .show(ui, card_w);
                                card_resp = Some(resp);
                            });
                            if let Some(resp) = card_resp {
                                if resp.clicked() || resp.play_clicked {
                                    play_album_item_helper(state, album, &fallback_provider);
                                }
                            }
                        },
                    );
                }
            });
        });
}
