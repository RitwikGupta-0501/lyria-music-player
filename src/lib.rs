use serde::{Serialize, Deserialize};
use tokio::sync::oneshot;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;
pub mod db;
pub mod audio;
pub mod providers;
pub mod queue;
pub mod telemetry;
pub mod feature_flags;
pub mod sandbox;
pub mod logger;
pub mod download;
pub mod lyrics;
pub mod extensions;
pub mod library;
pub mod app_state;
pub mod startup;

pub use app_state::{
    get_active_cache_dir, set_active_cache_dir, AppEventReceivers, AppState, StartupConfig,
    UiWakeCallback,
};
pub use extensions::{import_extension, open_extensions_folder, sync_providers};
pub use library::{fuzzy_match_tracks, is_supported_audio_extension, scan_local_directory};
pub use startup::{
    default_cache_dir, get_artwork_cache_dir, get_extensions_dir, get_lyria_data_dir,
    has_existing_user_data, init_app_state, resolve_cache_dir, validate_writable_dir,
};

use providers::TrackResult;
use audio::AudioCommand;
use db::DbRequest;

pub use queue::playback::{self, PlaybackUiEvent};

pub const SETTING_ONBOARDING_COMPLETED: &str = "onboarding_completed";
pub const SETTING_APP_THEME: &str = "app_theme";
pub const SETTING_LAUNCH_ANIMATION: &str = "launch_animation";
pub const SETTING_SIDEBAR_MOTION: &str = "sidebar_motion";
pub const SETTING_CACHE_DIR: &str = "cache_dir";
pub const SETTING_MUSIC_FOLDER: &str = "music_folder";
pub const SETTING_DOWNLOAD_FOLDER: &str = "download_folder";
pub const SETTING_DEFAULT_START_TAB: &str = "default_start_tab";
pub const SETTING_SEARCH_PAGINATION_MODE: &str = "search_pagination_mode";
pub const SETTING_HIDDEN_HOME_EXTENSIONS: &str = "hidden_home_extensions";

pub const DEFAULT_APP_THEME: &str = "obsidian_brass";
pub const DEFAULT_LAUNCH_ANIMATION: &str = "pulse";
pub const DEFAULT_SIDEBAR_MOTION: &str = "liquid";
pub const DEFAULT_START_TAB: &str = "library";
pub const DEFAULT_SEARCH_PAGINATION_MODE: &str = "explicit";

#[derive(Serialize, Deserialize, Clone)]
pub struct Album {
    pub id: i64,
    pub title: String,
    pub artist: Option<String>,
    pub cover_art_path: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct LocalTrack {
    pub id: i64,
    pub title: String,
    pub artist: Option<String>,
    pub album_id: Option<i64>,
    pub genre: Option<String>,
    pub track_number: Option<i64>,
    pub file_path: String,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Playlist {
    pub id: i64,
    pub name: String,
}

#[derive(serde::Serialize, serde::Deserialize, Clone)]
pub struct ProviderInfo {
    pub id: String,
    pub name: String,
    pub author: String,
    pub version: String,
    pub file_path: String,
    pub status: String,
    pub error_message: Option<String>,
    pub checksum: Option<String>,
    pub capabilities: Option<Vec<String>>,
    pub homepage: Option<String>,
    pub settings_schema: Option<String>,
    pub priority: i32,
    pub icon: Option<String>,
    pub settings: Option<String>,
    pub description: Option<String>,
}

pub async fn get_providers(state: &AppState) -> Result<Vec<ProviderInfo>, String> {
    let providers = state
        .db_client
        .read(db::queries::get_providers, |resp| DbRequest::GetProviders { resp })
        .await?;

    state.provider_manager.sync_registry(providers.clone());

    Ok(providers)
}

pub async fn warmup_all_eligible_providers(state: &AppState) {
    let (tx, rx) = tokio::sync::oneshot::channel();
    if let Err(e) = state.db_tx.send(crate::db::DbRequest::GetProviders { resp: tx }) {
        tracing::warn!("Failed to request providers for warmup: {}", e);
        return;
    }
    
    let providers = match rx.await {
        Ok(Ok(p)) => p,
        _ => return,
    };
    
    state.provider_manager.sync_registry(providers);
    let warmup_ids = state.provider_manager.get_warmup_eligible_providers();
    
    if warmup_ids.is_empty() {
        return;
    }
    
    tracing::info!("Starting background prewarm for {} provider(s): {:?}", warmup_ids.len(), warmup_ids);
    for id in warmup_ids {
        if let Err(e) = state.provider_manager.warmup_provider(&id).await {
            tracing::warn!("Failed to warmup provider '{}': {}", id, e);
        }
    }
    tracing::info!("Background prewarm for all eligible providers completed successfully");
}


pub async fn delete_provider(state: &AppState, provider_id: String) -> Result<(), String> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    state.db_tx.send(crate::db::DbRequest::DeleteProvider {
        provider_id: provider_id.clone(),
        resp: tx,
    }).map_err(|e| e.to_string())?;

    let file_path_opt = rx.await.map_err(|e| e.to_string())??;

    if let Some(file_path) = file_path_opt {
        let path = std::path::PathBuf::from(&file_path);
        let ext_dir = get_extensions_dir().ok();
        let mut removed_parent = false;
        if let Some(ref root_ext) = ext_dir {
            if let Some(parent) = path.parent() {
                if parent != root_ext && parent.parent() == Some(root_ext.as_path()) {
                    let _ = std::fs::remove_dir_all(parent);
                    removed_parent = true;
                }
            }
        }
        if !removed_parent {
            if path.exists() {
                let _ = std::fs::remove_file(&path);
            }
            let json_manifest = path.with_extension("json");
            if json_manifest.exists() {
                let _ = std::fs::remove_file(&json_manifest);
            }
        }
    }

    state.provider_manager.remove_provider(&provider_id);

    let _ = sync_providers(state).await;
    Ok(())
}

pub async fn toggle_provider(
    provider_id: String,
    enabled: bool,
    state: &AppState,
) -> Result<(), String> {
    let (tx, rx) = oneshot::channel();
    state.db_tx.send(crate::db::DbRequest::ToggleProvider { 
        provider_id, 
        enabled, 
        resp: tx 
    }).map_err(|e| e.to_string())?;
    rx.await.map_err(|e| e.to_string())??;
    Ok(())
}

pub async fn save_provider_settings(
    provider_id: String,
    settings_json: String,
    state: &AppState,
) -> Result<(), String> {
    let (tx, rx) = oneshot::channel();
    state.db_tx.send(crate::db::DbRequest::SaveProviderSettings {
        provider_id,
        settings_json,
        resp: tx,
    }).map_err(|e| e.to_string())?;
    
    rx.await.map_err(|e| e.to_string())??;
    Ok(())
}

pub async fn get_lyrics(
    state: &AppState,
    query: lyrics::models::LyricsQuery,
    provider_override: Option<String>,
) -> Result<Option<lyrics::models::LyricsResult>, String> {
    state.lyrics_manager.get_lyrics(&query, provider_override.as_deref()).await
}

pub async fn get_lyrics_providers(
    state: &AppState,
) -> Result<Vec<lyrics::models::LyricsProviderMeta>, String> {
    state.lyrics_manager.get_lyrics_providers().await
}

pub async fn set_preferred_lyrics_provider(
    state: &AppState,
    provider_id: Option<String>,
) -> Result<(), String> {
    state.lyrics_manager.set_preferred_lyrics_provider(provider_id).await
}

pub async fn clear_lyrics_cache(
    state: &AppState,
    canonical_key: Option<String>,
    target_title: Option<String>,
    target_artist: Option<String>,
) -> Result<(), String> {
    let key = if canonical_key.is_some() {
        canonical_key
    } else if let (Some(t), Some(a)) = (target_title, target_artist) {
        Some(state.lyrics_manager.generate_track_key(&t, &a))
    } else {
        None
    };
    state.lyrics_manager.clear_cache(key).await
}

pub async fn search_lyrics(
    state: &AppState,
    query: String,
    provider_override: Option<String>,
) -> Result<Vec<lyrics::models::LyricsSearchResultItem>, String> {
    state.lyrics_manager.search_lyrics(&query, provider_override.as_deref()).await
}

pub async fn apply_selected_lyrics(
    state: &AppState,
    target_title: String,
    target_artist: String,
    candidate: lyrics::models::LyricsSearchResultItem,
) -> Result<lyrics::models::LyricsResult, String> {
    let canonical_key = state.lyrics_manager.generate_track_key(&target_title, &target_artist);
    state.lyrics_manager.apply_selected_lyrics(&canonical_key, &candidate).await
}


pub async fn browse_provider_album(
    state: &AppState,
    provider_id: String,
    album_id: String,
) -> Result<crate::providers::AlbumDetailResult, String> {
    state.provider_manager.browse_album(&provider_id, &album_id).await.map_err(|e| e.to_string())
}

pub async fn browse_provider_artist(
    state: &AppState,
    provider_id: String,
    artist_id: String,
) -> Result<crate::providers::ArtistDetailResult, String> {
    let res = state.provider_manager.browse_artist(&provider_id, &artist_id).await.map_err(|e| e.to_string())?;

    // Asynchronously persist artist portrait & canonical name to SQLite cache
    let (tx, _rx) = oneshot::channel();
    let _ = state.db_tx.send(crate::db::DbRequest::UpsertArtistMetadata {
        id: artist_id.clone(),
        name: res.name.clone(),
        avatar_url: res.avatar_url.clone(),
        bio: res.bio.clone(),
        provider_id: provider_id.clone(),
        resp: tx,
    });

    Ok(res)
}

pub async fn search_provider_categorized(
    state: &AppState,
    provider_id: String,
    query: String,
    filter: Option<String>,
) -> Result<crate::providers::CategorizedSearchResult, String> {
    search_provider_categorized_page(state, provider_id, query, filter, None).await
}

pub async fn search_provider_categorized_page(
    state: &AppState,
    provider_id: String,
    query: String,
    filter: Option<String>,
    continuation_token: Option<String>,
) -> Result<crate::providers::CategorizedSearchResult, String> {
    if state.provider_manager.is_lyrics_provider(&provider_id) {
        return Err(format!("Provider '{}' is a lyrics extension and cannot be searched for songs", provider_id));
    }
    let input = crate::providers::SearchQueryInput {
        query,
        filter,
        continuation_token,
    };
    let results = state.provider_manager
        .search_categorized(&provider_id, &input)
        .await
        .map_err(|e| e.to_string())?;

    Ok(results)
}

pub async fn search_provider(state: &AppState, provider_id: String, query: String) -> Result<Vec<TrackResult>, String> {
    if state.provider_manager.is_lyrics_provider(&provider_id) {
        return Err(format!("Provider '{}' is a lyrics extension and cannot be searched for songs", provider_id));
    }
    let results = state.provider_manager
        .search(&provider_id, &query)
        .await
        .map_err(|e| e.to_string())?;

    Ok(results)
}


#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HomeFeedPayload {
    pub quick_picks: Vec<crate::db::queries::CanonicalSong>,
    pub keep_listening: Vec<crate::db::queries::CanonicalSong>,
    pub forgotten_favorites: Vec<crate::db::queries::CanonicalSong>,
    pub discover_seeds: Vec<crate::db::queries::CanonicalSong>,
}


