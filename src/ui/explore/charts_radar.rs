use egui::{pos2, vec2, Align2, Color32, FontId, Rect, ScrollArea, Sense, Stroke, Ui};
use lyria_core::providers::TrackResult;
use lyria_core::AppState;

use super::image_cache::RemoteImageCache;
use super::state::{
    play_album_item_helper, play_track_result_helper, ChartTab, ExploreIcons, ExploreState,
};
use crate::ui::components::{render_spinner, EmptyState, ErrorState};
use crate::ui::player_bar::paint_icon;


#[allow(clippy::too_many_arguments)]
pub fn render_charts_and_radar(
    ui: &mut Ui,
    state: &AppState,
    explore_state: &mut ExploreState,
    icons: &ExploreIcons,
    image_cache: &mut RemoteImageCache,
) {
    let full_w = ui.available_width();
    let gap = 24.0_f32;

    if full_w >= 780.0 {
        // Split 58% / 42% layout
        let left_w = ((full_w - gap) * 0.58).floor();
        let right_w = full_w - gap - left_w;

        ui.horizontal_top(|ui| {
            ui.allocate_ui(vec2(left_w, ui.available_height()), |ui| {
                render_top_charts_ledger(ui, state, explore_state, icons, image_cache, left_w);
            });

            ui.add_space(gap);

            ui.allocate_ui(vec2(right_w, ui.available_height()), |ui| {
                render_new_release_radar(ui, state, explore_state, icons, image_cache, right_w);
            });
        });
    } else {
        // Stacked layout for smaller window sizes
        render_top_charts_ledger(ui, state, explore_state, icons, image_cache, full_w);
        ui.add_space(gap);
        render_new_release_radar(ui, state, explore_state, icons, image_cache, full_w);
    }
}

// ── Left Column: Top Charts Ledger ──

