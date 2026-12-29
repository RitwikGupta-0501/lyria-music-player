use egui::{pos2, vec2, Align2, Color32, CornerRadius, FontId, Rect, RichText, ScrollArea, Sense, Stroke, Ui};
use lyria_core::providers::{
    AlbumItem, ArtistItem, EditorialSpotlight, ModuleItem, ModuleLayout, PlaylistItem, TrackResult,
};
use lyria_core::AppState;

use crate::ui::album_card::AlbumCard;
use crate::ui::components::culled_card;
use crate::ui::explore::image_cache::RemoteImageCache;
use crate::ui::explore::state::{play_album_item_helper, play_track_result_helper};
use crate::ui::home::icons::HomeIcons;
use crate::ui::home::paint_rounded_texture;
use crate::ui::home::state::{HomeExtensionShelf, HomeViewState};
use crate::ui::playlist_card::PlaylistCard;

const CARD_W: f32 = 176.0;
const CARD_GAP: f32 = 16.0;

pub fn render_extension_shelves(
    ui: &mut Ui,
    state: &AppState,
    home_state: &HomeViewState,
    icons: &HomeIcons,
    image_cache: &mut RemoteImageCache,
) {
    if home_state.extension_shelves.is_empty() {
        return;
    }

    let hidden_cache_id = egui::Id::unique("hidden_home_extensions_cache");
    let hidden_set: std::collections::HashSet<String> = ui
        .ctx()
        .data(|d| d.get_temp(hidden_cache_id))
        .unwrap_or_default();

    let visible: Vec<&HomeExtensionShelf> = home_state
        .extension_shelves
        .iter()
        .filter(|s| !hidden_set.contains(&s.provider_id) && !s.items.is_empty())
        .collect();

    if visible.is_empty() {
        return;
    }

    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing = vec2(0.0, 36.0);
        for shelf in visible {
            render_single_shelf(ui, state, shelf, icons, image_cache);
        }
    });
}

fn render_single_shelf(
    ui: &mut Ui,
    state: &AppState,
    shelf: &HomeExtensionShelf,
    icons: &HomeIcons,
    image_cache: &mut RemoteImageCache,
) {
    let p = crate::ui::theme::palette();

    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing = vec2(0.0, 14.0);

        // Section Header + Provider Attribution Pill
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 0.0);
            let (icon_rect, _) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::hover());
            ui.painter().text(
                icon_rect.center(),
                Align2::CENTER_CENTER,
                icons.broadcast,
                FontId::proportional(18.0),
                p.primary,
            );
            ui.label(
                RichText::new(&shelf.title)
                    .size(20.0)
                    .strong()
                    .color(p.text_1),
            );
            ui.add_space(4.0);
            egui::Frame::NONE
                .fill(p.surface_elevated)
                .stroke(Stroke::new(1.0_f32, p.border_subtle))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(egui::Margin::symmetric(8, 2))
                .show(ui, |ui| {
                    ui.label(
                        RichText::new(format!("via {}", shelf.provider_name))
                            .size(11.0)
                            .color(p.text_2),
                    );
                });
        });

        if let Some(sub) = shelf.subtitle.as_deref().filter(|s| !s.trim().is_empty()) {
            ui.add_space(-8.0);
            ui.label(RichText::new(sub).size(12.5).color(p.text_2));
        }

        // Dispatch by closed ModuleLayout enum
        match shelf.layout {
            ModuleLayout::List | ModuleLayout::Chart4Row => {
                render_list_shelf(ui, state, shelf, image_cache);
            }
            ModuleLayout::Grid => {
                render_grid_shelf(ui, state, shelf, image_cache);
            }
            ModuleLayout::Carousel | ModuleLayout::GenreCloud | ModuleLayout::Unknown => {
                render_carousel_shelf(ui, state, shelf, image_cache);
            }
        }
    });
}

fn render_carousel_shelf(
    ui: &mut Ui,
    state: &AppState,
    shelf: &HomeExtensionShelf,
    image_cache: &mut RemoteImageCache,
) {
    let scroll_id = format!("home_ext_carousel_{}_{}", shelf.provider_id, shelf.module_id);
    ScrollArea::horizontal()
        .id_salt(scroll_id)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing = vec2(CARD_GAP, 0.0);
                for (idx, item) in shelf.items.iter().enumerate() {
                    render_module_card(ui, state, shelf, idx, item, image_cache);
                }
            });
        });
}

