use std::collections::HashSet;
use std::time::Instant;
use egui::{ColorImage, Context, TextureHandle, TextureOptions};
use lyria_core::queue::{QueueTrack, TrackSourceInfo};
use lyria_core::AppState;
use lyria_core::LocalTrack;
use lyria_core::providers::{
    AlbumItem, ArtistItem, CategoryShelf, EditorialSpotlight, GenreItem, PlaylistItem, TopResultItem,
    TrackResult,
};

// ── Explore Vector Icons ──

pub struct ExploreIcons {
    pub search: TextureHandle,
    pub close: TextureHandle,
    pub refresh: TextureHandle,
    pub disc: TextureHandle,
    pub chart: TextureHandle,
    pub flame: TextureHandle,
    pub globe: TextureHandle,
    pub map_pin: TextureHandle,
    pub squares_four: TextureHandle,
    pub caret_left: TextureHandle,
    pub caret_right: TextureHandle,
    pub caret_down: TextureHandle,
    pub caret_up: TextureHandle,
    pub arrow_left: TextureHandle,
    pub music_notes: TextureHandle,
    pub sparkle: TextureHandle,
    pub check: TextureHandle,
}

impl ExploreIcons {
    pub fn new(ctx: &Context) -> Self {
        Self {
            search: load_tex(ctx, "exp_search", include_bytes!("../../../assets/icons/explore/magnifying_glass_bold.png")),
            close: load_tex(ctx, "exp_close", include_bytes!("../../../assets/icons/explore/x_bold.png")),
            refresh: load_tex(ctx, "exp_refresh", include_bytes!("../../../assets/icons/explore/arrow_clockwise_bold.png")),
            disc: load_tex(ctx, "exp_disc", include_bytes!("../../../assets/icons/explore/disc_bold.png")),
            chart: load_tex(ctx, "exp_chart", include_bytes!("../../../assets/icons/explore/chart_line_up_bold.png")),
            flame: load_tex(ctx, "exp_flame", include_bytes!("../../../assets/icons/explore/flame_bold.png")),
            globe: load_tex(ctx, "exp_globe", include_bytes!("../../../assets/icons/explore/globe_bold.png")),
            map_pin: load_tex(ctx, "exp_map_pin", include_bytes!("../../../assets/icons/explore/map_pin_bold.png")),
            squares_four: load_tex(ctx, "exp_squares_four", include_bytes!("../../../assets/icons/explore/squares_four_bold.png")),
            caret_left: load_tex(ctx, "exp_caret_left", include_bytes!("../../../assets/icons/explore/caret_left_bold.png")),
            caret_right: load_tex(ctx, "exp_caret_right", include_bytes!("../../../assets/icons/explore/caret_right_bold.png")),
            caret_down: load_tex(ctx, "exp_caret_down", include_bytes!("../../../assets/icons/explore/caret_down_bold.png")),
            caret_up: load_tex(ctx, "exp_caret_up", include_bytes!("../../../assets/icons/explore/caret_up_bold.png")),
            arrow_left: load_tex(ctx, "exp_arrow_left", include_bytes!("../../../assets/icons/explore/arrow_left_bold.png")),
            music_notes: load_tex(ctx, "exp_music_notes", include_bytes!("../../../assets/icons/explore/music_notes_bold.png")),
            sparkle: load_tex(ctx, "exp_sparkle", include_bytes!("../../../assets/icons/explore/sparkle_bold.png")),
            check: load_tex(ctx, "exp_check", include_bytes!("../../../assets/icons/explore/check_bold.png")),
        }
    }
}

fn load_tex(ctx: &Context, name: &str, bytes: &[u8]) -> TextureHandle {
    let img = image::load_from_memory(bytes).expect("Valid embedded PNG icon").to_rgba8();
    let (w, h) = img.dimensions();
    let pixels = img.into_raw();
    let color_img = ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &pixels);
    ctx.load_texture(name, color_img, TextureOptions::LINEAR)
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SearchFilter {
    #[default]
    All,
    Songs,
    Albums,
    Artists,
    Playlists,
}

