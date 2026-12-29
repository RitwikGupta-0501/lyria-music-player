use std::path::{Path, PathBuf};
use std::sync::{mpsc, Arc};

use crate::app_state::{set_active_cache_dir, AppEventReceivers, AppState, StartupConfig, UiWakeCallback};
use crate::providers::ProviderManager;
use crate::queue::QueueState;
use crate::{
    audio, db, download, feature_flags, logger, lyrics, providers, queue, sandbox, sync_providers,
    telemetry, warmup_all_eligible_providers, DEFAULT_APP_THEME, DEFAULT_LAUNCH_ANIMATION,
    DEFAULT_SIDEBAR_MOTION, DEFAULT_START_TAB, SETTING_APP_THEME, SETTING_CACHE_DIR,
    SETTING_DEFAULT_START_TAB, SETTING_LAUNCH_ANIMATION, SETTING_ONBOARDING_COMPLETED,
    SETTING_SIDEBAR_MOTION,
};

pub fn get_lyria_data_dir() -> Result<PathBuf, String> {
    let data_base =
        dirs::data_dir().ok_or_else(|| "Could not determine system data directory".to_string())?;
    let lyria_dir = data_base.join("Lyria");

    // Migration 1: com.ritwik.lyria -> Lyria
    let legacy_app_dir = data_base.join("com.ritwik.lyria");
    if legacy_app_dir.exists() && !lyria_dir.exists() && legacy_app_dir != lyria_dir {
        tracing::info!(
            "Migrating legacy app data dir {:?} to {:?}",
            legacy_app_dir,
            lyria_dir
        );
        let _ = std::fs::rename(&legacy_app_dir, &lyria_dir);
    }

    if !lyria_dir.exists() {
        let _ = std::fs::create_dir_all(&lyria_dir);
    }

    // Migration 2: Lyria/providers -> Lyria/extensions
    let ext_dir = lyria_dir.join("extensions");
    let legacy_prov_dir = lyria_dir.join("providers");
    if legacy_prov_dir.exists() && !ext_dir.exists() {
        tracing::info!(
            "Migrating legacy providers dir {:?} to {:?}",
            legacy_prov_dir,
            ext_dir
        );
        let _ = std::fs::rename(&legacy_prov_dir, &ext_dir);
    }

    Ok(lyria_dir)
}

pub fn get_extensions_dir() -> Result<PathBuf, String> {
    let lyria_dir = get_lyria_data_dir()?;
    let ext_dir = lyria_dir.join("extensions");
    if !ext_dir.exists() {
        let _ = std::fs::create_dir_all(&ext_dir);
    }
    Ok(ext_dir)
}

pub fn default_cache_dir() -> Result<PathBuf, String> {
    get_lyria_data_dir()
}

/// Validates that `path` is an absolute writable directory.
/// Performs blocking filesystem I/O (including creating missing parent directories
/// and writing a temporary probe file), so call it off the UI thread.
pub fn validate_writable_dir(path: &Path) -> Result<(), String> {
    if !path.is_absolute() {
        return Err("Cache directory path must be absolute".to_string());
    }
    if path.exists() && !path.is_dir() {
        return Err(format!("Path exists and is not a directory: {}", path.display()));
    }
    if !path.exists() {
        std::fs::create_dir_all(path)
            .map_err(|e| format!("Failed to create directory {}: {}", path.display(), e))?;
    }
    let probe = path.join(".lyria_write_probe");
    std::fs::write(&probe, b"ok")
        .map_err(|e| format!("Directory is not writable {}: {}", path.display(), e))?;
    let _ = std::fs::remove_file(&probe);
    Ok(())
}

/// Resolve the active cache directory from an optional configured path string.
/// Falls back to `default_cache_dir()` when unset, empty, or invalid/unwritable.
pub fn resolve_cache_dir(configured: Option<&str>) -> Result<(PathBuf, bool), String> {
    if let Some(raw) = configured.map(str::trim).filter(|s| !s.is_empty()) {
        let candidate = PathBuf::from(raw);
        match validate_writable_dir(&candidate) {
            Ok(()) => return Ok((candidate, true)),
            Err(e) => {
                tracing::warn!(
                    "Configured cache_dir '{}' is invalid ({}); falling back to default cache dir",
                    raw,
                    e
                );
            }
        }
    }
    Ok((default_cache_dir()?, false))
}

