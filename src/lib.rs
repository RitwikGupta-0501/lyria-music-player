use std::sync::Arc;
use serde::{Serialize, Deserialize};
use std::sync::mpsc::{self, Sender};
use walkdir::WalkDir;
use tokio::sync::oneshot;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::{MetadataOptions, StandardTagKey};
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

use providers::{ProviderManager, TrackResult};
use audio::AudioCommand;
use db::{DbRequest, TrackData};
use queue::QueueState;

pub use queue::playback::{self, PlaybackUiEvent};

pub type UiWakeCallback = Arc<dyn Fn() + Send + Sync>;

pub const SETTING_ONBOARDING_COMPLETED: &str = "onboarding_completed";
pub const SETTING_APP_THEME: &str = "app_theme";
pub const SETTING_LAUNCH_ANIMATION: &str = "launch_animation";
pub const SETTING_CACHE_DIR: &str = "cache_dir";
pub const SETTING_MUSIC_FOLDER: &str = "music_folder";
pub const SETTING_DOWNLOAD_FOLDER: &str = "download_folder";
pub const SETTING_DEFAULT_START_TAB: &str = "default_start_tab";
pub const SETTING_SEARCH_PAGINATION_MODE: &str = "search_pagination_mode";

pub const DEFAULT_APP_THEME: &str = "obsidian_brass";
pub const DEFAULT_LAUNCH_ANIMATION: &str = "pulse";
pub const DEFAULT_START_TAB: &str = "library";
pub const DEFAULT_SEARCH_PAGINATION_MODE: &str = "explicit";

static ACTIVE_CACHE_DIR: std::sync::RwLock<Option<std::path::PathBuf>> =
    std::sync::RwLock::new(None);

#[derive(Debug, Clone)]
pub struct StartupConfig {
    pub onboarding_completed: bool,
    pub app_theme: String,
    pub launch_animation: String,
    pub default_start_tab: String,
    pub cache_dir: std::path::PathBuf,
    pub is_custom_cache_dir: bool,
}

impl StartupConfig {
    pub fn default_with_cache_dir(cache_dir: std::path::PathBuf) -> Self {
        Self {
            onboarding_completed: true,
            app_theme: DEFAULT_APP_THEME.to_string(),
            launch_animation: DEFAULT_LAUNCH_ANIMATION.to_string(),
            default_start_tab: DEFAULT_START_TAB.to_string(),
            cache_dir,
            is_custom_cache_dir: false,
        }
    }
}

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

#[derive(Clone)]
pub struct AppState {
    pub audio_tx: Arc<std::sync::Mutex<Sender<AudioCommand>>>,
    pub db_tx: std::sync::mpsc::Sender<DbRequest>,
    pub provider_manager: Arc<ProviderManager>,
    pub recommendation_compiler: Arc<providers::recommendations::RecommendationCompiler>,
    pub in_flight_recommendation_cancel: Arc<std::sync::Mutex<Option<tokio_util::sync::CancellationToken>>>,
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
    pub playback_event_rx: crossbeam_channel::Receiver<PlaybackUiEvent>,
    pub ui_wake_callback: Arc<std::sync::Mutex<Option<UiWakeCallback>>>,
    pub startup_config: StartupConfig,
}

impl AppState {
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
        if let Ok(tx) = self.audio_tx.lock() {
            let _ = tx.send(AudioCommand::Quit);
        }
        let _ = self.db_tx.send(DbRequest::Quit);
        
        if let Ok(mut lock) = self.audio_thread.lock() {
            if let Some(handle) = lock.take() {
                let _ = handle.join();
            }
        };
        
        if let Ok(mut lock) = self.db_thread.lock() {
            if let Some(handle) = lock.take() {
                let _ = handle.join();
            }
        };
        tracing::info!("Lyria shutdown complete");
    }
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

pub fn get_lyria_data_dir() -> Result<std::path::PathBuf, String> {
    let data_base = dirs::data_dir().ok_or_else(|| "Could not determine system data directory".to_string())?;
    let lyria_dir = data_base.join("Lyria");

    // Migration 1: com.ritwik.lyria -> Lyria
    let legacy_app_dir = data_base.join("com.ritwik.lyria");
    if legacy_app_dir.exists() && !lyria_dir.exists() && legacy_app_dir != lyria_dir {
        tracing::info!("Migrating legacy app data dir {:?} to {:?}", legacy_app_dir, lyria_dir);
        let _ = std::fs::rename(&legacy_app_dir, &lyria_dir);
    }

    if !lyria_dir.exists() {
        let _ = std::fs::create_dir_all(&lyria_dir);
    }

    // Migration 2: Lyria/providers -> Lyria/extensions
    let ext_dir = lyria_dir.join("extensions");
    let legacy_prov_dir = lyria_dir.join("providers");
    if legacy_prov_dir.exists() && !ext_dir.exists() {
        tracing::info!("Migrating legacy providers dir {:?} to {:?}", legacy_prov_dir, ext_dir);
        let _ = std::fs::rename(&legacy_prov_dir, &ext_dir);
    }

    Ok(lyria_dir)
}