#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResolvedUrlPayload {
    pub provider_id: String,
    pub provider_name: String,
    pub track: crate::providers::TrackResult,
}

pub async fn resolve_stream_url(
    state: &AppState,
    url: String,
) -> Result<Option<ResolvedUrlPayload>, String> {
    match state.provider_manager.resolve_url(&url).await {
        Ok(Some((provider_id, provider_name, track))) => {
            Ok(Some(ResolvedUrlPayload {
                provider_id,
                provider_name,
                track,
            }))
        }
        Ok(None) => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}


pub async fn get_home_local_shelves(
    state: &AppState,
    mood: Option<String>,
) -> Result<providers::recommendations::HomeLocalShelves, String> {
    if !feature_flags::FEATURE_FLAGS.is_enabled(feature_flags::FeatureFlag::PageHome) {
        return Ok(providers::recommendations::HomeLocalShelves {
            quick_picks: Vec::new(),
            keep_listening: Vec::new(),
            jump_back_in: Vec::new(),
            heavy_rotation: crate::db::queries::HeavyRotationShelf { artists: Vec::new(), albums: Vec::new() },
            forgotten_favorites: Vec::new(),
            cold_start_seeds: Vec::new(),
        });
    }
    let mood_filter = if mood.as_deref() == Some("All") { None } else { mood };
    let compiler = state.recommendation_compiler.clone();
    tokio::task::spawn_blocking(move || compiler.get_local_shelves(mood_filter.as_deref()))
        .await
        .unwrap_or_else(|e| Err(e.to_string()))
}

pub async fn get_home_remote_shelves(
    state: &AppState,
    mood: Option<String>,
) -> Result<providers::recommendations::FederatedShelfResult, String> {
    if !feature_flags::FEATURE_FLAGS.is_enabled(feature_flags::FeatureFlag::PageHome)
        || !feature_flags::FEATURE_FLAGS.is_enabled(feature_flags::FeatureFlag::HomeDailyDiscover)
    {
        return Ok(providers::recommendations::FederatedShelfResult::empty());
    }
    let new_token = tokio_util::sync::CancellationToken::new();
    {
        let mut lock = state.in_flight_recommendation_cancel.lock().unwrap();
        if let Some(old_token) = lock.take() {
            old_token.cancel();
        }
        *lock = Some(new_token.clone());
    }

    let mood_filter = if mood.as_deref() == Some("All") { None } else { mood };
    let compiler = state.recommendation_compiler.clone();
    let seeds = tokio::task::spawn_blocking(move || compiler.get_daily_discover_seeds(mood_filter.as_deref()))
        .await
        .unwrap_or_else(|e| Err(e.to_string()))?;
    
    Ok(state.recommendation_compiler.get_federated_daily_discover(seeds, new_token).await)
}


pub async fn get_home_radios(
    state: &AppState,
    mood: Option<String>,
) -> Result<Vec<providers::recommendations::RadioMixCard>, String> {
    if !feature_flags::FEATURE_FLAGS.is_enabled(feature_flags::FeatureFlag::PageHome)
        || !feature_flags::FEATURE_FLAGS.is_enabled(feature_flags::FeatureFlag::HomeRadioMix)
    {
        return Ok(Vec::new());
    }
    let mood_filter = if mood.as_deref() == Some("All") { None } else { mood };
    let compiler = state.recommendation_compiler.clone();
    tokio::task::spawn_blocking(move || compiler.compile_algorithmic_radios(mood_filter.as_deref()))
        .await
        .unwrap_or_else(|e| Err(e.to_string()))
}

pub async fn get_home_adjacent_horizons(
    state: &AppState,
) -> Result<Vec<providers::recommendations::AdjacentHorizonPayload>, String> {
    if !feature_flags::FEATURE_FLAGS.is_enabled(feature_flags::FeatureFlag::PageHome)
        || !feature_flags::FEATURE_FLAGS.is_enabled(feature_flags::FeatureFlag::HomeAdjacentHorizons)
    {
        return Ok(Vec::new());
    }
    let compiler = state.recommendation_compiler.clone();
    tokio::task::spawn_blocking(move || compiler.compute_adjacent_horizons())
        .await
        .unwrap_or_else(|e| Err(e.to_string()))
}

pub async fn get_home_adjacent_horizon(
    state: &AppState,
) -> Result<Option<providers::recommendations::AdjacentHorizonPayload>, String> {
    let compiler = state.recommendation_compiler.clone();
    tokio::task::spawn_blocking(move || compiler.compute_adjacent_horizon())
        .await
        .unwrap_or_else(|e| Err(e.to_string()))
}

pub async fn resolve_autoplay_next_track(
    state: &AppState,
    seed: queue::QueueTrack,
) -> Result<Option<queue::QueueTrack>, String> {
    queue::autoplay::resolve_autoplay_next_track(state, &seed).await
}

pub async fn get_radio_stream(
    state: &AppState,
    #[allow(unused_variables)] provider_id: String,
    seed: providers::CanonicalSeedV1,
) -> Result<providers::RadioStreamResultV1, String> {
    state.recommendation_compiler.compile_federated_radio(&seed).await
}

pub async fn get_home_feed(state: &AppState, mood: Option<String>) -> Result<HomeFeedPayload, String> {
    let mood_filter = if mood.as_deref() == Some("All") { None } else { mood };

    let (tx_qp, rx_qp) = tokio::sync::oneshot::channel();
    state.db_tx.send(crate::db::DbRequest::GetCanonicalQuickPicks { mood: mood_filter.clone(), limit: 20, resp: tx_qp }).map_err(|e| e.to_string())?;
    let qp = rx_qp.await.map_err(|e| e.to_string())??;

    let (tx_kl, rx_kl) = tokio::sync::oneshot::channel();
    state.db_tx.send(crate::db::DbRequest::GetCanonicalKeepListening { mood: mood_filter.clone(), limit: 20, resp: tx_kl }).map_err(|e| e.to_string())?;
    let kl = rx_kl.await.map_err(|e| e.to_string())??;

    let (tx_ff, rx_ff) = tokio::sync::oneshot::channel();
    state.db_tx.send(crate::db::DbRequest::GetCanonicalForgottenFavorites { mood: mood_filter.clone(), limit: 20, resp: tx_ff }).map_err(|e| e.to_string())?;
    let ff = rx_ff.await.map_err(|e| e.to_string())??;

    let (tx_ds, rx_ds) = tokio::sync::oneshot::channel();
    state.db_tx.send(crate::db::DbRequest::GetCanonicalDiscoverSeeds { mood: mood_filter, limit: 5, resp: tx_ds }).map_err(|e| e.to_string())?;
    let ds = rx_ds.await.map_err(|e| e.to_string())??;

    Ok(HomeFeedPayload {
        quick_picks: qp,
        keep_listening: kl,
        forgotten_favorites: ff,
        discover_seeds: ds,
    })
}

#[allow(clippy::too_many_arguments)]
pub async fn record_track_play(
    state: &AppState,
    title: String,
    artist: String,
    album: Option<String>,
    genre: Option<String>,
    cover_art_url: Option<String>,
    provider_id: String,
    source_id: String,
    duration_ms: Option<u64>,
) -> Result<(), String> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    state.db_tx.send(crate::db::DbRequest::RecordPlaybackEvent {
        title,
        artist,
        album,
        genre,
        cover_art_url,
        provider_id: provider_id.clone(),
        source_id: source_id.clone(),
        duration_ms,
        resp: tx,
    }).map_err(|e| e.to_string())?;
    rx.await.map_err(|e| e.to_string())??;

    if provider_id != "local" && !source_id.is_empty() {
        let p_mgr = state.provider_manager.clone();
        let p_id = provider_id.clone();
        let s_id = source_id.clone();
        let dur = duration_ms.unwrap_or(0);
        tokio::spawn(async move {
            let event = crate::providers::PlaybackTelemetryEventV1 {
                native_track_id: s_id,
                duration_ms: dur,
                total_track_duration_ms: dur,
                completed: true,
            };
            let _ = p_mgr.notify_playback_completed(&p_id, &event).await;
        });
    }

    Ok(())
}

