use std::collections::HashMap;
use std::time::Instant;
use tokio::sync::oneshot;

use lyria_core::providers::TrackResult;
use lyria_core::{AppState, ProviderInfo};
use crate::ui::explore::RemoteImageCache;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ExtensionTab {
    #[default]
    Details,
    Configure,
    TestSandbox,
}

impl ExtensionTab {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Details => "Details",
            Self::Configure => "Configure",
            Self::TestSandbox => "Test Sandbox",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IntegrityStatus {
    Idle,
    Verifying(Instant),
    Verified(Instant),
}

pub struct ExtensionsViewState {
    pub providers: Vec<ProviderInfo>,
    pub active_provider_path: Option<String>,
    pub active_tab: ExtensionTab,
    pub draft_settings: HashMap<String, serde_json::Value>,

    // Search / Sandbox
    pub search_query: String,
    pub search_results: Vec<TrackResult>,
    pub search_error: Option<String>,
    pub cover_cache: RemoteImageCache,

    // Status flags
    pub is_scanning: bool,
    pub is_importing: bool,
    pub is_searching: bool,
    pub is_saving_settings: bool,
    pub is_deleting: bool,
    pub currently_playing_track_id: Option<String>,
    pub import_error: Option<String>,
    pub show_import_dropdown: bool,
    pub show_delete_modal: bool,
    pub integrity_status: IntegrityStatus,
    pub is_dragging_over: bool,

    // Async task receivers
    pub pending_providers_rx: Option<oneshot::Receiver<Result<Vec<ProviderInfo>, String>>>,
    pub pending_sync_rx: Option<oneshot::Receiver<Result<(), String>>>,
    pub pending_pick_rx: Option<oneshot::Receiver<Option<String>>>,
    pub pending_import_rxs: Vec<oneshot::Receiver<Result<ProviderInfo, String>>>,
    pub pending_delete_rx: Option<oneshot::Receiver<Result<(), String>>>,
    pub pending_save_rx: Option<oneshot::Receiver<Result<(), String>>>,
    pub pending_search_rx: Option<oneshot::Receiver<Result<Vec<TrackResult>, String>>>,

    // Feedback toast
    pub toast: Option<(String, Instant, bool)>,
}

impl ExtensionsViewState {
    pub fn new(state: &AppState) -> Self {
        let mut this = Self {
            providers: Vec::new(),
            active_provider_path: None,
            active_tab: ExtensionTab::Details,
            draft_settings: HashMap::new(),
            search_query: String::new(),
            search_results: Vec::new(),
            search_error: None,
            cover_cache: RemoteImageCache::default(),
            is_scanning: false,
            is_importing: false,
            is_searching: false,
            is_saving_settings: false,
            is_deleting: false,
            currently_playing_track_id: None,
            import_error: None,
            show_import_dropdown: false,
            show_delete_modal: false,
            integrity_status: IntegrityStatus::Idle,
            is_dragging_over: false,
            pending_providers_rx: None,
            pending_sync_rx: None,
            pending_pick_rx: None,
            pending_import_rxs: Vec::new(),
            pending_delete_rx: None,
            pending_save_rx: None,
            pending_search_rx: None,
            toast: None,
        };

        this.load_providers(state);
        this
    }

    pub fn show_toast(&mut self, message: impl Into<String>, is_error: bool) {
        self.toast = Some((message.into(), Instant::now(), is_error));
    }

    pub fn active_provider(&self) -> Option<&ProviderInfo> {
        let path = self.active_provider_path.as_ref()?;
        self.providers.iter().find(|p| &p.file_path == path)
    }

    pub fn set_active_provider(&mut self, path: String) {
        self.active_provider_path = Some(path);
        self.search_results.clear();
        self.search_error = None;
        self.search_query.clear();
        self.sync_draft_settings();
    }

    pub fn sync_draft_settings(&mut self) {
        self.draft_settings.clear();
        if let Some(active) = self.active_provider() {
            if let Some(ref settings_json) = active.settings {
                if let Ok(val) = serde_json::from_str::<serde_json::Value>(settings_json) {
                    if let Some(obj) = val.as_object() {
                        for (k, v) in obj {
                            self.draft_settings.insert(k.clone(), v.clone());
                        }
                    }
                }
            }
        }
    }