fn render_grid_shelf(
    ui: &mut Ui,
    state: &AppState,
    shelf: &HomeExtensionShelf,
    image_cache: &mut RemoteImageCache,
) {
    let avail_w = ui.available_width().max(CARD_W);
    let cols = ((avail_w + CARD_GAP) / (CARD_W + CARD_GAP)).floor().max(1.0) as usize;
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing = vec2(0.0, CARD_GAP);
        for (row_idx, chunk) in shelf.items.chunks(cols).enumerate() {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing = vec2(CARD_GAP, 0.0);
                for (col_idx, item) in chunk.iter().enumerate() {
                    let idx = row_idx * cols + col_idx;
                    render_module_card(ui, state, shelf, idx, item, image_cache);
                }
            });
        }
    });
}

fn render_module_card(
    ui: &mut Ui,
    state: &AppState,
    shelf: &HomeExtensionShelf,
    idx: usize,
    item: &ModuleItem,
    image_cache: &mut RemoteImageCache,
) {
    let key = format!("ext_{}_{}_{}", shelf.provider_id, shelf.module_id, idx);
    match item {
        ModuleItem::Album(album) => {
            render_album_card(ui, state, &key, album, &shelf.provider_id, image_cache);
        }
        ModuleItem::Playlist(playlist) => {
            render_playlist_card(ui, state, &key, playlist, &shelf.provider_id, image_cache);
        }
        ModuleItem::Track(track) => {
            render_track_card(ui, state, &key, track, &shelf.provider_id, image_cache);
        }
        ModuleItem::Artist(artist) => {
            render_artist_card(ui, artist, image_cache);
        }
        ModuleItem::Spotlight(spotlight) => {
            render_spotlight_card(ui, state, spotlight, &shelf.provider_id, image_cache);
        }
        ModuleItem::Shelf(inner) => {
            for (sub_idx, pl) in inner.items.iter().take(4).enumerate() {
                let sub_key = format!("{key}_{sub_idx}");
                render_playlist_card(ui, state, &sub_key, pl, &shelf.provider_id, image_cache);
            }
        }
        ModuleItem::Genre(_) => {}
    }
}

fn render_album_card(
    ui: &mut Ui,
    state: &AppState,
    id_key: &str,
    album: &AlbumItem,
    provider_id: &str,
    image_cache: &mut RemoteImageCache,
) {
    let card_h = CARD_W + 48.0;
    culled_card(ui, vec2(CARD_W, card_h), Sense::hover(), |ui, rect, _| {
        let tex = album
            .cover_art_url
            .as_deref()
            .and_then(|url| image_cache.get_or_request(ui.ctx(), url));
        let mut clicked = false;
        ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
            let resp = AlbumCard::new(id_key, &album.title, &album.artist)
                .cover_texture(tex)
                .glassy(ui.ctx())
                .show(ui, CARD_W);
            clicked = resp.clicked() || resp.play_clicked;
        });
        if clicked {
            play_album_item_helper(state, album, provider_id);
        }
    });
}

fn render_playlist_card(
    ui: &mut Ui,
    state: &AppState,
    id_key: &str,
    playlist: &PlaylistItem,
    provider_id: &str,
    image_cache: &mut RemoteImageCache,
) {
    let card_h = CARD_W + 48.0;
    let subtitle = playlist.author.as_deref().unwrap_or("Playlist");
    culled_card(ui, vec2(CARD_W, card_h), Sense::hover(), |ui, rect, _| {
        let tex = playlist
            .cover_art_url
            .as_deref()
            .and_then(|url| image_cache.get_or_request(ui.ctx(), url));
        let mut clicked = false;
        ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
            let resp = PlaylistCard::new(id_key, &playlist.title, subtitle)
                .cover_texture(tex)
                .show(ui, CARD_W);
            clicked = resp.card_clicked || resp.play_clicked;
        });
        if clicked {
            let album_proxy = AlbumItem {
                id: playlist.id.clone(),
                title: playlist.title.clone(),
                artist: subtitle.to_string(),
                cover_art_url: playlist.cover_art_url.clone(),
                year: None,
                provider_id: playlist.provider_id.clone(),
            };
            play_album_item_helper(state, &album_proxy, provider_id);
        }
    });
}

fn render_track_card(
    ui: &mut Ui,
    state: &AppState,
    id_key: &str,
    track: &TrackResult,
    provider_id: &str,
    image_cache: &mut RemoteImageCache,
) {
    let card_h = CARD_W + 48.0;
    culled_card(ui, vec2(CARD_W, card_h), Sense::hover(), |ui, rect, _| {
        let tex = track
            .cover_art_url
            .as_deref()
            .and_then(|url| image_cache.get_or_request(ui.ctx(), url));
        let mut clicked = false;
        ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
            let resp = AlbumCard::new(id_key, &track.title, &track.artist)
                .cover_texture(tex)
                .glassy(ui.ctx())
                .show(ui, CARD_W);
            clicked = resp.clicked() || resp.play_clicked;
        });
        if clicked {
            play_track_result_helper(state, track, provider_id);
        }
    });
}