fn render_top_charts_ledger(
    ui: &mut Ui,
    state: &AppState,
    explore_state: &mut ExploreState,
    icons: &ExploreIcons,
    image_cache: &mut RemoteImageCache,
    width: f32,
) {
    let p = crate::ui::theme::palette();
    ui.vertical(|ui| {
        ui.set_width(width);
        // Section Header Row
        let header_h = 36.0_f32;
        let (header_rect, _) = ui.allocate_exact_size(vec2(width, header_h), Sense::hover());

        // Icon + Title
        let icon_rect = Rect::from_center_size(
            pos2(header_rect.left() + 12.0, header_rect.center().y),
            vec2(20.0, 20.0),
        );
        paint_icon(ui.painter(), icons.chart, icon_rect, p.primary);

        ui.painter().text(
            pos2(header_rect.left() + 28.0, header_rect.center().y),
            Align2::LEFT_CENTER,
            "Top Charts",
            FontId::proportional(19.0),
            p.text_1,
        );

        // Tab Pills on the right of header
        let tabs = [
            (ChartTab::Global, "Global Top 50", icons.globe),
            (ChartTab::Viral, "Trending Viral", icons.flame),
            (ChartTab::Regional, "Regional Hits", icons.map_pin),
        ];

        let mut tab_x = header_rect.right();
        let mut clicked_tab: Option<ChartTab> = None;
        for (tab, label, tab_icon) in tabs.iter().rev() {
            let is_active = explore_state.chart_tab == *tab;
            let pill_font = FontId::proportional(11.0);
            let text_w = ui.painter().layout_no_wrap(label.to_string(), pill_font.clone(), p.text_1).size().x;
            let pill_w = text_w + 32.0;
            let pill_h = 28.0_f32;
            tab_x -= pill_w;

            let pill_rect = Rect::from_min_size(
                pos2(tab_x, header_rect.center().y - pill_h / 2.0),
                vec2(pill_w, pill_h),
            );
            let pill_resp = ui.interact(pill_rect, ui.scope_id().with(label), Sense::click());

            let bg_color = if is_active {
                p.primary
            } else if pill_resp.hovered() {
                p.surface_hover
            } else {
                p.surface_elevated
            };

            let stroke = if is_active {
                Stroke::new(1.0_f32, p.primary)
            } else {
                Stroke::new(1.0_f32, p.border_subtle)
            };

            ui.painter().rect_filled(pill_rect, 14.0, bg_color);
            ui.painter().rect_stroke(pill_rect, 14.0, stroke, egui::StrokeKind::Inside);

            let fg_col = if is_active { p.accent_on_primary } else { p.text_2 };
            paint_icon(
                ui.painter(),
                tab_icon,
                Rect::from_center_size(pos2(pill_rect.left() + 13.0, pill_rect.center().y), vec2(13.0, 13.0)),
                fg_col,
            );

            ui.painter().text(
                pos2(pill_rect.left() + 24.0, pill_rect.center().y),
                Align2::LEFT_CENTER,
                *label,
                pill_font,
                fg_col,
            );

            if pill_resp.clicked() {
                clicked_tab = Some(*tab);
            }

            tab_x -= 8.0; // gap between pills
        }
        if let Some(tab) = clicked_tab {
            explore_state.select_chart_tab(state, tab, false);
        }

        ui.add_space(10.0);

        // Ledger Container
        let container_h = 440.0_f32;
        let (box_rect, _) = ui.allocate_exact_size(vec2(width, container_h), Sense::hover());

        ui.painter().rect_filled(box_rect, 12.0, p.surface_elevated);
        ui.painter().rect_stroke(
            box_rect,
            12.0,
            Stroke::new(1.0_f32, p.border_subtle),
            egui::StrokeKind::Inside,
        );

        let content_rect = box_rect.shrink(8.0);
        let mut child_ui = ui.new_child(egui::UiBuilder::new().max_rect(content_rect));

        let tracks = explore_state.current_chart_tracks().to_vec();
        let fallback_provider = explore_state.fallback_provider().to_string();

        if explore_state.is_chart_loading {
            child_ui.vertical_centered(|ui| {
                ui.add_space(150.0);
                render_spinner(ui, 24.0, crate::ui::theme::palette().primary);
                ui.add_space(10.0);
                ui.label(egui::RichText::new("Loading chart...").size(13.0).color(crate::ui::theme::palette().text_2));
            });
        } else if let Some(err) = explore_state.chart_error.clone() {
            child_ui.add_space(60.0);
            if ErrorState::render(&mut child_ui, "Failed to load chart", &err, Some("Retry")) {
                explore_state.select_chart_tab(state, explore_state.chart_tab, true);
            }
        } else if tracks.is_empty() {
            child_ui.add_space(80.0);
            EmptyState::render(
                &mut child_ui,
                Some(icons.chart),
                28.0,
                "No chart tracks available",
                Some("Switch chart tabs or refresh Explore to load tracks."),
            );
        } else {
            ScrollArea::vertical()
                .id_salt("charts_ledger_scroll")
                .auto_shrink([false, false])
                .show(&mut child_ui, |ui| {
                    ui.set_width(content_rect.width());
                    for (idx, track) in tracks.iter().take(20).enumerate() {
                        render_chart_track_row(
                            ui,
                            state,
                            track,
                            &fallback_provider,
                            idx + 1,
                            icons,
                            image_cache,
                        );
                        ui.add_space(4.0);
                    }
                });
        }
    });
}