pub fn get_artwork_cache_dir(cache_dir: &Path) -> PathBuf {
    cache_dir.join("artwork")
}

/// Checks whether an existing SQLite DB already contains user data so upgraded
/// installs are not forced through first-launch onboarding.
pub fn has_existing_user_data(conn: &rusqlite::Connection) -> bool {
    for sql in [
        "SELECT EXISTS(SELECT 1 FROM tracks LIMIT 1)",
        "SELECT EXISTS(SELECT 1 FROM playback_events LIMIT 1)",
        "SELECT EXISTS(SELECT 1 FROM saved_albums LIMIT 1)",
    ] {
        if let Ok(exists) = conn.query_row(sql, [], |r| r.get::<_, bool>(0)) {
            if exists {
                return true;
            }
        }
    }
    false
}

pub fn init_app_state(
    tokio_handle: tokio::runtime::Handle,
) -> Result<(AppState, AppEventReceivers), String> {
    logger::init_logger();
    tracing::info!("Lyria starting up");

    // Setup shared reqwest client with strict redirect/SSRF policy and timeouts
    let redirect_policy = reqwest::redirect::Policy::custom(|attempt| {
        if attempt.previous().len() >= 10 {
            return attempt.stop();
        }
        if providers::check_url_allowed(attempt.url().as_str()).is_err() {
            attempt.stop()
        } else {
            attempt.follow()
        }
    });
    let reqwest_client = reqwest::Client::builder()
        .redirect(redirect_policy)
        .timeout(std::time::Duration::from_secs(30))
        .connect_timeout(std::time::Duration::from_secs(10))
        .build()
        .map_err(|e| format!("Failed to build reqwest client: {e}"))?;

    let app_data_dir = get_lyria_data_dir()?;
    let db_dir = app_data_dir.join("database");
    let extensions_dir = app_data_dir.join("extensions");

    std::fs::create_dir_all(&db_dir)
        .map_err(|e| format!("Failed to create database directory: {e}"))?;
    std::fs::create_dir_all(&extensions_dir)
        .map_err(|e| format!("Failed to create extensions directory: {e}"))?;

    let db_path = db_dir.join("echo_library.db");
    let conn = db::schema::init_db(&db_path)
        .map_err(|e| format!("Failed to initialize SQLite: {e}"))?;

    // Resolve startup snapshot settings before moving `conn` into DB actor
    let onboarding_completed: bool = match db::queries::get_setting(&conn, SETTING_ONBOARDING_COMPLETED)
        .ok()
        .flatten()
        .as_deref()
    {
        Some("true") => true,
        Some("false") => false,
        None if has_existing_user_data(&conn) => {
            let _ = db::queries::set_setting(&conn, SETTING_ONBOARDING_COMPLETED, "true");
            true
        }
        _ => false,
    };

    let app_theme = db::queries::get_setting(&conn, SETTING_APP_THEME)
        .ok()
        .flatten()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| DEFAULT_APP_THEME.to_string());

    let launch_animation = db::queries::get_setting(&conn, SETTING_LAUNCH_ANIMATION)
        .ok()
        .flatten()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| DEFAULT_LAUNCH_ANIMATION.to_string());

    let sidebar_motion = db::queries::get_setting(&conn, SETTING_SIDEBAR_MOTION)
        .ok()
        .flatten()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| DEFAULT_SIDEBAR_MOTION.to_string());

    let default_start_tab = db::queries::get_setting(&conn, SETTING_DEFAULT_START_TAB)
        .ok()
        .flatten()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| DEFAULT_START_TAB.to_string());

    let configured_cache_dir = db::queries::get_setting(&conn, SETTING_CACHE_DIR)
        .ok()
        .flatten();
    let track_click_behavior_setting = db::queries::get_setting(&conn, "track_click_behavior")
        .ok()
        .flatten()
        .unwrap_or_else(|| "interrupt".to_string());
    let track_click_behavior = Arc::new(std::sync::atomic::AtomicU8::new(
        match track_click_behavior_setting.trim() {
            "clear" => 1,
            "append" => 2,
            _ => 0,
        },
    ));
    let autoplay_enabled = db::queries::get_setting(&conn, "autoplay")
        .ok()
        .flatten()
        .map(|v| v.trim() != "false")
        .unwrap_or(true);
    let autoplay = Arc::new(std::sync::atomic::AtomicBool::new(autoplay_enabled));
    let keep_playing_enabled = db::queries::get_setting(&conn, "keep_playing_on_queue_clear")
        .ok()
        .flatten()
        .map(|v| v.trim() == "true")
        .unwrap_or(false);
    let keep_playing_on_queue_clear =
        Arc::new(std::sync::atomic::AtomicBool::new(keep_playing_enabled));
    let queue_comp_setting = db::queries::get_setting(&conn, "queue_completion_behavior")
        .ok()
        .flatten()
        .unwrap_or_else(|| "retain_stopped".to_string());
    let queue_completion_behavior = Arc::new(std::sync::atomic::AtomicU8::new(
        match queue_comp_setting.trim() {
            "pause_end" => 1,
            "collapse_idle" => 2,
            _ => 0,
        },
    ));
    let (cache_dir, is_custom_cache_dir) = resolve_cache_dir(configured_cache_dir.as_deref())?;
    let artwork_dir = get_artwork_cache_dir(&cache_dir);
    std::fs::create_dir_all(&artwork_dir)
        .map_err(|e| format!("Failed to create artwork directory: {e}"))?;
    set_active_cache_dir(cache_dir.clone());

    let startup_config = StartupConfig {
        onboarding_completed,
        app_theme,
        launch_animation,
        sidebar_motion,
        default_start_tab,
        cache_dir,
        is_custom_cache_dir,
    };

    // Recover queue state on startup
    let recovered_queue = queue::recovery::recover_on_startup(&conn).unwrap_or_else(|e| {
        tracing::warn!("Queue recovery failed: {}, starting fresh", e);
        telemetry::record_error("queue_recovery", &e);
        QueueState::new()
    });

    tracing::info!(
        "Queue initialized with {} tracks",
        recovered_queue.tracks.len()
    );

    // Initialize Feature Flags from persistent SQLite table
    feature_flags::FEATURE_FLAGS.init_from_db(&conn);

    // Read configurable sandbox helper idle hibernation TTL before moving `conn` into DB actor
    let sandbox_idle_timeout = sandbox::client::parse_idle_timeout_setting(
        db::queries::get_setting(&conn, sandbox::client::SANDBOX_IDLE_TIMEOUT_SETTING_KEY)
            .ok()
            .flatten()
            .as_deref(),
    );
    let audio_config = audio::AudioEngineConfig::from_db(&conn);

    let (db_tx, db_rx) = mpsc::channel();
    let db_read_pool = db::DbReadPool::open(&db_path, db::DbReadPool::DEFAULT_POOL_SIZE)
        .map_err(|e| {
            tracing::warn!("WAL read pool unavailable ({e}); falling back to writer actor");
            e
        })
        .ok();
    let db_client = db::DbClient::new(db_tx.clone(), db_read_pool);
    let db_thread_handle = db::start_db_thread(conn, db_rx);

    // Copy / update extension bundles into extensions_dir
    {
        let mut source_dirs = Vec::new();
        if let Ok(exe_path) = std::env::current_exe() {
            if let Some(exe_dir) = exe_path.parent() {
                source_dirs.push(exe_dir.join("extensions"));
                #[cfg(target_os = "macos")]
                source_dirs.push(exe_dir.join("../Resources/extensions"));
            }
        }
        source_dirs.push(PathBuf::from("../extensions"));
        source_dirs.push(PathBuf::from("extensions"));

        for src in source_dirs {
            if src.exists() && src.is_dir() {
                if let Ok(entries) = std::fs::read_dir(&src) {
                    for entry in entries.flatten() {
                        let p = entry.path();
                        if p.is_file() {
                            if let Some(name) = p.file_name() {
                                let dest = extensions_dir.join(name);
                                let should_copy = if !dest.exists() {
                                    true
                                } else if let (Ok(meta_src), Ok(meta_dest)) =
                                    (p.metadata(), dest.metadata())
                                {
                                    meta_src.len() != meta_dest.len()
                                        || meta_src
                                            .modified()
                                            .unwrap_or(std::time::SystemTime::UNIX_EPOCH)
                                            > meta_dest
                                                .modified()
                                                .unwrap_or(std::time::SystemTime::UNIX_EPOCH)
                                } else {
                                    false
                                };
                                if should_copy {
                                    let _ = std::fs::copy(&p, &dest);
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    let (audio_tx, audio_rx) = crossbeam_channel::unbounded();
    let shared_audio = Arc::new(audio::SharedAudioState::new());
    let playback_generation = Arc::new(std::sync::atomic::AtomicU64::new(0));
    let pending_stop_acks = Arc::new(std::sync::atomic::AtomicU64::new(0));
    let resolving_track_id = Arc::new(std::sync::Mutex::new(None));
    let (playback_event_tx, playback_event_rx) = crossbeam_channel::unbounded();
    let (audio_event_tx, audio_event_rx) = crossbeam_channel::bounded(64);
    let ui_wake_callback: Arc<std::sync::Mutex<Option<UiWakeCallback>>> =
        Arc::new(std::sync::Mutex::new(None));
    let sandbox_client = Arc::new(sandbox::SandboxClient::with_idle_timeout(sandbox_idle_timeout));
    let provider_manager = Arc::new(ProviderManager::new(
        (*sandbox_client).clone(),
        reqwest_client.clone(),
        db_tx.clone(),
    ));
    let lyrics_manager = Arc::new(lyrics::LyricsManager::new(
        provider_manager.clone(),
        db_tx.clone(),
    ));
    let recommendation_compiler = Arc::new(providers::recommendations::RecommendationCompiler::new(
        provider_manager.clone(),
        db_path.clone(),
    ));
    let in_flight_recommendation_cancel = Arc::new(std::sync::Mutex::new(None));
    let audio_thread_handle = audio::start_audio_thread(
        audio_rx,
        shared_audio.clone(),
        Some(audio_event_tx),
        reqwest_client.clone(),
        tokio_handle.clone(),
        audio_config,
        playback_generation.clone(),
        pending_stop_acks.clone(),
    );
    let download_circuit_breaker = Arc::new(download::CircuitBreaker::default());
    let download_resolver = Arc::new(download::DownloadResolver::new(download_circuit_breaker));
    let (download_event_tx, _) = tokio::sync::broadcast::channel(256);
    let download_manager = Arc::new(download::DownloadManager::new(
        Some(download_event_tx),
        reqwest_client.clone(),
        db_tx.clone(),
        provider_manager.clone(),
        download_resolver.clone(),
        3,
    ));

    let app_state = AppState {
        audio_tx,
        db_tx,
        db_client,
        provider_manager,
        recommendation_compiler,
        in_flight_recommendation_cancel,
        audio_thread: Arc::new(std::sync::Mutex::new(Some(audio_thread_handle))),
        db_thread: Arc::new(std::sync::Mutex::new(Some(db_thread_handle))),
        queue: Arc::new(std::sync::Mutex::new(recovered_queue)),
        reqwest_client,
        sandbox_client,
        download_resolver,
        download_manager,
        lyrics_manager,
        shared_audio,
        tokio_handle: tokio_handle.clone(),
        playback_generation,
        pending_stop_acks,
        resolving_track_id,
        playback_event_tx,
        ui_wake_callback,
        track_click_behavior,
        autoplay,
        keep_playing_on_queue_clear,
        queue_completion_behavior,
        startup_config,
    };
    let event_receivers = AppEventReceivers {
        playback_event_rx,
        audio_event_rx,
    };

    // Spawn startup provider sync and (when onboarded) warmup in Tokio background task
    let state_clone = app_state.clone();
    tokio_handle.spawn(async move {
        if let Err(e) = sync_providers(&state_clone).await {
            tracing::warn!("Background startup sync_providers failed: {}", e);
        } else {
            tracing::info!("Background startup sync_providers completed successfully");
        }
        if state_clone.startup_config.onboarding_completed {
            warmup_all_eligible_providers(&state_clone).await;
        } else {
            tracing::info!("Skipping provider warmup until onboarding is completed");
        }
    });

    Ok((app_state, event_receivers))
}