pub fn get_extensions_dir() -> Result<std::path::PathBuf, String> {
    let lyria_dir = get_lyria_data_dir()?;
    let ext_dir = lyria_dir.join("extensions");
    if !ext_dir.exists() {
        let _ = std::fs::create_dir_all(&ext_dir);
    }
    Ok(ext_dir)
}

pub fn default_cache_dir() -> Result<std::path::PathBuf, String> {
    get_lyria_data_dir()
}

/// Validates that `path` is an absolute writable directory.
/// Performs blocking filesystem I/O (including creating missing parent directories
/// and writing a temporary probe file), so call it off the UI thread.
pub fn validate_writable_dir(path: &std::path::Path) -> Result<(), String> {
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
pub fn resolve_cache_dir(configured: Option<&str>) -> Result<(std::path::PathBuf, bool), String> {
    if let Some(raw) = configured.map(str::trim).filter(|s| !s.is_empty()) {
        let candidate = std::path::PathBuf::from(raw);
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

pub fn get_artwork_cache_dir(cache_dir: &std::path::Path) -> std::path::PathBuf {
    cache_dir.join("artwork")
}

pub fn set_active_cache_dir(cache_dir: std::path::PathBuf) {
    if let Ok(mut guard) = ACTIVE_CACHE_DIR.write() {
        *guard = Some(cache_dir);
    }
}

pub fn get_active_cache_dir() -> Result<std::path::PathBuf, String> {
    if let Ok(guard) = ACTIVE_CACHE_DIR.read() {
        if let Some(ref dir) = *guard {
            return Ok(dir.clone());
        }
    }
    default_cache_dir()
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

fn parse_json_provider(
    manifest_path: &std::path::Path,
    base_dir: &std::path::Path,
    default_status: &str,
) -> Option<ProviderInfo> {
    let content = std::fs::read_to_string(manifest_path).ok()?;
    let json: serde_json::Value = serde_json::from_str(&content).ok()?;

    let fallback_id = manifest_path.file_stem()?.to_string_lossy().into_owned();
    let id = json["id"].as_str().unwrap_or(&fallback_id).to_string();
    if id.is_empty() {
        return None;
    }
    let name = json["name"].as_str().unwrap_or(&id).to_string();
    let author = json["author"].as_str().unwrap_or("Unknown").to_string();
    let version = json["version"].as_str().unwrap_or("0.0.0").to_string();

    let main_file = json["main"].as_str().unwrap_or("");
    let target_file_path = if !main_file.is_empty() {
        base_dir.join(main_file)
    } else if base_dir.join("main.wasm").exists() {
        base_dir.join("main.wasm")
    } else if base_dir.join("plugin.wasm").exists() {
        base_dir.join("plugin.wasm")
    } else {
        manifest_path.with_extension("wasm")
    };

    let checksum = if target_file_path.exists() {
        if let Ok(bytes) = std::fs::read(&target_file_path) {
            use sha2::{Sha256, Digest};
            let mut hasher = Sha256::new();
            hasher.update(&bytes);
            Some(hasher.finalize().iter().map(|b| format!("{:02x}", b)).collect::<String>())
        } else {
            None
        }
    } else {
        None
    };

    let capabilities = json["capabilities"]
        .as_array()
        .map(|arr| arr.iter().filter_map(|v| v.as_str().map(|s| s.to_string())).collect::<Vec<String>>());

    let homepage = json["homepage"].as_str().map(|s| s.to_string());
    let settings_schema = json["settings_schema"].as_str().map(|s| s.to_string());
    let icon = json["icon"].as_str().map(|s| s.to_string());
    let description = json["description"].as_str().map(|s| s.to_string());

    Some(ProviderInfo {
        id,
        name,
        author,
        version,
        file_path: target_file_path.to_string_lossy().into_owned(),
        status: default_status.to_string(),
        error_message: None,
        checksum,
        capabilities,
        homepage,
        settings_schema,
        priority: 0,
        icon,
        settings: None,
        description,
    })
}

fn copy_dir_all(src: &std::path::Path, dst: &std::path::Path) -> Result<(), String> {
    if let Ok(canonical_src) = src.canonicalize() {
        if dst.exists() {
            if let Ok(canonical_dst) = dst.canonicalize() {
                if canonical_src == canonical_dst {
                    return Ok(());
                }
                if canonical_dst.starts_with(&canonical_src) {
                    return Err("Cannot copy a directory into its own subdirectory".to_string());
                }
            }
        }
    }

    if !dst.exists() {
        std::fs::create_dir_all(dst).map_err(|e| e.to_string())?;
    }

    const IGNORED: &[&str] = &["target", ".git", "node_modules", ".DS_Store", ".cargo"];

    for entry in std::fs::read_dir(src).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let file_name = entry.file_name();
        let name_str = file_name.to_string_lossy();
        if IGNORED.iter().any(|ig| ig.eq_ignore_ascii_case(&name_str)) {
            continue;
        }

        let ty = entry.file_type().map_err(|e| e.to_string())?;
        let dest_path = dst.join(&file_name);
        if ty.is_dir() {
            copy_dir_all(&entry.path(), &dest_path)?;
        } else {
            std::fs::copy(entry.path(), dest_path).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

fn extract_zip_extension(
    zip_path: &std::path::Path,
    extensions_dir: &std::path::Path,
) -> Result<std::path::PathBuf, String> {
    let file = std::fs::File::open(zip_path).map_err(|e| format!("Failed to open zip file: {}", e))?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| format!("Invalid zip archive: {}", e))?;

    let default_folder_name = zip_path
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();

    let mut has_json_manifest = false;
    let mut has_wasm = false;
    let mut entries_info: Vec<(std::path::PathBuf, bool)> = Vec::new();
    let mut top_levels = std::collections::HashSet::new();

    for i in 0..archive.len() {
        if let Ok(file) = archive.by_index(i) {
            if let Some(enclosed) = file.enclosed_name() {
                let path_buf = enclosed.to_path_buf();
                if path_buf.as_os_str().is_empty() {
                    continue;
                }
                if let Some(first_comp) = path_buf.components().next() {
                    let first_str = first_comp.as_os_str().to_string_lossy();
                    if first_str == "__MACOSX" {
                        continue;
                    }
                    top_levels.insert(first_str.into_owned());
                }
                if !file.is_dir() {
                    let s = path_buf.to_string_lossy().to_lowercase();
                    if s.ends_with(".json") {
                        has_json_manifest = true;
                    } else if s.ends_with(".wasm") {
                        has_wasm = true;
                    }
                }
                entries_info.push((path_buf, file.is_dir()));
            }
        }
    }

    if !has_json_manifest {
        if has_wasm {
            return Err(
                "Archive is missing a manifest (.json). A companion manifest.json is required alongside the .wasm binary."
                    .to_string(),
            );
        }
        return Err(
            "Archive is not a valid extension: missing manifest.json or .wasm binary.".to_string(),
        );
    }

    let single_top_level = if top_levels.len() == 1 {
        top_levels.iter().next().cloned()
    } else {
        None
    };

    let single_top_is_dir = single_top_level.as_ref().is_some_and(|top| {
        entries_info.iter().any(|(p, is_dir)| {
            let mut comps = p.components();
            let matches_top = comps
                .next()
                .is_some_and(|c| c.as_os_str().to_string_lossy() == top.as_str());
            matches_top && (*is_dir || comps.next().is_some())
        })
    });

    // Determine whether we should unwrap an extra wrapper directory (e.g. outer/inner/manifest.json)
    let unwrap_prefix: Option<std::path::PathBuf> = if let Some(ref top) = single_top_level {
        if single_top_is_dir {
            let has_direct_ext_file = entries_info.iter().any(|(p, is_dir)| {
                if *is_dir {
                    return false;
                }
                let comps: Vec<_> = p.components().collect();
                if comps.len() == 2 && comps[0].as_os_str().to_string_lossy() == top.as_str() {
                    let name = comps[1].as_os_str().to_string_lossy().to_lowercase();
                    return name.ends_with(".json") || name.ends_with(".wasm");
                }
                false
            });

            if !has_direct_ext_file {
                let mut second_levels = std::collections::HashSet::new();
                for (p, is_dir) in &entries_info {
                    let comps: Vec<_> = p.components().collect();
                    if comps.len() >= 2
                        && comps[0].as_os_str().to_string_lossy() == top.as_str()
                        && (comps.len() > 2 || *is_dir)
                    {
                        second_levels.insert(comps[1].as_os_str().to_string_lossy().into_owned());
                    }
                }
                if second_levels.len() == 1 {
                    Some(std::path::PathBuf::from(top))
                } else {
                    None
                }
            } else {
                None
            }
        } else {
            None
        }
    } else {
        None
    };

    let (target_base_dir, returned_dir) = if let Some(ref top) = single_top_level {
        if single_top_is_dir {
            if let Some(ref strip) = unwrap_prefix {
                let inner = entries_info
                    .iter()
                    .find_map(|(p, is_dir)| {
                        let rel = p.strip_prefix(strip).ok()?;
                        let mut comps = rel.components();
                        let first = comps.next()?;
                        if *is_dir || comps.next().is_some() {
                            Some(first.as_os_str().to_string_lossy().into_owned())
                        } else {
                            None
                        }
                    })
                    .unwrap_or_else(|| default_folder_name.clone());
                (extensions_dir.to_path_buf(), extensions_dir.join(inner))
            } else {
                (extensions_dir.to_path_buf(), extensions_dir.join(top))
            }
        } else {
            let folder = extensions_dir.join(&default_folder_name);
            std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
            (folder.clone(), folder)
        }
    } else {
        let folder = extensions_dir.join(&default_folder_name);
        std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
        (folder.clone(), folder)
    };

    for i in 0..archive.len() {
        let mut file =
            archive.by_index(i).map_err(|e| format!("Error reading zip entry #{}: {}", i, e))?;
        let enclosed_name = match file.enclosed_name() {
            Some(path) => path.to_owned(),
            None => continue,
        };
        if enclosed_name
            .components()
            .next()
            .is_some_and(|c| c.as_os_str().to_string_lossy() == "__MACOSX")
        {
            continue;
        }

        let relative_path = if let Some(ref strip) = unwrap_prefix {
            match enclosed_name.strip_prefix(strip) {
                Ok(rel) if !rel.as_os_str().is_empty() => rel.to_path_buf(),
                _ => continue,
            }
        } else {
            enclosed_name
        };

        let outpath = target_base_dir.join(relative_path);

        if file.is_dir() {
            std::fs::create_dir_all(&outpath).map_err(|e| e.to_string())?;
        } else {
            if let Some(p) = outpath.parent() {
                if !p.exists() {
                    std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
                }
            }
            let mut outfile = std::fs::File::create(&outpath).map_err(|e| e.to_string())?;
            std::io::copy(&mut file, &mut outfile).map_err(|e| e.to_string())?;
        }
    }

    Ok(returned_dir)
}

fn find_imported_provider<'a>(
    providers: &'a [ProviderInfo],
    target_prefix: &std::path::Path,
) -> Option<&'a ProviderInfo> {
    if target_prefix.is_file() {
        providers
            .iter()
            .find(|p| std::path::Path::new(&p.file_path) == target_prefix)
    } else {
        providers
            .iter()
            .find(|p| std::path::Path::new(&p.file_path).starts_with(target_prefix))
    }
}

pub async fn sync_providers(state: &AppState) -> Result<(), String> {
    let mut providers = Vec::new();
    let extensions_dir = get_extensions_dir()?;
    let default_status = if state.startup_config.onboarding_completed {
        "enabled"
    } else {
        "disabled"
    };

    if let Ok(entries) = std::fs::read_dir(&extensions_dir) {
        for entry in entries.filter_map(|e| e.ok()) {
            let path = entry.path();
            if path.is_file() {
                let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
                if ext == "json" {
                    if let Some(p) = parse_json_provider(&path, &extensions_dir, default_status) {
                        providers.push(p);
                    }
                }
            } else if path.is_dir() {
                // Strictly 1-depth sub-directory inspection
                let mut found_provider = false;
                for candidate in ["manifest.json", "extension.json"] {
                    let manifest_file = path.join(candidate);
                    if manifest_file.exists() {
                        if let Some(p) = parse_json_provider(&manifest_file, &path, default_status) {
                            providers.push(p);
                            found_provider = true;
                            break;
                        }
                    }
                }

                if !found_provider {
                    // Look for any .json directly in the subfolder
                    if let Ok(sub_entries) = std::fs::read_dir(&path) {
                        for sub_entry in sub_entries.filter_map(|e| e.ok()) {
                            let sub_path = sub_entry.path();
                            if sub_path.is_file() && sub_path.extension().and_then(|e| e.to_str()) == Some("json") {
                                if let Some(p) = parse_json_provider(&sub_path, &path, default_status) {
                                    providers.push(p);
                                    break;
                                }
                            }
                        }
                    }
                }


            }
        }
    }

    let (tx, rx) = tokio::sync::oneshot::channel();
    state.db_tx.send(crate::db::DbRequest::SyncProviders { providers, resp: tx }).map_err(|e| e.to_string())?;
    rx.await.map_err(|e| e.to_string())??;

    Ok(())
}

/// Sanitizes an extension ID for use as a directory name inside `extensions/`.
pub(crate) fn sanitize_extension_dir_name(raw_id: &str) -> String {
    let trimmed = raw_id.trim();
    let without_wasm = trimmed.strip_suffix(".wasm").unwrap_or(trimmed);
    let sanitized: String = without_wasm
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.' {
                c
            } else {
                '-'
            }
        })
        .collect();
    let cleaned = sanitized.trim_matches(|c| c == '.' || c == '-');
    if cleaned.is_empty() {
        "extension".to_string()
    } else {
        cleaned.to_string()
    }
}