pub async fn get_liked_songs(
    state: &AppState,
    limit: Option<usize>,
) -> Result<Vec<crate::db::queries::CanonicalSong>, String> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    state.db_tx.send(crate::db::DbRequest::GetCanonicalLikedSongs {
        limit: limit.unwrap_or(500),
        resp: tx,
    }).map_err(|e| e.to_string())?;
    rx.await.map_err(|e| e.to_string())?
}

#[allow(clippy::too_many_arguments)]
pub async fn toggle_track_like(
    state: &AppState,
    canonical_key: String,
    title: Option<String>,
    artist: Option<String>,
    album: Option<String>,
    cover_art_url: Option<String>,
    provider_id: Option<String>,
    source_id: Option<String>,
    local_track_id: Option<i64>,
    duration_ms: Option<u64>,
) -> Result<bool, String> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    state.db_tx.send(crate::db::DbRequest::ToggleCanonicalLike {
        canonical_key,
        title,
        artist,
        album,
        cover_art_url,
        provider_id,
        source_id,
        local_track_id,
        duration_ms,
        resp: tx,
    }).map_err(|e| e.to_string())?;
    rx.await.map_err(|e| e.to_string())?
}

pub async fn get_extension_metrics(
    state: &AppState,
) -> Result<Vec<crate::db::queries::ExtensionMetric>, String> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    state.db_tx.send(crate::db::DbRequest::GetExtensionMetrics { resp: tx }).map_err(|e| e.to_string())?;
    rx.await.map_err(|e| e.to_string())?
}

pub fn parse_hidden_home_extensions(raw: Option<&str>) -> std::collections::HashSet<String> {
    raw.and_then(|s| serde_json::from_str::<Vec<String>>(s).ok())
        .map(|v| v.into_iter().collect())
        .unwrap_or_default()
}

pub fn serialize_hidden_home_extensions(hidden: &std::collections::HashSet<String>) -> String {
    let mut sorted: Vec<&String> = hidden.iter().collect();
    sorted.sort();
    serde_json::to_string(&sorted).unwrap_or_else(|_| "[]".to_string())
}

pub async fn get_home_modules(
    state: &AppState,
    hidden_provider_ids: &std::collections::HashSet<String>,
) -> Vec<crate::providers::AggregatedModule> {
    state.provider_manager.get_all_home_modules(hidden_provider_ids).await
}

pub async fn fetch_home_module_data(
    state: &AppState,
    provider_id: String,
    module_id: String,
    force_refresh: bool,
) -> Result<providers::ModuleData, String> {
    if !force_refresh {
        let (tx, rx) = oneshot::channel();
        if state
            .db_tx
            .send(DbRequest::GetFeedCache {
                provider_id: provider_id.clone(),
                module_id: module_id.clone(),
                resp: tx,
            })
            .is_ok()
        {
            if let Ok(Ok(Some(json_str))) = rx.await {
                if let Ok(data) = serde_json::from_str::<providers::ModuleData>(&json_str) {
                    if !data.items.is_empty() {
                        return Ok(data);
                    }
                }
            }
        }
    }

    let results = state
        .provider_manager
        .fetch_module(&provider_id, &module_id)
        .await
        .map_err(|e| e.to_string())?;

    if let Ok(json_str) = serde_json::to_string(&results) {
        let (tx, _rx) = oneshot::channel();
        let _ = state.db_tx.send(DbRequest::SetFeedCache {
            provider_id,
            module_id,
            payload_json: json_str,
            ttl_seconds: 86400,
            resp: tx,
        });
    }

    Ok(results)
}