impl SearchFilter {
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

// ── Search Result Structure ──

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

    pub fn total_count(&self) -> usize {
        (if self.top_result.is_some() { 1 } else { 0 })
            + self.songs.len()
            + self.albums.len()
            + self.artists.len()
            + self.playlists.len()
            + self.local_tracks.len()
    }
}

// ── Playback Dispatch Helpers ──

pub fn play_track_result_helper(state: &AppState, track: &TrackResult, default_provider: &str) {
    let p_id = track.provider_id.clone().unwrap_or_else(|| default_provider.to_string());
    let queue_track = QueueTrack {
        instance_id: uuid::Uuid::new_v4().to_string(),
        title: track.title.clone(),
        artist: Some(track.artist.clone()),
        track_number: Some(1),
        source: TrackSourceInfo::Remote {
            provider_id: p_id,
            remote_track_id: track.id.clone(),
            stream_url: None,
            quality_hint: Some("lossless".to_string()),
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
    let p_id = default_provider.to_string();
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

#[allow(dead_code)]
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
    pub pending_search_rx: Option<tokio::sync::oneshot::Receiver<SearchResultsFeedData>>,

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
    pub category_tracks: Vec<TrackResult>,
    pub category_albums: Vec<AlbumItem>,
    pub is_category_loading: bool,

    pub is_loading: bool,
    pub is_initialized: bool,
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
            pending_search_rx: None,

            spotlights: default_spotlights(),
            active_spotlight_idx: 0,
            last_spotlight_advance: Instant::now(),
            is_spotlight_hovered: false,

            chart_tab: ChartTab::Global,
            global_charts: default_global_charts(),
            viral_charts: default_viral_charts(),
            regional_charts: default_regional_charts(),

            new_releases: default_new_releases(),
            new_releases_page: 0,

            category_grid: default_category_grid(),
            show_all_categories: false,

            trending_albums: default_trending_albums(),

            active_category: None,
            category_shelves: Vec::new(),
            category_tracks: Vec::new(),
            category_albums: Vec::new(),
            is_category_loading: false,

            is_loading: false,
            is_initialized: false,
        }
    }
}

impl ExploreState {
    pub fn current_chart_tracks(&self) -> &[TrackResult] {
        match self.chart_tab {
            ChartTab::Global => &self.global_charts,
            ChartTab::Viral => &self.viral_charts,
            ChartTab::Regional => &self.regional_charts,
        }
    }
}

// ── Default Curated Data ──

fn default_spotlights() -> Vec<EditorialSpotlight> {
    vec![
        EditorialSpotlight {
            id: "spotlight-ram".to_string(),
            title: "Random Access Memories".to_string(),
            artist: "Daft Punk".to_string(),
            cover_art_url: Some("https://images.unsplash.com/photo-1618005182384-a83a8bd57fbe?q=80&w=600&auto=format&fit=crop".to_string()),
            description: Some("Grammy-winning electronic masterpiece featuring organic instrumentation and analog synthesizers.".to_string()),
            release_year: Some("2013".to_string()),
            track_count: Some(13),
        },
        EditorialSpotlight {
            id: "spotlight-starboy".to_string(),
            title: "Starboy".to_string(),
            artist: "The Weeknd".to_string(),
            cover_art_url: Some("https://images.unsplash.com/photo-1514525253161-7a46d19cd819?q=80&w=600&auto=format&fit=crop".to_string()),
            description: Some("Chart-topping electropop and R&B with moody synths and infectious kinetic rhythms.".to_string()),
            release_year: Some("2016".to_string()),
            track_count: Some(18),
        },
        EditorialSpotlight {
            id: "spotlight-nightcall".to_string(),
            title: "OutRun".to_string(),
            artist: "Kavinsky".to_string(),
            cover_art_url: Some("https://images.unsplash.com/photo-1508700115892-45ecd05ae2ad?q=80&w=600&auto=format&fit=crop".to_string()),
            description: Some("Pioneering synthwave and cinematic French electro featuring the iconic anthem Nightcall.".to_string()),
            release_year: Some("2013".to_string()),
            track_count: Some(14),
        },
    ]
}