fn find_manifest_in_dir(dir: &std::path::Path) -> Option<std::path::PathBuf> {
    for candidate in ["manifest.json", "extension.json"] {
        let p = dir.join(candidate);
        if p.is_file() {
            return Some(p);
        }
    }
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.filter_map(|e| e.ok()) {
            let p = entry.path();
            if p.is_file()
                && p.extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case("json"))
            {
                return Some(p);
            }
        }
    }
    None
}

fn read_manifest_id_and_main(
    manifest_path: &std::path::Path,
) -> Option<(String, Option<String>)> {
    let content = std::fs::read_to_string(manifest_path).ok()?;
    let json: serde_json::Value = serde_json::from_str(&content).ok()?;
    let fallback_id = manifest_path.file_stem()?.to_string_lossy().into_owned();
    let id = json["id"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(&fallback_id)
        .to_string();
    let main_file = json["main"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    Some((id, main_file))
}

fn write_extension_checksum_sidecar(dir: &std::path::Path) {
    let Some(manifest_path) = find_manifest_in_dir(dir) else {
        return;
    };
    let main_file = read_manifest_id_and_main(&manifest_path)
        .and_then(|(_, main)| main)
        .unwrap_or_default();
    let target_wasm = if !main_file.is_empty() {
        dir.join(&main_file)
    } else if dir.join("main.wasm").exists() {
        dir.join("main.wasm")
    } else if dir.join("plugin.wasm").exists() {
        dir.join("plugin.wasm")
    } else {
        return;
    };
    if let Ok(bytes) = std::fs::read(&target_wasm) {
        use sha2::{Digest, Sha256};
        let mut hasher = Sha256::new();
        hasher.update(&bytes);
        let hex: String = hasher
            .finalize()
            .iter()
            .map(|b| format!("{:02x}", b))
            .collect();
        let file_name = target_wasm
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "plugin.wasm".to_string());
        let _ = std::fs::write(dir.join("checksum.sha256"), format!("{hex}  {file_name}\n"));
    }
}

fn normalize_imported_extension_dir(
    extensions_dir: &std::path::Path,
    staged_dir: &std::path::Path,
) -> Result<std::path::PathBuf, String> {
    let manifest_path = find_manifest_in_dir(staged_dir)
        .ok_or_else(|| "Imported extension is missing a manifest (.json) file.".to_string())?;
    let (raw_id, _) = read_manifest_id_and_main(&manifest_path)
        .ok_or_else(|| "Failed to parse extension manifest JSON.".to_string())?;
    let target_dir = extensions_dir.join(sanitize_extension_dir_name(&raw_id));

    if staged_dir != target_dir {
        if target_dir.exists() {
            std::fs::remove_dir_all(&target_dir)
                .map_err(|e| format!("Failed to replace existing extension folder: {}", e))?;
        }
        if std::fs::rename(staged_dir, &target_dir).is_err() {
            copy_dir_all(staged_dir, &target_dir)?;
            let _ = std::fs::remove_dir_all(staged_dir);
        }
    }

    write_extension_checksum_sidecar(&target_dir);
    Ok(target_dir)
}

pub async fn import_extension(state: &AppState, path: String) -> Result<ProviderInfo, String> {
    let source_path = std::path::PathBuf::from(&path);
    if !source_path.exists() {
        return Err(format!("Source path does not exist: {}", path));
    }

    let extensions_dir = get_extensions_dir()?;

    let target_prefix = tokio::task::spawn_blocking(move || -> Result<std::path::PathBuf, String> {
        if source_path.is_dir() {
            let manifest_path = find_manifest_in_dir(&source_path).ok_or_else(|| {
                "Selected folder is missing a manifest (.json) file at the folder root.".to_string()
            })?;
            let (raw_id, _) = read_manifest_id_and_main(&manifest_path)
                .ok_or_else(|| "Failed to parse extension manifest JSON.".to_string())?;
            let target_dir = extensions_dir.join(sanitize_extension_dir_name(&raw_id));
            if source_path != target_dir {
                if target_dir.exists() {
                    std::fs::remove_dir_all(&target_dir)
                        .map_err(|e| format!("Failed to replace existing extension folder: {}", e))?;
                }
                copy_dir_all(&source_path, &target_dir)?;
            }
            write_extension_checksum_sidecar(&target_dir);
            Ok(target_dir)
        } else {
            let ext = source_path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
            if ext == "zip" {
                let extracted_dir = extract_zip_extension(&source_path, &extensions_dir)?;
                normalize_imported_extension_dir(&extensions_dir, &extracted_dir)
            } else if ext == "wasm" {
                let matching_json = source_path.with_extension("json");
                if !matching_json.exists() {
                    return Err(
                        "Standalone .wasm files require a matching .json manifest in the same folder."
                            .to_string(),
                    );
                }

                let (raw_id, _) = read_manifest_id_and_main(&matching_json)
                    .ok_or_else(|| "Failed to parse companion .json manifest.".to_string())?;
                let target_dir = extensions_dir.join(sanitize_extension_dir_name(&raw_id));
                if target_dir.exists() {
                    std::fs::remove_dir_all(&target_dir)
                        .map_err(|e| format!("Failed to replace existing extension folder: {}", e))?;
                }
                std::fs::create_dir_all(&target_dir)
                    .map_err(|e| format!("Failed to create extension directory: {}", e))?;

                let file_name = source_path.file_name()
                    .ok_or_else(|| "Invalid file name".to_string())?;
                let target_wasm = target_dir.join(file_name);
                std::fs::copy(&source_path, &target_wasm)
                    .map_err(|e| format!("Failed to copy file: {}", e))?;

                let target_json = target_dir.join("manifest.json");
                std::fs::copy(&matching_json, &target_json)
                    .map_err(|e| format!("Failed to copy manifest: {}", e))?;

                write_extension_checksum_sidecar(&target_dir);
                Ok(target_dir)
            } else {
                Err("Unsupported format. Please select a .zip, .wasm, or extension directory.".to_string())
            }
        }
    }).await.map_err(|e| e.to_string())??;

    // Synchronize extension registry
    sync_providers(state).await?;

    let (tx, rx) = tokio::sync::oneshot::channel();
    state.db_tx.send(crate::db::DbRequest::GetProviders { resp: tx })
        .map_err(|e| e.to_string())?;
    let all = rx.await.map_err(|e| e.to_string())??;

    if let Some(matched) = find_imported_provider(&all, &target_prefix) {
        return Ok(matched.clone());
    }

    Err("Extension package copied, but no valid manifest (manifest.json) or metadata found.".to_string())
}

pub fn open_extensions_folder() -> Result<(), String> {
    let extensions_dir = get_extensions_dir()?;
    let path_str = extensions_dir.to_string_lossy().to_string();

    #[cfg(target_os = "linux")]
    let _ = std::process::Command::new("xdg-open").arg(&path_str).spawn();
    #[cfg(target_os = "windows")]
    let _ = std::process::Command::new("explorer").arg(&path_str).spawn();
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg(&path_str).spawn();

    Ok(())
}

pub async fn get_providers(state: &AppState) -> Result<Vec<ProviderInfo>, String> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    state.db_tx.send(crate::db::DbRequest::GetProviders { resp: tx }).map_err(|e| e.to_string())?;
    let providers = rx.await.map_err(|e| e.to_string())??;
    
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

pub fn fuzzy_match_tracks(local_track: LocalTrack, remote_tracks: Vec<providers::TrackResult>) -> Vec<providers::TrackResult> {
    let mut matches = Vec::new();
    let local_title = local_track.title.to_lowercase();
    let local_artist = local_track.artist.unwrap_or_default().to_lowercase();

    for remote in remote_tracks {
        let remote_title = remote.title.to_lowercase();
        let remote_artist = remote.artist.to_lowercase();
        
        let title_sim = strsim::jaro_winkler(&local_title, &remote_title);
        let artist_sim = strsim::jaro_winkler(&local_artist, &remote_artist);
        
        if title_sim > 0.85 && artist_sim > 0.85 {
            matches.push(remote);
        }
    }
    matches
}

pub async fn scan_local_directory(state: &AppState, path: String) -> Result<usize, String> {
    let path_clone = path.clone();
    
    let tracks = tokio::task::spawn_blocking(move || {
        let mut found_tracks = Vec::new();
        let cleaner = regex::Regex::new(r"(?i)\s*(?:\[[^\]]*\]|\([^\)]*\))").unwrap();
        
        for entry in WalkDir::new(path_clone).into_iter().filter_map(|e| e.ok()) {
            let entry_path = entry.path();
            if entry_path.is_file() {
                if let Some(ext) = entry_path.extension().and_then(|s| s.to_str()) {
                    let ext = ext.to_lowercase();
                    if is_supported_audio_extension(&ext) {
                        let mut title = entry_path.file_name().unwrap_or_default().to_string_lossy().to_string();
                        let mut artist = None;
                        let mut album = None;
                        let mut genre = None;
                        let mut track_number = None;
                        if let Ok(file) = std::fs::File::open(entry_path) {
                            let mss = MediaSourceStream::new(Box::new(file), Default::default());
                            let mut hint = Hint::new();
                            hint.with_extension(&ext);

                            if let Ok(mut probed) = symphonia::default::get_probe().format(
                                &hint,
                                mss,
                                &FormatOptions::default(),
                                &MetadataOptions::default(),
                            ) {
                                // Try format metadata first, then global metadata
                                let mut meta_opt = probed.format.metadata().current().cloned();
                                if meta_opt.is_none() {
                                    meta_opt = probed.metadata.get().as_ref().and_then(|m| m.current()).cloned();
                                }
                                
                                if let Some(metadata) = meta_opt {
                                    for tag in metadata.tags() {
                                        match tag.std_key {
                                            Some(StandardTagKey::TrackTitle) => {
                                                let t = cleaner.replace_all(&tag.value.to_string(), "").trim().to_string();
                                                title = if t.is_empty() { tag.value.to_string() } else { t };
                                            },
                                            Some(StandardTagKey::Artist) => artist = Some(tag.value.to_string()),
                                            Some(StandardTagKey::Album) => {
                                                let a = cleaner.replace_all(&tag.value.to_string(), "").trim().to_string();
                                                album = Some(if a.is_empty() { tag.value.to_string() } else { a });
                                            },
                                            Some(StandardTagKey::Genre) => genre = Some(tag.value.to_string()),
                                            Some(StandardTagKey::TrackNumber) => {
                                                let val = tag.value.to_string();
                                                if let Ok(num) = val.parse::<i64>() {
                                                    track_number = Some(num);
                                                } else if let Some(num_str) = val.split('/').next() {
                                                    if let Ok(num) = num_str.parse::<i64>() {
                                                        track_number = Some(num);
                                                    }
                                                }
                                            },
                                            _ => {}
                                        }
                                    }
                                }
                            }
                        }
                        
                        found_tracks.push(TrackData {
                            title, artist, album, genre, track_number, file_path: entry_path.to_string_lossy().to_string()
                        });
                    }
                }
            }
        }
        found_tracks
    }).await.map_err(|e| e.to_string())?;

    let (tx, rx) = oneshot::channel();
    state.db_tx.send(DbRequest::InsertTracks { tracks, resp: tx }).map_err(|e| e.to_string())?;
    rx.await.map_err(|e| e.to_string())?
}

pub async fn get_local_tracks(state: &AppState, limit: u32, offset: u32) -> Result<Vec<LocalTrack>, String> {
    let (tx, rx) = oneshot::channel();
    state.db_tx.send(DbRequest::GetLocalTracks { limit, offset, resp: tx }).map_err(|e| e.to_string())?;
    rx.await.map_err(|e| e.to_string())?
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
    let (tx, rx) = oneshot::channel();
    state.db_tx.send(DbRequest::GetAllSettings { resp: tx }).map_err(|e| e.to_string())?;
    rx.await.map_err(|e| e.to_string())?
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
    if let Ok(tx) = state.audio_tx.lock() {
        let _ = tx.send(AudioCommand::SyncState);
    }
    Ok(())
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

pub fn init_app_state(tokio_handle: tokio::runtime::Handle) -> Result<AppState, String> {
    logger::init_logger();
    tracing::info!("Lyria starting up");
    
    // Setup shared reqwest client with strict redirect/SSRF policy and timeouts
    let redirect_policy = reqwest::redirect::Policy::custom(|attempt| {
        if attempt.previous().len() >= 10 {
            return attempt.stop();
        }
        if crate::providers::check_url_allowed(attempt.url().as_str()).is_err() {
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
        .map_err(|e| format!("Failed to build reqwest client: {}", e))?;

    let app_data_dir = get_lyria_data_dir()?;
    let db_dir = app_data_dir.join("database");
    let extensions_dir = app_data_dir.join("extensions");
    
    std::fs::create_dir_all(&db_dir).map_err(|e| format!("Failed to create database directory: {}", e))?;
    std::fs::create_dir_all(&extensions_dir).map_err(|e| format!("Failed to create extensions directory: {}", e))?;
    
    let db_path = db_dir.join("echo_library.db");
    let conn = db::schema::init_db(&db_path).map_err(|e| format!("Failed to initialize SQLite: {}", e))?;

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

    let default_start_tab = db::queries::get_setting(&conn, SETTING_DEFAULT_START_TAB)
        .ok()
        .flatten()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| DEFAULT_START_TAB.to_string());

    let configured_cache_dir = db::queries::get_setting(&conn, SETTING_CACHE_DIR)
        .ok()
        .flatten();
    let (cache_dir, is_custom_cache_dir) = resolve_cache_dir(configured_cache_dir.as_deref())?;
    let artwork_dir = get_artwork_cache_dir(&cache_dir);
    std::fs::create_dir_all(&artwork_dir)
        .map_err(|e| format!("Failed to create artwork directory: {}", e))?;
    set_active_cache_dir(cache_dir.clone());

    let startup_config = StartupConfig {
        onboarding_completed,
        app_theme,
        launch_animation,
        default_start_tab,
        cache_dir,
        is_custom_cache_dir,
    };

    // Recover queue state on startup
    let recovered_queue = queue::recovery::recover_on_startup(&conn)
        .unwrap_or_else(|e| {
            tracing::warn!("Queue recovery failed: {}, starting fresh", e);
            telemetry::record_error("queue_recovery", &e);
            QueueState::new()
        });

    tracing::info!("Queue initialized with {} tracks", recovered_queue.tracks.len());

    // Initialize Feature Flags from persistent SQLite table
    feature_flags::FEATURE_FLAGS.init_from_db(&conn);

    // Read configurable sandbox helper idle hibernation TTL before moving `conn` into DB actor
    let sandbox_idle_timeout = sandbox::client::parse_idle_timeout_setting(
        db::queries::get_setting(&conn, sandbox::client::SANDBOX_IDLE_TIMEOUT_SETTING_KEY)
            .ok()
            .flatten()
            .as_deref(),
    );

    let (db_tx, db_rx) = mpsc::channel();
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
        source_dirs.push(std::path::PathBuf::from("../extensions"));
        source_dirs.push(std::path::PathBuf::from("extensions"));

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
                                } else if let (Ok(meta_src), Ok(meta_dest)) = (p.metadata(), dest.metadata()) {
                                    meta_src.len() != meta_dest.len() || meta_src.modified().unwrap_or(std::time::SystemTime::UNIX_EPOCH) > meta_dest.modified().unwrap_or(std::time::SystemTime::UNIX_EPOCH)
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

    let (audio_tx, audio_rx) = mpsc::channel();
    let shared_audio = Arc::new(audio::SharedAudioState::new());
    let playback_generation = Arc::new(std::sync::atomic::AtomicU64::new(0));
    let pending_stop_acks = Arc::new(std::sync::atomic::AtomicU64::new(0));
    let resolving_track_id = Arc::new(std::sync::Mutex::new(None));
    let (playback_event_tx, playback_event_rx) = crossbeam_channel::unbounded();
    let ui_wake_callback: Arc<std::sync::Mutex<Option<UiWakeCallback>>> =
        Arc::new(std::sync::Mutex::new(None));
    let sandbox_client = Arc::new(sandbox::SandboxClient::with_idle_timeout(sandbox_idle_timeout));
    let provider_manager = Arc::new(ProviderManager::new((*sandbox_client).clone(), reqwest_client.clone(), db_tx.clone()));
    let lyrics_manager = Arc::new(lyrics::LyricsManager::new(provider_manager.clone(), db_tx.clone()));
    let recommendation_compiler = Arc::new(providers::recommendations::RecommendationCompiler::new(
        provider_manager.clone(),
        db_path.clone(),
    ));
    let in_flight_recommendation_cancel = Arc::new(std::sync::Mutex::new(None));
    let (audio_event_tx, audio_event_rx) = crossbeam_channel::unbounded();
    let audio_thread_handle = audio::start_audio_thread(
        audio_rx,
        shared_audio.clone(),
        Some(audio_event_tx),
        reqwest_client.clone(),
        tokio_handle.clone(),
        db_tx.clone(),
        playback_generation.clone(),
        pending_stop_acks.clone(),
    );
    {
        let playback_tx = playback_event_tx.clone();
        let wake_cb = ui_wake_callback.clone();
        std::thread::Builder::new()
            .name("audio-event-bridge".to_string())
            .spawn(move || {
                while let Ok(event) = audio_event_rx.recv() {
                    match event {
                        audio::AudioEvent::Error(err) => {
                            crate::telemetry::record_error("audio", &err);
                            let _ = playback_tx.send(PlaybackUiEvent::Error {
                                title: "Playback Failed".to_string(),
                                message: err,
                            });
                            if let Ok(guard) = wake_cb.lock() {
                                if let Some(ref cb) = *guard {
                                    cb();
                                }
                            }
                        }
                        audio::AudioEvent::DeviceDisconnected => {
                            crate::telemetry::record_error("audio", "Audio output device disconnected");
                        }
                        audio::AudioEvent::TrackAdvanced | audio::AudioEvent::TrackEnded => {}
                    }
                }
            })
            .ok();
    }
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
        audio_tx: Arc::new(std::sync::Mutex::new(audio_tx)),
        db_tx,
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
        playback_event_rx,
        ui_wake_callback,
        startup_config,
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

    Ok(app_state)
}

/// Check if a lowercase file extension is supported by the local library scanner.
#[inline]
pub fn is_supported_audio_extension(ext: &str) -> bool {
    matches!(ext, "mp3" | "flac" | "wav" | "m4a" | "ogg" | "opus")
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let (audio_tx, _audio_rx) = mpsc::channel();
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
        let (playback_event_tx, playback_event_rx) = crossbeam_channel::unbounded();

        let state = AppState {
            tokio_handle: tokio::runtime::Handle::current(),
            audio_tx: Arc::new(std::sync::Mutex::new(audio_tx)),
            db_tx: db_tx.clone(),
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
            playback_event_rx,
            ui_wake_callback: Arc::new(std::sync::Mutex::new(None)),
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

