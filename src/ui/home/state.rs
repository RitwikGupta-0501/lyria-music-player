use std::sync::Arc;
use tokio::sync::oneshot;
use tokio_util::sync::CancellationToken;

use lyria_core::AppState;
use lyria_core::db::canonical::FederatedTrack;
use lyria_core::db::queries::{ColdStartSeedItem, IncompleteSessionItem};
use lyria_core::db::DbRequest;
use lyria_core::providers::recommendations::{
    AdjacentHorizonPayload, FederatedShelfResult, HomeLocalShelves, RadioMixCard,
};
use lyria_core::queue::{QueueTrack, TrackSourceInfo};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeavyRotationTab {
    Artists,
    Albums,
}

#[derive(Debug, Clone)]
pub struct HomeExtensionShelf {
    pub provider_id: String,
    pub provider_name: String,
    pub module_id: String,
    pub title: String,
    pub subtitle: Option<String>,
    pub layout: lyria_core::providers::ModuleLayout,
    pub items: Vec<lyria_core::providers::ModuleItem>,
}

pub struct HomeViewState {
    pub current_mood: String,
    pub is_loading_local: bool,
    pub is_loading_remote: bool,
    pub phase1_loaded: bool,
    pub has_telemetry: bool,
    pub initialized: bool,

    pub local_shelves: Option<HomeLocalShelves>,
    pub radio_mixes: Vec<RadioMixCard>,
    pub adjacent_horizons: Vec<AdjacentHorizonPayload>,
    pub active_horizon_index: usize,
    pub daily_discover: Vec<FederatedTrack>,
    pub heavy_rotation_tab: HeavyRotationTab,
    pub extension_shelves: Vec<HomeExtensionShelf>,

    // Carousel scroll offsets for smooth mousewheel/chevron dragging
    pub radio_scroll_offset: f32,
    pub discover_scroll_offset: f32,
    pub artists_scroll_offset: f32,
    pub albums_scroll_offset: f32,
    pub forgotten_scroll_offset: f32,
    pub jump_back_scroll_offset: f32,

    ui_events: Option<crate::ui::events::UiEventSender>,
}

impl HomeViewState {
    pub fn new(state: &AppState, ui_events: &crate::ui::events::UiEventSender) -> Self {
        let mut view = Self {
            current_mood: "All".to_string(),
            is_loading_local: false,
            is_loading_remote: false,
            phase1_loaded: false,
            has_telemetry: false,
            initialized: false,
            local_shelves: None,
            radio_mixes: Vec::new(),
            adjacent_horizons: Vec::new(),
            active_horizon_index: 0,
            daily_discover: Vec::new(),
            heavy_rotation_tab: HeavyRotationTab::Artists,
            extension_shelves: Vec::new(),
            radio_scroll_offset: 0.0,
            discover_scroll_offset: 0.0,
            artists_scroll_offset: 0.0,
            albums_scroll_offset: 0.0,
            forgotten_scroll_offset: 0.0,
            jump_back_scroll_offset: 0.0,
            ui_events: Some(ui_events.clone()),
        };

        if state.startup_config.onboarding_completed
            && state.startup_config.default_start_tab == "home"
        {
            view.refresh_all(state);
        }
        view
    }

    pub fn ensure_initialized(&mut self, state: &AppState) {
        if !self.initialized && !self.is_loading_local && !self.phase1_loaded {
            self.refresh_all(state);
        }
    }

    pub fn apply_local_loaded(&mut self, result: Result<HomeLocalShelves, String>) {
        self.is_loading_local = false;
        self.phase1_loaded = true;
        if let Ok(shelves) = result {
            let has_any_activity = !shelves.quick_picks.is_empty()
                || !shelves.heavy_rotation.artists.is_empty()
                || !shelves.heavy_rotation.albums.is_empty()
                || !shelves.jump_back_in.is_empty()
                || !shelves.forgotten_favorites.is_empty();
            self.has_telemetry = has_any_activity;
            self.local_shelves = Some(shelves);
        }
    }

    pub fn apply_radios_loaded(&mut self, result: Result<Vec<RadioMixCard>, String>) {
        if let Ok(cards) = result {
            self.radio_mixes = cards;
        }
    }

    pub fn apply_horizons_loaded(&mut self, result: Result<Vec<AdjacentHorizonPayload>, String>) {
        if let Ok(horizons) = result {
            self.adjacent_horizons = horizons;
            if self.active_horizon_index >= self.adjacent_horizons.len() {
                self.active_horizon_index = 0;
            }
        }
    }