pub async fn get_explore_feed(state: &AppState) -> Result<Vec<crate::providers::AggregatedModule>, String> {
    if !feature_flags::FEATURE_FLAGS.is_enabled(feature_flags::FeatureFlag::PageExplore) {
        return Ok(Vec::new());
    }
    state.provider_manager.get_all_explore_modules_checked().await
}

pub async fn get_provider_modules(state: &AppState, provider_id: String) -> Result<Vec<providers::ProviderModule>, String> {
    let results = state.provider_manager
        .get_modules(&provider_id)
        .await
        .map_err(|e| e.to_string())?;

    Ok(results)
}

pub async fn fetch_provider_module(
    state: &AppState, 
    provider_id: String, 
    module_id: String,
    force_refresh: Option<bool>,
) -> Result<providers::ModuleData, String> {
    if !feature_flags::FEATURE_FLAGS.is_enabled(feature_flags::FeatureFlag::PageExplore) {
        return Ok(providers::ModuleData { items: Vec::new() });
    }
    let is_force = force_refresh.unwrap_or(false);

    if !is_force {
        let (tx, rx) = oneshot::channel();
        if state.db_tx.send(DbRequest::GetFeedCache {
            provider_id: provider_id.clone(),
            module_id: module_id.clone(),
            resp: tx,
        }).is_ok() {
            if let Ok(Ok(Some(json_str))) = rx.await {
                if let Ok(data) = serde_json::from_str::<providers::ModuleData>(&json_str) {
                    if !data.items.is_empty() {
                        return Ok(data);
                    }
                }
            }
        }
    }

    let results = state.provider_manager
        .fetch_module(&provider_id, &module_id)
        .await
        .map_err(|e| e.to_string())?;

    if let Ok(json_str) = serde_json::to_string(&results) {
        let (tx, _rx) = oneshot::channel();
        let _ = state.db_tx.send(DbRequest::SetFeedCache {
            provider_id,
            module_id,
            payload_json: json_str,
            ttl_seconds: 86400,
            resp: tx,
        });
    }

    Ok(results)
}

pub async fn get_provider_config(
    state: &AppState,
    provider_id: String,
    key: String,
) -> Result<Option<String>, String> {
    let secret_store = providers::secrets::ProviderSecretStore::new();
    Ok(secret_store.get(&provider_id, &key, &state.db_tx))
}

pub async fn set_provider_config(
    state: &AppState,
    provider_id: String,
    key: String,
    value: String,
) -> Result<(), String> {
    let secret_store = providers::secrets::ProviderSecretStore::new();
    secret_store.set(&provider_id, &key, &value, &state.db_tx)
}

pub async fn search_library(state: &AppState, query: String, limit: u32) -> Result<Vec<LocalTrack>, String> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    state.db_tx.send(DbRequest::SearchLibrary { query, limit, resp: tx }).map_err(|e| e.to_string())?;
    rx.await.map_err(|e| e.to_string())?
}

pub async fn get_local_tracks(state: &AppState, limit: u32, offset: u32) -> Result<Vec<LocalTrack>, String> {
    state
        .db_client
        .read(
            move |c| db::queries::get_local_tracks(c, limit, offset),
            |resp| DbRequest::GetLocalTracks { limit, offset, resp },
        )
        .await
}


pub async fn get_recent_albums(
    state: &AppState,
    limit: u32,
) -> Result<Vec<crate::Album>, String> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    state.db_tx.send(crate::db::DbRequest::GetRecentAlbums { limit, resp: tx }).map_err(|e| e.to_string())?;
    rx.await.map_err(|e| e.to_string())?
}

pub async fn resolve_track(
    state: &AppState,
    provider_id: String,
    track_id: String,
) -> Result<crate::providers::ResolvedTrack, String> {
    state.provider_manager.resolve(&provider_id, &track_id).await.map_err(|e| e.to_string())
}

pub async fn get_albums(state: &AppState, limit: u32, offset: u32) -> Result<Vec<Album>, String> {
    let (tx, rx) = oneshot::channel();
    state.db_tx.send(DbRequest::GetAlbums { limit, offset, resp: tx }).map_err(|e| e.to_string())?;
    rx.await.map_err(|e| e.to_string())?
}

pub async fn toggle_save_album(
    id: String,
    title: String,
    artist: Option<String>,
    cover_art_url: Option<String>,
    provider_id: Option<String>,
    state: &AppState,
) -> Result<bool, String> {
    let (tx, rx) = oneshot::channel();
    let p_id = provider_id.unwrap_or_else(|| "local".to_string());
    state.db_tx.send(crate::db::DbRequest::ToggleSavedAlbum {
        id,
        title,
        artist,
        cover_art_url,
        provider_id: p_id,
        resp: tx,
    }).map_err(|e| e.to_string())?;
    rx.await.map_err(|e| e.to_string())?
}

pub async fn get_saved_albums(
    state: &AppState,
) -> Result<Vec<crate::db::queries::SavedAlbum>, String> {
    let (tx, rx) = oneshot::channel();
    state.db_tx.send(crate::db::DbRequest::GetSavedAlbums { resp: tx }).map_err(|e| e.to_string())?;
    rx.await.map_err(|e| e.to_string())?
}

pub async fn resolve_effective_remote_provider(state: &AppState) -> String {
    let (tx, rx) = oneshot::channel();
    if state.db_tx.send(crate::db::DbRequest::GetSetting {
        key: "default_remote_provider".to_string(),
        resp: tx,
    }).is_ok() {
        if let Ok(Ok(Some(p))) = rx.await {
            if p != "local" && !p.trim().is_empty() {
                return p;
            }
        }
    }
    "youtube-wasm".to_string()
}

pub async fn toggle_save_playlist(
    id: String,
    title: String,
    author: Option<String>,
    cover_art_url: Option<String>,
    provider_id: Option<String>,
    state: &AppState,
) -> Result<bool, String> {
    let (tx, rx) = oneshot::channel();
    let p_id = match provider_id {
        Some(p) if !p.trim().is_empty() => p,
        _ => resolve_effective_remote_provider(state).await,
    };
    state.db_tx.send(crate::db::DbRequest::ToggleSavedPlaylist {
        id,
        title,
        author,
        cover_art_url,
        provider_id: p_id,
        resp: tx,
    }).map_err(|e| e.to_string())?;
    rx.await.map_err(|e| e.to_string())?
}

pub async fn get_saved_playlists(
    state: &AppState,
) -> Result<Vec<crate::db::queries::SavedPlaylist>, String> {
    let (tx, rx) = oneshot::channel();
    state.db_tx.send(crate::db::DbRequest::GetSavedPlaylists { resp: tx }).map_err(|e| e.to_string())?;
    rx.await.map_err(|e| e.to_string())?
}

pub async fn save_artist_metadata(
    state: &AppState,
    id: String,
    name: String,
    avatar_url: Option<String>,
    bio: Option<String>,
    provider_id: Option<String>,
) -> Result<(), String> {
    let (tx, rx) = oneshot::channel();
    let p_id = match provider_id {
        Some(p) if !p.trim().is_empty() => p,
        _ => resolve_effective_remote_provider(state).await,
    };
    state.db_tx.send(crate::db::DbRequest::UpsertArtistMetadata {
        id,
        name,
        avatar_url,
        bio,
        provider_id: p_id,
        resp: tx,
    }).map_err(|e| e.to_string())?;
    rx.await.map_err(|e| e.to_string())?
}

