pub mod canonical;
use rusqlite::{Connection, OpenFlags};
use std::path::Path;
use std::sync::mpsc::Receiver;
use std::sync::Arc;
use tokio::sync::oneshot;

pub mod schema;
pub mod queries;

use crate::{Album, LocalTrack, Playlist};

/// Small WAL-mode read-only SQLite connection pool so UI read queries do not stall behind
/// background write batches (e.g., folder scans, queue persistence).
#[derive(Clone)]
pub struct DbReadPool {
    idle_tx: crossbeam_channel::Sender<Connection>,
    idle_rx: crossbeam_channel::Receiver<Connection>,
    size: usize,
}

impl DbReadPool {
    pub const DEFAULT_POOL_SIZE: usize = 3;

    pub fn open(db_path: &Path, pool_size: usize) -> Result<Self, String> {
        let size = pool_size.max(1);
        let (idle_tx, idle_rx) = crossbeam_channel::bounded(size);
        let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
        for _ in 0..size {
            let conn = Connection::open_with_flags(db_path, flags)
                .map_err(|e| format!("Failed to open read-only SQLite connection: {e}"))?;
            conn.busy_timeout(std::time::Duration::from_secs(5))
                .map_err(|e| format!("Failed to configure busy_timeout: {e}"))?;
            conn.execute_batch("PRAGMA query_only = ON;")
                .map_err(|e| format!("Failed to enable query_only pragma: {e}"))?;
            let _ = idle_tx.send(conn);
        }
        Ok(Self {
            idle_tx,
            idle_rx,
            size,
        })
    }

    pub fn pool_size(&self) -> usize {
        self.size
    }

    /// Executes a synchronous read closure on a pooled read-only connection inside `spawn_blocking`.
    pub async fn read<T, F>(&self, f: F) -> Result<T, String>
    where
        T: Send + 'static,
        F: FnOnce(&Connection) -> Result<T, String> + Send + 'static,
    {
        let rx = self.idle_rx.clone();
        let tx = self.idle_tx.clone();
        tokio::task::spawn_blocking(move || {
            let conn = rx
                .recv()
                .map_err(|_| "Read connection pool closed".to_string())?;
            let res = f(&conn);
            let _ = tx.send(conn);
            res
        })
        .await
        .map_err(|e| format!("Read task panicked or cancelled: {e}"))?
    }
}

/// High-level client for the SQLite writer actor and optional WAL read-only connection pool.
#[derive(Clone)]
pub struct DbClient {
    tx: std::sync::mpsc::Sender<DbRequest>,
    read_pool: Option<Arc<DbReadPool>>,
}

impl DbClient {
    pub fn new(tx: std::sync::mpsc::Sender<DbRequest>, read_pool: Option<DbReadPool>) -> Self {
        Self {
            tx,
            read_pool: read_pool.map(Arc::new),
        }
    }

    pub fn sender(&self) -> &std::sync::mpsc::Sender<DbRequest> {
        &self.tx
    }

    pub fn has_read_pool(&self) -> bool {
        self.read_pool.is_some()
    }

    /// Sends a request to the single writer actor and awaits the typed response.
    pub async fn call<T>(
        &self,
        make_req: impl FnOnce(oneshot::Sender<Result<T, String>>) -> DbRequest,
    ) -> Result<T, String> {
        let (tx, rx) = oneshot::channel();
        self.tx
            .send(make_req(tx))
            .map_err(|_| "DB actor stopped".to_string())?;
        rx.await
            .map_err(|_| "DB actor dropped response".to_string())?
    }

    /// Sends a fire-and-forget request without waiting for a response.
    pub fn fire(&self, req: DbRequest) -> Result<(), String> {
        self.tx
            .send(req)
            .map_err(|_| "DB actor stopped".to_string())
    }

    /// Runs a read query on the WAL read-only pool when available, otherwise falls back
    /// to dispatching `fallback` to the writer actor (e.g., for in-memory test DBs).
    pub async fn read<T, F, M>(&self, pool_fn: F, fallback: M) -> Result<T, String>
    where
        T: Send + 'static,
        F: FnOnce(&Connection) -> Result<T, String> + Send + 'static,
        M: FnOnce(oneshot::Sender<Result<T, String>>) -> DbRequest,
    {
        if let Some(ref pool) = self.read_pool {
            pool.read(pool_fn).await
        } else {
            self.call(fallback).await
        }
    }
}

