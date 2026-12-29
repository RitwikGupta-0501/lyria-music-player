pub mod category_grid;
pub mod category_hub;
pub mod charts_radar;
pub mod image_cache;
pub mod search_bar;
pub mod search_feed;
pub mod spotlight;
pub mod state;
pub mod thematic_shelf;

use egui::{ScrollArea, Ui};
use lyria_core::providers::SearchItem;
use lyria_core::AppState;

pub use image_cache::RemoteImageCache;
pub use state::{ExploreIcons, ExploreState};

use self::category_grid::render_category_grid;
use self::category_hub::render_category_hub_view;
use self::charts_radar::render_charts_and_radar;
use self::search_bar::render_discovery_search_bar;
use self::search_feed::render_search_results_feed;
use self::spotlight::render_spotlight_carousel;
use self::state::SearchResultsFeedData;
use self::thematic_shelf::render_thematic_shelf;
use crate::ui::components::{
    ghost_button, refresh_icon_button, render_spinner, EmptyState, ErrorState, PageHeader,
    PAGE_HEADER_PAD_X,
};


#[allow(clippy::too_many_arguments)]
pub fn render_explore_view(
    ui: &mut Ui,
    state: &AppState,
    explore_state: &mut ExploreState,
    icons: &ExploreIcons,
    image_cache: &mut RemoteImageCache,
) {
    // ── 1. Poll all in-flight Explore async tasks (feed, charts, category hub, search) ──
    explore_state.poll(ui.ctx());

    // Lazy initial fetch on first Explore view render (if not already started eagerly)
    if !explore_state.is_initialized
        && !explore_state.is_loading
        && explore_state.feed_error.is_none()
    {
        explore_state.refresh_feed(state, false);
    }

    // ── 2. Debounce and Asynchronous Search Dispatch ──
    handle_search_dispatch(state, explore_state);
    handle_search_category_dispatch(state, explore_state);

    // ── 3. Sticky Shared Header + Main Scrollable Canvas ──
    let is_refreshing = explore_state.is_loading || explore_state.is_searching;
    let has_query = !explore_state.search_query.trim().is_empty();
    let mut refresh_clicked = false;

    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;

        PageHeader::new("Explore")
            .subtitle("Search across providers and discover trending music.")
            .show_with_secondary(
                ui,
                |ui| {
                    if refresh_icon_button(ui, icons.refresh, is_refreshing).clicked() {
                        refresh_clicked = true;
                    }
                },
                |ui| {
                    render_discovery_search_bar(ui, state, explore_state, icons, image_cache);
                },
            );

        if refresh_clicked {
            if has_query {
                explore_state.last_searched_query.clear();
                explore_state.search_debounce =
                    Some(std::time::Instant::now() - std::time::Duration::from_millis(500));
            } else if let Some(cat) = explore_state.active_category.clone() {
                explore_state.open_category(state, cat, true);
            } else {
                explore_state.refresh_feed(state, true);
            }
        }

        ScrollArea::vertical()
            .id_salt("explore_canvas_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                egui::Frame::NONE
                    .inner_margin(egui::Margin {
                        left: PAGE_HEADER_PAD_X,
                        right: PAGE_HEADER_PAD_X,
                        top: 24,
                        bottom: 0,
                    })
                    .show(ui, |ui| {
                        // Canvas View Branching
                        let query = explore_state.search_query.trim();
                        if !query.is_empty() {
                            // View 1: Search Results Feed
                            render_search_results_feed(ui, state, explore_state, icons, image_cache);
                        } else if explore_state.active_category.is_some() {
                            // View 2: Category Hub Sub-View
                            render_category_hub_view(ui, state, explore_state, icons, image_cache);
                        } else {
                            // View 3: Curated Explore Canvas
                            render_curated_explore_canvas(ui, state, explore_state, icons, image_cache);
                        }

                        // Floating Player Bar bottom clearance (160px so all content scrolls cleanly past it)
                        ui.add_space(160.0);
                    });
            });
    });
}