fn default_global_charts() -> Vec<TrackResult> {
    vec![
        TrackResult {
            id: "dQw4w9WgXcQ".to_string(),
            title: "Starboy".to_string(),
            artist: "The Weeknd ft. Daft Punk".to_string(),
            album: Some("Starboy".to_string()),
            cover_art_url: Some("https://images.unsplash.com/photo-1514525253161-7a46d19cd819?q=80&w=400&auto=format&fit=crop".to_string()),
            stream_url: None,
            quality_hint: Some("lossless".to_string()),
            duration_ms: Some(230_000),
            isrc: None,
            plays: Some("2.8B".to_string()),
            provider_id: Some("youtube-wasm".to_string()),
        },
        TrackResult {
            id: "4NRXx6U8ABQ".to_string(),
            title: "Nightcall".to_string(),
            artist: "Kavinsky".to_string(),
            album: Some("OutRun".to_string()),
            cover_art_url: Some("https://images.unsplash.com/photo-1618005182384-a83a8bd57fbe?q=80&w=400&auto=format&fit=crop".to_string()),
            stream_url: None,
            quality_hint: Some("hi-res".to_string()),
            duration_ms: Some(259_000),
            isrc: None,
            plays: Some("840M".to_string()),
            provider_id: Some("youtube-wasm".to_string()),
        },
        TrackResult {
            id: "dX3k_QDnzHE".to_string(),
            title: "Midnight City".to_string(),
            artist: "M83".to_string(),
            album: Some("Hurry Up, We're Dreaming".to_string()),
            cover_art_url: Some("https://images.unsplash.com/photo-1518709268805-4e9042af9f23?q=80&w=400&auto=format&fit=crop".to_string()),
            stream_url: None,
            quality_hint: Some("lossless".to_string()),
            duration_ms: Some(243_000),
            isrc: None,
            plays: Some("1.2B".to_string()),
            provider_id: Some("youtube-wasm".to_string()),
        },
        TrackResult {
            id: "a5uQMwRMHcs".to_string(),
            title: "Instant Crush".to_string(),
            artist: "Daft Punk ft. Julian Casablancas".to_string(),
            album: Some("Random Access Memories".to_string()),
            cover_art_url: Some("https://images.unsplash.com/photo-1598488035139-bdbb2231ce04?q=80&w=400&auto=format&fit=crop".to_string()),
            stream_url: None,
            quality_hint: Some("lossless".to_string()),
            duration_ms: Some(337_000),
            isrc: None,
            plays: Some("680M".to_string()),
            provider_id: Some("youtube-wasm".to_string()),
        },
        TrackResult {
            id: "5NV6Rdv1a3I".to_string(),
            title: "Get Lucky".to_string(),
            artist: "Daft Punk ft. Pharrell Williams".to_string(),
            album: Some("Random Access Memories".to_string()),
            cover_art_url: Some("https://images.unsplash.com/photo-1508700115892-45ecd05ae2ad?q=80&w=400&auto=format&fit=crop".to_string()),
            stream_url: None,
            quality_hint: Some("lossless".to_string()),
            duration_ms: Some(248_000),
            isrc: None,
            plays: Some("1.5B".to_string()),
            provider_id: Some("youtube-wasm".to_string()),
        },
    ]
}