fn render_artist_card(
    ui: &mut Ui,
    artist: &ArtistItem,
    image_cache: &mut RemoteImageCache,
) {
    let p = crate::ui::theme::palette();
    let card_w = 152.0_f32;
    let card_h = card_w + 40.0;
    culled_card(ui, vec2(card_w, card_h), Sense::hover(), |ui, rect, _| {
        let avatar_r = (card_w - 24.0) * 0.5;
        let center = pos2(rect.center().x, rect.top() + avatar_r + 6.0);
        let tex = artist
            .avatar_url
            .as_deref()
            .and_then(|url| image_cache.get_or_request(ui.ctx(), url));
        if let Some(t) = tex {
            let img_rect = Rect::from_center_size(center, vec2(avatar_r * 2.0, avatar_r * 2.0));
            paint_rounded_texture(ui.painter(), img_rect, t.id(), avatar_r, Color32::WHITE);
        } else {
            ui.painter().circle_filled(center, avatar_r, p.surface_elevated);
            ui.painter().text(
                center,
                Align2::CENTER_CENTER,
                egui_phosphor::regular::USER,
                FontId::proportional(34.0),
                p.text_3,
            );
        }
        ui.painter()
            .circle_stroke(center, avatar_r, Stroke::new(1.0_f32, p.border_subtle));

        let mut job = egui::text::LayoutJob::single_section(
            artist.name.clone(),
            egui::TextFormat::simple(FontId::proportional(13.0), p.text_1),
        );
        job.wrap = egui::text::TextWrapping {
            max_width: card_w - 8.0,
            max_rows: 1,
            break_anywhere: true,
            overflow_character: Some('…'),
        };
        let galley = ui.painter().layout_job(job);
        let text_pos = pos2(
            rect.center().x - galley.size().x * 0.5,
            center.y + avatar_r + 10.0,
        );
        ui.painter().galley(text_pos, galley, p.text_1);
    });
}

fn render_spotlight_card(
    ui: &mut Ui,
    state: &AppState,
    spotlight: &EditorialSpotlight,
    provider_id: &str,
    image_cache: &mut RemoteImageCache,
) {
    let p = crate::ui::theme::palette();
    let card_w = 340.0_f32;
    let card_h = 180.0_f32;
    culled_card(ui, vec2(card_w, card_h), Sense::click(), |ui, rect, resp| {
        let hovered = resp.hovered();
        let bg = if hovered { p.surface_hover } else { p.surface_elevated };
        let border = if hovered { p.border_strong } else { p.border_subtle };

        ui.painter().rect_filled(rect, CornerRadius::same(12), bg);
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(12),
            Stroke::new(1.0_f32, border),
            egui::StrokeKind::Inside,
        );

        let art_size = card_h - 24.0;
        let art_rect = Rect::from_min_size(pos2(rect.left() + 12.0, rect.top() + 12.0), vec2(art_size, art_size));
        if let Some(url) = spotlight.cover_art_url.as_deref() {
            if let Some(tex) = image_cache.get_or_request(ui.ctx(), url) {
                paint_rounded_texture(ui.painter(), art_rect, tex.id(), 8.0, Color32::WHITE);
            } else {
                ui.painter().rect_filled(art_rect, CornerRadius::same(8), p.surface);
            }
        } else {
            ui.painter().rect_filled(art_rect, CornerRadius::same(8), p.surface);
        }

        let text_left = art_rect.right() + 14.0;
        let text_w = (rect.right() - text_left - 12.0).max(40.0);
        let clip = Rect::from_min_max(pos2(text_left, rect.top() + 14.0), pos2(rect.right() - 12.0, rect.bottom() - 14.0))
            .intersect(ui.clip_rect());
        let painter = ui.painter().with_clip_rect(clip);

        painter.text(
            pos2(text_left, rect.top() + 20.0),
            Align2::LEFT_TOP,
            "FEATURED",
            FontId::proportional(10.0),
            p.primary,
        );

        let mut title_job = egui::text::LayoutJob::single_section(
            spotlight.title.clone(),
            egui::TextFormat::simple(FontId::proportional(16.0), p.text_1),
        );
        title_job.wrap = egui::text::TextWrapping {
            max_width: text_w,
            max_rows: 2,
            break_anywhere: false,
            overflow_character: Some('…'),
        };
        let title_galley = painter.layout_job(title_job);
        let title_h = title_galley.size().y;
        painter.galley(pos2(text_left, rect.top() + 38.0), title_galley, p.text_1);

        let mut artist_job = egui::text::LayoutJob::single_section(
            spotlight.artist.clone(),
            egui::TextFormat::simple(FontId::proportional(12.5), p.text_2),
        );
        artist_job.wrap = egui::text::TextWrapping {
            max_width: text_w,
            max_rows: 1,
            break_anywhere: true,
            overflow_character: Some('…'),
        };
        let artist_galley = painter.layout_job(artist_job);
        painter.galley(pos2(text_left, rect.top() + 44.0 + title_h), artist_galley, p.text_2);

        if let Some(desc) = spotlight.description.as_deref() {
            let mut desc_job = egui::text::LayoutJob::single_section(
                desc.to_string(),
                egui::TextFormat::simple(FontId::proportional(11.5), p.text_3),
            );
            desc_job.wrap = egui::text::TextWrapping {
                max_width: text_w,
                max_rows: 2,
                break_anywhere: false,
                overflow_character: Some('…'),
            };
            let desc_galley = painter.layout_job(desc_job);
            painter.galley(pos2(text_left, rect.bottom() - 42.0), desc_galley, p.text_3);
        }

        if resp.clicked() {
            let album_proxy = AlbumItem {
                id: spotlight.id.clone(),
                title: spotlight.title.clone(),
                artist: spotlight.artist.clone(),
                cover_art_url: spotlight.cover_art_url.clone(),
                year: spotlight.release_year.clone(),
                provider_id: spotlight.provider_id.clone(),
            };
            play_album_item_helper(state, &album_proxy, provider_id);
        }
    });
}