    pub fn load_providers(&mut self, state: &AppState) {
        self.is_scanning = true;
        let (tx, rx) = oneshot::channel();
        let state_clone = state.clone();
        tokio::spawn(async move {
            let res = lyria_core::get_providers(&state_clone).await;
            let _ = tx.send(res);
        });
        self.pending_providers_rx = Some(rx);
    }

    pub fn sync_providers(&mut self, state: &AppState) {
        self.is_scanning = true;
        let (tx, rx) = oneshot::channel();
        let state_clone = state.clone();
        tokio::spawn(async move {
            let res = lyria_core::sync_providers(&state_clone).await;
            let _ = tx.send(res);
        });
        self.pending_sync_rx = Some(rx);
    }

    pub fn has_in_flight(&self) -> bool {
        self.pending_providers_rx.is_some()
            || self.pending_sync_rx.is_some()
            || self.pending_pick_rx.is_some()
            || !self.pending_import_rxs.is_empty()
            || self.pending_delete_rx.is_some()
            || self.pending_save_rx.is_some()
            || self.pending_search_rx.is_some()
    }

    pub fn import_path(&mut self, state: &AppState, path: String) {
        self.is_importing = true;
        self.import_error = None;
        let (tx, rx) = oneshot::channel();
        let state_clone = state.clone();
        tokio::spawn(async move {
            let res = lyria_core::import_extension(&state_clone, path).await;
            let _ = tx.send(res);
        });
        self.pending_import_rxs.push(rx);
    }

    pub fn pick_and_import_archive(&mut self) {
        let (tx, rx) = oneshot::channel();
        tokio::spawn(async move {
            let path = rfd::AsyncFileDialog::new()
                .add_filter("Extensions", &["zip", "wasm"])
                .set_title("Import Extension Archive (.zip, .wasm)")
                .pick_file()
                .await
                .map(|file| file.path().to_string_lossy().to_string());
            let _ = tx.send(path);
        });
        self.pending_pick_rx = Some(rx);
    }

    pub fn pick_and_import_folder(&mut self) {
        let (tx, rx) = oneshot::channel();
        tokio::spawn(async move {
            let path = rfd::AsyncFileDialog::new()
                .set_title("Import Extension Folder")
                .pick_folder()
                .await
                .map(|folder| folder.path().to_string_lossy().to_string());
            let _ = tx.send(path);
        });
        self.pending_pick_rx = Some(rx);
    }

    pub fn toggle_provider(&mut self, state: &AppState, provider_id: String, enabled: bool) {
        // Optimistic update
        for p in &mut self.providers {
            if p.id == provider_id {
                p.status = if enabled { "enabled".to_string() } else { "disabled".to_string() };
            }
        }

        let state_clone = state.clone();
        tokio::spawn(async move {
            let _ = lyria_core::toggle_provider(provider_id, enabled, &state_clone).await;
        });
    }

    pub fn delete_provider(&mut self, state: &AppState) {
        let active = match self.active_provider() {
            Some(a) => a.clone(),
            None => return,
        };

        self.is_deleting = true;
        let provider_id = active.id.clone();
        let (tx, rx) = oneshot::channel();
        let state_clone = state.clone();
        tokio::spawn(async move {
            let res = lyria_core::delete_provider(&state_clone, provider_id).await;
            let _ = tx.send(res);
        });
        self.pending_delete_rx = Some(rx);
    }

    pub fn save_settings(&mut self, state: &AppState) {
        let active = match self.active_provider() {
            Some(a) => a.clone(),
            None => return,
        };

        self.is_saving_settings = true;
        let provider_id = active.id.clone();
        let settings_json = serde_json::to_string(&self.draft_settings).unwrap_or_else(|_| "{}".to_string());

        let (tx, rx) = oneshot::channel();
        let state_clone = state.clone();
        tokio::spawn(async move {
            let res = lyria_core::save_provider_settings(provider_id, settings_json, &state_clone).await;
            let _ = tx.send(res);
        });
        self.pending_save_rx = Some(rx);
    }