fn render_curated_explore_canvas(
    ui: &mut Ui,
    state: &AppState,
    explore_state: &mut ExploreState,
    icons: &ExploreIcons,
    image_cache: &mut RemoteImageCache,
) {
    let canvas_empty = explore_state.is_canvas_empty();

    if explore_state.is_loading && canvas_empty {
        ui.vertical_centered(|ui| {
            ui.add_space(80.0);
            render_spinner(ui, 28.0, crate::ui::theme::palette().primary);
            ui.add_space(12.0);
            ui.label(
                egui::RichText::new("Loading Explore feed...")
                    .size(14.0)
                    .color(crate::ui::theme::palette().text_2),
            );
            ui.add_space(80.0);
        });
        return;
    }

    if canvas_empty {
        if let Some(err) = explore_state.feed_error.clone() {
            if ErrorState::render_large(ui, "Failed to load Explore", &err, Some("Retry")) {
                explore_state.refresh_feed(state, true);
            }
            return;
        }

        if explore_state.is_initialized {
            EmptyState::render_large(
                ui,
                Some(icons.disc),
                "No Explore content available",
                "Enable an Explore-capable extension in Extensions to discover charts, releases, and categories.",
            );
            ui.vertical_centered(|ui| {
                if ghost_button(
                    ui,
                    Some(icons.refresh),
                    "Refresh",
                    explore_state.is_loading,
                    false,
                )
                .clicked()
                {
                    explore_state.refresh_feed(state, true);
                }
            });
            return;
        }
    }

    if let Some(err) = explore_state.feed_error.clone() {
        if ErrorState::render(
            ui,
            "Some Explore modules failed to load",
            &err,
            Some("Retry"),
        ) {
            explore_state.refresh_feed(state, true);
        }
        ui.add_space(16.0);
    }

    // 1. Editorial Spotlight Hero Carousel
    if !explore_state.spotlights.is_empty() {
        render_spotlight_carousel(ui, state, explore_state, icons, image_cache);
        ui.add_space(28.0);
    }

    // 2. Discovery Split: Top Charts Ledger (58%) & New Release Radar (42%)
    render_charts_and_radar(ui, state, explore_state, icons, image_cache);
    ui.add_space(28.0);

    // 3. Mood & Genre Matrix (4-column grid with theme accent strips)
    if !explore_state.category_grid.is_empty() {
        render_category_grid(ui, state, explore_state, icons);
        ui.add_space(28.0);
    }

    // 4. Thematic Collections: Trending Albums Shelf
    if !explore_state.trending_albums.is_empty() {
        render_thematic_shelf(ui, state, explore_state, icons, image_cache);
    }
}

fn handle_search_dispatch(state: &AppState, explore_state: &mut ExploreState) {
    if let Some(debounce_time) = explore_state.search_debounce {
        if debounce_time.elapsed().as_millis() >= 250 {
            explore_state.search_debounce = None;
            let query = explore_state.search_query.trim().to_string();

            if query != explore_state.last_searched_query {
                explore_state.last_searched_query = query.clone();
                explore_state.search_error = None;
                explore_state.loaded_search_categories.clear();
                explore_state.loading_search_category = None;
                explore_state.category_continuation_tokens.clear();
                explore_state.requested_search_category = None;

                if query.is_empty() {
                    explore_state.search_generation = explore_state.search_generation.wrapping_add(1);
                    explore_state.search_results = None;
                    explore_state.is_searching = false;
                } else if let Some(ev_tx) = explore_state.ui_events.clone() {
                    explore_state.search_generation = explore_state.search_generation.wrapping_add(1);
                    let gen = explore_state.search_generation;
                    explore_state.is_searching = true;

                    let state_clone = state.clone();
                    let query_clone = query;
                    let active_sources = explore_state.active_sources.clone();
                    let preferred_provider = explore_state.primary_explore_provider.clone();

                    state.tokio_handle.spawn(async move {
                        let mut feed = SearchResultsFeedData::default();
                        let mut errors = Vec::new();

                        // 1. Remote Provider Search
                        let remote_provider = state_clone
                            .provider_manager
                            .resolve_explore_provider_id(preferred_provider.as_deref())
                            .or_else(|| {
                                active_sources
                                    .iter()
                                    .find(|s| s.as_str() != "local")
                                    .cloned()
                            });

                        if active_sources.iter().any(|s| s != "local") {
                            if let Some(p_id) = remote_provider {
                                match lyria_core::search_provider_categorized(
                                    &state_clone,
                                    p_id.clone(),
                                    query_clone.clone(),
                                    None,
                                )
                                .await
                                {
                                    Ok(categorized) => {
                                        populate_feed_from_categorized(&mut feed, categorized, &p_id);
                                    }
                                    Err(err) => errors.push(err),
                                }
                            }
                        }

                        // 2. Local SQLite Library Search
                        if active_sources.contains("local") {
                            match lyria_core::search_library(&state_clone, query_clone, 100).await {
                                Ok(locals) => feed.local_tracks = locals,
                                Err(err) => errors.push(err),
                            }
                        }

                        let result = if feed.is_empty() && !errors.is_empty() {
                            Err(errors.join("; "))
                        } else {
                            Ok(feed)
                        };
                        ev_tx.send(crate::ui::events::UiEvent::ExploreSearchLoaded { gen, result });
                    });
                }
            }
        }
    }
}