fn default_viral_charts() -> Vec<TrackResult> {
    vec![
        TrackResult {
            id: "viral-1".to_string(),
            title: "Birds of a Feather".to_string(),
            artist: "Billie Eilish".to_string(),
            album: Some("HIT ME HARD AND SOFT".to_string()),
            cover_art_url: Some("https://images.unsplash.com/photo-1534447677768-be436bb09401?q=80&w=400&auto=format&fit=crop".to_string()),
            stream_url: None,
            quality_hint: Some("lossless".to_string()),
            duration_ms: Some(198_000),
            isrc: None,
            plays: Some("1.1B".to_string()),
            provider_id: Some("youtube-wasm".to_string()),
        },
        TrackResult {
            id: "viral-2".to_string(),
            title: "Espresso".to_string(),
            artist: "Sabrina Carpenter".to_string(),
            album: Some("Short n' Sweet".to_string()),
            cover_art_url: Some("https://images.unsplash.com/photo-1511671782779-c97d3d27a1d4?q=80&w=400&auto=format&fit=crop".to_string()),
            stream_url: None,
            quality_hint: Some("lossless".to_string()),
            duration_ms: Some(175_000),
            isrc: None,
            plays: Some("1.4B".to_string()),
            provider_id: Some("youtube-wasm".to_string()),
        },
        TrackResult {
            id: "viral-3".to_string(),
            title: "Heat Waves".to_string(),
            artist: "Glass Animals".to_string(),
            album: Some("Dreamland".to_string()),
            cover_art_url: Some("https://images.unsplash.com/photo-1501386761578-eac5c94b800a?q=80&w=400&auto=format&fit=crop".to_string()),
            stream_url: None,
            quality_hint: Some("lossless".to_string()),
            duration_ms: Some(238_000),
            isrc: None,
            plays: Some("2.4B".to_string()),
            provider_id: Some("youtube-wasm".to_string()),
        },
        TrackResult {
            id: "viral-4".to_string(),
            title: "Houdini".to_string(),
            artist: "Dua Lipa".to_string(),
            album: Some("Radical Optimism".to_string()),
            cover_art_url: Some("https://images.unsplash.com/photo-1514525253161-7a46d19cd819?q=80&w=400&auto=format&fit=crop".to_string()),
            stream_url: None,
            quality_hint: Some("lossless".to_string()),
            duration_ms: Some(185_000),
            isrc: None,
            plays: Some("580M".to_string()),
            provider_id: Some("youtube-wasm".to_string()),
        },
    ]
}

fn default_regional_charts() -> Vec<TrackResult> {
    vec![
        TrackResult {
            id: "reg-1".to_string(),
            title: "Chammak Challo".to_string(),
            artist: "Vishal-Shekhar ft. Akon".to_string(),
            album: Some("Ra.One".to_string()),
            cover_art_url: Some("https://images.unsplash.com/photo-1493225457124-a3eb161ffa5f?q=80&w=400&auto=format&fit=crop".to_string()),
            stream_url: None,
            quality_hint: Some("lossless".to_string()),
            duration_ms: Some(226_000),
            isrc: None,
            plays: Some("520M".to_string()),
            provider_id: Some("youtube-wasm".to_string()),
        },
        TrackResult {
            id: "reg-2".to_string(),
            title: "Lover".to_string(),
            artist: "Diljit Dosanjh".to_string(),
            album: Some("MoonChild Era".to_string()),
            cover_art_url: Some("https://images.unsplash.com/photo-1465847899084-d164df4dedc6?q=80&w=400&auto=format&fit=crop".to_string()),
            stream_url: None,
            quality_hint: Some("lossless".to_string()),
            duration_ms: Some(191_000),
            isrc: None,
            plays: Some("320M".to_string()),
            provider_id: Some("youtube-wasm".to_string()),
        },
        TrackResult {
            id: "reg-3".to_string(),
            title: "Kesariya".to_string(),
            artist: "Arijit Singh & Pritam".to_string(),
            album: Some("Brahmastra".to_string()),
            cover_art_url: Some("https://images.unsplash.com/photo-1518709268805-4e9042af9f23?q=80&w=400&auto=format&fit=crop".to_string()),
            stream_url: None,
            quality_hint: Some("lossless".to_string()),
            duration_ms: Some(268_000),
            isrc: None,
            plays: Some("710M".to_string()),
            provider_id: Some("youtube-wasm".to_string()),
        },
    ]
}

