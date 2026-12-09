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

pub struct HomeViewState {
    pub current_mood: String,
    pub is_loading_local: bool,
    pub is_loading_remote: bool,
    pub phase1_loaded: bool,
    pub has_telemetry: bool,

    pub local_shelves: Option<HomeLocalShelves>,
    pub radio_mixes: Vec<RadioMixCard>,
    pub adjacent_horizons: Vec<AdjacentHorizonPayload>,
    pub active_horizon_index: usize,
    pub daily_discover: Vec<FederatedTrack>,
    pub heavy_rotation_tab: HeavyRotationTab,

    // Carousel scroll offsets for smooth mousewheel/chevron dragging
    pub radio_scroll_offset: f32,
    pub discover_scroll_offset: f32,
    pub artists_scroll_offset: f32,
    pub albums_scroll_offset: f32,
    pub forgotten_scroll_offset: f32,
    pub jump_back_scroll_offset: f32,

    // Async task receivers
    pending_local_rx: Option<oneshot::Receiver<Result<HomeLocalShelves, String>>>,
    pending_radios_rx: Option<oneshot::Receiver<Result<Vec<RadioMixCard>, String>>>,
    pending_horizons_rx: Option<oneshot::Receiver<Result<Vec<AdjacentHorizonPayload>, String>>>,
    pending_discover_rx: Option<oneshot::Receiver<FederatedShelfResult>>,
}

impl HomeViewState {
    pub fn new(state: &AppState) -> Self {
        let mut view = Self {
            current_mood: "All".to_string(),
            is_loading_local: false,
            is_loading_remote: false,
            phase1_loaded: false,
            has_telemetry: false,
            local_shelves: None,
            radio_mixes: Vec::new(),
            adjacent_horizons: Vec::new(),
            active_horizon_index: 0,
            daily_discover: Vec::new(),
            heavy_rotation_tab: HeavyRotationTab::Artists,
            radio_scroll_offset: 0.0,
            discover_scroll_offset: 0.0,
            artists_scroll_offset: 0.0,
            albums_scroll_offset: 0.0,
            forgotten_scroll_offset: 0.0,
            jump_back_scroll_offset: 0.0,
            pending_local_rx: None,
            pending_radios_rx: None,
            pending_horizons_rx: None,
            pending_discover_rx: None,
        };

        view.refresh_all(state);
        view
    }

    pub fn poll(&mut self, ctx: &egui::Context) {
        if let Some(mut rx) = self.pending_local_rx.take() {
            match rx.try_recv() {
                Ok(result) => {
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
                    ctx.request_repaint();
                }
                Err(oneshot::error::TryRecvError::Empty) => {
                    self.pending_local_rx = Some(rx);
                }
                Err(oneshot::error::TryRecvError::Closed) => {
                    self.is_loading_local = false;
                    self.phase1_loaded = true;
                }
            }
        }

        if let Some(mut rx) = self.pending_radios_rx.take() {
            match rx.try_recv() {
                Ok(result) => {
                    if let Ok(cards) = result {
                        self.radio_mixes = cards;
                    }
                    ctx.request_repaint();
                }
                Err(oneshot::error::TryRecvError::Empty) => {
                    self.pending_radios_rx = Some(rx);
                }
                Err(oneshot::error::TryRecvError::Closed) => {}
            }
        }

        if let Some(mut rx) = self.pending_horizons_rx.take() {
            match rx.try_recv() {
                Ok(result) => {
                    if let Ok(horizons) = result {
                        self.adjacent_horizons = horizons;
                        if self.active_horizon_index >= self.adjacent_horizons.len() {
                            self.active_horizon_index = 0;
                        }
                    }
                    ctx.request_repaint();
                }
                Err(oneshot::error::TryRecvError::Empty) => {
                    self.pending_horizons_rx = Some(rx);
                }
                Err(oneshot::error::TryRecvError::Closed) => {}
            }
        }

        if let Some(mut rx) = self.pending_discover_rx.take() {
            match rx.try_recv() {
                Ok(shelf_result) => {
                    self.is_loading_remote = false;
                    self.daily_discover = shelf_result.tracks;
                    ctx.request_repaint();
                }
                Err(oneshot::error::TryRecvError::Empty) => {
                    self.pending_discover_rx = Some(rx);
                }
                Err(oneshot::error::TryRecvError::Closed) => {
                    self.is_loading_remote = false;
                }
            }
        }
    }

