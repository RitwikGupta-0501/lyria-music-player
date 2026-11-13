pub mod category_grid;
pub mod category_hub;
pub mod charts_radar;
pub mod image_cache;
pub mod search_bar;
pub mod search_feed;
pub mod spotlight;
pub mod state;

use egui::{ScrollArea, Ui};
use lyria_core::providers::SearchItem;
use lyria_core::AppState;
use tokio::sync::oneshot;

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

pub mod thematic_shelf;

#[allow(clippy::too_many_arguments)]
pub fn render_explore_view(
    ui: &mut Ui,
    state: &AppState,
    explore_state: &mut ExploreState,
    icons: &ExploreIcons,
    image_cache: &mut RemoteImageCache,
) {
    // ── 1. Debounce and Asynchronous Search Dispatch ──
    handle_search_dispatch(state, explore_state);

    // ── 2. Poll Pending Search Task ──
    if let Some(mut rx) = explore_state.pending_search_rx.take() {
        match rx.try_recv() {
            Ok(data) => {
                explore_state.search_results = Some(data);
                explore_state.is_searching = false;
            }
            Err(oneshot::error::TryRecvError::Empty) => {
                // Task is still running in background
                explore_state.pending_search_rx = Some(rx);
            }
            Err(oneshot::error::TryRecvError::Closed) => {
                explore_state.is_searching = false;
            }
        }
    }

    // ── 3. Main Scrollable Canvas ──
    ScrollArea::vertical()
        .id_salt("explore_canvas_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.add_space(8.0);

            // A. Discovery Search Bar (Top of canvas)
            render_discovery_search_bar(ui, state, explore_state, icons, image_cache);
            ui.add_space(24.0);

            // B. Canvas View Branching (Matching SvelteKit ExploreView.svelte 1:1)
            let query = explore_state.search_query.trim();
            if !query.is_empty() {
                // View 1: Search Results Feed
                render_search_results_feed(ui, state, explore_state, icons, image_cache);
            } else if explore_state.active_category.is_some() {
                // View 2: Category Hub Sub-View
                render_category_hub_view(ui, state, explore_state, icons, image_cache);
            } else {
                // View 3: Curated Explore Canvas
                // 1. Editorial Spotlight Hero Carousel
                render_spotlight_carousel(ui, state, explore_state, icons, image_cache);
                ui.add_space(28.0);

                // 2. Discovery Split: Top Charts Ledger (58%) & New Release Radar (42%)
                render_charts_and_radar(ui, state, explore_state, icons, image_cache);
                ui.add_space(28.0);

                // 3. Mood & Genre Matrix (4-column grid with theme accent strips)
                render_category_grid(ui, explore_state, icons);
                ui.add_space(28.0);

                // 4. Thematic Collections: Trending Albums Shelf
                render_thematic_shelf(ui, state, explore_state, icons, image_cache);
            }

            // Floating Player Bar bottom clearance (160px so all content scrolls cleanly past it)
            ui.add_space(160.0);
        });
}

fn handle_search_dispatch(state: &AppState, explore_state: &mut ExploreState) {
    if let Some(debounce_time) = explore_state.search_debounce {
        if debounce_time.elapsed().as_millis() >= 250 {
            explore_state.search_debounce = None;
            let query = explore_state.search_query.trim().to_string();

            if query != explore_state.last_searched_query {
                explore_state.last_searched_query = query.clone();

                if query.is_empty() {
                    explore_state.search_results = None;
                    explore_state.is_searching = false;
                } else {
                    explore_state.is_searching = true;
                    let (tx, rx) = oneshot::channel();
                    explore_state.pending_search_rx = Some(rx);

                    let state_clone = state.clone();
                    let query_clone = query.clone();
                    let active_sources = explore_state.active_sources.clone();

                    if let Ok(handle) = tokio::runtime::Handle::try_current() {
                        handle.spawn(async move {
                            let mut feed = SearchResultsFeedData::default();

                            // 1. Remote Provider Search (YouTube Music)
                            if active_sources.contains("youtube-wasm") {
                                if let Ok(categorized) = lyria_core::search_provider_categorized(
                                    &state_clone,
                                    "youtube-wasm".to_string(),
                                    query_clone.clone(),
                                    None,
                                ).await {
                                    for section in categorized.sections {
                                        match section.category.as_str() {
                                            "Top Result" => {
                                                for item in section.items {
                                                    if let SearchItem::TopResult(top) = item {
                                                        if feed.top_result.is_none() {
                                                            feed.top_result = Some(top);
                                                        }
                                                    }
                                                }
                                            }
                                            "Songs" => {
                                                for item in section.items {
                                                    if let SearchItem::Track(t) = item {
                                                        feed.songs.push(t);
                                                    }
                                                }
                                            }
                                            "Albums" => {
                                                for item in section.items {
                                                    if let SearchItem::Album(a) = item {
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
                                                    if let SearchItem::Playlist(pl) = item {
                                                        feed.playlists.push(pl);
                                                    }
                                                }
                                            }
                                            _ => {}
                                        }
                                    }
                                }
                            }

                            // 2. Local SQLite Library Search
                            if active_sources.contains("local") {
                                if let Ok(locals) = lyria_core::search_library(&state_clone, query_clone, 15).await {
                                    feed.local_tracks = locals;
                                }
                            }

                            let _ = tx.send(feed);
                        });
                    }
                }
            }
        }
    }
}