    pub fn apply_discover_loaded(&mut self, shelf_result: FederatedShelfResult) {
        self.is_loading_remote = false;
        self.daily_discover = shelf_result.tracks;
    }

    pub fn apply_extension_shelves_loaded(&mut self, shelves: Vec<HomeExtensionShelf>) {
        self.extension_shelves = shelves;
    }

    pub fn poll(&mut self, _ctx: &egui::Context) {
        // Home async results arrive via UiEvent.
    }

    pub fn refresh_all(&mut self, state: &AppState) {
        self.initialized = true;
        self.refresh_local(state);
        self.refresh_remote(state);
    }

    pub fn refresh_local(&mut self, state: &AppState) {
        let Some(ev_tx) = self.ui_events.clone() else {
            return;
        };
        self.is_loading_local = true;
        let compiler = state.recommendation_compiler.clone();
        let mood = if self.current_mood == "All" {
            None
        } else {
            Some(self.current_mood.clone())
        };

        state.tokio_handle.spawn(async move {
            let res = tokio::task::spawn_blocking(move || compiler.get_local_shelves(mood.as_deref()))
                .await
                .unwrap_or_else(|e| Err(e.to_string()));
            ev_tx.send(crate::ui::events::UiEvent::HomeLocalLoaded(res));
        });
    }

    pub fn refresh_remote(&mut self, state: &AppState) {
        let Some(ev_tx) = self.ui_events.clone() else {
            return;
        };
        self.is_loading_remote = true;
        let compiler_radios = state.recommendation_compiler.clone();
        let mood = if self.current_mood == "All" {
            None
        } else {
            Some(self.current_mood.clone())
        };

        // 1. Radio mixes
        let ev_radios = ev_tx.clone();
        state.tokio_handle.spawn(async move {
            let res = tokio::task::spawn_blocking(move || {
                compiler_radios.compile_algorithmic_radios(mood.as_deref())
            })
            .await
            .unwrap_or_else(|e| Err(e.to_string()));
            ev_radios.send(crate::ui::events::UiEvent::HomeRadiosLoaded(res));
        });

        // 2. Adjacent horizons
        let compiler_horizons = state.recommendation_compiler.clone();
        let ev_horizons = ev_tx.clone();
        state.tokio_handle.spawn(async move {
            let res = tokio::task::spawn_blocking(move || compiler_horizons.compute_adjacent_horizons())
                .await
                .unwrap_or_else(|e| Err(e.to_string()));
            ev_horizons.send(crate::ui::events::UiEvent::HomeHorizonsLoaded(res));
        });

        // 3. Daily Discover
        let compiler_discover = state.recommendation_compiler.clone();
        let mood_discover = if self.current_mood == "All" {
            None
        } else {
            Some(self.current_mood.clone())
        };

        state.tokio_handle.spawn(async move {
            let seeds = tokio::task::spawn_blocking({
                let comp = compiler_discover.clone();
                move || comp.get_daily_discover_seeds(mood_discover.as_deref()).unwrap_or_default()
            })
            .await
            .unwrap_or_default();

            let cancel = CancellationToken::new();
            let res = compiler_discover
                .get_federated_daily_discover(seeds, cancel)
                .await;
            ev_tx.send(crate::ui::events::UiEvent::HomeDiscoverLoaded(res));
        });

        // 4. Extension Home Sections (appended below Zone 3 / Cold Start; fails silently)
        if let Some(ev_ext) = self.ui_events.clone() {
            let sc = state.clone();
            state.tokio_handle.spawn(async move {
                let hidden_raw = lyria_core::get_setting(
                    &sc,
                    lyria_core::SETTING_HIDDEN_HOME_EXTENSIONS.to_string(),
                )
                .await
                .ok()
                .flatten();
                let hidden = lyria_core::parse_hidden_home_extensions(hidden_raw.as_deref());
                let modules = lyria_core::get_home_modules(&sc, &hidden).await;
                let mut shelves = Vec::new();
                for agg in modules {
                    match lyria_core::fetch_home_module_data(
                        &sc,
                        agg.provider_id.clone(),
                        agg.module.id.clone(),
                        false,
                    )
                    .await
                    {
                        Ok(mut data) => {
                            data.items
                                .truncate(lyria_core::providers::MAX_HOME_ITEMS_PER_MODULE);
                            if !data.items.is_empty() {
                                shelves.push(HomeExtensionShelf {
                                    provider_id: agg.provider_id,
                                    provider_name: agg.provider_name,
                                    module_id: agg.module.id,
                                    title: agg.module.name,
                                    subtitle: agg.module.subtitle,
                                    layout: agg.module.layout,
                                    items: data.items,
                                });
                            }
                        }
                        Err(e) => {
                            tracing::warn!(
                                "Failed to fetch home module '{}/{}': {}",
                                agg.provider_id,
                                agg.module.id,
                                e
                            );
                        }
                    }
                }
                ev_ext.send(crate::ui::events::UiEvent::HomeExtensionShelvesLoaded(shelves));
            });
        }
    }

