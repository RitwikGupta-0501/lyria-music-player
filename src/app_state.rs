use std::path::PathBuf;
use std::sync::Arc;

use crate::audio::{self, AudioCommand};
use crate::db::{self, DbRequest};
use crate::providers::ProviderManager;
use crate::queue::QueueState;
use crate::{
    download, lyrics, sandbox, PlaybackUiEvent, DEFAULT_APP_THEME, DEFAULT_LAUNCH_ANIMATION,
    DEFAULT_SIDEBAR_MOTION, DEFAULT_START_TAB,
};

pub type UiWakeCallback = Arc<dyn Fn() + Send + Sync>;

static ACTIVE_CACHE_DIR: std::sync::RwLock<Option<PathBuf>> = std::sync::RwLock::new(None);

#[derive(Debug, Clone)]
pub struct StartupConfig {
    pub onboarding_completed: bool,
    pub app_theme: String,
    pub launch_animation: String,
    pub sidebar_motion: String,
    pub default_start_tab: String,
    pub cache_dir: PathBuf,
    pub is_custom_cache_dir: bool,
}

impl StartupConfig {
    pub fn default_with_cache_dir(cache_dir: PathBuf) -> Self {
        Self {
            onboarding_completed: true,
            app_theme: DEFAULT_APP_THEME.to_string(),
            launch_animation: DEFAULT_LAUNCH_ANIMATION.to_string(),
            sidebar_motion: DEFAULT_SIDEBAR_MOTION.to_string(),
            default_start_tab: DEFAULT_START_TAB.to_string(),
            cache_dir,
            is_custom_cache_dir: false,
        }
    }
}

/// Non-`Clone` container for UI-facing backend event receivers so cloned `AppState`
/// handles cannot accidentally steal events from `LyriaApp`.
pub struct AppEventReceivers {
    pub playback_event_rx: crossbeam_channel::Receiver<PlaybackUiEvent>,
    pub audio_event_rx: crossbeam_channel::Receiver<audio::AudioEvent>,
}

#[derive(Clone)]
pub struct AppState {
    pub audio_tx: crossbeam_channel::Sender<AudioCommand>,
    pub db_tx: std::sync::mpsc::Sender<DbRequest>,
    pub db_client: db::DbClient,
    pub provider_manager: Arc<ProviderManager>,
    pub recommendation_compiler: Arc<crate::providers::recommendations::RecommendationCompiler>,
    pub in_flight_recommendation_cancel:
        Arc<std::sync::Mutex<Option<tokio_util::sync::CancellationToken>>>,
    pub audio_thread: Arc<std::sync::Mutex<Option<std::thread::JoinHandle<()>>>>,
    pub db_thread: Arc<std::sync::Mutex<Option<std::thread::JoinHandle<()>>>>,
    pub queue: Arc<std::sync::Mutex<QueueState>>,
    pub reqwest_client: reqwest::Client,
    pub sandbox_client: Arc<sandbox::SandboxClient>,
    pub download_resolver: Arc<download::DownloadResolver>,
    pub download_manager: Arc<download::DownloadManager>,
    pub lyrics_manager: Arc<lyrics::LyricsManager>,
    pub shared_audio: Arc<audio::SharedAudioState>,
    pub tokio_handle: tokio::runtime::Handle,
    pub playback_generation: Arc<std::sync::atomic::AtomicU64>,
    pub pending_stop_acks: Arc<std::sync::atomic::AtomicU64>,
    pub resolving_track_id: Arc<std::sync::Mutex<Option<String>>>,
    pub playback_event_tx: crossbeam_channel::Sender<PlaybackUiEvent>,
    pub ui_wake_callback: Arc<std::sync::Mutex<Option<UiWakeCallback>>>,
    pub track_click_behavior: Arc<std::sync::atomic::AtomicU8>,
    pub autoplay: Arc<std::sync::atomic::AtomicBool>,
    pub keep_playing_on_queue_clear: Arc<std::sync::atomic::AtomicBool>,
    pub queue_completion_behavior: Arc<std::sync::atomic::AtomicU8>,
    pub startup_config: StartupConfig,
}

impl AppState {
    pub fn set_track_click_behavior(&self, behavior: &str) {
        let code = match behavior.trim() {
            "clear" => 1,
            "append" => 2,
            _ => 0,
        };
        self.track_click_behavior
            .store(code, std::sync::atomic::Ordering::Relaxed);
    }

    pub fn track_click_behavior(&self) -> &'static str {
        match self
            .track_click_behavior
            .load(std::sync::atomic::Ordering::Relaxed)
        {
            1 => "clear",
            2 => "append",
            _ => "interrupt",
        }
    }

    pub fn set_autoplay(&self, enabled: bool) {
        self.autoplay
            .store(enabled, std::sync::atomic::Ordering::Relaxed);
    }

    pub fn autoplay(&self) -> bool {
        self.autoplay.load(std::sync::atomic::Ordering::Relaxed)
    }

    pub fn set_keep_playing_on_queue_clear(&self, enabled: bool) {
        self.keep_playing_on_queue_clear
            .store(enabled, std::sync::atomic::Ordering::Relaxed);
    }

    pub fn keep_playing_on_queue_clear(&self) -> bool {
        self.keep_playing_on_queue_clear
            .load(std::sync::atomic::Ordering::Relaxed)
    }

    pub fn set_queue_completion_behavior(&self, behavior: &str) {
        let code = match behavior.trim() {
            "pause_end" => 1,
            "collapse_idle" => 2,
            _ => 0,
        };
        self.queue_completion_behavior
            .store(code, std::sync::atomic::Ordering::Relaxed);
    }

    pub fn queue_completion_behavior(&self) -> &'static str {
        match self
            .queue_completion_behavior
            .load(std::sync::atomic::Ordering::Relaxed)
        {
            1 => "pause_end",
            2 => "collapse_idle",
            _ => "retain_stopped",
        }
    }

    pub fn set_ui_wake_callback(&self, callback: UiWakeCallback) {
        if let Ok(mut guard) = self.ui_wake_callback.lock() {
            *guard = Some(callback);
        }
    }

    pub fn wake_ui(&self) {
        let cb = self.ui_wake_callback.lock().ok().and_then(|g| g.clone());
        if let Some(cb) = cb {
            cb();
        }
    }

    pub fn shutdown(&self) {
        tracing::info!("Lyria shutting down: stopping background threads");
        self.sandbox_client.shutdown_blocking();
        let _ = self.audio_tx.send(AudioCommand::Quit);
        let _ = self.db_tx.send(DbRequest::Quit);

        if let Ok(mut lock) = self.audio_thread.lock() {
            if let Some(handle) = lock.take() {
                let _ = handle.join();
            }
        }

        if let Ok(mut lock) = self.db_thread.lock() {
            if let Some(handle) = lock.take() {
                let _ = handle.join();
            }
        }
        tracing::info!("Lyria shutdown complete");
    }
}

pub fn set_active_cache_dir(cache_dir: PathBuf) {
    if let Ok(mut guard) = ACTIVE_CACHE_DIR.write() {
        *guard = Some(cache_dir);
    }
}

pub fn get_active_cache_dir() -> Result<PathBuf, String> {
    if let Ok(guard) = ACTIVE_CACHE_DIR.read() {
        if let Some(ref dir) = *guard {
            return Ok(dir.clone());
        }
    }
    crate::default_cache_dir()
}