fn default_new_releases() -> Vec<AlbumItem> {
    vec![
        AlbumItem {
            id: "nr-1".to_string(),
            title: "CHROMAKOPIA".to_string(),
            artist: "Tyler, The Creator".to_string(),
            year: Some("2024".to_string()),
            cover_art_url: Some("https://images.unsplash.com/photo-1514525253161-7a46d19cd819?q=80&w=400&auto=format&fit=crop".to_string()),
        },
        AlbumItem {
            id: "nr-2".to_string(),
            title: "HIT ME HARD AND SOFT".to_string(),
            artist: "Billie Eilish".to_string(),
            year: Some("2024".to_string()),
            cover_art_url: Some("https://images.unsplash.com/photo-1534447677768-be436bb09401?q=80&w=400&auto=format&fit=crop".to_string()),
        },
        AlbumItem {
            id: "nr-3".to_string(),
            title: "Short n' Sweet".to_string(),
            artist: "Sabrina Carpenter".to_string(),
            year: Some("2024".to_string()),
            cover_art_url: Some("https://images.unsplash.com/photo-1511671782779-c97d3d27a1d4?q=80&w=400&auto=format&fit=crop".to_string()),
        },
        AlbumItem {
            id: "nr-4".to_string(),
            title: "GNX".to_string(),
            artist: "Kendrick Lamar".to_string(),
            year: Some("2024".to_string()),
            cover_art_url: Some("https://images.unsplash.com/photo-1508700115892-45ecd05ae2ad?q=80&w=400&auto=format&fit=crop".to_string()),
        },
        AlbumItem {
            id: "nr-5".to_string(),
            title: "Brat".to_string(),
            artist: "Charli xcx".to_string(),
            year: Some("2024".to_string()),
            cover_art_url: Some("https://images.unsplash.com/photo-1598488035139-bdbb2231ce04?q=80&w=400&auto=format&fit=crop".to_string()),
        },
        AlbumItem {
            id: "nr-6".to_string(),
            title: "The Tortured Poets Department".to_string(),
            artist: "Taylor Swift".to_string(),
            year: Some("2024".to_string()),
            cover_art_url: Some("https://images.unsplash.com/photo-1470225620780-dba8ba36b745?q=80&w=400&auto=format&fit=crop".to_string()),
        },
    ]
}

fn default_category_grid() -> Vec<GenreItem> {
    vec![
        GenreItem { id: "electronic".to_string(), title: "Electronic".to_string(), endpoint_params: None, color_hex: Some("#D48B38".to_string()) },
        GenreItem { id: "classical".to_string(), title: "Classical".to_string(), endpoint_params: None, color_hex: Some("#946342".to_string()) },
        GenreItem { id: "jazz".to_string(), title: "Jazz & Soul".to_string(), endpoint_params: None, color_hex: Some("#C69055".to_string()) },
        GenreItem { id: "ambient".to_string(), title: "Ambient".to_string(), endpoint_params: None, color_hex: Some("#5C768D".to_string()) },
        GenreItem { id: "rock".to_string(), title: "Rock".to_string(), endpoint_params: None, color_hex: Some("#A84C3C".to_string()) },
        GenreItem { id: "hip-hop".to_string(), title: "Hip-Hop".to_string(), endpoint_params: None, color_hex: Some("#B5733A".to_string()) },
        GenreItem { id: "focus".to_string(), title: "Focus".to_string(), endpoint_params: None, color_hex: Some("#4A6B6C".to_string()) },
        GenreItem { id: "chill".to_string(), title: "Chill".to_string(), endpoint_params: None, color_hex: Some("#6A7B6E".to_string()) },
        GenreItem { id: "pop".to_string(), title: "Pop".to_string(), endpoint_params: None, color_hex: Some("#D4A86E".to_string()) },
        GenreItem { id: "workout".to_string(), title: "Workout".to_string(), endpoint_params: None, color_hex: Some("#C46B72".to_string()) },
        GenreItem { id: "rnb".to_string(), title: "R&B".to_string(), endpoint_params: None, color_hex: Some("#8B7EA8".to_string()) },
        GenreItem { id: "indie".to_string(), title: "Indie".to_string(), endpoint_params: None, color_hex: Some("#5E9E68".to_string()) },
    ]
}