fn render_chart_track_row(
    ui: &mut Ui,
    state: &AppState,
    track: &TrackResult,
    fallback_provider: &str,
    rank: usize,
    icons: &ExploreIcons,
    image_cache: &mut RemoteImageCache,
) {
    let row_h = 46.0_f32;
    let row_w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(vec2(row_w, row_h), Sense::click());

    let p = crate::ui::theme::palette();
    let is_hovered = resp.hovered();
    let bg_color = if is_hovered {
        p.surface_hover
    } else {
        Color32::TRANSPARENT
    };

    if is_hovered {
        ui.painter().rect_filled(rect, 8.0, bg_color);
    }

    // Rank Number
    let rank_w = 34.0_f32;
    let rank_str = format!("{:02}", rank);
    let rank_color = if rank <= 3 {
        p.primary
    } else {
        p.text_3
    };
    let rank_font = if rank <= 3 {
        FontId::proportional(14.0)
    } else {
        FontId::proportional(12.5)
    };

    ui.painter().text(
        pos2(rect.left() + rank_w / 2.0 + 4.0, rect.center().y),
        Align2::CENTER_CENTER,
        &rank_str,
        rank_font,
        rank_color,
    );

    // Track Squircle Art
    let art_size = 38.0_f32;
    let art_rect = Rect::from_min_size(
        pos2(rect.left() + rank_w + 8.0, rect.center().y - art_size / 2.0),
        vec2(art_size, art_size),
    );

    let mut painted_art = false;
    if let Some(url) = &track.cover_art_url {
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
        ui.painter().rect_filled(art_rect, 6.0, p.surface);
        paint_icon(
            ui.painter(),
            icons.music_notes,
            Rect::from_center_size(art_rect.center(), vec2(18.0, 18.0)),
            p.text_3,
        );
    }

    ui.painter().rect_stroke(
        art_rect,
        6.0,
        Stroke::new(1.0_f32, p.border_subtle),
        egui::StrokeKind::Inside,
    );

    // Hover play overlay on squircle
    if is_hovered {
        ui.painter().rect_filled(art_rect, 6.0, Color32::from_rgba_unmultiplied(0, 0, 0, 110));
        paint_icon(
            ui.painter(),
            icons.disc,
            Rect::from_center_size(art_rect.center(), vec2(16.0, 16.0)),
            crate::ui::theme::palette().primary,
        );
    }

    // Title & Artist Layout (native ellipsis truncation + clip guard against duration overlap)
    let meta_left = art_rect.right() + 12.0;
    let dur_w = 48.0_f32;
    let meta_w = (rect.right() - meta_left - dur_w - 12.0).max(24.0);
    let meta_clip = Rect::from_min_max(
        pos2(meta_left, rect.top()),
        pos2(meta_left + meta_w, rect.bottom()),
    )
    .intersect(ui.clip_rect());
    let meta_painter = ui.painter().with_clip_rect(meta_clip);

    let title_font = FontId::proportional(13.0);
    let artist_font = FontId::proportional(11.5);

    let mut title_job = egui::text::LayoutJob::single_section(
        track.title.clone(),
        egui::TextFormat::simple(title_font, p.text_1),
    );
    title_job.wrap = egui::text::TextWrapping {
        max_width: meta_w,
        max_rows: 1,
        break_anywhere: true,
        overflow_character: Some('…'),
    };
    let title_galley = meta_painter.layout_job(title_job);
    let title_pos = pos2(meta_left, rect.center().y - 10.0);
    meta_painter.galley(title_pos, title_galley, p.text_1);

    let mut artist_job = egui::text::LayoutJob::single_section(
        track.artist.clone(),
        egui::TextFormat::simple(artist_font, p.text_2),
    );
    artist_job.wrap = egui::text::TextWrapping {
        max_width: meta_w,
        max_rows: 1,
        break_anywhere: true,
        overflow_character: Some('…'),
    };
    let artist_galley = meta_painter.layout_job(artist_job);
    let artist_pos = pos2(meta_left, rect.center().y + 5.0);
    meta_painter.galley(artist_pos, artist_galley, p.text_2);

    // Duration on right
    let dur_secs = track.duration_ms.unwrap_or(210_000) / 1000;
    let dur_str = format!("{}:{:02}", dur_secs / 60, dur_secs % 60);
    ui.painter().text(
        pos2(rect.right() - 12.0, rect.center().y),
        Align2::RIGHT_CENTER,
        dur_str,
        FontId::monospace(11.5),
        crate::ui::theme::palette().text_2,
    );

    if resp.clicked() || resp.double_clicked() {
        play_track_result_helper(state, track, fallback_provider);
    }
}

// ── Right Column: New Release Radar ──

