use std::collections::HashMap;
use std::time::Instant;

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

    // Async task state & event bus
    pub providers_in_flight: bool,
    pub sync_in_flight: bool,
    pub pick_in_flight: bool,
    pub import_in_flight_count: usize,
    ui_events: Option<crate::ui::events::UiEventSender>,
}

impl ExtensionsViewState {
    pub fn new(state: &AppState, ui_events: &crate::ui::events::UiEventSender) -> Self {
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
            providers_in_flight: false,
            sync_in_flight: false,
            pick_in_flight: false,
            import_in_flight_count: 0,
            ui_events: Some(ui_events.clone()),
        };

        this.load_providers(state);
        this
    }

    pub fn show_toast(
        &mut self,
        kind: crate::ui::components::ToastKind,
        message: impl Into<String>,
    ) {
        if let Some(ref ev_tx) = self.ui_events {
            ev_tx.send(crate::ui::events::UiEvent::ShowToast {
                kind,
                message: message.into(),
                action: None,
            });
        }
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
        let Some(ev_tx) = self.ui_events.clone() else {
            return;
        };
        self.is_scanning = true;
        self.providers_in_flight = true;
        let state_clone = state.clone();
        state.tokio_handle.spawn(async move {
            let res = lyria_core::get_providers(&state_clone).await;
            ev_tx.send(crate::ui::events::UiEvent::ExtensionsLoaded(res));
        });
    }

    pub fn sync_providers(&mut self, state: &AppState) {
        let Some(ev_tx) = self.ui_events.clone() else {
            return;
        };
        self.is_scanning = true;
        self.sync_in_flight = true;
        let state_clone = state.clone();
        state.tokio_handle.spawn(async move {
            let res = lyria_core::sync_providers(&state_clone).await;
            ev_tx.send(crate::ui::events::UiEvent::ExtensionsSynced(res));
        });
    }

    pub fn has_in_flight(&self) -> bool {
        self.providers_in_flight
            || self.sync_in_flight
            || self.pick_in_flight
            || self.import_in_flight_count > 0
            || self.is_deleting
            || self.is_saving_settings
            || self.is_searching
    }

    pub fn import_path(&mut self, state: &AppState, path: String) {
        let Some(ev_tx) = self.ui_events.clone() else {
            return;
        };
        self.is_importing = true;
        self.import_error = None;
        self.import_in_flight_count += 1;
        let state_clone = state.clone();
        state.tokio_handle.spawn(async move {
            let res = lyria_core::import_extension(&state_clone, path).await;
            ev_tx.send(crate::ui::events::UiEvent::ExtensionImported(res));
        });
    }

    pub fn pick_and_import_archive(&mut self) {
        let Some(ev_tx) = self.ui_events.clone() else {
            return;
        };
        self.pick_in_flight = true;
        tokio::spawn(async move {
            let path = rfd::AsyncFileDialog::new()
                .add_filter("Extensions", &["zip", "wasm"])
                .set_title("Import Extension Archive (.zip, .wasm)")
                .pick_file()
                .await
                .map(|file| file.path().to_string_lossy().to_string());
            ev_tx.send(crate::ui::events::UiEvent::ExtensionPathPicked(path));
        });
    }

    pub fn pick_and_import_folder(&mut self) {
        let Some(ev_tx) = self.ui_events.clone() else {
            return;
        };
        self.pick_in_flight = true;
        tokio::spawn(async move {
            let path = rfd::AsyncFileDialog::new()
                .set_title("Import Extension Folder")
                .pick_folder()
                .await
                .map(|folder| folder.path().to_string_lossy().to_string());
            ev_tx.send(crate::ui::events::UiEvent::ExtensionPathPicked(path));
        });
    }

    pub fn toggle_provider(&mut self, state: &AppState, provider_id: String, enabled: bool) {
        // Optimistic update
        for p in &mut self.providers {
            if p.id == provider_id {
                p.status = if enabled { "enabled".to_string() } else { "disabled".to_string() };
            }
        }

        let state_clone = state.clone();
        state.tokio_handle.spawn(async move {
            let _ = lyria_core::toggle_provider(provider_id, enabled, &state_clone).await;
        });
    }

    pub fn delete_provider(&mut self, state: &AppState) {
        let active = match self.active_provider() {
            Some(a) => a.clone(),
            None => return,
        };
        let Some(ev_tx) = self.ui_events.clone() else {
            return;
        };

        self.is_deleting = true;
        let provider_id = active.id.clone();
        let state_clone = state.clone();
        state.tokio_handle.spawn(async move {
            let res = lyria_core::delete_provider(&state_clone, provider_id).await;
            ev_tx.send(crate::ui::events::UiEvent::ExtensionDeleted(res));
        });
    }

    pub fn save_settings(&mut self, state: &AppState) {
        let active = match self.active_provider() {
            Some(a) => a.clone(),
            None => return,
        };
        let Some(ev_tx) = self.ui_events.clone() else {
            return;
        };

        self.is_saving_settings = true;
        let provider_id = active.id.clone();
        let settings_json = serde_json::to_string(&self.draft_settings).unwrap_or_else(|_| "{}".to_string());

        let state_clone = state.clone();
        state.tokio_handle.spawn(async move {
            let res = lyria_core::save_provider_settings(provider_id, settings_json, &state_clone).await;
            ev_tx.send(crate::ui::events::UiEvent::ExtensionSettingsSaved(res));
        });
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
        let Some(ev_tx) = self.ui_events.clone() else {
            return;
        };

        self.is_searching = true;
        self.search_error = None;
        self.search_results.clear();

        let state_clone = state.clone();
        state.tokio_handle.spawn(async move {
            let res = lyria_core::search_provider(&state_clone, active.id, query).await;
            ev_tx.send(crate::ui::events::UiEvent::ExtensionSearchLoaded(res));
        });
    }

    pub fn apply_providers_loaded(&mut self, res: Result<Vec<ProviderInfo>, String>) {
        self.providers_in_flight = false;
        self.is_scanning = false;
        match res {
            Ok(providers) => {
                self.providers = providers;
                if self.active_provider_path.is_none() && !self.providers.is_empty() {
                    if let Some(first_enabled) = self.providers.iter().find(|p| p.status == "enabled") {
                        self.set_active_provider(first_enabled.file_path.clone());
                    } else if let Some(first) = self.providers.first() {
                        self.set_active_provider(first.file_path.clone());
                    }
                }
            }
            Err(e) => {
                self.show_toast(
                    crate::ui::components::ToastKind::Error,
                    format!("Failed to load providers: {e}"),
                );
            }
        }
    }

    pub fn apply_providers_synced(&mut self, state: &AppState, res: Result<(), String>) {
        self.sync_in_flight = false;
        self.is_scanning = false;
        match res {
            Ok(()) => {
                self.show_toast(
                    crate::ui::components::ToastKind::Success,
                    "Extensions synchronized",
                );
                self.load_providers(state);
            }
            Err(e) => {
                self.show_toast(
                    crate::ui::components::ToastKind::Error,
                    format!("Failed to sync extensions: {e}"),
                );
            }
        }
    }

    pub fn apply_path_picked(&mut self, state: &AppState, path: Option<String>) {
        self.pick_in_flight = false;
        if let Some(path) = path {
            self.import_path(state, path);
        }
    }

    pub fn apply_imported(&mut self, state: &AppState, res: Result<ProviderInfo, String>) {
        self.import_in_flight_count = self.import_in_flight_count.saturating_sub(1);
        self.is_importing = self.import_in_flight_count > 0;
        match res {
            Ok(imported) => {
                self.show_toast(
                    crate::ui::components::ToastKind::Success,
                    format!("Imported \"{}\" successfully!", imported.name),
                );
                self.set_active_provider(imported.file_path.clone());
                self.load_providers(state);
            }
            Err(e) => {
                self.import_error = Some(e.clone());
                self.show_toast(
                    crate::ui::components::ToastKind::Error,
                    format!("Failed to import extension: {e}"),
                );
            }
        }
    }

    pub fn apply_deleted(&mut self, state: &AppState, res: Result<(), String>) {
        self.is_deleting = false;
        match res {
            Ok(()) => {
                self.show_delete_modal = false;
                self.active_provider_path = None;
                self.show_toast(
                    crate::ui::components::ToastKind::Success,
                    "Deleted extension successfully",
                );
                self.load_providers(state);
            }
            Err(e) => {
                self.show_toast(
                    crate::ui::components::ToastKind::Error,
                    format!("Failed to delete extension: {e}"),
                );
            }
        }
    }

    pub fn apply_settings_saved(&mut self, state: &AppState, res: Result<(), String>) {
        self.is_saving_settings = false;
        match res {
            Ok(()) => {
                let name = self.active_provider().map(|p| p.name.as_str()).unwrap_or("Extension");
                self.show_toast(
                    crate::ui::components::ToastKind::Success,
                    format!("Saved settings for {name}"),
                );
                self.load_providers(state);
            }
            Err(e) => {
                self.show_toast(
                    crate::ui::components::ToastKind::Error,
                    format!("Failed to save settings: {e}"),
                );
            }
        }
    }

    pub fn apply_search_loaded(&mut self, res: Result<Vec<TrackResult>, String>) {
        self.is_searching = false;
        match res {
            Ok(results) => {
                self.search_results = results;
            }
            Err(e) => {
                self.search_error = Some(e);
            }
        }
    }

    pub fn poll_pending_tasks(&mut self, _state: &AppState) {
        // Extensions async results arrive via UiEvent.
        // Integrity status timer:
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
            providers_in_flight: false,
            sync_in_flight: false,
            pick_in_flight: false,
            import_in_flight_count: 0,
            ui_events: None,
        };

        state.set_active_provider("/path/to/ext1.wasm".to_string());
        assert_eq!(state.active_provider().unwrap().name, "Provider One");
        assert!(state.search_query.is_empty());
        assert!(state.search_error.is_none());
        assert_eq!(state.draft_settings.get("quality").and_then(|v| v.as_str()), Some("flac"));
    }

    #[test]
    fn test_toast_notification_set() {
        let bus = crate::ui::events::UiEventBus::new(std::sync::Arc::new(std::sync::Mutex::new(None)));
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
            providers_in_flight: false,
            sync_in_flight: false,
            pick_in_flight: false,
            import_in_flight_count: 0,
            ui_events: Some(bus.tx),
        };

        state.show_toast(crate::ui::components::ToastKind::Success, "Extensions synchronized");
        match bus.rx.try_recv().expect("expected ShowToast event") {
            crate::ui::events::UiEvent::ShowToast { kind, message, .. } => {
                assert_eq!(kind, crate::ui::components::ToastKind::Success);
                assert_eq!(message, "Extensions synchronized");
            }
            _ => panic!("unexpected UiEvent variant"),
        }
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
            providers_in_flight: false,
            sync_in_flight: false,
            pick_in_flight: false,
            import_in_flight_count: 0,
            ui_events: None,
        };

        assert!(!state.has_in_flight());

        state.pick_in_flight = true;
        assert!(state.has_in_flight());
        state.pick_in_flight = false;
        assert!(!state.has_in_flight());

        state.import_in_flight_count += 1;
        assert!(state.has_in_flight());
        state.import_in_flight_count = 0;
        assert!(!state.has_in_flight());
    }
}
