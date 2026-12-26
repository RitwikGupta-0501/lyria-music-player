use std::collections::{HashMap, HashSet};
use std::time::Instant;
use egui::Context;
use lyria_core::providers::{
    AggregatedModule, AlbumItem, ArtistItem, CategoryShelf, EditorialSpotlight, GenreItem,
    ModuleData, ModuleItem, PlaylistItem, TopResultItem, TrackResult,
};
use lyria_core::queue::{QueueTrack, TrackSourceInfo};
use lyria_core::AppState;
use lyria_core::LocalTrack;
use tokio::sync::oneshot;

// ── Explore Vector Icons ──

#[derive(Clone, Copy)]
pub struct ExploreIcons {
    pub search: &'static str,
    pub close: &'static str,
    pub refresh: &'static str,
    pub disc: &'static str,
    pub chart: &'static str,
    pub flame: &'static str,
    pub globe: &'static str,
    pub map_pin: &'static str,
    pub squares_four: &'static str,
    pub caret_left: &'static str,
    pub caret_right: &'static str,
    pub caret_down: &'static str,
    pub caret_up: &'static str,
    pub arrow_left: &'static str,
    pub music_notes: &'static str,
    pub sparkle: &'static str,
    pub check: &'static str,
}

impl Default for ExploreIcons {
    fn default() -> Self {
        Self {
            search: egui_phosphor::regular::MAGNIFYING_GLASS,
            close: egui_phosphor::regular::X,
            refresh: egui_phosphor::regular::ARROW_CLOCKWISE,
            disc: egui_phosphor::regular::DISC,
            chart: egui_phosphor::regular::CHART_LINE_UP,
            flame: egui_phosphor::regular::FLAME,
            globe: egui_phosphor::regular::GLOBE,
            map_pin: egui_phosphor::regular::MAP_PIN,
            squares_four: egui_phosphor::regular::SQUARES_FOUR,
            caret_left: egui_phosphor::regular::CARET_LEFT,
            caret_right: egui_phosphor::regular::CARET_RIGHT,
            caret_down: egui_phosphor::regular::CARET_DOWN,
            caret_up: egui_phosphor::regular::CARET_UP,
            arrow_left: egui_phosphor::regular::ARROW_LEFT,
            music_notes: egui_phosphor::regular::MUSIC_NOTES,
            sparkle: egui_phosphor::regular::SPARKLE,
            check: egui_phosphor::regular::CHECK,
        }
    }
}

impl ExploreIcons {
    pub fn new(_ctx: &Context) -> Self {
        Self::default()
    }
}

// ── Enums & Filter Tabs ──

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ChartTab {
    #[default]
    Global,
    Viral,
    Regional,
}

impl ChartTab {
    #[allow(dead_code)]
    pub fn label(&self) -> &'static str {
        match self {
            Self::Global => "Global Top 50",
            Self::Viral => "Trending Viral",
            Self::Regional => "Regional Hits",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum SearchFilter {
    #[default]
    All,
    Songs,
    Albums,
    Artists,
    Playlists,
}

impl SearchFilter {
    pub fn provider_filter_key(self) -> Option<&'static str> {
        match self {
            Self::All => None,
            Self::Songs => Some("songs"),
            Self::Albums => Some("albums"),
            Self::Artists => Some("artists"),
            Self::Playlists => Some("playlists"),
        }
    }

    #[allow(dead_code)]
    pub fn label(&self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Songs => "Songs",
            Self::Albums => "Albums",
            Self::Artists => "Artists",
            Self::Playlists => "Playlists",
        }
    }
}

// ── Search & Async Payloads ──

#[derive(Debug, Clone, Default)]
pub struct SearchResultsFeedData {
    pub top_result: Option<TopResultItem>,
    pub songs: Vec<TrackResult>,
    pub albums: Vec<AlbumItem>,
    pub artists: Vec<ArtistItem>,
    pub playlists: Vec<PlaylistItem>,
    pub local_tracks: Vec<LocalTrack>,
}

impl SearchResultsFeedData {
    pub fn is_empty(&self) -> bool {
        self.top_result.is_none()
            && self.songs.is_empty()
            && self.albums.is_empty()
            && self.artists.is_empty()
            && self.playlists.is_empty()
            && self.local_tracks.is_empty()
    }