pub struct TrackData {
    pub title: String,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub genre: Option<String>,
    pub track_number: Option<i64>,
    pub file_path: String,
    pub cover_art_path: Option<String>,
}

pub enum DbRequest {
    RecordPlaybackEvent {
        title: String,
        artist: String,
        album: Option<String>,
        genre: Option<String>,
        cover_art_url: Option<String>,
        provider_id: String,
        source_id: String,
        duration_ms: Option<u64>,
        resp: oneshot::Sender<Result<(), String>>,
    },
    RecordResolutionResult {
        provider_id: String,
        success: bool,
        resp: oneshot::Sender<Result<(), String>>,
    },
    GetCanonicalQuickPicks {
        mood: Option<String>,
        limit: usize,
        resp: oneshot::Sender<Result<Vec<queries::CanonicalSong>, String>>,
    },
    GetCanonicalKeepListening {
        mood: Option<String>,
        limit: usize,
        resp: oneshot::Sender<Result<Vec<queries::CanonicalSong>, String>>,
    },
    GetCanonicalForgottenFavorites {
        mood: Option<String>,
        limit: usize,
        resp: oneshot::Sender<Result<Vec<queries::CanonicalSong>, String>>,
    },
    GetCanonicalDiscoverSeeds {
        mood: Option<String>,
        limit: usize,
        resp: oneshot::Sender<Result<Vec<queries::CanonicalSong>, String>>,
    },
    ToggleCanonicalLike {
        canonical_key: String,
        title: Option<String>,
        artist: Option<String>,
        album: Option<String>,
        cover_art_url: Option<String>,
        provider_id: Option<String>,
        source_id: Option<String>,
        local_track_id: Option<i64>,
        duration_ms: Option<u64>,
        resp: oneshot::Sender<Result<bool, String>>,
    },
    GetCanonicalLikedSongs {
        limit: usize,
        resp: oneshot::Sender<Result<Vec<queries::CanonicalSong>, String>>,
    },
    GetExtensionMetrics {
        resp: oneshot::Sender<Result<Vec<queries::ExtensionMetric>, String>>,
    },
    GetHeavyRotation7d {
        limit: usize,
        resp: oneshot::Sender<Result<queries::HeavyRotationShelf, String>>,
    },
    GetIncompletePlaybackSessions {
        limit: usize,
        resp: oneshot::Sender<Result<Vec<queries::IncompleteSessionItem>, String>>,
    },
    GetColdStartLocalArtists {
        limit: usize,
        resp: oneshot::Sender<Result<Vec<queries::ColdStartSeedItem>, String>>,
    },
    GetLocalTracks { limit: u32, offset: u32, resp: oneshot::Sender<Result<Vec<LocalTrack>, String>> },
    GetAlbums { limit: u32, offset: u32, resp: oneshot::Sender<Result<Vec<Album>, String>> },
    GetRecentAlbums { limit: u32, resp: oneshot::Sender<Result<Vec<Album>, String>> },
    GetAlbumTracks { album_id: i64, limit: u32, offset: u32, resp: oneshot::Sender<Result<Vec<LocalTrack>, String>> },
    GetPlaylists { limit: u32, offset: u32, resp: oneshot::Sender<Result<Vec<Playlist>, String>> },
    CreatePlaylist { name: String, resp: oneshot::Sender<Result<i64, String>> },
    SaveQueueAsPlaylist { name: String, tracks: Vec<crate::queue::QueueTrack>, resp: oneshot::Sender<Result<i64, String>> },
    AddToPlaylist { playlist_id: i64, track_id: i64, resp: oneshot::Sender<Result<(), String>> },
    GetPlaylistTracks { playlist_id: i64, limit: u32, offset: u32, resp: oneshot::Sender<Result<Vec<LocalTrack>, String>> },
    RemoveFromPlaylist { playlist_id: i64, track_id: i64, resp: oneshot::Sender<Result<(), String>> },
    DeletePlaylist { playlist_id: i64, resp: oneshot::Sender<Result<(), String>> },
    RenamePlaylist { playlist_id: i64, new_name: String, resp: oneshot::Sender<Result<(), String>> },
    ReorderPlaylistTrack { playlist_id: i64, from_pos: i64, to_pos: i64, resp: oneshot::Sender<Result<(), String>> },
    ClearLocalLibrary { resp: oneshot::Sender<Result<(), String>> },
    GetSetting { key: String, resp: oneshot::Sender<Result<Option<String>, String>> },
    GetAllSettings { resp: oneshot::Sender<Result<std::collections::HashMap<String, String>, String>> },
    SetSetting { key: String, value: String, resp: oneshot::Sender<Result<(), String>> },
    FactoryReset { resp: oneshot::Sender<Result<(), String>> },
    PurgeData { categories: Vec<queries::DataCategory>, resp: oneshot::Sender<Result<(), String>> },
    InsertTracks { tracks: Vec<TrackData>, resp: oneshot::Sender<Result<usize, String>> },
    LoadAudioCache { path: String, resp: oneshot::Sender<Result<(), String>> },
    RemoveTrackByPath { path: String, resp: oneshot::Sender<Result<(), String>> },
    SearchLibrary { query: String, limit: u32, resp: oneshot::Sender<Result<Vec<LocalTrack>, String>> },
    SyncProviders { providers: Vec<crate::ProviderInfo>, resp: oneshot::Sender<Result<(), String>> },
    GetProviders { resp: oneshot::Sender<Result<Vec<crate::ProviderInfo>, String>> },
    DeleteProvider {
        provider_id: String,
        resp: oneshot::Sender<Result<Option<String>, String>>,
    },
    ToggleProvider { provider_id: String, enabled: bool, resp: oneshot::Sender<Result<(), String>> },
    SaveProviderSettings { provider_id: String, settings_json: String, resp: oneshot::Sender<Result<(), String>> },
    GetProviderStorage { provider_id: String, key: String, resp: oneshot::Sender<Result<Option<String>, String>> },
    SetProviderStorage { provider_id: String, key: String, value: String, resp: oneshot::Sender<Result<(), String>> },
    GetFeedCache { provider_id: String, module_id: String, resp: oneshot::Sender<Result<Option<String>, String>> },
    SetFeedCache { provider_id: String, module_id: String, payload_json: String, ttl_seconds: i64, resp: oneshot::Sender<Result<(), String>> },
    ToggleSavedAlbum {
        id: String,
        title: String,
        artist: Option<String>,
        cover_art_url: Option<String>,
        provider_id: String,
        resp: oneshot::Sender<Result<bool, String>>,
    },
    GetSavedAlbums {
        resp: oneshot::Sender<Result<Vec<queries::SavedAlbum>, String>>,
    },
    ToggleSavedPlaylist {
        id: String,
        title: String,
        author: Option<String>,
        cover_art_url: Option<String>,
        provider_id: String,
        resp: oneshot::Sender<Result<bool, String>>,
    },
    GetSavedPlaylists {
        resp: oneshot::Sender<Result<Vec<queries::SavedPlaylist>, String>>,
    },
    UpsertArtistMetadata {
        id: String,
        name: String,
        avatar_url: Option<String>,
        bio: Option<String>,
        provider_id: String,
        resp: oneshot::Sender<Result<(), String>>,
    },
    GetArtistMetadata {
        query: String,
        resp: oneshot::Sender<Result<Option<queries::ArtistMetadata>, String>>,
    },
    SetFeatureFlag {
        key: String,
        enabled: bool,
        resp: oneshot::Sender<Result<(), String>>,
    },
    ResetFeatureFlags {
        resp: oneshot::Sender<Result<(), String>>,
    },
    GetMarkovAutoplayCandidate {
        seed_artist: Option<String>,
        seed_album_id: Option<i64>,
        seed_track_id: Option<i64>,
        seed_file_path: Option<String>,
        seed_duration_ms: Option<u64>,
        resp: oneshot::Sender<Result<Option<LocalTrack>, String>>,
    },
    SetDedupOverride {
        key_a: String,
        key_b: String,
        should_merge: bool,
        resp: oneshot::Sender<Result<(), String>>,
    },
    SaveRecommendationCache {
        seed_canonical_key: String,
        provider_id: String,
        shelf_type: String,
        payload_json: String,
        ttl_seconds: u64,
        resp: oneshot::Sender<Result<(), String>>,
    },
    ClearRecommendationCache {
        resp: oneshot::Sender<Result<(), String>>,
    },
    RecordProviderSuccess {
        provider_id: String,
        resp: oneshot::Sender<Result<(), String>>,
    },
    RecordProviderFailure {
        provider_id: String,
        cooldown_sec: i64,
        resp: oneshot::Sender<Result<(), String>>,
    },
    SaveQueueState {
        queue_state: crate::queue::QueueState,
        resp: oneshot::Sender<Result<(), String>>,
    },
    EnqueueDownloadJob {
        download: queries::DownloadRecord,
        items: Vec<queries::DownloadItemRecord>,
        resp: oneshot::Sender<Result<(), String>>,
    },
    UpdateDownloadItemProgress {
        item_id: String,
        downloaded_bytes: u64,
        total_bytes: u64,
    },
    SetDownloadItemStatus {
        item_id: String,
        status: String,
        error_message: Option<String>,
        resp: oneshot::Sender<Result<(), String>>,
    },
    CompleteDownloadItem {
        item_id: String,
        local_path: String,
        track_data: TrackData,
        resp: oneshot::Sender<Result<i64, String>>,
    },
    SetDownloadJobStatus {
        download_id: String,
        status: String,
        resp: oneshot::Sender<Result<(), String>>,
    },
    GetDownloadQueue {
        resp: oneshot::Sender<Result<Vec<queries::DownloadJobSummary>, String>>,
    },
    GetActiveDownloadItems {
        resp: oneshot::Sender<Result<Vec<queries::DownloadItemRecord>, String>>,
    },
    DeleteDownloadJob {
        download_id: String,
        resp: oneshot::Sender<Result<(), String>>,
    },
    RetryDownloadItem {
        item_id: String,
        resp: oneshot::Sender<Result<String, String>>,
    },
    DismissDownloadItem {
        item_id: String,
        resp: oneshot::Sender<Result<(), String>>,
    },
    RetryAllFailedDownloads {
        resp: oneshot::Sender<Result<Vec<String>, String>>,
    },
    ClearCompletedDownloads {
        resp: oneshot::Sender<Result<(), String>>,
    },
    GetDownloadedTracks {
        resp: oneshot::Sender<Result<Vec<crate::LocalTrack>, String>>,
    },
    GetCachedLyrics {
        canonical_key: String,
        provider_id: Option<String>,
        resp: oneshot::Sender<Result<Option<crate::lyrics::LyricsResult>, String>>,
    },
    SaveCachedLyrics {
        canonical_key: String,
        lyrics: crate::lyrics::LyricsResult,
        is_manual: bool,
        resp: oneshot::Sender<Result<(), String>>,
    },
    ClearLyricsCache {
        canonical_key: Option<String>,
        resp: oneshot::Sender<Result<(), String>>,
    },
    Quit,
}