fn render_list_shelf(
    ui: &mut Ui,
    state: &AppState,
    shelf: &HomeExtensionShelf,
    image_cache: &mut RemoteImageCache,
) {
    let p = crate::ui::theme::palette();
    egui::Frame::NONE
        .fill(p.surface_elevated)
        .stroke(Stroke::new(1.0_f32, p.border_subtle))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(egui::Margin::symmetric(10, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            for item in &shelf.items {
                if let ModuleItem::Track(track) = item {
                    let row_h = 46.0_f32;
                    let row_w = ui.available_width();
                    let (rect, resp) = ui.allocate_exact_size(vec2(row_w, row_h), Sense::click());
                    if !ui.is_rect_visible(rect) {
                        continue;
                    }
                    if resp.hovered() {
                        ui.painter().rect_filled(rect, CornerRadius::same(8), p.surface_hover);
                    }
                    let art_size = 36.0_f32;
                    let art_rect = Rect::from_min_size(
                        pos2(rect.left() + 6.0, rect.center().y - art_size * 0.5),
                        vec2(art_size, art_size),
                    );
                    if let Some(url) = track.cover_art_url.as_deref() {
                        if let Some(tex) = image_cache.get_or_request(ui.ctx(), url) {
                            paint_rounded_texture(ui.painter(), art_rect, tex.id(), 6.0, Color32::WHITE);
                        } else {
                            ui.painter().rect_filled(art_rect, CornerRadius::same(6), p.surface);
                        }
                    } else {
                        ui.painter().rect_filled(art_rect, CornerRadius::same(6), p.surface);
                    }

                    let meta_left = art_rect.right() + 12.0;
                    let dur_w = 48.0_f32;
                    let meta_w = (rect.right() - meta_left - dur_w - 12.0).max(24.0);
                    let meta_clip = Rect::from_min_max(
                        pos2(meta_left, rect.top()),
                        pos2(meta_left + meta_w, rect.bottom()),
                    )
                    .intersect(ui.clip_rect());
                    let painter = ui.painter().with_clip_rect(meta_clip);

                    let mut title_job = egui::text::LayoutJob::single_section(
                        track.title.clone(),
                        egui::TextFormat::simple(FontId::proportional(13.0), p.text_1),
                    );
                    title_job.wrap = egui::text::TextWrapping {
                        max_width: meta_w,
                        max_rows: 1,
                        break_anywhere: true,
                        overflow_character: Some('…'),
                    };
                    let title_galley = painter.layout_job(title_job);
                    painter.galley(pos2(meta_left, rect.center().y - 10.0), title_galley, p.text_1);

                    let mut artist_job = egui::text::LayoutJob::single_section(
                        track.artist.clone(),
                        egui::TextFormat::simple(FontId::proportional(11.5), p.text_2),
                    );
                    artist_job.wrap = egui::text::TextWrapping {
                        max_width: meta_w,
                        max_rows: 1,
                        break_anywhere: true,
                        overflow_character: Some('…'),
                    };
                    let artist_galley = painter.layout_job(artist_job);
                    painter.galley(pos2(meta_left, rect.center().y + 5.0), artist_galley, p.text_2);

                    if let Some(dur_ms) = track.duration_ms {
                        let secs = dur_ms / 1000;
                        ui.painter().text(
                            pos2(rect.right() - 12.0, rect.center().y),
                            Align2::RIGHT_CENTER,
                            format!("{}:{:02}", secs / 60, secs % 60),
                            FontId::monospace(11.5),
                            p.text_2,
                        );
                    }

                    if resp.clicked() {
                        play_track_result_helper(state, track, &shelf.provider_id);
                    }
                }
            }
        });
}