fn render_new_release_radar(
    ui: &mut Ui,
    state: &AppState,
    explore_state: &mut ExploreState,
    icons: &ExploreIcons,
    image_cache: &mut RemoteImageCache,
    width: f32,
) {
    let p = crate::ui::theme::palette();
    ui.vertical(|ui| {
        ui.set_width(width);
        // Section Header Row
        let header_h = 36.0_f32;
        let (header_rect, _) = ui.allocate_exact_size(vec2(width, header_h), Sense::hover());

        let icon_rect = Rect::from_center_size(
            pos2(header_rect.left() + 12.0, header_rect.center().y),
            vec2(20.0, 20.0),
        );
        paint_icon(ui.painter(), icons.disc, icon_rect, p.primary);

        ui.painter().text(
            pos2(header_rect.left() + 28.0, header_rect.center().y),
            Align2::LEFT_CENTER,
            "New Releases",
            FontId::proportional(19.0),
            p.text_1,
        );

        let total_albums = explore_state.new_releases.len();
        let total_pages = total_albums.div_ceil(4);
        let cur_page = explore_state.new_releases_page;

        // Chevron Controls on right
        if total_pages > 1 {
            let chevron_size = 28.0_f32;
            let next_rect = Rect::from_min_size(
                pos2(header_rect.right() - chevron_size, header_rect.center().y - chevron_size / 2.0),
                vec2(chevron_size, chevron_size),
            );
            let prev_rect = Rect::from_min_size(
                pos2(next_rect.left() - chevron_size - 6.0, header_rect.center().y - chevron_size / 2.0),
                vec2(chevron_size, chevron_size),
            );

            let prev_resp = ui.interact(prev_rect, ui.scope_id().with("nr_prev"), Sense::click());
            let next_resp = ui.interact(next_rect, ui.scope_id().with("nr_next"), Sense::click());

            let prev_can_click = cur_page > 0;
            let next_can_click = cur_page + 1 < total_pages;

            let p = crate::ui::theme::palette();
            let prev_bg = if prev_resp.hovered() && prev_can_click {
                p.surface_active
            } else {
                p.surface_elevated
            };
            let next_bg = if next_resp.hovered() && next_can_click {
                p.surface_active
            } else {
                p.surface_elevated
            };

            ui.painter().rect_filled(prev_rect, 6.0, prev_bg);
            ui.painter().rect_filled(next_rect, 6.0, next_bg);

            let prev_col = if prev_can_click { p.text_1 } else { p.text_3 };
            let next_col = if next_can_click { p.text_1 } else { p.text_3 };

            paint_icon(
                ui.painter(),
                icons.caret_left,
                Rect::from_center_size(prev_rect.center(), vec2(14.0, 14.0)),
                prev_col,
            );
            paint_icon(
                ui.painter(),
                icons.caret_right,
                Rect::from_center_size(next_rect.center(), vec2(14.0, 14.0)),
                next_col,
            );

            if prev_resp.clicked() && prev_can_click {
                explore_state.new_releases_page = cur_page.saturating_sub(1);
            }
            if next_resp.clicked() && next_can_click {
                explore_state.new_releases_page = (cur_page + 1).min(total_pages - 1);
            }
        }

        ui.add_space(10.0);

        // 2x2 Grid Layout
        if explore_state.new_releases.is_empty() {
            EmptyState::render(
                ui,
                Some(icons.disc),
                28.0,
                "No new releases",
                Some("New album releases from enabled providers will appear here."),
            );
            return;
        }

        let grid_gap = 12.0_f32;
        let col_w = ((width - grid_gap) / 2.0).floor();
        let card_h = 210.0_f32;

        let start_idx = cur_page * 4;
        let page_albums: Vec<_> = explore_state.new_releases.iter().skip(start_idx).take(4).cloned().collect();
        let fallback_provider = explore_state.fallback_provider().to_string();

        egui::Grid::new("new_releases_2x2")
            .spacing(vec2(grid_gap, grid_gap))
            .show(ui, |ui| {
                for (i, album) in page_albums.iter().enumerate() {
                    ui.allocate_ui(vec2(col_w, card_h), |ui| {
                        render_radar_album_card(
                            ui,
                            state,
                            album,
                            &fallback_provider,
                            icons,
                            image_cache,
                            col_w,
                            card_h,
                        );
                    });
                    if i % 2 == 1 {
                        ui.end_row();
                    }
                }
            });
    });
}