pub fn start_db_thread(mut conn: Connection, rx: Receiver<DbRequest>) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        while let Ok(req) = rx.recv() {
            match req {
                DbRequest::RecordPlaybackEvent { title, artist, album, genre, cover_art_url, provider_id, source_id, duration_ms, resp } => {
                    let res = queries::record_playback_event(&conn, &title, &artist, album.as_deref(), genre.as_deref(), cover_art_url.as_deref(), &provider_id, &source_id, duration_ms).map_err(|e| e.to_string());
                    let _ = resp.send(res);
                }
                DbRequest::RecordResolutionResult { provider_id, success, resp } => {
                    let res = queries::record_resolution_result(&conn, &provider_id, success).map_err(|e| e.to_string());
                    let _ = resp.send(res);
                }
                DbRequest::GetCanonicalQuickPicks { mood, limit, resp } => {
                    let res = queries::get_canonical_quick_picks(&conn, mood.as_deref(), limit).map_err(|e| e.to_string());
                    let _ = resp.send(res);
                }
                DbRequest::GetCanonicalKeepListening { mood, limit, resp } => {
                    let res = queries::get_canonical_keep_listening(&conn, mood.as_deref(), limit).map_err(|e| e.to_string());
                    let _ = resp.send(res);
                }
                DbRequest::GetCanonicalForgottenFavorites { mood, limit, resp } => {
                    let res = queries::get_canonical_forgotten_favorites(&conn, mood.as_deref(), limit).map_err(|e| e.to_string());
                    let _ = resp.send(res);
                }
                DbRequest::GetCanonicalDiscoverSeeds { mood, limit, resp } => {
                    let res = queries::get_canonical_discover_seeds(&conn, mood.as_deref(), limit).map_err(|e| e.to_string());
                    let _ = resp.send(res);
                }
                DbRequest::ToggleCanonicalLike {
                    canonical_key,
                    title,
                    artist,
                    album,
                    cover_art_url,
                    provider_id,
                    source_id,
                    local_track_id,
                    duration_ms,
                    resp,
                } => {
                    let res = queries::toggle_canonical_like(
                        &conn,
                        &canonical_key,
                        title.as_deref(),
                        artist.as_deref(),
                        album.as_deref(),
                        cover_art_url.as_deref(),
                        provider_id.as_deref(),
                        source_id.as_deref(),
                        local_track_id,
                        duration_ms,
                    ).map_err(|e| e.to_string());
                    let _ = resp.send(res);
                }
                DbRequest::GetCanonicalLikedSongs { limit, resp } => {
                    let res = queries::get_canonical_liked_songs(&conn, limit).map_err(|e| e.to_string());
                    let _ = resp.send(res);
                }
                DbRequest::GetExtensionMetrics { resp } => {
                    let res = queries::get_extension_metrics(&conn).map_err(|e| e.to_string());
                    let _ = resp.send(res);
                }
                DbRequest::GetHeavyRotation7d { limit, resp } => {
                    let res = queries::get_heavy_rotation_7d(&conn, limit).map_err(|e| e.to_string());
                    let _ = resp.send(res);
                }
                DbRequest::GetIncompletePlaybackSessions { limit, resp } => {
                    let res = queries::get_incomplete_playback_sessions(&conn, limit).map_err(|e| e.to_string());
                    let _ = resp.send(res);
                }
                DbRequest::GetColdStartLocalArtists { limit, resp } => {
                    let res = queries::get_cold_start_local_artists(&conn, limit).map_err(|e| e.to_string());
                    let _ = resp.send(res);
                }
                DbRequest::GetLocalTracks { limit, offset, resp } => {
                    let _ = resp.send(queries::get_local_tracks(&conn, limit, offset));
                }
                DbRequest::GetAlbums { limit, offset, resp } => {
                    let _ = resp.send(queries::get_albums(&conn, limit, offset));
                }
                DbRequest::GetRecentAlbums { limit, resp } => {
                    let _ = resp.send(queries::get_recent_albums(&conn, limit));
                }
                DbRequest::GetAlbumTracks { album_id, limit, offset, resp } => {
                    let _ = resp.send(queries::get_album_tracks(&conn, album_id, limit, offset));
                }
                DbRequest::GetPlaylists { limit, offset, resp } => {
                    let _ = resp.send(queries::get_playlists(&conn, limit, offset));
                }
                DbRequest::SaveQueueAsPlaylist { name, tracks, resp } => {
                    let _ = resp.send(queries::save_queue_as_playlist(&mut conn, &name, &tracks));
                }
                DbRequest::CreatePlaylist { name, resp } => {
                    let _ = resp.send(queries::create_playlist(&conn, &name));
                }
                DbRequest::AddToPlaylist { playlist_id, track_id, resp } => {
                    let _ = resp.send(queries::add_to_playlist(&conn, playlist_id, track_id));
                }
                DbRequest::GetPlaylistTracks { playlist_id, limit, offset, resp } => {
                    let _ = resp.send(queries::get_playlist_tracks(&conn, playlist_id, limit, offset));
                }
                DbRequest::RemoveFromPlaylist { playlist_id, track_id, resp } => {
                    let _ = resp.send(queries::remove_from_playlist(&mut conn, playlist_id, track_id));
                }
                DbRequest::DeletePlaylist { playlist_id, resp } => {
                    let _ = resp.send(queries::delete_playlist(&conn, playlist_id));
                }
                DbRequest::RenamePlaylist { playlist_id, new_name, resp } => {
                    let _ = resp.send(queries::rename_playlist(&conn, playlist_id, &new_name));
                }
                DbRequest::ReorderPlaylistTrack { playlist_id, from_pos, to_pos, resp } => {
                    let _ = resp.send(queries::reorder_playlist_track(&mut conn, playlist_id, from_pos, to_pos));
                }
                DbRequest::ClearLocalLibrary { resp } => {
                    let _ = resp.send(queries::clear_local_library(&conn));
                }
                DbRequest::GetSetting { key, resp } => {
                    let _ = resp.send(queries::get_setting(&conn, &key));
                }
                DbRequest::GetAllSettings { resp } => {
                    let _ = resp.send(queries::get_all_settings(&conn));
                }
                DbRequest::SetSetting { key, value, resp } => {
                    let _ = resp.send(queries::set_setting(&conn, &key, &value));
                }
                DbRequest::FactoryReset { resp } => {
                    let _ = resp.send(queries::factory_reset(&conn));
                }
                DbRequest::PurgeData { categories, resp } => {
                    let _ = resp.send(queries::purge_data(&conn, &categories));
                }
                DbRequest::InsertTracks { tracks, resp } => {
                    let _ = resp.send(queries::insert_tracks(&mut conn, tracks));
                }
                DbRequest::LoadAudioCache { path, resp } => {
                    let _ = resp.send(queries::load_audio_cache(&conn, &path));
                }
                DbRequest::RemoveTrackByPath { path, resp } => {
                    let _ = resp.send(queries::remove_track_by_path(&conn, &path));
                }
                DbRequest::SearchLibrary { query, limit, resp } => {
                    let _ = resp.send(queries::search_library(&conn, &query, limit));
                }
                DbRequest::SyncProviders { providers, resp } => {
                    let _ = resp.send(queries::sync_providers(&conn, providers));
                }
                DbRequest::GetProviders { resp } => {
                    let _ = resp.send(queries::get_providers(&conn));
                }
                DbRequest::DeleteProvider { provider_id, resp } => {
                    let res = queries::delete_provider(&conn, &provider_id);
                    let _ = resp.send(res);
                }
                DbRequest::ToggleProvider { provider_id, enabled, resp } => {
                    let _ = resp.send(queries::toggle_provider(&conn, &provider_id, enabled));
                }
                DbRequest::SaveProviderSettings { provider_id, settings_json, resp } => {
                    let _ = resp.send(queries::save_provider_settings(&conn, &provider_id, &settings_json));
                }
                DbRequest::GetProviderStorage { provider_id, key, resp } => {
                    let _ = resp.send(queries::get_provider_storage(&conn, &provider_id, &key));
                }
                DbRequest::SetProviderStorage { provider_id, key, value, resp } => {
                    let _ = resp.send(queries::set_provider_storage(&conn, &provider_id, &key, &value));
                }
                DbRequest::GetFeedCache { provider_id, module_id, resp } => {
                    let res = queries::get_feed_cache(&conn, &provider_id, &module_id).map_err(|e| e.to_string());
                    let _ = resp.send(res);
                }
                DbRequest::SetFeedCache { provider_id, module_id, payload_json, ttl_seconds, resp } => {
                    let res = queries::set_feed_cache(&conn, &provider_id, &module_id, &payload_json, ttl_seconds).map_err(|e| e.to_string());
                    let _ = resp.send(res);
                }
                DbRequest::ToggleSavedAlbum { id, title, artist, cover_art_url, provider_id, resp } => {
                    let res = queries::toggle_saved_album(&conn, &id, &title, artist.as_deref(), cover_art_url.as_deref(), &provider_id).map_err(|e| e.to_string());
                    let _ = resp.send(res);
                }
                DbRequest::GetSavedAlbums { resp } => {
                    let res = queries::get_saved_albums(&conn).map_err(|e| e.to_string());
                    let _ = resp.send(res);
                }
                DbRequest::ToggleSavedPlaylist { id, title, author, cover_art_url, provider_id, resp } => {
                    let res = queries::toggle_saved_playlist(&conn, &id, &title, author.as_deref(), cover_art_url.as_deref(), &provider_id).map_err(|e| e.to_string());
                    let _ = resp.send(res);
                }
                DbRequest::GetSavedPlaylists { resp } => {
                    let res = queries::get_saved_playlists(&conn).map_err(|e| e.to_string());
                    let _ = resp.send(res);
                }
                DbRequest::UpsertArtistMetadata { id, name, avatar_url, bio, provider_id, resp } => {
                    let res = queries::upsert_artist_metadata(&conn, &id, &name, avatar_url.as_deref(), bio.as_deref(), &provider_id).map_err(|e| e.to_string());
                    let _ = resp.send(res);
                }
                DbRequest::GetArtistMetadata { query, resp } => {
                    let res = queries::get_artist_metadata(&conn, &query).map_err(|e| e.to_string());
                    let _ = resp.send(res);
                }
                DbRequest::SetFeatureFlag { key, enabled, resp } => {
                    let res = queries::set_feature_flag(&conn, &key, enabled).map_err(|e| e.to_string());
                    let _ = resp.send(res);
                }
                DbRequest::ResetFeatureFlags { resp } => {
                    let res = queries::reset_feature_flags(&conn).map_err(|e| e.to_string());
                    let _ = resp.send(res);
                }
                DbRequest::GetMarkovAutoplayCandidate { seed_artist, seed_album_id, seed_track_id, seed_file_path, seed_duration_ms, resp } => {
                    let res = queries::get_markov_autoplay_candidate(
                        &conn,
                        seed_artist.as_deref(),
                        seed_album_id,
                        seed_track_id,
                        seed_file_path.as_deref(),
                        seed_duration_ms,
                    ).map_err(|e| e.to_string());
                    let _ = resp.send(res);
                }
                DbRequest::SetDedupOverride { key_a, key_b, should_merge, resp } => {
                    let res = queries::set_dedup_override(&conn, &key_a, &key_b, should_merge);
                    let _ = resp.send(res);
                }
                DbRequest::SaveRecommendationCache { seed_canonical_key, provider_id, shelf_type, payload_json, ttl_seconds, resp } => {
                    let res = queries::save_recommendation_cache(
                        &conn,
                        &seed_canonical_key,
                        &provider_id,
                        &shelf_type,
                        &payload_json,
                        ttl_seconds,
                    );
                    let _ = resp.send(res);
                }
                DbRequest::ClearRecommendationCache { resp } => {
                    let res = queries::purge_data(
                        &conn,
                        &[queries::DataCategory::RecommendationAndFeedCache],
                    );
                    let _ = resp.send(res);
                }
                DbRequest::RecordProviderSuccess { provider_id, resp } => {
                    let res = queries::record_provider_success(&conn, &provider_id);
                    let _ = resp.send(res);
                }
                DbRequest::RecordProviderFailure { provider_id, cooldown_sec, resp } => {
                    let res = queries::record_provider_failure(&conn, &provider_id, cooldown_sec);
                    let _ = resp.send(res);
                }
                DbRequest::SaveQueueState { queue_state, resp } => {
                    let res = crate::queue::persistence::save_queue_state(&mut conn, &queue_state).map(|_| ());
                    let _ = resp.send(res);
                }
                DbRequest::EnqueueDownloadJob { download, items, resp } => {
                    let _ = resp.send(queries::enqueue_download_job(&mut conn, &download, &items));
                }
                DbRequest::UpdateDownloadItemProgress { item_id, downloaded_bytes, total_bytes } => {
                    let _ = queries::update_download_item_progress(&conn, &item_id, downloaded_bytes, total_bytes);
                }
                DbRequest::SetDownloadItemStatus { item_id, status, error_message, resp } => {
                    let _ = resp.send(queries::set_download_item_status(&conn, &item_id, &status, error_message.as_deref()));
                }
                DbRequest::CompleteDownloadItem { item_id, local_path, track_data, resp } => {
                    let _ = resp.send(queries::complete_download_item(&mut conn, &item_id, &local_path, &track_data));
                }
                DbRequest::SetDownloadJobStatus { download_id, status, resp } => {
                    let _ = resp.send(queries::set_download_job_status(&conn, &download_id, &status));
                }
                DbRequest::GetDownloadQueue { resp } => {
                    let _ = resp.send(queries::get_download_queue(&conn));
                }
                DbRequest::GetActiveDownloadItems { resp } => {
                    let _ = resp.send(queries::get_active_download_items(&conn));
                }
                DbRequest::DeleteDownloadJob { download_id, resp } => {
                    let _ = resp.send(queries::delete_download_job(&conn, &download_id));
                }
                DbRequest::RetryDownloadItem { item_id, resp } => {
                    let _ = resp.send(queries::retry_download_item(&conn, &item_id));
                }
                DbRequest::DismissDownloadItem { item_id, resp } => {
                    let _ = resp.send(queries::dismiss_download_item(&conn, &item_id));
                }
                DbRequest::RetryAllFailedDownloads { resp } => {
                    let _ = resp.send(queries::retry_all_failed_downloads(&conn));
                }
                DbRequest::ClearCompletedDownloads { resp } => {
                    let _ = resp.send(queries::clear_completed_downloads(&conn));
                }
                DbRequest::GetDownloadedTracks { resp } => {
                    let _ = resp.send(queries::get_downloaded_tracks(&conn));
                }
                DbRequest::GetCachedLyrics { canonical_key, provider_id, resp } => {
                    let res = queries::get_cached_lyrics(&conn, &canonical_key, provider_id.as_deref());
                    let _ = resp.send(res);
                }
                DbRequest::SaveCachedLyrics { canonical_key, lyrics, is_manual, resp } => {
                    let res = queries::save_cached_lyrics(&conn, &canonical_key, &lyrics, is_manual);
                    let _ = resp.send(res);
                }
                DbRequest::ClearLyricsCache { canonical_key, resp } => {
                    let res = queries::clear_lyrics_cache(&conn, canonical_key.as_deref());
                    let _ = resp.send(res);
                }
                DbRequest::Quit => {
                    break;
                }
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_db_client_call_and_fire() {
        let dir = tempfile::tempdir().unwrap();
        let db_path = dir.path().join("client_test.db");
        let conn = schema::init_db(&db_path).unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        let handle = start_db_thread(conn, rx);
        let pool = DbReadPool::open(&db_path, 2).unwrap();
        let client = DbClient::new(tx, Some(pool));

        client
            .call(|resp| DbRequest::SetSetting {
                key: "theme_test".to_string(),
                value: "paper_light".to_string(),
                resp,
            })
            .await
            .unwrap();

        let fetched = client
            .read(
                |c| queries::get_setting(c, "theme_test"),
                |resp| DbRequest::GetSetting {
                    key: "theme_test".to_string(),
                    resp,
                },
            )
            .await
            .unwrap();
        assert_eq!(fetched.as_deref(), Some("paper_light"));

        client.fire(DbRequest::Quit).unwrap();
        handle.join().unwrap();
    }

    #[tokio::test]
    async fn test_db_read_pool_concurrent_reads() {
        let dir = tempfile::tempdir().unwrap();
        let db_path = dir.path().join("pool_test.db");
        let mut writer = schema::init_db(&db_path).unwrap();
        queries::set_setting(&writer, "k", "v").unwrap();

        let pool = DbReadPool::open(&db_path, 3).unwrap();
        // Hold an active writer transaction on the writer connection while reading concurrently.
        let tx = writer.transaction().unwrap();
        tx.execute(
            "INSERT OR REPLACE INTO settings (key, value) VALUES ('uncommitted', '1')",
            [],
        )
        .unwrap();

        let (r1, r2, r3) = tokio::join!(
            pool.read(|c| queries::get_setting(c, "k")),
            pool.read(|c| queries::get_setting(c, "uncommitted")),
            pool.read(|c| queries::get_setting(c, "k")),
        );
        assert_eq!(r1.unwrap().as_deref(), Some("v"));
        assert_eq!(r2.unwrap(), None, "read pool must not see uncommitted writes");
        assert_eq!(r3.unwrap().as_deref(), Some("v"));
        tx.commit().unwrap();
    }
}