    pub fn test_search(&mut self, state: &AppState) {
        let query = self.search_query.trim().to_string();
        if query.is_empty() {
            return;
        }

        let active = match self.active_provider() {
            Some(a) => a.clone(),
            None => return,
        };

        self.is_searching = true;
        self.search_error = None;
        self.search_results.clear();

        let (tx, rx) = oneshot::channel();
        let state_clone = state.clone();
        tokio::spawn(async move {
            let res = lyria_core::search_provider(&state_clone, active.id, query).await;
            let _ = tx.send(res);
        });
        self.pending_search_rx = Some(rx);
    }

    pub fn poll_pending_tasks(&mut self, state: &AppState) {
        // 1. Providers load
        if let Some(mut rx) = self.pending_providers_rx.take() {
            match rx.try_recv() {
                Ok(Ok(providers)) => {
                    self.providers = providers;
                    self.is_scanning = false;
                    // Auto-select first enabled provider if none active
                    if self.active_provider_path.is_none() && !self.providers.is_empty() {
                        if let Some(first_enabled) = self.providers.iter().find(|p| p.status == "enabled") {
                            self.set_active_provider(first_enabled.file_path.clone());
                        } else if let Some(first) = self.providers.first() {
                            self.set_active_provider(first.file_path.clone());
                        }
                    }
                }
                Ok(Err(e)) => {
                    self.is_scanning = false;
                    self.show_toast(format!("Failed to load providers: {e}"), true);
                }
                Err(oneshot::error::TryRecvError::Empty) => {
                    self.pending_providers_rx = Some(rx);
                }
                Err(oneshot::error::TryRecvError::Closed) => {
                    self.is_scanning = false;
                }
            }
        }

        // 2. Sync providers
        if let Some(mut rx) = self.pending_sync_rx.take() {
            match rx.try_recv() {
                Ok(Ok(())) => {
                    self.is_scanning = false;
                    self.show_toast("Extensions synchronized", false);
                    self.load_providers(state);
                }
                Ok(Err(e)) => {
                    self.is_scanning = false;
                    self.show_toast(format!("Failed to sync extensions: {e}"), true);
                }
                Err(oneshot::error::TryRecvError::Empty) => {
                    self.pending_sync_rx = Some(rx);
                }
                Err(oneshot::error::TryRecvError::Closed) => {
                    self.is_scanning = false;
                }
            }
        }

        // 3. File / folder picker result
        if let Some(mut rx) = self.pending_pick_rx.take() {
            match rx.try_recv() {
                Ok(Some(path)) => {
                    self.import_path(state, path);
                }
                Ok(None) | Err(oneshot::error::TryRecvError::Closed) => {}
                Err(oneshot::error::TryRecvError::Empty) => {
                    self.pending_pick_rx = Some(rx);
                }
            }
        }

        // 4. Import provider(s)
        if !self.pending_import_rxs.is_empty() {
            let mut still_pending = Vec::new();
            let mut any_succeeded = false;
            for mut rx in std::mem::take(&mut self.pending_import_rxs) {
                match rx.try_recv() {
                    Ok(Ok(imported)) => {
                        any_succeeded = true;
                        self.show_toast(format!("Imported \"{}\" successfully!", imported.name), false);
                        self.set_active_provider(imported.file_path.clone());
                    }
                    Ok(Err(e)) => {
                        self.import_error = Some(e.clone());
                        self.show_toast(format!("Failed to import extension: {e}"), true);
                    }
                    Err(oneshot::error::TryRecvError::Empty) => {
                        still_pending.push(rx);
                    }
                    Err(oneshot::error::TryRecvError::Closed) => {}
                }
            }
            self.pending_import_rxs = still_pending;
            self.is_importing = !self.pending_import_rxs.is_empty();
            if any_succeeded {
                self.load_providers(state);
            }
        }

        // 4. Delete provider
        if let Some(mut rx) = self.pending_delete_rx.take() {
            match rx.try_recv() {
                Ok(Ok(())) => {
                    self.is_deleting = false;
                    self.show_delete_modal = false;
                    self.active_provider_path = None;
                    self.show_toast("Deleted extension successfully", false);
                    self.load_providers(state);
                }
                Ok(Err(e)) => {
                    self.is_deleting = false;
                    self.show_toast(format!("Failed to delete extension: {e}"), true);
                }
                Err(oneshot::error::TryRecvError::Empty) => {
                    self.pending_delete_rx = Some(rx);
                }
                Err(oneshot::error::TryRecvError::Closed) => {
                    self.is_deleting = false;
                }
            }
        }

        // 5. Save settings
        if let Some(mut rx) = self.pending_save_rx.take() {
            match rx.try_recv() {
                Ok(Ok(())) => {
                    self.is_saving_settings = false;
                    let name = self.active_provider().map(|p| p.name.as_str()).unwrap_or("Extension");
                    self.show_toast(format!("Saved settings for {name}"), false);
                    self.load_providers(state);
                }
                Ok(Err(e)) => {
                    self.is_saving_settings = false;
                    self.show_toast(format!("Failed to save settings: {e}"), true);
                }
                Err(oneshot::error::TryRecvError::Empty) => {
                    self.pending_save_rx = Some(rx);
                }
                Err(oneshot::error::TryRecvError::Closed) => {
                    self.is_saving_settings = false;
                }
            }
        }

        // 6. Search provider
        if let Some(mut rx) = self.pending_search_rx.take() {
            match rx.try_recv() {
                Ok(Ok(results)) => {
                    self.is_searching = false;
                    self.search_results = results;
                }
                Ok(Err(e)) => {
                    self.is_searching = false;
                    self.search_error = Some(e);
                }
                Err(oneshot::error::TryRecvError::Empty) => {
                    self.pending_search_rx = Some(rx);
                }
                Err(oneshot::error::TryRecvError::Closed) => {
                    self.is_searching = false;
                }
            }
        }

        // 7. Integrity status timer
        match self.integrity_status {
            IntegrityStatus::Verifying(start) => {
                if start.elapsed().as_millis() > 800 {
                    self.integrity_status = IntegrityStatus::Verified(Instant::now());
                }
            }
            IntegrityStatus::Verified(start) => {
                if start.elapsed().as_secs() >= 3 {
                    self.integrity_status = IntegrityStatus::Idle;
                }
            }
            IntegrityStatus::Idle => {}
        }
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::extensions::configure::SchemaField;

    #[test]
    fn test_extension_tab_labels() {
        assert_eq!(ExtensionTab::Details.label(), "Details");
        assert_eq!(ExtensionTab::Configure.label(), "Configure");
        assert_eq!(ExtensionTab::TestSandbox.label(), "Test Sandbox");
    }

    #[test]
    fn test_schema_field_deserialization() {
        let schema_json = r#"[
            {
                "key": "bitrate",
                "label": "Streaming Bitrate",
                "description": "Select desired audio bitrate",
                "type": "select",
                "required": true,
                "default_value": "320k",
                "options": [
                    { "label": "128 kbps", "value": "128k" },
                    { "label": "320 kbps", "value": "320k" }
                ]
            },
            {
                "key": "enable_flac",
                "label": "Lossless FLAC",
                "type": "boolean",
                "required": false
            }
        ]"#;

        let fields: Vec<SchemaField> = serde_json::from_str(schema_json).expect("Valid schema JSON");
        assert_eq!(fields.len(), 2);
        assert_eq!(fields[0].key, "bitrate");
        assert_eq!(fields[0].field_type, "select");
        assert!(fields[0].required);
        assert_eq!(fields[0].options.as_ref().unwrap().len(), 2);

        assert_eq!(fields[1].key, "enable_flac");
        assert_eq!(fields[1].field_type, "boolean");
        assert!(!fields[1].required);
    }