#[allow(clippy::too_many_arguments)]
fn render_radar_album_card(
    ui: &mut Ui,
    state: &AppState,
    album: &lyria_core::providers::AlbumItem,
    fallback_provider: &str,
    icons: &ExploreIcons,
    image_cache: &mut RemoteImageCache,
    width: f32,
    height: f32,
) {
    let p = crate::ui::theme::palette();
    let (card_rect, resp) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    let is_hovered = resp.hovered();

    let bg_color = if is_hovered {
        p.surface_hover
    } else {
        p.surface_elevated
    };

    let stroke = if is_hovered {
        Stroke::new(1.0_f32, p.primary_tint(120))
    } else {
        Stroke::new(1.0_f32, p.border_subtle)
    };

    ui.painter().rect_filled(card_rect, 10.0, bg_color);
    ui.painter().rect_stroke(card_rect, 10.0, stroke, egui::StrokeKind::Inside);

    // Square Artwork Container
    let pad = 8.0_f32;
    let art_size = (width - pad * 2.0).min(height - 54.0).max(60.0);
    let art_x = card_rect.left() + (width - art_size) * 0.5;
    let art_rect = Rect::from_min_size(
        pos2(art_x, card_rect.top() + pad),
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
        ui.painter().rect_filled(art_rect, 0.0, p.surface);
        paint_icon(
            ui.painter(),
            icons.disc,
            Rect::from_center_size(art_rect.center(), vec2(28.0, 28.0)),
            p.text_3,
        );
    }

    ui.painter().rect_stroke(
        art_rect,
        0.0,
        Stroke::new(1.0_f32, p.border_subtle),
        egui::StrokeKind::Inside,
    );

    // Hover Play Action Button on Art
    let play_btn_size = 32.0_f32;
    let play_btn_rect = Rect::from_min_size(
        pos2(art_rect.right() - play_btn_size - 6.0, art_rect.bottom() - play_btn_size - 6.0),
        vec2(play_btn_size, play_btn_size),
    );

    if is_hovered {
        ui.painter().circle_filled(play_btn_rect.center(), play_btn_size / 2.0, p.primary);
        paint_icon(
            ui.painter(),
            icons.disc,
            Rect::from_center_size(play_btn_rect.center(), vec2(16.0, 16.0)),
            p.accent_on_primary,
        );
    }

    // Title & Artist (clipped strictly within the card bounds)
    let meta_y = art_rect.bottom() + 8.0;
    let meta_clip = Rect::from_min_max(
        pos2(card_rect.left() + pad, meta_y - 2.0),
        pos2(card_rect.right() - pad, card_rect.bottom() - 4.0),
    )
    .intersect(ui.clip_rect());
    let text_painter = ui.painter().with_clip_rect(meta_clip);

    let max_title_chars = ((width - pad * 2.0) / 7.2).floor().max(8.0) as usize;
    let max_artist_chars = ((width - pad * 2.0) / 6.4).floor().max(8.0) as usize;
    let title_str = truncate_label(&album.title, max_title_chars);
    let artist_str = truncate_label(&album.artist, max_artist_chars);

    let title_galley = text_painter.layout_no_wrap(title_str, FontId::proportional(13.0), p.text_1);
    text_painter.galley(pos2(card_rect.left() + pad, meta_y), title_galley, p.text_1);

    let artist_galley = text_painter.layout_no_wrap(artist_str, FontId::proportional(11.5), p.text_2);
    text_painter.galley(pos2(card_rect.left() + pad, meta_y + 17.0), artist_galley, p.text_2);

    if resp.clicked() {
        play_album_item_helper(state, album, fallback_provider);
    }
}

fn truncate_label(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        s.to_string()
    } else {
        let cut: String = s.chars().take(max_chars.saturating_sub(1)).collect();
        format!("{cut}…")
    }
}