    #[cfg(test)]
    pub fn total_count(&self) -> usize {
        (if self.top_result.is_some() { 1 } else { 0 })
            + self.songs.len()
            + self.albums.len()
            + self.artists.len()
            + self.playlists.len()
            + self.local_tracks.len()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExploreFeedPayload {
    pub primary_provider_id: Option<String>,
    pub spotlights: Vec<EditorialSpotlight>,
    pub global_charts: Vec<TrackResult>,
    pub new_releases: Vec<AlbumItem>,
    pub category_grid: Vec<GenreItem>,
    pub trending_albums: Vec<AlbumItem>,
    pub partial_error: Option<String>,
}

impl ExploreFeedPayload {
    pub fn is_empty(&self) -> bool {
        self.spotlights.is_empty()
            && self.global_charts.is_empty()
            && self.new_releases.is_empty()
            && self.category_grid.is_empty()
            && self.trending_albums.is_empty()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CategoryHubPayload {
    pub shelves: Vec<CategoryShelf>,
    pub playlists: Vec<PlaylistItem>,
    pub tracks: Vec<TrackResult>,
    pub albums: Vec<AlbumItem>,
}

type SearchFetchReceiver = oneshot::Receiver<(u64, Result<SearchResultsFeedData, String>)>;
type SearchCategoryFetchReceiver = oneshot::Receiver<(
    u64,
    SearchFilter,
    Result<(SearchResultsFeedData, Option<String>), String>,
)>;
type ChartFetchReceiver = oneshot::Receiver<(ChartTab, u64, Result<Vec<TrackResult>, String>)>;
type CategoryFetchReceiver = oneshot::Receiver<(u64, Result<CategoryHubPayload, String>)>;
type FeedFetchReceiver = oneshot::Receiver<(u64, Result<ExploreFeedPayload, String>)>;

// ── Playback Dispatch Helpers ──

pub fn play_track_result_helper(state: &AppState, track: &TrackResult, default_provider: &str) {
    let p_id = track
        .provider_id
        .clone()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| default_provider.to_string());
    let queue_track = QueueTrack {
        instance_id: uuid::Uuid::new_v4().to_string(),
        title: track.title.clone(),
        artist: Some(track.artist.clone()),
        track_number: Some(1),
        source: TrackSourceInfo::Remote {
            provider_id: p_id,
            remote_track_id: track.id.clone(),
            stream_url: track.stream_url.clone(),
            quality_hint: track.quality_hint.clone().or_else(|| Some("lossless".to_string())),
            cover_art_url: track.cover_art_url.clone(),
            duration_ms: track.duration_ms,
        },
    };
    if let Ok(mut q) = state.queue.lock() {
        let _ = q.set_queue(vec![queue_track.clone()], 0);
    }
    crate::ui::player_bar::play_queue_track(state, &queue_track);
}

pub fn play_album_item_helper(state: &AppState, album: &AlbumItem, default_provider: &str) {
    let p_id = album
        .provider_id
        .clone()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| default_provider.to_string());
    let queue_track = QueueTrack {
        instance_id: uuid::Uuid::new_v4().to_string(),
        title: album.title.clone(),
        artist: Some(album.artist.clone()),
        track_number: Some(1),
        source: TrackSourceInfo::Remote {
            provider_id: p_id,
            remote_track_id: album.id.clone(),
            stream_url: None,
            quality_hint: Some("lossless".to_string()),
            cover_art_url: album.cover_art_url.clone(),
            duration_ms: Some(210_000),
        },
    };
    if let Ok(mut q) = state.queue.lock() {
        let _ = q.set_queue(vec![queue_track.clone()], 0);
    }
    crate::ui::player_bar::play_queue_track(state, &queue_track);
}

pub fn play_local_track_helper(state: &AppState, track: &LocalTrack) {
    let queue_track = QueueTrack {
        instance_id: uuid::Uuid::new_v4().to_string(),
        title: track.title.clone(),
        artist: track.artist.clone(),
        track_number: track.track_number,
        source: TrackSourceInfo::Local {
            track_id: track.id,
            file_path: track.file_path.clone(),
            album_id: track.album_id,
        },
    };
    if let Ok(mut q) = state.queue.lock() {
        let _ = q.set_queue(vec![queue_track.clone()], 0);
    }
    crate::ui::player_bar::play_queue_track(state, &queue_track);
}

// ── Main Explore Tab State ──

pub struct ExploreState {
    // Search
    pub search_query: String,
    pub last_searched_query: String,
    pub search_debounce: Option<Instant>,
    pub is_searching: bool,
    pub active_search_filter: SearchFilter,
    pub active_sources: HashSet<String>,
    pub is_source_menu_open: bool,
    pub search_results: Option<SearchResultsFeedData>,
    pub search_error: Option<String>,
    pub pending_search_rx: Option<SearchFetchReceiver>,
    pub pending_search_category_rx: Option<SearchCategoryFetchReceiver>,
    pub loaded_search_categories: HashSet<SearchFilter>,
    pub loading_search_category: Option<SearchFilter>,
    pub category_continuation_tokens: HashMap<SearchFilter, String>,
    pub requested_search_category: Option<SearchFilter>,
    pub search_pagination_infinite: bool,
    pub search_generation: u64,

    // Spotlight Carousel
    pub spotlights: Vec<EditorialSpotlight>,
    pub active_spotlight_idx: usize,
    pub last_spotlight_advance: Instant,
    pub is_spotlight_hovered: bool,

    // Top Charts
    pub chart_tab: ChartTab,
    pub global_charts: Vec<TrackResult>,
    pub viral_charts: Vec<TrackResult>,
    pub regional_charts: Vec<TrackResult>,
    pub is_chart_loading: bool,
    pub chart_error: Option<String>,
    pending_chart_rx: Option<ChartFetchReceiver>,
    chart_generation: u64,

    // New Releases
    pub new_releases: Vec<AlbumItem>,
    pub new_releases_page: usize,

    // Categories / Moods
    pub category_grid: Vec<GenreItem>,
    pub show_all_categories: bool,

    // Thematic Collections
    pub trending_albums: Vec<AlbumItem>,

    // Category Hub View
    pub active_category: Option<GenreItem>,
    pub category_shelves: Vec<CategoryShelf>,
    pub category_playlists: Vec<PlaylistItem>,
    pub category_tracks: Vec<TrackResult>,
    pub category_albums: Vec<AlbumItem>,
    pub is_category_loading: bool,
    pub category_error: Option<String>,
    pending_category_rx: Option<CategoryFetchReceiver>,
    category_generation: u64,

    // Feed Loading & Errors
    pub primary_explore_provider: Option<String>,
    pub is_loading: bool,
    pub is_initialized: bool,
    pub feed_error: Option<String>,
    pending_feed_rx: Option<FeedFetchReceiver>,
    feed_generation: u64,

    // Saved Library State (for Album/Playlist heart badges)
    pub saved_album_ids: HashSet<String>,
    pub saved_playlist_ids: HashSet<String>,
    saved_state_loaded: bool,
    pending_saved_rx: Option<oneshot::Receiver<(HashSet<String>, HashSet<String>)>>,
}

impl Default for ExploreState {
    fn default() -> Self {
        let mut active_sources = HashSet::new();
        active_sources.insert("local".to_string());
        active_sources.insert("youtube-wasm".to_string());

        Self {
            search_query: String::new(),
            last_searched_query: String::new(),
            search_debounce: None,
            is_searching: false,
            active_search_filter: SearchFilter::All,
            active_sources,
            is_source_menu_open: false,
            search_results: None,
            search_error: None,
            pending_search_rx: None,
            pending_search_category_rx: None,
            loaded_search_categories: HashSet::new(),
            loading_search_category: None,
            category_continuation_tokens: HashMap::new(),
            requested_search_category: None,
            search_pagination_infinite: false,
            search_generation: 0,

            spotlights: Vec::new(),
            active_spotlight_idx: 0,
            last_spotlight_advance: Instant::now(),
            is_spotlight_hovered: false,

            chart_tab: ChartTab::Global,
            global_charts: Vec::new(),
            viral_charts: Vec::new(),
            regional_charts: Vec::new(),
            is_chart_loading: false,
            chart_error: None,
            pending_chart_rx: None,
            chart_generation: 0,

            new_releases: Vec::new(),
            new_releases_page: 0,

            category_grid: Vec::new(),
            show_all_categories: false,

            trending_albums: Vec::new(),

            active_category: None,
            category_shelves: Vec::new(),
            category_playlists: Vec::new(),
            category_tracks: Vec::new(),
            category_albums: Vec::new(),
            is_category_loading: false,
            category_error: None,
            pending_category_rx: None,
            category_generation: 0,

            primary_explore_provider: None,
            is_loading: false,
            is_initialized: false,
            feed_error: None,
            pending_feed_rx: None,
            feed_generation: 0,

            saved_album_ids: HashSet::new(),
            saved_playlist_ids: HashSet::new(),
            saved_state_loaded: false,
            pending_saved_rx: None,
        }
    }
}

impl ExploreState {
    pub fn ensure_saved_loaded(&mut self, state: &AppState) {
        if self.saved_state_loaded || self.pending_saved_rx.is_some() {
            return;
        }
        let (tx, rx) = oneshot::channel();
        self.pending_saved_rx = Some(rx);
        let state_clone = state.clone();
        state.tokio_handle.spawn(async move {
            let album_ids = lyria_core::get_saved_albums(&state_clone)
                .await
                .unwrap_or_default()
                .into_iter()
                .map(|a| a.id)
                .collect();
            let playlist_ids = lyria_core::get_saved_playlists(&state_clone)
                .await
                .unwrap_or_default()
                .into_iter()
                .map(|p| p.id)
                .collect();
            let _ = tx.send((album_ids, playlist_ids));
            state_clone.wake_ui();
        });
    }

    pub fn toggle_save_album(&mut self, state: &AppState, album: &AlbumItem) {
        if self.saved_album_ids.contains(&album.id) {
            self.saved_album_ids.remove(&album.id);
        } else {
            self.saved_album_ids.insert(album.id.clone());
        }
        let id = album.id.clone();
        let title = album.title.clone();
        let artist = if album.artist.trim().is_empty() {
            None
        } else {
            Some(album.artist.clone())
        };
        let cover_art_url = album.cover_art_url.clone();
        let provider_id = album.provider_id.clone();
        let state_clone = state.clone();
        state.tokio_handle.spawn(async move {
            let _ = lyria_core::toggle_save_album(
                id,
                title,
                artist,
                cover_art_url,
                provider_id,
                &state_clone,
            )
            .await;
            state_clone.wake_ui();
        });
    }

    pub fn toggle_save_playlist(&mut self, state: &AppState, pl: &PlaylistItem) {
        if self.saved_playlist_ids.contains(&pl.id) {
            self.saved_playlist_ids.remove(&pl.id);
        } else {
            self.saved_playlist_ids.insert(pl.id.clone());
        }
        let id = pl.id.clone();
        let title = pl.title.clone();
        let author = pl.author.clone();
        let cover_art_url = pl.cover_art_url.clone();
        let provider_id = pl.provider_id.clone();
        let state_clone = state.clone();
        state.tokio_handle.spawn(async move {
            let _ = lyria_core::toggle_save_playlist(
                id,
                title,
                author,
                cover_art_url,
                provider_id,
                &state_clone,
            )
            .await;
            state_clone.wake_ui();
        });
    }
    pub fn current_chart_tracks(&self) -> &[TrackResult] {
        match self.chart_tab {
            ChartTab::Global => &self.global_charts,
            ChartTab::Viral => &self.viral_charts,
            ChartTab::Regional => &self.regional_charts,
        }
    }

    pub fn is_canvas_empty(&self) -> bool {
        self.spotlights.is_empty()
            && self.global_charts.is_empty()
            && self.viral_charts.is_empty()
            && self.regional_charts.is_empty()
            && self.new_releases.is_empty()
            && self.category_grid.is_empty()
            && self.trending_albums.is_empty()
    }

    pub fn is_category_empty(&self) -> bool {
        self.category_shelves.is_empty()
            && self.category_playlists.is_empty()
            && self.category_tracks.is_empty()
            && self.category_albums.is_empty()
    }

    pub fn has_in_flight(&self) -> bool {
        self.pending_feed_rx.is_some()
            || self.pending_chart_rx.is_some()
            || self.pending_category_rx.is_some()
            || self.pending_search_rx.is_some()
    }

    pub fn fallback_provider(&self) -> &str {
        self.primary_explore_provider
            .as_deref()
            .unwrap_or("youtube-wasm")
    }

    pub fn refresh_feed(&mut self, state: &AppState, force_refresh: bool) {
        self.feed_generation = self.feed_generation.wrapping_add(1);
        let gen = self.feed_generation;
        self.is_loading = true;
        self.feed_error = None;

        let (tx, rx) = oneshot::channel();
        self.pending_feed_rx = Some(rx);

        let state_clone = state.clone();
        state.tokio_handle.spawn(async move {
            let result = fetch_explore_feed_payload(&state_clone, force_refresh).await;
            let _ = tx.send((gen, result));
            state_clone.wake_ui();
        });
    }

    pub fn select_chart_tab(&mut self, state: &AppState, tab: ChartTab, force_refresh: bool) {
        self.chart_tab = tab;
        self.chart_error = None;

        let (module_id, needs_fetch) = match tab {
            ChartTab::Global => ("charts_top".to_string(), force_refresh),
            ChartTab::Viral => (
                "charts_viral".to_string(),
                force_refresh || self.viral_charts.is_empty(),
            ),
            ChartTab::Regional => (
                format!("charts_regional_{}", detect_region_code()),
                force_refresh || self.regional_charts.is_empty(),
            ),
        };

        if !needs_fetch {
            self.is_chart_loading = false;
            self.pending_chart_rx = None;
            return;
        }

        let Some(provider_id) = state
            .provider_manager
            .resolve_explore_provider_id(self.primary_explore_provider.as_deref())
        else {
            self.is_chart_loading = false;
            self.pending_chart_rx = None;
            self.chart_error = Some("No Explore-capable provider extension is enabled.".to_string());
            return;
        };

        self.chart_generation = self.chart_generation.wrapping_add(1);
        let gen = self.chart_generation;
        self.is_chart_loading = true;

        let (tx, rx) = oneshot::channel();
        self.pending_chart_rx = Some(rx);

        let state_clone = state.clone();
        state.tokio_handle.spawn(async move {
            let res = lyria_core::fetch_provider_module(
                &state_clone,
                provider_id.clone(),
                module_id,
                Some(force_refresh),
            )
            .await
            .map(|data| {
                data.items
                    .into_iter()
                    .filter_map(|item| match item {
                        ModuleItem::Track(mut t) => {
                            if t.provider_id.as_deref().is_none_or(|s| s.trim().is_empty()) {
                                t.provider_id = Some(provider_id.clone());
                            }
                            Some(t)
                        }
                        _ => None,
                    })
                    .collect::<Vec<_>>()
            });
            let _ = tx.send((tab, gen, res));
            state_clone.wake_ui();
        });
    }

    pub fn open_category(&mut self, state: &AppState, category: GenreItem, force_refresh: bool) {
        self.category_generation = self.category_generation.wrapping_add(1);
        let gen = self.category_generation;

        self.active_category = Some(category.clone());
        self.category_shelves.clear();
        self.category_playlists.clear();
        self.category_tracks.clear();
        self.category_albums.clear();
        self.category_error = None;

        let Some(provider_id) = category
            .provider_id
            .clone()
            .filter(|s| !s.trim().is_empty())
            .or_else(|| {
                state
                    .provider_manager
                    .resolve_explore_provider_id(self.primary_explore_provider.as_deref())
            })
        else {
            self.is_category_loading = false;
            self.pending_category_rx = None;
            self.category_error =
                Some("No Explore-capable provider extension is enabled.".to_string());
            return;
        };

        let module_id = category_module_id(&category);
        self.is_category_loading = true;

        let (tx, rx) = oneshot::channel();
        self.pending_category_rx = Some(rx);

        let state_clone = state.clone();
        state.tokio_handle.spawn(async move {
            let res = lyria_core::fetch_provider_module(
                &state_clone,
                provider_id.clone(),
                module_id,
                Some(force_refresh),
            )
            .await
            .map(|data| build_category_hub_payload(&provider_id, data));
            let _ = tx.send((gen, res));
            state_clone.wake_ui();
        });
    }

    pub fn close_category(&mut self) {
        self.category_generation = self.category_generation.wrapping_add(1);
        self.active_category = None;
        self.category_shelves.clear();
        self.category_playlists.clear();
        self.category_tracks.clear();
        self.category_albums.clear();
        self.is_category_loading = false;
        self.category_error = None;
        self.pending_category_rx = None;
    }

    pub fn poll(&mut self, ctx: &Context) {
        if let Some(mut rx) = self.pending_feed_rx.take() {
            match rx.try_recv() {
                Ok((gen, result)) => {
                    if gen == self.feed_generation {
                        self.is_loading = false;
                        match result {
                            Ok(payload) => {
                                let has_content = payload.primary_provider_id.is_some()
                                    || !payload.spotlights.is_empty()
                                    || !payload.global_charts.is_empty()
                                    || !payload.new_releases.is_empty()
                                    || !payload.trending_albums.is_empty();
                                self.is_initialized = has_content;
                                if payload.primary_provider_id.is_some() {
                                    self.primary_explore_provider = payload.primary_provider_id;
                                }
                                self.spotlights = payload.spotlights;
                                if self.active_spotlight_idx >= self.spotlights.len() {
                                    self.active_spotlight_idx = 0;
                                }
                                self.global_charts = payload.global_charts;
                                self.new_releases = payload.new_releases;
                                let total_pages = self.new_releases.len().div_ceil(4);
                                if total_pages == 0 || self.new_releases_page >= total_pages {
                                    self.new_releases_page = 0;
                                }
                                self.category_grid = payload.category_grid;
                                self.trending_albums = payload.trending_albums;
                                self.feed_error = payload.partial_error;
                            }
                            Err(err) => {
                                self.is_initialized = true;
                                self.feed_error = Some(err);
                            }
                        }
                        ctx.request_repaint();
                    }
                }
                Err(oneshot::error::TryRecvError::Empty) => {
                    self.pending_feed_rx = Some(rx);
                }
                Err(oneshot::error::TryRecvError::Closed) => {
                    self.is_loading = false;
                    self.is_initialized = true;
                    self.feed_error =
                        Some("Explore feed task terminated unexpectedly.".to_string());
                    ctx.request_repaint();
                }
            }
        }

        if let Some(mut rx) = self.pending_chart_rx.take() {
            match rx.try_recv() {
                Ok((tab, gen, result)) => {
                    if gen == self.chart_generation {
                        self.is_chart_loading = false;
                        match result {
                            Ok(tracks) => {
                                self.chart_error = None;
                                match tab {
                                    ChartTab::Global => self.global_charts = tracks,
                                    ChartTab::Viral => self.viral_charts = tracks,
                                    ChartTab::Regional => self.regional_charts = tracks,
                                }
                            }
                            Err(err) => {
                                self.chart_error = Some(err);
                            }
                        }
                        ctx.request_repaint();
                    }
                }
                Err(oneshot::error::TryRecvError::Empty) => {
                    self.pending_chart_rx = Some(rx);
                }
                Err(oneshot::error::TryRecvError::Closed) => {
                    self.is_chart_loading = false;
                    self.chart_error = Some("Chart fetch task terminated unexpectedly.".to_string());
                    ctx.request_repaint();
                }
            }
        }

        if let Some(mut rx) = self.pending_category_rx.take() {
            match rx.try_recv() {
                Ok((gen, result)) => {
                    if gen == self.category_generation {
                        self.is_category_loading = false;
                        match result {
                            Ok(payload) => {
                                self.category_error = None;
                                self.category_shelves = payload.shelves;
                                self.category_playlists = payload.playlists;
                                self.category_tracks = payload.tracks;
                                self.category_albums = payload.albums;
                            }
                            Err(err) => {
                                self.category_error = Some(err);
                            }
                        }
                        ctx.request_repaint();
                    }
                }
                Err(oneshot::error::TryRecvError::Empty) => {
                    self.pending_category_rx = Some(rx);
                }
                Err(oneshot::error::TryRecvError::Closed) => {
                    self.is_category_loading = false;
                    self.category_error =
                        Some("Category fetch task terminated unexpectedly.".to_string());
                    ctx.request_repaint();
                }
            }
        }

        if let Some(mut rx) = self.pending_saved_rx.take() {
            match rx.try_recv() {
                Ok((albums, playlists)) => {
                    self.saved_album_ids = albums;
                    self.saved_playlist_ids = playlists;
                    self.saved_state_loaded = true;
                    ctx.request_repaint();
                }
                Err(oneshot::error::TryRecvError::Empty) => {
                    self.pending_saved_rx = Some(rx);
                }
                Err(oneshot::error::TryRecvError::Closed) => {
                    self.saved_state_loaded = true;
                }
            }
        }

        if let Some(mut rx) = self.pending_search_rx.take() {
            match rx.try_recv() {
                Ok((gen, result)) => {
                    if gen == self.search_generation {
                        self.is_searching = false;
                        self.loaded_search_categories.clear();
                        self.loading_search_category = None;
                        self.category_continuation_tokens.clear();
                        self.requested_search_category = None;
                        self.pending_search_category_rx = None;
                        match result {
                            Ok(data) => {
                                self.search_error = None;
                                self.search_results = Some(data);
                            }
                            Err(err) => {
                                self.search_error = Some(err);
                                self.search_results = None;
                            }
                        }
                        ctx.request_repaint();
                    }
                }
                Err(oneshot::error::TryRecvError::Empty) => {
                    self.pending_search_rx = Some(rx);
                }
                Err(oneshot::error::TryRecvError::Closed) => {
                    self.is_searching = false;
                    self.search_error = Some("Search task terminated unexpectedly.".to_string());
                    ctx.request_repaint();
                }
            }
        }

        if let Some(mut rx) = self.pending_search_category_rx.take() {
            match rx.try_recv() {
                Ok((gen, filter, result)) => {
                    if gen == self.search_generation {
                        self.loading_search_category = None;
                        self.loaded_search_categories.insert(filter);
                        if let (Ok((incoming, next_token)), Some(existing)) =
                            (result, self.search_results.as_mut())
                        {
                            merge_search_category_results(existing, filter, incoming);
                            apply_category_continuation_token(
                                &mut self.category_continuation_tokens,
                                filter,
                                next_token,
                            );
                        } else {
                            self.category_continuation_tokens.remove(&filter);
                        }
                        ctx.request_repaint();
                    }
                }
                Err(oneshot::error::TryRecvError::Empty) => {
                    self.pending_search_category_rx = Some(rx);
                }
                Err(oneshot::error::TryRecvError::Closed) => {
                    self.loading_search_category = None;
                    ctx.request_repaint();
                }
            }
        }
    }
}

/// Updates the continuation token map for `filter`, removing the token when empty
/// or identical to the previous token to prevent infinite pagination loops.
pub fn apply_category_continuation_token(
    tokens: &mut HashMap<SearchFilter, String>,
    filter: SearchFilter,
    next_token: Option<String>,
) {
    let trimmed = next_token
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty());
    match trimmed {
        Some(tok) => {
            if tokens.get(&filter).map(String::as_str) == Some(tok.as_str()) {
                tokens.remove(&filter);
            } else {
                tokens.insert(filter, tok);
            }
        }
        None => {
            tokens.remove(&filter);
        }
    }
}

pub fn merge_search_category_results(
    existing: &mut SearchResultsFeedData,
    filter: SearchFilter,
    incoming: SearchResultsFeedData,
) {
    match filter {
        SearchFilter::Songs => {
            let mut seen: HashSet<String> = existing.songs.iter().map(|t| t.id.clone()).collect();
            for track in incoming.songs {
                if seen.insert(track.id.clone()) {
                    existing.songs.push(track);
                }
            }
        }
        SearchFilter::Albums => {
            let mut seen: HashSet<String> = existing.albums.iter().map(|a| a.id.clone()).collect();
            for album in incoming.albums {
                if seen.insert(album.id.clone()) {
                    existing.albums.push(album);
                }
            }
        }
        SearchFilter::Artists => {
            let mut seen: HashSet<String> =
                existing.artists.iter().map(|a| a.id.clone()).collect();
            for artist in incoming.artists {
                if seen.insert(artist.id.clone()) {
                    existing.artists.push(artist);
                }
            }
        }
        SearchFilter::Playlists => {
            let mut seen: HashSet<String> =
                existing.playlists.iter().map(|p| p.id.clone()).collect();
            for pl in incoming.playlists {
                if seen.insert(pl.id.clone()) {
                    existing.playlists.push(pl);
                }
            }
        }
        SearchFilter::All => {}
    }
}

// ── Async Feed Fetch & Payload Builders ──

async fn fetch_explore_feed_payload(
    state: &AppState,
    force_refresh: bool,
) -> Result<ExploreFeedPayload, String> {
    let modules = lyria_core::get_explore_feed(state).await?;
    if modules.is_empty() {
        return Ok(ExploreFeedPayload::default());
    }

    let mut join_set = tokio::task::JoinSet::new();
    for (idx, agg) in modules.into_iter().enumerate() {
        let state_clone = state.clone();
        join_set.spawn(async move {
            let res = lyria_core::fetch_provider_module(
                &state_clone,
                agg.provider_id.clone(),
                agg.module.id.clone(),
                Some(force_refresh),
            )
            .await;
            (idx, agg, res)
        });
    }

    let mut collected = Vec::new();
    while let Some(joined) = join_set.join_next().await {
        match joined {
            Ok(tuple) => collected.push(tuple),
            Err(join_err) => {
                tracing::warn!("Explore module task panicked: {}", join_err);
            }
        }
    }
    collected.sort_by_key(|(idx, _, _)| *idx);

    let ordered: Vec<(AggregatedModule, Result<ModuleData, String>)> = collected
        .into_iter()
        .map(|(_, agg, res)| (agg, res))
        .collect();
    build_explore_feed_payload(ordered)
}

pub fn build_explore_feed_payload(
    modules_with_data: Vec<(AggregatedModule, Result<ModuleData, String>)>,
) -> Result<ExploreFeedPayload, String> {
    let mut primary_provider_id: Option<String> = None;
    let mut spotlights = Vec::new();
    let mut global_charts = Vec::new();
    let mut all_genres = Vec::new();
    let mut new_releases_albums = Vec::new();
    let mut trending_albums_list = Vec::new();
    let mut all_albums = Vec::new();
    let mut errors = Vec::new();

    for (agg, res) in modules_with_data {
        if primary_provider_id.is_none() {
            primary_provider_id = Some(agg.provider_id.clone());
        }
        match res {
            Err(err) => {
                errors.push(format!("{}/{}: {}", agg.provider_name, agg.module.id, err));
            }
            Ok(data) => {
                for item in data.items {
                    match item {
                        ModuleItem::Spotlight(mut s) => {
                            if s.provider_id.as_deref().is_none_or(|v| v.trim().is_empty()) {
                                s.provider_id = Some(agg.provider_id.clone());
                            }
                            spotlights.push(s);
                        }
                        ModuleItem::Genre(mut g) => {
                            if g.provider_id.as_deref().is_none_or(|v| v.trim().is_empty()) {
                                g.provider_id = Some(agg.provider_id.clone());
                            }
                            if g.color_hex.as_deref().is_none_or(|c| c.trim().is_empty()) {
                                g.color_hex = Some(default_category_color(&g.title).to_string());
                            }
                            all_genres.push(g);
                        }
                        ModuleItem::Track(mut t) => {
                            if t.provider_id.as_deref().is_none_or(|v| v.trim().is_empty()) {
                                t.provider_id = Some(agg.provider_id.clone());
                            }
                            global_charts.push(t);
                        }
                        ModuleItem::Album(mut a) => {
                            if a.provider_id.as_deref().is_none_or(|v| v.trim().is_empty()) {
                                a.provider_id = Some(agg.provider_id.clone());
                            }
                            if agg.module.id == "new_releases" {
                                new_releases_albums.push(a.clone());
                            } else if agg.module.id == "trending_albums" {
                                trending_albums_list.push(a.clone());
                            }
                            all_albums.push(a);
                        }
                        _ => {}
                    }
                }
            }
        }
    }

    let mut seen_genres = HashSet::new();
    let mut category_grid = Vec::new();
    for g in all_genres {
        let norm = g.title.trim().to_lowercase();
        if !norm.is_empty() && seen_genres.insert(norm) {
            category_grid.push(g);
        }
    }

    let new_releases: Vec<AlbumItem> = if !new_releases_albums.is_empty() {
        new_releases_albums
    } else {
        all_albums.iter().take(4).cloned().collect()
    };

    let trending_albums: Vec<AlbumItem> = if !trending_albums_list.is_empty() {
        trending_albums_list
    } else {
        all_albums
            .into_iter()
            .filter(|a| !new_releases.iter().any(|nr| nr.id == a.id))
            .collect()
    };

    let payload = ExploreFeedPayload {
        primary_provider_id,
        spotlights,
        global_charts,
        new_releases,
        category_grid,
        trending_albums,
        partial_error: None,
    };

    if payload.is_empty() && !errors.is_empty() {
        return Err(errors.join("; "));
    }

    let mut payload = payload;
    if !errors.is_empty() {
        payload.partial_error = Some(errors.join("; "));
    }
    Ok(payload)
}

pub fn build_category_hub_payload(provider_id: &str, data: ModuleData) -> CategoryHubPayload {
    let mut payload = CategoryHubPayload::default();
    for item in data.items {
        match item {
            ModuleItem::Shelf(mut shelf) => {
                for pl in &mut shelf.items {
                    if pl.provider_id.as_deref().is_none_or(|v| v.trim().is_empty()) {
                        pl.provider_id = Some(provider_id.to_string());
                    }
                }
                payload.shelves.push(shelf);
            }
            ModuleItem::Playlist(mut pl) => {
                if pl.provider_id.as_deref().is_none_or(|v| v.trim().is_empty()) {
                    pl.provider_id = Some(provider_id.to_string());
                }
                payload.playlists.push(pl);
            }
            ModuleItem::Track(mut t) => {
                if t.provider_id.as_deref().is_none_or(|v| v.trim().is_empty()) {
                    t.provider_id = Some(provider_id.to_string());
                }
                payload.tracks.push(t);
            }
            ModuleItem::Album(mut a) => {
                if a.provider_id.as_deref().is_none_or(|v| v.trim().is_empty()) {
                    a.provider_id = Some(provider_id.to_string());
                }
                payload.albums.push(a);
            }
            _ => {}
        }
    }
    payload
}

pub fn category_module_id(category: &GenreItem) -> String {
    if !category.id.trim().is_empty() {
        category.id.clone()
    } else {
        let param = category
            .endpoint_params
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(&category.title);
        format!("FEmusic_moods_and_genres_category:{param}")
    }
}

fn detect_region_code() -> String {
    for var in ["LC_ALL", "LC_CTYPE", "LANG"] {
        if let Ok(val) = std::env::var(var) {
            let locale = val.split('.').next().unwrap_or("");
            if let Some((_, region)) = locale.split_once('_') {
                let code = region.trim();
                if code.len() == 2 && code.chars().all(|c| c.is_ascii_alphabetic()) {
                    return code.to_ascii_uppercase();
                }
            }
        }
    }
    "US".to_string()
}

fn default_category_color(title: &str) -> &'static str {
    match title.trim().to_ascii_lowercase().as_str() {
        "electronic" | "dance & electronic" => "#D48B38",
        "classical" => "#946342",
        "jazz" | "jazz & soul" => "#C69055",
        "ambient" | "sleep" => "#5C768D",
        "rock" => "#A84C3C",
        "hip-hop" | "hip hop" => "#B5733A",
        "focus" => "#4A6B6C",
        "chill" => "#6A7B6E",
        "pop" => "#D4A86E",
        "workout" | "energy & workout" => "#C46B72",
        "r&b" | "rnb" | "r&b & soul" => "#8B7EA8",
        "indie" => "#5E9E68",
        _ => "#B58E62",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lyria_core::providers::{ModuleLayout, ProviderModule};
    use crate::ui::explore::category_grid::parse_hex_color;

    #[test]
    fn test_explore_state_default_init() {
        let state = ExploreState::default();
        assert!(state.spotlights.is_empty());
        assert!(state.global_charts.is_empty());
        assert!(state.viral_charts.is_empty());
        assert!(state.regional_charts.is_empty());
        assert!(state.new_releases.is_empty());
        assert!(state.category_grid.is_empty());
        assert!(state.trending_albums.is_empty());
        assert!(state.category_playlists.is_empty());
        assert!(state.is_canvas_empty());
        assert!(state.search_query.is_empty());
        assert!(state.active_category.is_none());
        assert!(!state.is_searching);
        assert!(!state.is_loading);
        assert!(!state.is_initialized);
        assert!(state.feed_error.is_none());
        assert!(state.category_error.is_none());
        assert!(state.chart_error.is_none());
    }

    #[test]
    fn test_chart_tabs_and_current_tracks() {
        let mut state = ExploreState::default();
        state.global_charts.push(TrackResult {
            id: "g1".to_string(),
            title: "Global".to_string(),
            artist: "Artist".to_string(),
            album: None,
            cover_art_url: None,
            stream_url: None,
            quality_hint: None,
            duration_ms: None,
            isrc: None,
            plays: None,
            provider_id: Some("p1".to_string()),
        });
        state.viral_charts.push(TrackResult {
            id: "v1".to_string(),
            title: "Viral".to_string(),
            artist: "Artist".to_string(),
            album: None,
            cover_art_url: None,
            stream_url: None,
            quality_hint: None,
            duration_ms: None,
            isrc: None,
            plays: None,
            provider_id: Some("p1".to_string()),
        });

        assert_eq!(state.chart_tab, ChartTab::Global);
        assert_eq!(state.current_chart_tracks().len(), 1);
        assert_eq!(state.current_chart_tracks()[0].id, "g1");

        state.chart_tab = ChartTab::Viral;
        assert_eq!(state.current_chart_tracks().len(), 1);
        assert_eq!(state.current_chart_tracks()[0].id, "v1");

        state.chart_tab = ChartTab::Regional;
        assert!(state.current_chart_tracks().is_empty());
    }

    #[test]
    fn test_build_explore_feed_payload_aggregates_and_dedups_genres() {
        let make_agg = |id: &str| AggregatedModule {
            provider_id: "yt-ext".to_string(),
            provider_name: "YT".to_string(),
            module: ProviderModule {
                id: id.to_string(),
                name: id.to_string(),
                layout: ModuleLayout::Grid,
            },
        };

        let modules = vec![
            (
                make_agg("spotlight"),
                Ok(ModuleData {
                    items: vec![ModuleItem::Spotlight(EditorialSpotlight {
                        id: "sp1".to_string(),
                        title: "Featured".to_string(),
                        artist: "Artist".to_string(),
                        cover_art_url: None,
                        description: None,
                        release_year: None,
                        track_count: None,
                        provider_id: None,
                    })],
                }),
            ),
            (
                make_agg("genres"),
                Ok(ModuleData {
                    items: vec![
                        ModuleItem::Genre(GenreItem {
                            id: "g1".to_string(),
                            title: "Jazz".to_string(),
                            endpoint_params: None,
                            color_hex: None,
                            provider_id: None,
                        }),
                        ModuleItem::Genre(GenreItem {
                            id: "g2".to_string(),
                            title: " jazz ".to_string(),
                            endpoint_params: None,
                            color_hex: Some("#112233".to_string()),
                            provider_id: None,
                        }),
                    ],
                }),
            ),
            (
                make_agg("new_releases"),
                Ok(ModuleData {
                    items: vec![ModuleItem::Album(AlbumItem {
                        id: "alb-nr".to_string(),
                        title: "Fresh Album".to_string(),
                        artist: "Artist".to_string(),
                        year: Some("2026".to_string()),
                        cover_art_url: None,
                        provider_id: None,
                    })],
                }),
            ),
            (
                make_agg("trending_albums"),
                Err("timeout".to_string()),
            ),
        ];

        let payload = build_explore_feed_payload(modules).expect("partial success should return Ok");
        assert_eq!(payload.primary_provider_id.as_deref(), Some("yt-ext"));
        assert_eq!(payload.spotlights.len(), 1);
        assert_eq!(payload.spotlights[0].provider_id.as_deref(), Some("yt-ext"));
        assert_eq!(payload.category_grid.len(), 1);
        assert_eq!(payload.category_grid[0].color_hex.as_deref(), Some("#C69055"));
        assert_eq!(payload.new_releases.len(), 1);
        assert!(payload.trending_albums.is_empty());
        assert!(payload.partial_error.as_deref().unwrap().contains("timeout"));
    }

    #[test]
    fn test_build_explore_feed_payload_all_failed_returns_err() {
        let agg = AggregatedModule {
            provider_id: "yt-ext".to_string(),
            provider_name: "YT".to_string(),
            module: ProviderModule {
                id: "charts_top".to_string(),
                name: "Charts".to_string(),
                layout: ModuleLayout::Chart4Row,
            },
        };
        let res = build_explore_feed_payload(vec![(agg, Err("network down".to_string()))]);
        assert!(res.is_err());
        assert!(res.unwrap_err().contains("network down"));
    }

    #[test]
    fn test_explore_poll_error_and_closed_channel_clears_loading() {
        let ctx = Context::default();
        let mut state = ExploreState::default();

        // Feed error clears is_loading and records feed_error
        let (feed_tx, feed_rx) = oneshot::channel();
        state.feed_generation = 1;
        state.is_loading = true;
        state.pending_feed_rx = Some(feed_rx);
        let _ = feed_tx.send((1, Err("feed failed".to_string())));
        state.poll(&ctx);
        assert!(!state.is_loading);
        assert!(state.is_initialized);
        assert_eq!(state.feed_error.as_deref(), Some("feed failed"));

        // Closed category channel clears is_category_loading and records category_error
        let (cat_tx, cat_rx) = oneshot::channel::<(u64, Result<CategoryHubPayload, String>)>();
        drop(cat_tx);
        state.is_category_loading = true;
        state.pending_category_rx = Some(cat_rx);
        state.poll(&ctx);
        assert!(!state.is_category_loading);
        assert!(state.category_error.is_some());

        // Stale generation result is ignored
        let (cat_tx2, cat_rx2) = oneshot::channel();
        state.category_generation = 5;
        state.is_category_loading = true;
        state.category_error = None;
        state.pending_category_rx = Some(cat_rx2);
        let _ = cat_tx2.send((4, Ok(CategoryHubPayload::default())));
        state.poll(&ctx);
        assert!(state.is_category_loading);

        // close_category clears state and bumps generation
        state.active_category = Some(GenreItem {
            id: "rock".to_string(),
            title: "Rock".to_string(),
            endpoint_params: None,
            color_hex: None,
            provider_id: Some("p1".to_string()),
        });
        state.close_category();
        assert!(state.active_category.is_none());
        assert!(!state.is_category_loading);
        assert!(!state.has_in_flight());
    }

    #[test]
    fn test_search_results_feed_data_counts() {
        let mut feed = SearchResultsFeedData::default();
        assert!(feed.is_empty());
        assert_eq!(feed.total_count(), 0);

        feed.songs.push(TrackResult {
            id: "s1".to_string(),
            title: "Song 1".to_string(),
            artist: "Artist 1".to_string(),
            album: None,
            cover_art_url: None,
            stream_url: None,
            quality_hint: None,
            duration_ms: Some(180_000),
            isrc: None,
            plays: None,
            provider_id: Some("youtube-wasm".to_string()),
        });

        assert!(!feed.is_empty());
        assert_eq!(feed.total_count(), 1);

        feed.top_result = Some(TopResultItem {
            id: "top-1".to_string(),
            title: "Top Title".to_string(),
            subtitle: "Top Subtitle".to_string(),
            item_type: "song".to_string(),
            cover_art_url: None,
            provider_id: Some("youtube-wasm".to_string()),
            provider_name: Some("YouTube Music".to_string()),
        });

        assert_eq!(feed.total_count(), 2);
    }

    #[test]
    fn test_category_hex_color_parser() {
        let c1 = parse_hex_color("#D48B38");
        assert_eq!(c1.r(), 0xD4);
        assert_eq!(c1.g(), 0x8B);
        assert_eq!(c1.b(), 0x38);

        let c2 = parse_hex_color("5C768D");
        assert_eq!(c2.r(), 0x5C);
        assert_eq!(c2.g(), 0x76);
        assert_eq!(c2.b(), 0x8D);

        // Fallback for invalid hex
        let fallback = parse_hex_color("invalid");
        assert_eq!(fallback, crate::ui::theme::palette().primary_dark);
    }

    #[test]
    fn test_search_filter_provider_keys() {
        assert_eq!(SearchFilter::All.provider_filter_key(), None);
        assert_eq!(SearchFilter::Songs.provider_filter_key(), Some("songs"));
        assert_eq!(SearchFilter::Albums.provider_filter_key(), Some("albums"));
        assert_eq!(SearchFilter::Artists.provider_filter_key(), Some("artists"));
        assert_eq!(SearchFilter::Playlists.provider_filter_key(), Some("playlists"));
    }

    #[test]
    fn test_merge_search_category_results_dedups() {
        let mut existing = SearchResultsFeedData::default();
        existing.songs.push(TrackResult {
            id: "s1".to_string(),
            title: "Song 1".to_string(),
            artist: "Artist".to_string(),
            album: None,
            cover_art_url: None,
            stream_url: None,
            quality_hint: None,
            duration_ms: None,
            isrc: None,
            plays: None,
            provider_id: None,
        });

        let mut incoming = SearchResultsFeedData::default();
        incoming.songs.push(existing.songs[0].clone());
        incoming.songs.push(TrackResult {
            id: "s2".to_string(),
            title: "Song 2".to_string(),
            artist: "Artist".to_string(),
            album: None,
            cover_art_url: None,
            stream_url: None,
            quality_hint: None,
            duration_ms: None,
            isrc: None,
            plays: None,
            provider_id: None,
        });

        merge_search_category_results(&mut existing, SearchFilter::Songs, incoming);
        assert_eq!(existing.songs.len(), 2);
        assert_eq!(existing.songs[0].id, "s1");
        assert_eq!(existing.songs[1].id, "s2");
    }

    #[test]
    fn test_search_query_input_serde_backwards_compat() {
        let old_json = r#"{"query":"radio bershy","filter":"songs"}"#;
        let parsed: lyria_core::providers::SearchQueryInput =
            serde_json::from_str(old_json).unwrap();
        assert_eq!(parsed.continuation_token, None);

        let with_token = lyria_core::providers::SearchQueryInput {
            query: "radio bershy".to_string(),
            filter: Some("songs".to_string()),
            continuation_token: Some("page2".to_string()),
        };
        let encoded = serde_json::to_string(&with_token).unwrap();
        assert!(encoded.contains("continuation_token"));
        let decoded: lyria_core::providers::SearchQueryInput =
            serde_json::from_str(&encoded).unwrap();
        assert_eq!(decoded, with_token);
    }

    #[test]
    fn test_continuation_token_loop_guard() {
        let mut tokens = HashMap::new();
        apply_category_continuation_token(&mut tokens, SearchFilter::Songs, Some("tok1".to_string()));
        assert_eq!(tokens.get(&SearchFilter::Songs).map(String::as_str), Some("tok1"));

        // Repeating the exact same token clears it to prevent infinite loops
        apply_category_continuation_token(&mut tokens, SearchFilter::Songs, Some("tok1".to_string()));
        assert!(!tokens.contains_key(&SearchFilter::Songs));

        // New token is accepted; empty/None clears
        apply_category_continuation_token(&mut tokens, SearchFilter::Songs, Some("tok2".to_string()));
        assert_eq!(tokens.get(&SearchFilter::Songs).map(String::as_str), Some("tok2"));
        apply_category_continuation_token(&mut tokens, SearchFilter::Songs, Some("   ".to_string()));
        assert!(!tokens.contains_key(&SearchFilter::Songs));
    }
}