pub async fn get_artist_metadata(
    state: &AppState,
    query: String,
) -> Result<Option<crate::db::queries::ArtistMetadata>, String> {
    let (tx, rx) = oneshot::channel();
    state.db_tx.send(crate::db::DbRequest::GetArtistMetadata {
        query,
        resp: tx,
    }).map_err(|e| e.to_string())?;
    rx.await.map_err(|e| e.to_string())?
}

pub async fn get_album_tracks(state: &AppState, album_id: i64, limit: u32, offset: u32) -> Result<Vec<LocalTrack>, String> {
    let (tx, rx) = oneshot::channel();
    state.db_tx.send(DbRequest::GetAlbumTracks { album_id, limit, offset, resp: tx }).map_err(|e| e.to_string())?;
    rx.await.map_err(|e| e.to_string())?
}

pub async fn get_playlists(state: &AppState, limit: u32, offset: u32) -> Result<Vec<Playlist>, String> {
    let (tx, rx) = oneshot::channel();
    state.db_tx.send(DbRequest::GetPlaylists { limit, offset, resp: tx }).map_err(|e| e.to_string())?;
    rx.await.map_err(|e| e.to_string())?
}

pub async fn save_queue_as_playlist(
    state: &AppState,
    name: String,
    tracks: Vec<crate::queue::QueueTrack>,
) -> Result<i64, String> {
    let (tx, rx) = oneshot::channel();
    state.db_tx.send(DbRequest::SaveQueueAsPlaylist { name, tracks, resp: tx }).map_err(|e| e.to_string())?;
    rx.await.map_err(|e| e.to_string())?
}

pub async fn create_playlist(state: &AppState, name: String) -> Result<i64, String> {
    let (tx, rx) = oneshot::channel();
    state.db_tx.send(DbRequest::CreatePlaylist { name, resp: tx }).map_err(|e| e.to_string())?;
    rx.await.map_err(|e| e.to_string())?
}

pub async fn add_to_playlist(state: &AppState, playlist_id: i64, track_id: i64) -> Result<(), String> {
    let (tx, rx) = oneshot::channel();
    state.db_tx.send(DbRequest::AddToPlaylist { playlist_id, track_id, resp: tx }).map_err(|e| e.to_string())?;
    rx.await.map_err(|e| e.to_string())?
}

pub async fn get_playlist_tracks(state: &AppState, playlist_id: i64, limit: u32, offset: u32) -> Result<Vec<LocalTrack>, String> {
    let (tx, rx) = oneshot::channel();
    state.db_tx.send(DbRequest::GetPlaylistTracks { playlist_id, limit, offset, resp: tx }).map_err(|e| e.to_string())?;
    rx.await.map_err(|e| e.to_string())?
}

pub async fn remove_from_playlist(state: &AppState, playlist_id: i64, track_id: i64) -> Result<(), String> {
    let (tx, rx) = oneshot::channel();
    state.db_tx.send(DbRequest::RemoveFromPlaylist { playlist_id, track_id, resp: tx }).map_err(|e| e.to_string())?;
    rx.await.map_err(|e| e.to_string())?
}

pub async fn delete_playlist(state: &AppState, playlist_id: i64) -> Result<(), String> {
    let (tx, rx) = oneshot::channel();
    state.db_tx.send(DbRequest::DeletePlaylist { playlist_id, resp: tx }).map_err(|e| e.to_string())?;
    rx.await.map_err(|e| e.to_string())?
}

pub async fn rename_playlist(state: &AppState, playlist_id: i64, new_name: String) -> Result<(), String> {
    let (tx, rx) = oneshot::channel();
    state.db_tx.send(DbRequest::RenamePlaylist { playlist_id, new_name, resp: tx }).map_err(|e| e.to_string())?;
    rx.await.map_err(|e| e.to_string())?
}

pub async fn reorder_playlist_track(state: &AppState, playlist_id: i64, from_pos: i64, to_pos: i64) -> Result<(), String> {
    let (tx, rx) = oneshot::channel();
    state.db_tx.send(DbRequest::ReorderPlaylistTrack { playlist_id, from_pos, to_pos, resp: tx }).map_err(|e| e.to_string())?;
    rx.await.map_err(|e| e.to_string())?
}

pub async fn clear_local_library(state: &AppState) -> Result<(), String> {
    let (tx, rx) = oneshot::channel();
    state.db_tx.send(DbRequest::ClearLocalLibrary { resp: tx }).map_err(|e| e.to_string())?;
    rx.await.map_err(|e| e.to_string())?
}

pub async fn get_setting(state: &AppState, key: String) -> Result<Option<String>, String> {
    let (tx, rx) = oneshot::channel();
    state.db_tx.send(DbRequest::GetSetting { key, resp: tx }).map_err(|e| e.to_string())?;
    rx.await.map_err(|e| e.to_string())?
}

pub async fn get_all_settings(state: &AppState) -> Result<std::collections::HashMap<String, String>, String> {
    state
        .db_client
        .read(db::queries::get_all_settings, |resp| DbRequest::GetAllSettings { resp })
        .await
}

pub async fn set_setting(state: &AppState, key: String, value: String) -> Result<(), String> {
    apply_runtime_setting(state, &key, &value);
    let (tx, rx) = oneshot::channel();
    state.db_tx.send(DbRequest::SetSetting { key, value, resp: tx }).map_err(|e| e.to_string())?;
    rx.await.map_err(|e| e.to_string())?
}

/// Applies runtime side-effects for settings keys that govern live host subsystems.
pub fn apply_runtime_setting(state: &AppState, key: &str, value: &str) {
    if key == sandbox::client::SANDBOX_IDLE_TIMEOUT_SETTING_KEY {
        let timeout = sandbox::client::parse_idle_timeout_setting(Some(value));
        state.sandbox_client.set_idle_timeout(timeout);
    }
}

pub async fn remove_track_by_path(state: &AppState, path: String) -> Result<(), String> {
    let (tx, rx) = oneshot::channel();
    state.db_tx.send(DbRequest::RemoveTrackByPath { path, resp: tx }).map_err(|e| e.to_string())?;
    rx.await.map_err(|e| e.to_string())?
}

fn recreate_clean_dir(dir: &std::path::Path) -> Result<(), String> {
    if dir.exists() {
        std::fs::remove_dir_all(dir)
            .map_err(|e| format!("Failed to remove directory '{}': {e}", dir.display()))?;
    }
    std::fs::create_dir_all(dir)
        .map_err(|e| format!("Failed to recreate directory '{}': {e}", dir.display()))
}

pub async fn purge_data(state: &AppState, categories: Vec<db::queries::DataCategory>) -> Result<(), String> {
    let app_data_dir = get_lyria_data_dir()?;

    if categories.contains(&db::queries::DataCategory::ArtworkCache) {
        recreate_clean_dir(&app_data_dir.join("artwork"))?;
    }

    if categories.contains(&db::queries::DataCategory::Extensions) {
        state.provider_manager.clear_all_plugin_cache();
        recreate_clean_dir(&app_data_dir.join("extensions"))?;
        state.provider_manager.sync_registry(Vec::new());
    }

    if categories.contains(&db::queries::DataCategory::RecommendationAndFeedCache) {
        state.provider_manager.clear_all_plugin_cache();
    }

    if categories.contains(&db::queries::DataCategory::Queue) {
        queue::playback::stop_playback(state);
        if let Ok(mut q) = state.queue.lock() {
            let _ = q.clear();
        }
    }

    if categories.contains(&db::queries::DataCategory::Settings) {
        feature_flags::FEATURE_FLAGS.reset_defaults();
    }

    let (tx, rx) = oneshot::channel();
    state.db_tx.send(DbRequest::PurgeData { categories, resp: tx }).map_err(|e| e.to_string())?;
    rx.await.map_err(|e| e.to_string())??;

    Ok(())
}