    pub fn refresh_all(&mut self, state: &AppState) {
        self.refresh_local(state);
        self.refresh_remote(state);
    }

    pub fn refresh_local(&mut self, state: &AppState) {
        self.is_loading_local = true;
        let compiler = state.recommendation_compiler.clone();
        let mood = if self.current_mood == "All" {
            None
        } else {
            Some(self.current_mood.clone())
        };

        let (tx, rx) = oneshot::channel();
        self.pending_local_rx = Some(rx);

        tokio::task::spawn_blocking(move || {
            let res = compiler.get_local_shelves(mood.as_deref());
            let _ = tx.send(res);
        });
    }

    pub fn refresh_remote(&mut self, state: &AppState) {
        self.is_loading_remote = true;
        let compiler_radios = state.recommendation_compiler.clone();
        let mood = if self.current_mood == "All" {
            None
        } else {
            Some(self.current_mood.clone())
        };

        // 1. Radio mixes
        let (radios_tx, radios_rx) = oneshot::channel();
        self.pending_radios_rx = Some(radios_rx);
        tokio::task::spawn_blocking(move || {
            let res = compiler_radios.compile_algorithmic_radios(mood.as_deref());
            let _ = radios_tx.send(res);
        });

        // 2. Adjacent horizons
        let compiler_horizons = state.recommendation_compiler.clone();
        let (horizons_tx, horizons_rx) = oneshot::channel();
        self.pending_horizons_rx = Some(horizons_rx);
        tokio::task::spawn_blocking(move || {
            let res = compiler_horizons.compute_adjacent_horizons();
            let _ = horizons_tx.send(res);
        });

        // 3. Daily Discover
        let compiler_discover = state.recommendation_compiler.clone();
        let mood_discover = if self.current_mood == "All" {
            None
        } else {
            Some(self.current_mood.clone())
        };

        let (discover_tx, discover_rx) = oneshot::channel();
        self.pending_discover_rx = Some(discover_rx);

        tokio::spawn(async move {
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
            let _ = discover_tx.send(res);
        });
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
        let source = track.sources.first().cloned().unwrap_or_else(|| {
            TrackSourceInfo::Remote {
                provider_id: "youtube-wasm".to_string(),
                remote_track_id: track.canonical_key.clone(),
                stream_url: None,
                quality_hint: Some("lossless".to_string()),
                cover_art_url: track.cover_art_url.clone(),
                duration_ms: track.duration_ms,
            }
        });

        let queue_track = QueueTrack {
            instance_id: uuid::Uuid::new_v4().to_string(),
            title: track.title.clone(),
            artist: Some(track.artist.clone()),
            track_number: Some(1),
            source,
        };

        if let Ok(mut q) = state.queue.lock() {
            let _ = q.set_queue(vec![queue_track.clone()], 0);
        }
        crate::ui::player_bar::play_queue_track(state, &queue_track);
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

        if let Ok(mut q) = state.queue.lock() {
            let _ = q.set_queue(vec![queue_track.clone()], 0);
        }
        crate::ui::player_bar::play_queue_track(state, &queue_track);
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

        if let Ok(mut q) = state.queue.lock() {
            let _ = q.set_queue(vec![queue_track.clone()], 0);
        }
        crate::ui::player_bar::play_queue_track(state, &queue_track);
    }

    pub fn play_radio_mix(&self, state: &AppState, card: &RadioMixCard) {
        let compiler = state.recommendation_compiler.clone();
        let seed = card.seed.clone();
        let app_state_clone = Arc::new(state.clone());

        tokio::spawn(async move {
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

                    if let Some(first_track) = queue_tracks.first().cloned() {
                        if let Ok(mut q) = app_state_clone.queue.lock() {
                            let _ = q.set_queue(queue_tracks, 0);
                        }
                        crate::ui::player_bar::play_queue_track(&app_state_clone, &first_track);
                    }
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
            radio_scroll_offset: 0.0,
            discover_scroll_offset: 0.0,
            artists_scroll_offset: 0.0,
            albums_scroll_offset: 0.0,
            forgotten_scroll_offset: 0.0,
            jump_back_scroll_offset: 0.0,
            pending_local_rx: None,
            pending_radios_rx: None,
            pending_horizons_rx: None,
            pending_discover_rx: None,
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