    pub fn select_mood(&mut self, state: &AppState, mood: &str) {
        if self.current_mood == mood {
            return;
        }
        self.current_mood = mood.to_string();
        self.refresh_all(state);
    }

    pub fn prev_horizon(&mut self) {
        let count = self.adjacent_horizons.len();
        if count > 0 {
            if self.active_horizon_index == 0 {
                self.active_horizon_index = count - 1;
            } else {
                self.active_horizon_index -= 1;
            }
        }
    }

    pub fn next_horizon(&mut self) {
        let count = self.adjacent_horizons.len();
        if count > 0 {
            self.active_horizon_index = (self.active_horizon_index + 1) % count;
        }
    }

    #[allow(dead_code)]
    pub fn active_horizon(&self) -> Option<&AdjacentHorizonPayload> {
        self.adjacent_horizons.get(self.active_horizon_index)
    }

    pub fn toggle_like(&mut self, state: &AppState, track: &FederatedTrack) {
        let new_liked = !track.liked;

        // Optimistically update in local shelves
        if let Some(shelves) = &mut self.local_shelves {
            for t in &mut shelves.quick_picks {
                if t.canonical_key == track.canonical_key {
                    t.liked = new_liked;
                }
            }
            for t in &mut shelves.keep_listening {
                if t.canonical_key == track.canonical_key {
                    t.liked = new_liked;
                }
            }
            for t in &mut shelves.forgotten_favorites {
                if t.canonical_key == track.canonical_key {
                    t.liked = new_liked;
                }
            }
        }

        // Optimistically update in daily discover
        for t in &mut self.daily_discover {
            if t.canonical_key == track.canonical_key {
                t.liked = new_liked;
            }
        }

        // Optimistically update in adjacent horizons preview tracks
        for h in &mut self.adjacent_horizons {
            for t in &mut h.preview_tracks {
                if t.canonical_key == track.canonical_key {
                    t.liked = new_liked;
                }
            }
        }

        // Send via DB actor channel
        let (source_id, local_id) = match track.sources.first() {
            Some(TrackSourceInfo::Local { track_id, .. }) => (None, Some(*track_id)),
            Some(TrackSourceInfo::Remote {
                remote_track_id, ..
            }) => (Some(remote_track_id.clone()), None),
            None => (None, None),
        };

        let (resp_tx, _) = oneshot::channel();
        let _ = state.db_tx.send(DbRequest::ToggleCanonicalLike {
            canonical_key: track.canonical_key.clone(),
            title: Some(track.title.clone()),
            artist: Some(track.artist.clone()),
            album: track.album.clone(),
            cover_art_url: track.cover_art_url.clone(),
            provider_id: track.sources.first().and_then(|s| match s {
                TrackSourceInfo::Remote { provider_id, .. } => Some(provider_id.clone()),
                _ => None,
            }),
            source_id,
            local_track_id: local_id,
            duration_ms: track.duration_ms,
            resp: resp_tx,
        });
    }

    pub fn play_federated_track(&self, state: &AppState, track: &FederatedTrack) {
        lyria_core::playback::play_federated_track(state, track);
    }

    pub fn play_cold_start_seed(&self, state: &AppState, seed: &ColdStartSeedItem) {
        let queue_track = QueueTrack {
            instance_id: uuid::Uuid::new_v4().to_string(),
            title: seed.track_title.clone(),
            artist: Some(seed.artist.clone()),
            track_number: Some(1),
            source: TrackSourceInfo::Local {
                track_id: seed.track_id,
                file_path: seed.file_path.clone().unwrap_or_default(),
                album_id: None,
            },
        };

        lyria_core::playback::play_single_track(state, queue_track);
    }

    pub fn play_incomplete_session(&self, state: &AppState, session: &IncompleteSessionItem) {
        let source = TrackSourceInfo::Remote {
            provider_id: session.provider_id.clone(),
            remote_track_id: session
                .last_source_id
                .clone()
                .unwrap_or_else(|| session.session_id.clone()),
            stream_url: None,
            quality_hint: Some("lossless".to_string()),
            cover_art_url: session.cover_art_url.clone(),
            duration_ms: None,
        };

        let queue_track = QueueTrack {
            instance_id: uuid::Uuid::new_v4().to_string(),
            title: session.title.clone(),
            artist: Some(session.subtitle.clone()),
            track_number: Some(session.current_track_index as i64 + 1),
            source,
        };

        lyria_core::playback::play_now(state, queue_track);
    }