fn handle_search_category_dispatch(state: &AppState, explore_state: &mut ExploreState) {
    let filter = explore_state.active_search_filter;
    let Some(filter_key) = filter.provider_filter_key() else {
        explore_state.requested_search_category = None;
        return;
    };
    let query = explore_state.last_searched_query.trim().to_string();
    if query.is_empty()
        || explore_state.is_searching
        || explore_state.search_results.is_none()
        || explore_state.loading_search_category.is_some()
    {
        return;
    }

    let is_initial_fetch = !explore_state.loaded_search_categories.contains(&filter);
    let is_paginated_fetch = explore_state.requested_search_category == Some(filter)
        && explore_state.category_continuation_tokens.contains_key(&filter);

    if !is_initial_fetch && !is_paginated_fetch {
        return;
    }
    explore_state.requested_search_category = None;

    if !explore_state.active_sources.iter().any(|s| s != "local") {
        explore_state.loaded_search_categories.insert(filter);
        return;
    }

    let remote_provider = state
        .provider_manager
        .resolve_explore_provider_id(explore_state.primary_explore_provider.as_deref())
        .or_else(|| {
            explore_state
                .active_sources
                .iter()
                .find(|s| s.as_str() != "local")
                .cloned()
        });
    let Some(p_id) = remote_provider else {
        explore_state.loaded_search_categories.insert(filter);
        return;
    };

    let continuation_token = if is_paginated_fetch {
        explore_state
            .category_continuation_tokens
            .get(&filter)
            .cloned()
    } else {
        None
    };

    let Some(ev_tx) = explore_state.ui_events.clone() else {
        return;
    };
    let gen = explore_state.search_generation;
    explore_state.loading_search_category = Some(filter);

    let state_clone = state.clone();
    state.tokio_handle.spawn(async move {
        let result = lyria_core::search_provider_categorized_page(
            &state_clone,
            p_id.clone(),
            query,
            Some(filter_key.to_string()),
            continuation_token,
        )
        .await
        .map(|categorized| {
            let next_token = categorized.continuation_token.clone();
            let mut feed = SearchResultsFeedData::default();
            populate_feed_from_categorized(&mut feed, categorized, &p_id);
            (feed, next_token)
        });
        ev_tx.send(crate::ui::events::UiEvent::ExploreSearchCategoryLoaded {
            gen,
            filter,
            result,
        });
    });
}

fn populate_feed_from_categorized(
    feed: &mut SearchResultsFeedData,
    categorized: lyria_core::providers::CategorizedSearchResult,
    p_id: &str,
) {
    for section in categorized.sections {
        match section.category.as_str() {
            "Top Result" => {
                for item in section.items {
                    if let SearchItem::TopResult(mut top) = item {
                        if top.provider_id.is_none() {
                            top.provider_id = Some(p_id.to_string());
                        }
                        if feed.top_result.is_none() {
                            feed.top_result = Some(top);
                        }
                    }
                }
            }
            "Songs" => {
                for item in section.items {
                    if let SearchItem::Track(mut t) = item {
                        if t.provider_id.is_none() {
                            t.provider_id = Some(p_id.to_string());
                        }
                        feed.songs.push(t);
                    }
                }
            }
            "Albums" => {
                for item in section.items {
                    if let SearchItem::Album(mut a) = item {
                        if a.provider_id.is_none() {
                            a.provider_id = Some(p_id.to_string());
                        }
                        feed.albums.push(a);
                    }
                }
            }
            "Artists" => {
                for item in section.items {
                    if let SearchItem::Artist(art) = item {
                        feed.artists.push(art);
                    }
                }
            }
            "Playlists" => {
                for item in section.items {
                    if let SearchItem::Playlist(mut pl) = item {
                        if pl.provider_id.is_none() {
                            pl.provider_id = Some(p_id.to_string());
                        }
                        feed.playlists.push(pl);
                    }
                }
            }
            _ => {}
        }
    }
}