fn default_trending_albums() -> Vec<AlbumItem> {
    vec![
        AlbumItem {
            id: "trend-1".to_string(),
            title: "OutRun".to_string(),
            artist: "Kavinsky".to_string(),
            year: Some("2013".to_string()),
            cover_art_url: Some("https://images.unsplash.com/photo-1508700115892-45ecd05ae2ad?q=80&w=400&auto=format&fit=crop".to_string()),
        },
        AlbumItem {
            id: "trend-2".to_string(),
            title: "Discovery".to_string(),
            artist: "Daft Punk".to_string(),
            year: Some("2001".to_string()),
            cover_art_url: Some("https://images.unsplash.com/photo-1518709268805-4e9042af9f23?q=80&w=400&auto=format&fit=crop".to_string()),
        },
        AlbumItem {
            id: "trend-3".to_string(),
            title: "Hurry Up, We're Dreaming".to_string(),
            artist: "M83".to_string(),
            year: Some("2011".to_string()),
            cover_art_url: Some("https://images.unsplash.com/photo-1493225457124-a3eb161ffa5f?q=80&w=400&auto=format&fit=crop".to_string()),
        },
        AlbumItem {
            id: "trend-4".to_string(),
            title: "Immunity".to_string(),
            artist: "Jon Hopkins".to_string(),
            year: Some("2013".to_string()),
            cover_art_url: Some("https://images.unsplash.com/photo-1514525253161-7a46d19cd819?q=80&w=400&auto=format&fit=crop".to_string()),
        },
        AlbumItem {
            id: "trend-5".to_string(),
            title: "Epoch".to_string(),
            artist: "Tycho".to_string(),
            year: Some("2016".to_string()),
            cover_art_url: Some("https://images.unsplash.com/photo-1534447677768-be436bb09401?q=80&w=400&auto=format&fit=crop".to_string()),
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::Color32;
    use crate::ui::explore::category_grid::parse_hex_color;

    #[test]
    fn test_explore_state_default_init() {
        let state = ExploreState::default();
        assert!(!state.spotlights.is_empty(), "Spotlights should be populated");
        assert_eq!(state.active_spotlight_idx, 0);
        assert_eq!(state.global_charts.len(), 5);
        assert_eq!(state.viral_charts.len(), 4);
        assert_eq!(state.regional_charts.len(), 3);
        assert_eq!(state.new_releases.len(), 6);
        assert_eq!(state.category_grid.len(), 12);
        assert_eq!(state.trending_albums.len(), 5);
        assert!(state.search_query.is_empty());
        assert!(state.active_category.is_none());
        assert!(!state.is_searching);
    }

    #[test]
    fn test_chart_tabs_and_current_tracks() {
        let mut state = ExploreState::default();
        assert_eq!(state.chart_tab, ChartTab::Global);
        assert_eq!(state.current_chart_tracks().len(), 5);

        state.chart_tab = ChartTab::Viral;
        assert_eq!(state.current_chart_tracks().len(), 4);

        state.chart_tab = ChartTab::Regional;
        assert_eq!(state.current_chart_tracks().len(), 3);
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
        assert_eq!(fallback, Color32::from_rgb(181, 142, 98));
    }
}