pub async fn factory_reset(state: &AppState) -> Result<(), String> {
    purge_data(state, vec![
            db::queries::DataCategory::LocalLibrary,
            db::queries::DataCategory::LikedSongs,
            db::queries::DataCategory::Playlists,
            db::queries::DataCategory::PlaybackHistory,
            db::queries::DataCategory::ArtistMetadata,
            db::queries::DataCategory::ArtworkCache,
            db::queries::DataCategory::RecommendationAndFeedCache,
            db::queries::DataCategory::Extensions,
            db::queries::DataCategory::Settings,
            db::queries::DataCategory::Queue,
        ],
    ).await
}

pub async fn extract_and_cache_artwork(track_id: i64, file_path: String) -> Result<Option<String>, String> {
    let cache_dir = get_active_cache_dir()?;
    let artwork_dir = get_artwork_cache_dir(&cache_dir);
    std::fs::create_dir_all(&artwork_dir).map_err(|e| e.to_string())?;

    let dest_path = artwork_dir.join(format!("{}.jpg", track_id));
    if dest_path.exists() {
        return Ok(Some(dest_path.to_string_lossy().to_string()));
    }

    let result = tokio::task::spawn_blocking(move || -> Result<Option<String>, String> {
        if let Ok(file) = std::fs::File::open(&file_path) {
            let mss = MediaSourceStream::new(Box::new(file), Default::default());
            let mut hint = Hint::new();
            if let Some(ext) = std::path::Path::new(&file_path).extension().and_then(|e| e.to_str()) {
                hint.with_extension(ext);
            }

            if let Ok(mut probed) = symphonia::default::get_probe().format(
                &hint,
                mss,
                &FormatOptions::default(),
                &MetadataOptions::default(),
            ) {
                let mut visual_data: Option<Vec<u8>> = None;
                
                if let Some(meta) = probed.format.metadata().current() {
                    if let Some(v) = meta.visuals().first() {
                        visual_data = Some(v.data.to_vec());
                    }
                }
                
                if visual_data.is_none() {
                    if let Some(global) = probed.metadata.get().as_ref() {
                        if let Some(meta) = global.current() {
                            if let Some(v) = meta.visuals().first() {
                                visual_data = Some(v.data.to_vec());
                            }
                        }
                    }
                }
                
                if let Some(data) = visual_data {
                    if std::fs::write(&dest_path, &data).is_ok() {
                        return Ok(Some(dest_path.to_string_lossy().to_string()));
                    }
                }
            }
        }
        Ok(None)
    }).await.map_err(|e| e.to_string())?;

    result
}

pub fn validate_queue_reorder(from_index: u32, to_index: u32, queue_length: u32) -> Result<(), String> {
    if from_index >= queue_length {
        return Err(format!("Invalid source index: {}", from_index));
    }
    if to_index >= queue_length {
        return Err(format!("Invalid target index: {}", to_index));
    }
    if from_index == to_index {
        return Err("Source and target indices are the same".to_string());
    }
    Ok(())
}

// ════════════════════════════════════════════════════════════════════════════════
// TELEMETRY & DIAGNOSTICS COMMANDS
// ════════════════════════════════════════════════════════════════════════════════

pub fn get_error_log() -> Vec<telemetry::ErrorEvent> {
    telemetry::get_error_log()
}

pub fn get_error_count() -> u64 {
    telemetry::error_count()
}

pub fn clear_error_log() {
    telemetry::clear_error_log();
    tracing::info!("Error log cleared");
}

// ════════════════════════════════════════════════════════════════════════════════
// FEATURE FLAG COMMANDS
// ════════════════════════════════════════════════════════════════════════════════

pub fn get_feature_flags() -> Vec<String> {
    feature_flags::FEATURE_FLAGS
        .get_enabled_flags()
        .iter()
        .map(|f| f.key().to_string())
        .collect()
}

pub fn get_feature_flags_detail() -> Vec<feature_flags::FlagDetail> {
    feature_flags::FEATURE_FLAGS.get_all_details()
}

pub fn is_feature_enabled(flag: String) -> bool {
    if let Some(f) = feature_flags::FeatureFlag::from_key(&flag) {
        feature_flags::FEATURE_FLAGS.is_enabled(f)
    } else {
        false
    }
}

pub async fn set_feature_flag(
    state: &AppState,
    flag: String,
    enabled: bool,
) -> Result<(), String> {
    let feature = feature_flags::FeatureFlag::from_key(&flag)
        .ok_or_else(|| format!("Unknown feature flag: {}", flag))?;

    feature_flags::FEATURE_FLAGS.set_flag(feature, enabled);

    let (tx, rx) = oneshot::channel();
    state.db_tx.send(crate::db::DbRequest::SetFeatureFlag {
        key: feature.key().to_string(),
        enabled,
        resp: tx,
    }).map_err(|e| e.to_string())?;
    rx.await.map_err(|e| e.to_string())?
}

pub async fn reset_feature_flags(
    state: &AppState,
) -> Result<(), String> {
    feature_flags::FEATURE_FLAGS.reset_defaults();

    let (tx, rx) = oneshot::channel();
    state.db_tx.send(crate::db::DbRequest::ResetFeatureFlags {
        resp: tx,
    }).map_err(|e| e.to_string())?;
    rx.await.map_err(|e| e.to_string())?
}

pub fn set_feature_enabled(flag: String, enabled: bool) {
    if let Some(f) = feature_flags::FeatureFlag::from_key(&flag) {
        feature_flags::FEATURE_FLAGS.set_flag(f, enabled);
    }
}

pub async fn sync_playback_state(state: &AppState) -> Result<(), String> {
    let _ = state.audio_tx.send(AudioCommand::SyncState);
    Ok(())
}



pub fn open_directory_bg(path: std::path::PathBuf) {
    if let Ok(handle) = tokio::runtime::Handle::try_current() {
        open_directory_async(&handle, path);
    } else {
        std::thread::spawn(move || {
            let _ = std::fs::create_dir_all(&path);
            let path_str = path.to_string_lossy().to_string();
            #[cfg(target_os = "linux")]
            let _ = std::process::Command::new("xdg-open").arg(&path_str).spawn();
            #[cfg(target_os = "windows")]
            let _ = std::process::Command::new("explorer").arg(&path_str).spawn();
            #[cfg(target_os = "macos")]
            let _ = std::process::Command::new("open").arg(&path_str).spawn();
        });
    }
}

pub fn open_directory_async(tokio_handle: &tokio::runtime::Handle, path: std::path::PathBuf) {
    tokio_handle.spawn(async move {
        let _ = tokio::task::spawn_blocking(move || {
            let _ = std::fs::create_dir_all(&path);
            let path_str = path.to_string_lossy().to_string();
            #[cfg(target_os = "linux")]
            let _ = std::process::Command::new("xdg-open").arg(&path_str).spawn();
            #[cfg(target_os = "windows")]
            let _ = std::process::Command::new("explorer").arg(&path_str).spawn();
            #[cfg(target_os = "macos")]
            let _ = std::process::Command::new("open").arg(&path_str).spawn();
        })
        .await;
    });
}