    #[test]
    fn test_active_provider_helpers() {
        let mut state = ExtensionsViewState {
            providers: vec![
                ProviderInfo {
                    id: "ext-1".to_string(),
                    name: "Provider One".to_string(),
                    author: "Tester".to_string(),
                    version: "1.0.0".to_string(),
                    file_path: "/path/to/ext1.wasm".to_string(),
                    status: "enabled".to_string(),
                    error_message: None,
                    checksum: Some("abc123hash".to_string()),
                    capabilities: Some(vec!["search".to_string(), "stream".to_string()]),
                    homepage: Some("https://example.com".to_string()),
                    settings_schema: None,
                    priority: 0,
                    icon: None,
                    settings: Some(r#"{"quality":"flac"}"#.to_string()),
                    description: Some("Test description".to_string()),
                },
            ],
            active_provider_path: None,
            active_tab: ExtensionTab::Details,
            draft_settings: HashMap::new(),
            search_query: "sample query".to_string(),
            search_results: vec![],
            search_error: Some("Old error".to_string()),
            cover_cache: RemoteImageCache::default(),
            is_scanning: false,
            is_importing: false,
            is_searching: false,
            is_saving_settings: false,
            is_deleting: false,
            currently_playing_track_id: None,
            import_error: None,
            show_import_dropdown: false,
            show_delete_modal: false,
            integrity_status: IntegrityStatus::Idle,
            is_dragging_over: false,
            pending_providers_rx: None,
            pending_sync_rx: None,
            pending_pick_rx: None,
            pending_import_rxs: Vec::new(),
            pending_delete_rx: None,
            pending_save_rx: None,
            pending_search_rx: None,
            toast: None,
        };

        state.set_active_provider("/path/to/ext1.wasm".to_string());
        assert_eq!(state.active_provider().unwrap().name, "Provider One");
        assert!(state.search_query.is_empty());
        assert!(state.search_error.is_none());
        assert_eq!(state.draft_settings.get("quality").and_then(|v| v.as_str()), Some("flac"));
    }

    #[test]
    fn test_toast_notification_set() {
        let mut state = ExtensionsViewState {
            providers: vec![],
            active_provider_path: None,
            active_tab: ExtensionTab::Details,
            draft_settings: HashMap::new(),
            search_query: String::new(),
            search_results: vec![],
            search_error: None,
            cover_cache: RemoteImageCache::default(),
            is_scanning: false,
            is_importing: false,
            is_searching: false,
            is_saving_settings: false,
            is_deleting: false,
            currently_playing_track_id: None,
            import_error: None,
            show_import_dropdown: false,
            show_delete_modal: false,
            integrity_status: IntegrityStatus::Idle,
            is_dragging_over: false,
            pending_providers_rx: None,
            pending_sync_rx: None,
            pending_pick_rx: None,
            pending_import_rxs: Vec::new(),
            pending_delete_rx: None,
            pending_save_rx: None,
            pending_search_rx: None,
            toast: None,
        };

        state.show_toast("Extensions synchronized", false);
        assert!(state.toast.is_some());
        let (msg, _, is_err) = state.toast.unwrap();
        assert_eq!(msg, "Extensions synchronized");
        assert!(!is_err);
    }

    #[test]
    fn test_has_in_flight_tracks_pick_and_import_receivers() {
        let mut state = ExtensionsViewState {
            providers: vec![],
            active_provider_path: None,
            active_tab: ExtensionTab::Details,
            draft_settings: HashMap::new(),
            search_query: String::new(),
            search_results: vec![],
            search_error: None,
            cover_cache: RemoteImageCache::default(),
            is_scanning: false,
            is_importing: false,
            is_searching: false,
            is_saving_settings: false,
            is_deleting: false,
            currently_playing_track_id: None,
            import_error: None,
            show_import_dropdown: false,
            show_delete_modal: false,
            integrity_status: IntegrityStatus::Idle,
            is_dragging_over: false,
            pending_providers_rx: None,
            pending_sync_rx: None,
            pending_pick_rx: None,
            pending_import_rxs: Vec::new(),
            pending_delete_rx: None,
            pending_save_rx: None,
            pending_search_rx: None,
            toast: None,
        };

        assert!(!state.has_in_flight());

        let (_tx1, rx1) = oneshot::channel();
        state.pending_pick_rx = Some(rx1);
        assert!(state.has_in_flight());
        state.pending_pick_rx = None;
        assert!(!state.has_in_flight());

        let (_tx2, rx2) = oneshot::channel();
        state.pending_import_rxs.push(rx2);
        assert!(state.has_in_flight());
        state.pending_import_rxs.clear();
        assert!(!state.has_in_flight());
    }
}