    pub fn play_radio_mix(&self, state: &AppState, card: &RadioMixCard) {
        let compiler = state.recommendation_compiler.clone();
        let seed = card.seed.clone();
        let app_state_clone = Arc::new(state.clone());

        state.tokio_handle.spawn(async move {
            if let Ok(res) = compiler.compile_federated_radio(&seed).await {
                if !res.tracks.is_empty() {
                    let queue_tracks: Vec<QueueTrack> = res
                        .tracks
                        .into_iter()
                        .enumerate()
                        .map(|(idx, t)| {
                            let p_id = t.provider_id.unwrap_or_else(|| "youtube-wasm".to_string());
                            QueueTrack {
                                instance_id: uuid::Uuid::new_v4().to_string(),
                                title: t.title,
                                artist: Some(t.artist),
                                track_number: Some((idx + 1) as i64),
                                source: TrackSourceInfo::Remote {
                                    provider_id: p_id,
                                    remote_track_id: t.id,
                                    stream_url: t.stream_url,
                                    quality_hint: t.quality_hint,
                                    cover_art_url: t.cover_art_url,
                                    duration_ms: t.duration_ms,
                                },
                            }
                        })
                        .collect();

                    lyria_core::playback::play_list(&app_state_clone, queue_tracks, 0);
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lyria_core::providers::CanonicalSeedV1;

    #[test]
    fn test_horizon_stepper_navigation() {
        let mut state = HomeViewState {
            current_mood: "All".to_string(),
            is_loading_local: false,
            is_loading_remote: false,
            phase1_loaded: true,
            has_telemetry: true,
            initialized: true,
            local_shelves: None,
            radio_mixes: Vec::new(),
            adjacent_horizons: vec![
                AdjacentHorizonPayload {
                    dominant_genre_or_artist: "Rock".to_string(),
                    suggested_genre: "Synthwave".to_string(),
                    tagline: "Horizon 1".to_string(),
                    description: "Desc 1".to_string(),
                    accent_color: "#FF8C38".to_string(),
                    seed: CanonicalSeedV1 {
                        abi_version: 1,
                        canonical_key: "seed1".to_string(),
                        title: "Title 1".to_string(),
                        artist: "Artist 1".to_string(),
                        album: None,
                        isrc: None,
                        duration_ms: None,
                        native_id: None,
                        provider_id: None,
                    },
                    preview_tracks: Vec::new(),
                },
                AdjacentHorizonPayload {
                    dominant_genre_or_artist: "Rock".to_string(),
                    suggested_genre: "Jazz".to_string(),
                    tagline: "Horizon 2".to_string(),
                    description: "Desc 2".to_string(),
                    accent_color: "#D4A86E".to_string(),
                    seed: CanonicalSeedV1 {
                        abi_version: 1,
                        canonical_key: "seed2".to_string(),
                        title: "Title 2".to_string(),
                        artist: "Artist 2".to_string(),
                        album: None,
                        isrc: None,
                        duration_ms: None,
                        native_id: None,
                        provider_id: None,
                    },
                    preview_tracks: Vec::new(),
                },
            ],
            active_horizon_index: 0,
            daily_discover: Vec::new(),
            heavy_rotation_tab: HeavyRotationTab::Artists,
            extension_shelves: Vec::new(),
            radio_scroll_offset: 0.0,
            discover_scroll_offset: 0.0,
            artists_scroll_offset: 0.0,
            albums_scroll_offset: 0.0,
            forgotten_scroll_offset: 0.0,
            jump_back_scroll_offset: 0.0,
            ui_events: None,
        };

        assert_eq!(state.active_horizon_index, 0);
        state.next_horizon();
        assert_eq!(state.active_horizon_index, 1);
        state.next_horizon();
        assert_eq!(state.active_horizon_index, 0, "Next should wrap to 0");

        state.prev_horizon();
        assert_eq!(state.active_horizon_index, 1, "Prev should wrap to last index");
        state.prev_horizon();
        assert_eq!(state.active_horizon_index, 0);
    }

    #[test]
    fn test_heavy_rotation_tab_switching() {
        let mut tab = HeavyRotationTab::Artists;
        assert_eq!(tab, HeavyRotationTab::Artists);
        tab = HeavyRotationTab::Albums;
        assert_eq!(tab, HeavyRotationTab::Albums);
    }
}