pub fn open_in_file_explorer(path: String) -> Result<(), String> {
    let p = std::path::Path::new(&path);
    if !p.exists() {
        return Err("Path does not exist".to_string());
    }
    
    // Convert to canonical absolute path to prevent traversal/symlink tricks
    let canonical_path = p.canonicalize().map_err(|e| e.to_string())?;
    
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("explorer")
            .arg("/select,")
            .arg(canonical_path)
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg("-R")
            .arg(canonical_path)
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    #[cfg(target_os = "linux")]
    {
        // On Linux, xdg-open on a file opens the file (potentially executing it).
        // We must safely extract the parent directory to just open the folder.
        let target = if canonical_path.is_file() {
            canonical_path.parent().unwrap_or(&canonical_path).to_path_buf()
        } else {
            canonical_path
        };
        
        std::process::Command::new("xdg-open")
            .arg(target)
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub async fn clear_recommendations_cache(state: &AppState) -> Result<(), String> {
    state.recommendation_compiler.clear_all_cache_async().await?;
    state.provider_manager.clear_all_plugin_cache();
    tracing::info!("Cleared recommendation cache and reloaded providers");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{mpsc, Arc};
    use crate::providers::ProviderManager;
    use crate::extensions::install::{
        extract_zip_extension, find_imported_provider, parse_json_provider,
        sanitize_extension_dir_name, sha256_file_hex, write_extension_checksum_sidecar,
    };

    #[test]
    fn test_sha256_file_hex_streaming_digest() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("sample.wasm");
        std::fs::write(&file, b"hello lyria").unwrap();
        let got = sha256_file_hex(&file).unwrap();
        assert_eq!(got.len(), 64);
        // Cross-check against direct in-memory SHA-256
        use sha2::{Digest, Sha256};
        let expected: String = Sha256::digest(b"hello lyria")
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        assert_eq!(got, expected);
    }

    #[test]
    pub fn test_supported_audio_extensions_includes_opus() {
        assert!(is_supported_audio_extension("opus"));
        assert!(is_supported_audio_extension("mp3"));
        assert!(is_supported_audio_extension("flac"));
        assert!(is_supported_audio_extension("wav"));
        assert!(is_supported_audio_extension("m4a"));
        assert!(is_supported_audio_extension("ogg"));
        assert!(!is_supported_audio_extension("txt"));
        assert!(!is_supported_audio_extension("exe"));
    }

    #[tokio::test]
    async fn test_clear_recommendations_cache_preserves_history_and_likes() {
        let temp_dir = tempfile::tempdir().unwrap();
        let db_path = temp_dir.path().join("test.db");
        let conn = db::schema::init_db(&db_path).unwrap();
        conn.execute(
            "INSERT INTO playback_events (canonical_key, provider_id, source_id, duration_ms, played_at)
             VALUES ('artist::song', 'local', 't1', 1000, datetime('now'))",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO song_telemetry (canonical_key, title, artist, play_count, liked, last_provider_id, last_source_id)
             VALUES ('artist::song', 'Song', 'Artist', 2, 1, 'local', 't1')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO recommendation_cache (seed_canonical_key, provider_id, shelf_type, payload_json)
             VALUES ('seed', 'yt', 'radio', '{}')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO feed_cache (provider_id, module_id, payload_json, fetched_at, ttl_seconds)
             VALUES ('yt', 'charts_top', '{}', 1, 86400)",
            [],
        )
        .unwrap();

        let (db_tx, db_rx) = mpsc::channel();
        let db_thread_handle = db::start_db_thread(conn, db_rx);
        let (audio_tx, _audio_rx) = crossbeam_channel::unbounded();
        let shared_audio = Arc::new(audio::SharedAudioState::new());
        let sandbox_client = Arc::new(sandbox::SandboxClient::default());
        let reqwest_client = reqwest::Client::new();
        let provider_manager = Arc::new(ProviderManager::new(
            (*sandbox_client).clone(),
            reqwest_client.clone(),
            db_tx.clone(),
        ));
        let lyrics_manager = Arc::new(lyrics::LyricsManager::new(
            provider_manager.clone(),
            db_tx.clone(),
        ));
        let recommendation_compiler = Arc::new(
            providers::recommendations::RecommendationCompiler::new(
                provider_manager.clone(),
                db_path.clone(),
            ),
        );
        let download_resolver = Arc::new(download::DownloadResolver::new(Arc::new(
            download::CircuitBreaker::default(),
        )));
        let download_manager = Arc::new(download::DownloadManager::new(
            None,
            reqwest_client.clone(),
            db_tx.clone(),
            provider_manager.clone(),
            download_resolver.clone(),
            1,
        ));
        let (playback_event_tx, _playback_event_rx) = crossbeam_channel::unbounded();

        let state = AppState {
            tokio_handle: tokio::runtime::Handle::current(),
            audio_tx,
            db_tx: db_tx.clone(),
            db_client: db::DbClient::new(db_tx.clone(), None),
            provider_manager,
            recommendation_compiler,
            in_flight_recommendation_cancel: Arc::new(std::sync::Mutex::new(None)),
            audio_thread: Arc::new(std::sync::Mutex::new(None)),
            db_thread: Arc::new(std::sync::Mutex::new(Some(db_thread_handle))),
            queue: Arc::new(std::sync::Mutex::new(queue::QueueState::new())),
            reqwest_client,
            sandbox_client,
            download_resolver,
            download_manager,
            lyrics_manager,
            shared_audio,
            playback_generation: Arc::new(std::sync::atomic::AtomicU64::new(0)),
            pending_stop_acks: Arc::new(std::sync::atomic::AtomicU64::new(0)),
            resolving_track_id: Arc::new(std::sync::Mutex::new(None)),
            playback_event_tx,
            ui_wake_callback: Arc::new(std::sync::Mutex::new(None)),
            track_click_behavior: Arc::new(std::sync::atomic::AtomicU8::new(0)),
            autoplay: Arc::new(std::sync::atomic::AtomicBool::new(true)),
            keep_playing_on_queue_clear: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            queue_completion_behavior: Arc::new(std::sync::atomic::AtomicU8::new(0)),
            startup_config: StartupConfig::default_with_cache_dir(temp_dir.path().to_path_buf()),
        };

        clear_recommendations_cache(&state).await.unwrap();

        let read_conn = rusqlite::Connection::open(&db_path).unwrap();
        assert_eq!(
            read_conn.query_row::<i64, _, _>("SELECT COUNT(*) FROM recommendation_cache", [], |r| r.get(0)).unwrap(),
            0
        );
        assert_eq!(
            read_conn.query_row::<i64, _, _>("SELECT COUNT(*) FROM feed_cache", [], |r| r.get(0)).unwrap(),
            0
        );
        assert_eq!(
            read_conn.query_row::<i64, _, _>("SELECT COUNT(*) FROM playback_events", [], |r| r.get(0)).unwrap(),
            1
        );
        assert_eq!(
            read_conn.query_row::<i64, _, _>("SELECT COUNT(*) FROM song_telemetry WHERE liked = 1", [], |r| r.get(0)).unwrap(),
            1
        );
        state.shutdown();
    }

    #[test]
    fn test_validate_and_resolve_cache_dir() {
        assert!(validate_writable_dir(std::path::Path::new("relative/path")).is_err());

        let temp_dir = tempfile::tempdir().unwrap();
        let nested = temp_dir.path().join("lyria_cache");
        assert!(validate_writable_dir(&nested).is_ok());
        assert!(nested.is_dir());

        let (resolved, is_custom) = resolve_cache_dir(nested.to_str()).unwrap();
        assert_eq!(resolved, nested);
        assert!(is_custom);

        let (_default_resolved, is_custom_empty) = resolve_cache_dir(Some("")).unwrap();
        assert!(!is_custom_empty);

        let (_fallback_resolved, is_custom_invalid) = resolve_cache_dir(Some("not/absolute")).unwrap();
        assert!(!is_custom_invalid);
    }

    #[test]
    fn test_has_existing_user_data_detection() {
        let temp_dir = tempfile::tempdir().unwrap();
        let db_path = temp_dir.path().join("test.db");
        let conn = db::schema::init_db(&db_path).unwrap();

        assert!(!has_existing_user_data(&conn));

        conn.execute(
            "INSERT INTO playback_events (canonical_key, provider_id, source_id, duration_ms, played_at)
             VALUES ('artist::song', 'local', 't1', 1000, datetime('now'))",
            [],
        )
        .unwrap();

        assert!(has_existing_user_data(&conn));
    }

    #[test]
    fn test_active_cache_dir_set_and_reset_to_default() {
        let temp_dir = tempfile::tempdir().unwrap();
        let custom = temp_dir.path().join("custom_cache");
        set_active_cache_dir(custom.clone());
        assert_eq!(get_active_cache_dir().unwrap(), custom);

        let default = default_cache_dir().unwrap();
        set_active_cache_dir(default.clone());
        assert_eq!(get_active_cache_dir().unwrap(), default);
    }

    #[test]
    fn test_parse_json_provider_respects_default_status() {
        let temp_dir = tempfile::tempdir().unwrap();
        let manifest_path = temp_dir.path().join("manifest.json");
        std::fs::write(
            &manifest_path,
            r#"{"id":"test-ext","name":"Test Ext","version":"1.0.0"}"#,
        )
        .unwrap();

        let enabled = parse_json_provider(&manifest_path, temp_dir.path(), "enabled").unwrap();
        assert_eq!(enabled.status, "enabled");

        let disabled = parse_json_provider(&manifest_path, temp_dir.path(), "disabled").unwrap();
        assert_eq!(disabled.status, "disabled");
    }

    fn write_test_zip(zip_path: &std::path::Path, entries: &[(&str, &[u8])]) {
        use std::io::Write;
        let file = std::fs::File::create(zip_path).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        let options = zip::write::SimpleFileOptions::default();
        for (name, bytes) in entries {
            if name.ends_with('/') {
                zip.add_directory(*name, options).unwrap();
            } else {
                zip.start_file(*name, options).unwrap();
                zip.write_all(bytes).unwrap();
            }
        }
        zip.finish().unwrap();
    }

    #[test]
    fn test_extract_zip_extension_mismatched_top_level_dir() {
        let temp_dir = tempfile::tempdir().unwrap();
        let ext_dir = temp_dir.path().join("extensions");
        std::fs::create_dir_all(&ext_dir).unwrap();
        let zip_path = temp_dir.path().join("my-plugin-v1.0.0.zip");

        write_test_zip(
            &zip_path,
            &[
                ("my-plugin/", b""),
                ("my-plugin/manifest.json", br#"{"id":"com.example.myplugin","name":"My Plugin"}"#),
                ("my-plugin/plugin.wasm", b"\x00asm"),
            ],
        );

        let extracted = extract_zip_extension(&zip_path, &ext_dir).unwrap();
        assert_eq!(extracted, ext_dir.join("my-plugin"));
        assert!(extracted.join("manifest.json").exists());
        assert!(extracted.join("plugin.wasm").exists());
    }

    #[test]
    fn test_extract_zip_extension_flat_root_entries() {
        let temp_dir = tempfile::tempdir().unwrap();
        let ext_dir = temp_dir.path().join("extensions");
        std::fs::create_dir_all(&ext_dir).unwrap();
        let zip_path = temp_dir.path().join("flat-ext.zip");

        write_test_zip(
            &zip_path,
            &[
                ("manifest.json", br#"{"id":"flat-ext","name":"Flat Ext"}"#),
                ("plugin.wasm", b"\x00asm"),
            ],
        );

        let extracted = extract_zip_extension(&zip_path, &ext_dir).unwrap();
        assert_eq!(extracted, ext_dir.join("flat-ext"));
        assert!(extracted.join("manifest.json").exists());
        assert!(extracted.join("plugin.wasm").exists());
    }

    #[test]
    fn test_extract_zip_extension_unwraps_extra_wrapper_dir() {
        let temp_dir = tempfile::tempdir().unwrap();
        let ext_dir = temp_dir.path().join("extensions");
        std::fs::create_dir_all(&ext_dir).unwrap();
        let zip_path = temp_dir.path().join("release.zip");

        write_test_zip(
            &zip_path,
            &[
                ("outer/inner/manifest.json", br#"{"id":"inner","name":"Inner"}"#),
                ("outer/inner/plugin.wasm", b"\x00asm"),
            ],
        );

        let extracted = extract_zip_extension(&zip_path, &ext_dir).unwrap();
        assert_eq!(extracted, ext_dir.join("inner"));
        assert!(extracted.join("manifest.json").exists());
        assert!(extracted.join("plugin.wasm").exists());
    }

    #[test]
    fn test_extract_zip_extension_rejects_wasm_without_manifest() {
        let temp_dir = tempfile::tempdir().unwrap();
        let ext_dir = temp_dir.path().join("extensions");
        std::fs::create_dir_all(&ext_dir).unwrap();
        let zip_path = temp_dir.path().join("only-wasm.zip");

        write_test_zip(&zip_path, &[("plugin.wasm", b"\x00asm")]);

        let err = extract_zip_extension(&zip_path, &ext_dir).unwrap_err();
        assert!(err.contains("manifest"), "unexpected error: {err}");
        assert_eq!(std::fs::read_dir(&ext_dir).unwrap().count(), 0);
    }

    #[test]
    fn test_find_imported_provider_avoids_substring_collision() {
        let temp_dir = tempfile::tempdir().unwrap();
        let existing_dir = temp_dir.path().join("foo");
        let new_dir = temp_dir.path().join("foo-bar");
        std::fs::create_dir_all(&existing_dir).unwrap();
        std::fs::create_dir_all(&new_dir).unwrap();

        let providers = vec![ProviderInfo {
            id: "foo".to_string(),
            name: "Foo".to_string(),
            author: "Tester".to_string(),
            version: "1.0.0".to_string(),
            file_path: existing_dir.join("plugin.wasm").to_string_lossy().into_owned(),
            status: "enabled".to_string(),
            error_message: None,
            checksum: None,
            capabilities: None,
            homepage: None,
            settings_schema: None,
            priority: 0,
            icon: None,
            settings: None,
            description: None,
        }];

        // Importing an extension into `foo-bar/` must NOT falsely match existing `foo`
        assert!(find_imported_provider(&providers, &new_dir).is_none());
        assert_eq!(
            find_imported_provider(&providers, &existing_dir).map(|p| p.id.as_str()),
            Some("foo")
        );
    }

    #[test]
    fn test_sanitize_extension_dir_name_and_checksum_sidecar() {
        assert_eq!(sanitize_extension_dir_name("lrclib-wasm.wasm"), "lrclib-wasm");
        assert_eq!(sanitize_extension_dir_name("  netease-wasm  "), "netease-wasm");
        assert_eq!(sanitize_extension_dir_name("my/evil id!"), "my-evil-id");
        assert_eq!(sanitize_extension_dir_name("..."), "extension");

        let temp_dir = tempfile::tempdir().unwrap();
        let ext_dir = temp_dir.path().join("sample-ext");
        std::fs::create_dir_all(&ext_dir).unwrap();
        std::fs::write(
            ext_dir.join("manifest.json"),
            r#"{"id":"sample-ext","main":"plugin.wasm"}"#,
        )
        .unwrap();
        std::fs::write(ext_dir.join("plugin.wasm"), b"fake-wasm-bytes").unwrap();

        write_extension_checksum_sidecar(&ext_dir);
        let sidecar = std::fs::read_to_string(ext_dir.join("checksum.sha256")).unwrap();
        assert!(sidecar.ends_with("  plugin.wasm\n"));
        assert_eq!(sidecar.split_whitespace().next().unwrap().len(), 64);
    }
}

