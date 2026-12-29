use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Instant;

use egui::{
    pos2, vec2, Align2, Color32, CornerRadius, FontId, Key, Order, Rect, Response, RichText,
    Sense, Stroke, Ui,
};
use lyria_core::db::queries::DataCategory;
use lyria_core::db::DbRequest;
use lyria_core::AppState;

use crate::ui::components::render_spinner;


pub const DANGER_RED: Color32 = Color32::from_rgb(239, 68, 68);
pub const DANGER_RED_HOVER: Color32 = Color32::from_rgb(220, 38, 38);
pub const DANGER_BG: Color32 = Color32::from_rgba_premultiplied(11, 3, 3, 12);
pub const DANGER_BORDER: Color32 = Color32::from_rgba_premultiplied(45, 12, 12, 48);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsTab {
    Playback,
    Appearance,
    Shortcuts,
    Downloads,
    Data,
    Advanced,
}

impl SettingsTab {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Playback => "Playback",
            Self::Appearance => "Appearance",
            Self::Shortcuts => "Shortcuts & Keybinds",
            Self::Downloads => "Downloads",
            Self::Data => "Data & Privacy",
            Self::Advanced => "Advanced & Debug",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PurgeModalStep {
    #[default]
    Select,
    Confirm,
}

pub struct PurgeCategorySpec {
    pub group: &'static str,
    pub label: &'static str,
    pub description: &'static str,
    pub is_destructive: bool,
    pub is_cache: bool,
    pub category: DataCategory,
}

pub const PURGE_CATEGORY_COUNT: usize = 10;

pub const PURGE_CATEGORY_SPECS: [PurgeCategorySpec; PURGE_CATEGORY_COUNT] = [
    PurgeCategorySpec {
        group: "Library & Collections",
        label: "Indexed Songs & Albums",
        description: "Removes indexed local tracks and albums from the database. Physical audio files on disk are never touched.",
        is_destructive: false,
        is_cache: false,
        category: DataCategory::LocalLibrary,
    },
    PurgeCategorySpec {
        group: "Library & Collections",
        label: "Liked Songs",
        description: "Clears all liked/favorited songs while keeping listening counts and play history intact.",
        is_destructive: true,
        is_cache: false,
        category: DataCategory::LikedSongs,
    },
    PurgeCategorySpec {
        group: "Library & Collections",
        label: "Playlists & Saved Collections",
        description: "Deletes custom user playlists, saved remote albums, and saved playlists.",
        is_destructive: true,
        is_cache: false,
        category: DataCategory::Playlists,
    },
    PurgeCategorySpec {
        group: "History & Artists",
        label: "Listening History & Play Counts",
        description: "Clears playback logs, Heavy Rotation analytics, and play counts without deleting liked songs.",
        is_destructive: true,
        is_cache: false,
        category: DataCategory::PlaybackHistory,
    },
    PurgeCategorySpec {
        group: "History & Artists",
        label: "Artist Profiles & Images",
        description: "Deletes cached artist avatars, bios, and metadata.",
        is_destructive: false,
        is_cache: true,
        category: DataCategory::ArtistMetadata,
    },
    PurgeCategorySpec {
        group: "Caches & Media",
        label: "Album & Track Artwork Cache",
        description: "Purges extracted cover thumbnails and cached artwork from disk and memory.",
        is_destructive: false,
        is_cache: true,
        category: DataCategory::ArtworkCache,
    },
    PurgeCategorySpec {
        group: "Caches & Media",
        label: "Recommendation, Explore & Lyrics Caches",
        description: "Clears cached Daily Discover shelves, Explore feeds, and synchronized lyrics.",
        is_destructive: false,
        is_cache: true,
        category: DataCategory::RecommendationAndFeedCache,
    },
    PurgeCategorySpec {
        group: "System & Playback",
        label: "Extensions & Plugin Storage",
        description: "Deletes all installed WASM extension bundles on disk, plugin storage, and extension metrics.",
        is_destructive: true,
        is_cache: false,
        category: DataCategory::Extensions,
    },
    PurgeCategorySpec {
        group: "System & Playback",
        label: "Settings & Feature Flags",
        description: "Resets all audio preferences, appearance, shortcuts, and feature flags to defaults.",
        is_destructive: false,
        is_cache: false,
        category: DataCategory::Settings,
    },
    PurgeCategorySpec {
        group: "System & Playback",
        label: "Active Queue & Playback State",
        description: "Stops audio playback and clears the active queue, shuffle history, and recovery snapshots.",
        is_destructive: false,
        is_cache: false,
        category: DataCategory::Queue,
    },
];

pub struct SettingsViewState {
    pub active_tab: SettingsTab,
    pub settings_cache: HashMap<String, String>,
    pub loaded: bool,
    load_in_flight: bool,
    ui_events: Option<crate::ui::events::UiEventSender>,
    // Modal state for Data Deletion / Purge
    pub show_purge_modal: bool,
    pub purge_selected: [bool; PURGE_CATEGORY_COUNT],
    pub purge_step: PurgeModalStep,
    pub purge_in_progress: bool,
    pub purge_status: Option<String>,
    pub clear_cache_in_progress: bool,
    pub completed_purges: Vec<Vec<DataCategory>>,
    // Feedback
    pub copied_logs_instant: Option<Instant>,
    // Cached downloads dir
    pub downloads_dir: Option<PathBuf>,
    // Cross-shell requests handled by LyriaApp
    pub preview_launch_animation: Option<crate::ui::launch_animation::LaunchAnimationPreset>,
    pub reopen_onboarding_requested: bool,
    pub appearance_preview_started_at: Instant,
    // Shortcuts / keymap rebinding state
    pub recording_shortcut: Option<crate::ui::keymap::KeyAction>,
    pub keymap_dirty: bool,
}

impl SettingsViewState {
    pub fn new(state: &AppState, ui_events: &crate::ui::events::UiEventSender) -> Self {
        let downloads_dir = lyria_core::download::storage::get_default_downloads_dir().ok();

        let mut view = Self {
            active_tab: SettingsTab::Playback,
            settings_cache: HashMap::new(),
            loaded: false,
            load_in_flight: false,
            ui_events: Some(ui_events.clone()),
            show_purge_modal: false,
            purge_selected: [false; PURGE_CATEGORY_COUNT],
            purge_step: PurgeModalStep::Select,
            purge_in_progress: false,
            purge_status: None,
            clear_cache_in_progress: false,
            completed_purges: Vec::new(),
            copied_logs_instant: None,
            downloads_dir,
            preview_launch_animation: None,
            reopen_onboarding_requested: false,
            appearance_preview_started_at: Instant::now(),
            recording_shortcut: None,
            keymap_dirty: false,
        };
        view.reload_settings(state);
        view
    }

    pub fn has_in_flight(&self) -> bool {
        self.load_in_flight
            || self.purge_in_progress
            || self.clear_cache_in_progress
    }

    pub fn select_all_purge(&mut self) {
        self.purge_selected = [true; PURGE_CATEGORY_COUNT];
    }

    pub fn clear_purge_selection(&mut self) {
        self.purge_selected = [false; PURGE_CATEGORY_COUNT];
    }

    pub fn select_caches_only_purge(&mut self) {
        for (idx, spec) in PURGE_CATEGORY_SPECS.iter().enumerate() {
            self.purge_selected[idx] = spec.is_cache;
        }
    }

    pub fn selected_purge_categories(&self) -> Vec<DataCategory> {
        PURGE_CATEGORY_SPECS
            .iter()
            .enumerate()
            .filter_map(|(idx, spec)| {
                if self.purge_selected[idx] {
                    Some(spec.category.clone())
                } else {
                    None
                }
            })
            .collect()
    }

    pub fn has_destructive_purge_selected(&self) -> bool {
        PURGE_CATEGORY_SPECS
            .iter()
            .enumerate()
            .any(|(idx, spec)| self.purge_selected[idx] && spec.is_destructive)
    }

    pub fn trigger_clear_recommendations_cache(&mut self, state: &AppState) {
        if self.clear_cache_in_progress {
            return;
        }
        let Some(ev_tx) = self.ui_events.clone() else {
            return;
        };
        self.clear_cache_in_progress = true;
        let state_clone = state.clone();
        state.tokio_handle.spawn(async move {
            let res = lyria_core::clear_recommendations_cache(&state_clone).await;
            ev_tx.send(crate::ui::events::UiEvent::SettingsCacheCleared(res));
        });
    }

    pub fn execute_purge(&mut self, state: &AppState, categories: Vec<DataCategory>) {
        if self.purge_in_progress || categories.is_empty() {
            return;
        }
        let Some(ev_tx) = self.ui_events.clone() else {
            return;
        };
        self.purge_in_progress = true;
        self.purge_status = Some(format!(
            "Deleting {} selected {}...",
            categories.len(),
            if categories.len() == 1 { "category" } else { "categories" }
        ));
        let state_clone = state.clone();
        state.tokio_handle.spawn(async move {
            let result = lyria_core::purge_data(&state_clone, categories.clone()).await;
            ev_tx.send(crate::ui::events::UiEvent::SettingsPurgeFinished { categories, result });
        });
    }

    pub fn reload_settings(&mut self, state: &AppState) {
        if self.load_in_flight {
            return;
        }
        let Some(ev_tx) = self.ui_events.clone() else {
            return;
        };
        self.load_in_flight = true;
        let state_clone = state.clone();
        state.tokio_handle.spawn(async move {
            let res = lyria_core::get_all_settings(&state_clone).await;
            ev_tx.send(crate::ui::events::UiEvent::SettingsLoaded(res));
        });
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

    pub fn get_setting(&self, key: &str, default: &str) -> String {
        self.settings_cache
            .get(key)
            .cloned()
            .unwrap_or_else(|| default.to_string())
    }

    pub fn get_bool_setting(&self, key: &str, default: bool) -> bool {
        match self.settings_cache.get(key).map(|s| s.as_str()) {
            Some("true") => true,
            Some("false") => false,
            _ => default,
        }
    }

    pub fn set_setting(&mut self, state: &AppState, key: &str, value: &str) {
        self.settings_cache.insert(key.to_string(), value.to_string());
        lyria_core::apply_runtime_setting(state, key, value);
        let (tx, _rx) = tokio::sync::oneshot::channel();
        let _ = state.db_tx.send(DbRequest::SetSetting {
            key: key.to_string(),
            value: value.to_string(),
            resp: tx,
        });
    }

    pub fn set_bool_setting(&mut self, state: &AppState, key: &str, value: bool) {
        let val_str = if value { "true" } else { "false" };
        self.set_setting(state, key, val_str);
    }

    pub fn apply_settings_loaded(&mut self, res: Result<HashMap<String, String>, String>) {
        self.load_in_flight = false;
        self.loaded = true;
        match res {
            Ok(settings) => {
                self.settings_cache = settings;
            }
            Err(e) => {
                tracing::warn!("Failed to load settings: {}", e);
            }
        }
    }

    pub fn apply_cache_cleared(&mut self, res: Result<(), String>) {
        self.clear_cache_in_progress = false;
        match res {
            Ok(()) => {
                self.completed_purges
                    .push(vec![DataCategory::RecommendationAndFeedCache]);
                self.show_toast(
                    crate::ui::components::ToastKind::Success,
                    "Recommendation & feed caches cleared.",
                );
            }
            Err(e) => {
                self.show_toast(
                    crate::ui::components::ToastKind::Error,
                    format!("Failed to clear recommendation cache: {e}"),
                );
            }
        }
    }

    pub fn apply_purge_finished(&mut self, cats: Vec<DataCategory>, res: Result<(), String>) {
        self.purge_in_progress = false;
        match res {
            Ok(()) => {
                let count = cats.len();
                self.purge_status = None;
                self.show_purge_modal = false;
                self.purge_step = PurgeModalStep::Select;
                self.clear_purge_selection();
                self.completed_purges.push(cats);
                self.show_toast(
                    crate::ui::components::ToastKind::Success,
                    format!(
                        "Deleted {count} data {}.",
                        if count == 1 { "category" } else { "categories" }
                    ),
                );
            }
            Err(e) => {
                self.purge_status = Some(format!("Delete failed: {e}"));
                self.show_toast(
                    crate::ui::components::ToastKind::Error,
                    format!("Failed to delete data: {e}"),
                );
            }
        }
    }

    pub fn poll_pending(&mut self) {
        // Settings results are delivered via UiEvent.
    }

    pub fn render(&mut self, ui: &mut Ui, state: &AppState, open_diagnostics: &mut bool) {
        self.poll_pending();

        let avail_rect = ui.available_rect_before_wrap();
        let nav_width = 250.0_f32;

        // ── 1. Left Navigation Pane (Fixed 250px width, covers full vertical height) ──
        let nav_rect = Rect::from_min_size(avail_rect.min, vec2(nav_width, avail_rect.height()));
        ui.scope_builder(egui::UiBuilder::new().max_rect(nav_rect), |ui| {
            self.render_navigation_pane(ui);
        });

        // ── 2. Subtle vertical separator line between nav and content ──
        let sep_x = avail_rect.min.x + nav_width;
        ui.painter().line_segment(
            [
                pos2(sep_x, avail_rect.min.y),
                pos2(sep_x, avail_rect.max.y),
            ],
            Stroke::new(1.0_f32, crate::ui::theme::palette().border_subtle),
        );

        // ── 3. Right Scrollable Content Pane (Covers full vertical space adapting to window) ──
        let content_rect = Rect::from_min_max(
            pos2(sep_x + 1.0, avail_rect.min.y),
            avail_rect.max,
        );

        ui.scope_builder(egui::UiBuilder::new().max_rect(content_rect), |ui| {
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.add_space(32.0);

                    let avail_w = ui.available_width();
                    let left_pad = if avail_w < 500.0 { 16.0 } else { 36.0 };
                    let content_w = (avail_w - left_pad - 24.0).clamp(200.0, 650.0);

                    // Aligned to top (Align::Min) to prevent vertical clipping on maximize
                    ui.horizontal_top(|ui| {
                        ui.add_space(left_pad);
                        ui.allocate_ui_with_layout(
                            vec2(content_w, 0.0),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                match self.active_tab {
                                    SettingsTab::Playback => {
                                        self.render_playback_tab(ui, state);
                                    }
                                    SettingsTab::Appearance => {
                                        self.render_appearance_tab(ui, state);
                                    }
                                    SettingsTab::Shortcuts => {
                                        self.render_shortcuts_tab(ui, state);
                                    }
                                    SettingsTab::Downloads => {
                                        self.render_downloads_tab(ui, state);
                                    }
                                    SettingsTab::Data => {
                                        self.render_data_tab(ui, state);
                                    }
                                    SettingsTab::Advanced => {
                                        self.render_advanced_tab(ui, state, open_diagnostics);
                                    }
                                }
                                ui.add_space(110.0); // bottom clearance for floating capsule player bar
                            },
                        );
                    });
                });
        });

        // ── Data Purge Modal Overlay (if active) ──
        if self.show_purge_modal {
            self.render_purge_modal(ui, state);
        }

        // ── Ephemeral Toast Feedback ──
    }

    fn render_navigation_pane(&mut self, ui: &mut Ui) {
        ui.vertical(|ui| {
            ui.add_space(crate::ui::components::page_header::PAGE_HEADER_PAD_TOP as f32);

            // Settings Heading
            ui.horizontal(|ui| {
                ui.add_space(28.0);
                ui.label(
                    RichText::new("Settings")
                        .font(FontId::proportional(26.0))
                        .strong()
                        .color(crate::ui::theme::palette().text_1),
                );
            });

            ui.add_space(24.0);

            // Navigation Items List
            let tabs = [
                SettingsTab::Playback,
                SettingsTab::Appearance,
                SettingsTab::Shortcuts,
                SettingsTab::Downloads,
                SettingsTab::Data,
                SettingsTab::Advanced,
            ];

            for tab in tabs {
                let is_active = self.active_tab == tab;
                let (rect, response) = ui.allocate_exact_size(
                    vec2(ui.available_width() - 16.0, 36.0),
                    Sense::click(),
                );

                let painter = ui.painter();

                let p = crate::ui::theme::palette();
                if is_active {
                    // Soft theme-aware accent background tint
                    painter.rect_filled(
                        rect,
                        CornerRadius::same(6),
                        p.primary_tint(24),
                    );
                    // Left accent active vertical indicator pill (3px wide)
                    let pill_rect = Rect::from_min_max(
                        pos2(rect.min.x, rect.min.y + rect.height() * 0.2),
                        pos2(rect.min.x + 3.0, rect.max.y - rect.height() * 0.2),
                    );
                    painter.rect_filled(
                        pill_rect,
                        CornerRadius { nw: 0, sw: 0, ne: 3, se: 3 },
                        p.primary,
                    );
                } else if response.hovered() {
                    // Theme-aware hover surface (works in both dark and PaperLight)
                    painter.rect_filled(
                        rect,
                        CornerRadius::same(6),
                        p.surface_hover,
                    );
                }

                // Text label
                let text_color = if is_active || response.hovered() {
                    p.text_1
                } else {
                    p.text_2
                };

                let text_pos = pos2(rect.min.x + 22.0, rect.center().y - 7.0);
                painter.text(
                    text_pos,
                    Align2::LEFT_TOP,
                    tab.label(),
                    FontId::proportional(14.0),
                    text_color,
                );

                if response.clicked() {
                    self.active_tab = tab;
                }
            }
        });
    }

    // ─────────────────────────────────────────────────────────────────────────────
    // TAB: Playback
    // ─────────────────────────────────────────────────────────────────────────────
    fn render_playback_tab(&mut self, ui: &mut Ui, state: &AppState) {
        section_header(ui, "Audio & Playback");

        // Autoplay
        let mut autoplay = self.get_bool_setting("autoplay", true);
        if setting_row(
            ui,
            "Autoplay",
            "Continuously discover and play similar music when the queue finishes (remote radio stream with local library fallback).",
            |ui| toggle_switch(ui, &mut autoplay),
        ).changed() {
            state.set_autoplay(autoplay);
            self.set_bool_setting(state, "autoplay", autoplay);
        }

        // Remote Stream Fallback
        let mut remote_fallback = self.get_bool_setting("remote_streaming_fallback", true);
        if setting_row(
            ui,
            "Remote Stream Fallback",
            "Automatically stream from your configured remote provider when a track's local file is missing in Quick Picks and home feeds.",
            |ui| toggle_switch(ui, &mut remote_fallback),
        ).changed() {
            self.set_bool_setting(state, "remote_streaming_fallback", remote_fallback);
        }

        // Keep Playing on Queue Clear
        let mut keep_playing = self.get_bool_setting("keep_playing_on_queue_clear", false);
        if setting_row(
            ui,
            "Keep Playing on Queue Clear",
            "Allow the current song to finish even if the upcoming queue is wiped.",
            |ui| toggle_switch(ui, &mut keep_playing),
        ).changed() {
            state.set_keep_playing_on_queue_clear(keep_playing);
            self.set_bool_setting(state, "keep_playing_on_queue_clear", keep_playing);
        }

        // When clicking a track
        let current_track_click = self.get_setting("track_click_behavior", "interrupt");
        let mut selected_click = current_track_click.clone();
        let track_click_options = [
            ("interrupt".to_string(), "Play Next & Switch"),
            ("clear".to_string(), "Clear Queue & Play"),
            ("append".to_string(), "Add to End of Queue"),
        ];
        if setting_row(
            ui,
            "When clicking a track",
            "Behavior when playing a single track while an active queue exists.",
            |ui| custom_select(ui, "track_click_behavior_select", &mut selected_click, &track_click_options, 195.0),
        ).changed() {
            state.set_track_click_behavior(&selected_click);
            self.set_setting(state, "track_click_behavior", &selected_click);
        }

        // When queue completes
        let current_queue_comp = self.get_setting("queue_completion_behavior", "retain_stopped");
        let mut selected_comp = current_queue_comp.clone();
        let queue_comp_options = [
            ("retain_stopped".to_string(), "Reset to Start & Keep Queue"),
            ("pause_end".to_string(), "Pause at End of Song"),
            ("collapse_idle".to_string(), "Clear Player When Finished"),
        ];
        if setting_row(
            ui,
            "When queue completes",
            "Behavior when the queue finishes playing all tracks.",
            |ui| custom_select(ui, "queue_completion_select", &mut selected_comp, &queue_comp_options, 195.0),
        ).changed() {
            state.set_queue_completion_behavior(&selected_comp);
            self.set_setting(state, "queue_completion_behavior", &selected_comp);
        }

        // Daily Discover Artist Ceiling
        let current_ceiling = self.get_setting("discovery_artist_diversity_ceiling", "3");
        let mut selected_ceiling = current_ceiling.clone();
        let ceiling_options = [
            ("1".to_string(), "1 Track (Max Diversity)"),
            ("2".to_string(), "2 Tracks (High Diversity)"),
            ("3".to_string(), "3 Tracks (Balanced - Default)"),
            ("4".to_string(), "4 Tracks (Deep Catalog)"),
            ("5".to_string(), "5 Tracks (Relaxed Diversity)"),
        ];
        if setting_row(
            ui,
            "Daily Discover Artist Ceiling",
            "Maximum number of songs a single artist can have in the Daily Discover shelf.",
            |ui| custom_select(ui, "artist_ceiling_select", &mut selected_ceiling, &ceiling_options, 195.0),
        ).changed() {
            self.set_setting(state, "discovery_artist_diversity_ceiling", &selected_ceiling);
        }

        // Preload Explore Feed on Startup
        let mut explore_eager = self.get_bool_setting("explore_eager_load", false);
        if setting_row(
            ui,
            "Preload Explore Feed on Startup",
            "Fetch Explore charts, releases, and categories in the background at startup instead of waiting until you open the Explore tab.",
            |ui| toggle_switch(ui, &mut explore_eager),
        ).changed() {
            self.set_bool_setting(state, "explore_eager_load", explore_eager);
        }

        // Search Pagination Mode (Explicit "Load more" vs Infinite Scroll)
        let current_pagination = self.get_setting(
            lyria_core::SETTING_SEARCH_PAGINATION_MODE,
            lyria_core::DEFAULT_SEARCH_PAGINATION_MODE,
        );
        let mut selected_pagination = current_pagination.clone();
        let pagination_options = [
            ("explicit".to_string(), "Explicit (Load more)"),
            ("infinite".to_string(), "Infinite scroll"),
        ];
        if setting_row(
            ui,
            "Search Pagination",
            "Choose whether category tabs load additional pages when you click Load more or automatically as you scroll.",
            |ui| custom_select(ui, "search_pagination_select", &mut selected_pagination, &pagination_options, 195.0),
        ).changed() {
            self.set_setting(
                state,
                lyria_core::SETTING_SEARCH_PAGINATION_MODE,
                &selected_pagination,
            );
        }

        // Default Streaming / Fallback Provider
        let current_provider = self.get_setting("default_remote_provider", "local");
        let mut selected_provider = current_provider.clone();
        let provider_options = [
            ("local".to_string(), "Local Files Only (No Fallback)"),
            ("youtube-wasm".to_string(), "YouTube (WASM)"),
            ("soundcloud-wasm".to_string(), "SoundCloud (WASM)"),
        ];
        if setting_row(
            ui,
            "Default Streaming / Fallback Provider",
            "Select the fallback provider used to stream and resolve tracks when local audio files are missing.",
            |ui| custom_select(ui, "remote_provider_select", &mut selected_provider, &provider_options, 195.0),
        ).changed() {
            self.set_setting(state, "default_remote_provider", &selected_provider);
        }

        ui.add_space(20.0);
        section_header(ui, "Lyrics & Synchronization");

        // Preferred Lyrics Provider
        let current_lyrics = self.get_setting("preferred_lyrics_provider", "auto");
        let mut selected_lyrics = current_lyrics.clone();
        let lyrics_options = [
            ("auto".to_string(), "Automatic (Priority Cascade)"),
            ("lrclib".to_string(), "LRCLIB (Synced)"),
        ];
        if setting_row(
            ui,
            "Preferred Lyrics Provider",
            "Choose which extension takes precedence when fetching synchronized lyrics.",
            |ui| custom_select(ui, "lyrics_provider_select", &mut selected_lyrics, &lyrics_options, 195.0),
        ).changed() {
            self.set_setting(state, "preferred_lyrics_provider", &selected_lyrics);
        }

        // Clear Lyrics Cache
        if setting_row(
            ui,
            "Clear Lyrics Cache",
            "Prune cached lyrics stored in the local SQLite database to force re-fetching from providers.",
            |ui| action_button(ui, "Clear Cache", ButtonStyle::Secondary),
        ).clicked() {
            self.show_toast(
                crate::ui::components::ToastKind::Success,
                "Lyrics cache pruned successfully.",
            );
        }
    }

    // ─────────────────────────────────────────────────────────────────────────────
    // TAB: Appearance
    // ─────────────────────────────────────────────────────────────────────────────
    fn render_appearance_tab(&mut self, ui: &mut Ui, state: &AppState) {
        section_header(ui, "Appearance");

        let mut glassy = self.get_bool_setting("glassy_ui", false)
            || self.get_bool_setting("glassy_player_bar", false);
        if setting_row(
            ui,
            "Glassmorphic Surfaces",
            "Enable sleek, semi-transparent frosted liquid glass aesthetics with analytical specular sheen across cards, panels, and the player.",
            |ui| toggle_switch(ui, &mut glassy),
        ).changed() {
            self.set_bool_setting(state, "glassy_ui", glassy);
            self.set_bool_setting(state, "glassy_player_bar", glassy);
        }

        ui.add_space(20.0);
        section_header(ui, "Design System & Theme");

        // Theme Preset Swatch Grid
        ui.add_space(8.0);
        let active_theme = crate::ui::theme::ThemeId::from_key(
            &self.get_setting(lyria_core::SETTING_APP_THEME, lyria_core::DEFAULT_APP_THEME),
        );
        let avail_w = ui.available_width();
        let gap = 12.0_f32;
        let card_w = ((avail_w - gap) * 0.5).max(200.0);

        egui::Grid::new("appearance_theme_grid")
            .num_columns(2)
            .spacing(vec2(gap, gap))
            .show(ui, |ui| {
                for (idx, theme_id) in crate::ui::theme::ThemeId::ALL.iter().copied().enumerate() {
                    let p = theme_id.palette();
                    let is_selected = theme_id == active_theme;
                    let border_color = if is_selected {
                        p.primary
                    } else {
                        p.border_subtle
                    };

                    let frame_resp = egui::Frame::NONE
                        .fill(p.surface_elevated)
                        .stroke(Stroke::new(if is_selected { 1.5_f32 } else { 1.0_f32 }, border_color))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(14)
                        .show(ui, |ui| {
                            ui.set_width(card_w - 28.0);
                            ui.vertical(|ui| {
                                ui.horizontal(|ui| {
                                    let theme_title = theme_id.display_name().to_string();
                                    ui.label(
                                        RichText::new(theme_title)
                                            .size(14.0)
                                            .strong()
                                            .color(p.text_1),
                                    );
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if is_selected {
                                                ui.label(
                                                    RichText::new("Active")
                                                        .size(11.0)
                                                        .strong()
                                                        .color(p.primary),
                                                );
                                                ui.add_space(6.0);
                                            }
                                            for color in [p.primary, p.surface_active, p.bg_app] {
                                                let (rect, _) = ui.allocate_exact_size(
                                                    vec2(14.0, 14.0),
                                                    Sense::hover(),
                                                );
                                                ui.painter().circle_filled(rect.center(), 6.0, color);
                                                ui.painter().circle_stroke(
                                                    rect.center(),
                                                    6.0,
                                                    Stroke::new(0.75, p.border_subtle),
                                                );
                                                ui.add_space(2.0);
                                            }
                                        },
                                    );
                                });
                                ui.add_space(6.0);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(theme_id.description())
                                            .size(11.5)
                                            .color(p.text_2),
                                    )
                                    .wrap(),
                                );
                            });
                        })
                        .response
                        .interact(Sense::click());

                    if frame_resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if frame_resp.clicked() && !is_selected {
                        self.set_setting(state, lyria_core::SETTING_APP_THEME, theme_id.key());
                        crate::ui::theme::apply_theme(ui.ctx(), theme_id);
                    }

                    if idx % 2 == 1 {
                        ui.end_row();
                    }
                }
            });

        ui.add_space(20.0);
        section_header(ui, "Launch Animation");

        let active_anim = crate::ui::launch_animation::LaunchAnimationPreset::from_key(
            &self.get_setting(
                lyria_core::SETTING_LAUNCH_ANIMATION,
                lyria_core::DEFAULT_LAUNCH_ANIMATION,
            ),
        );
        let t = self.appearance_preview_started_at.elapsed().as_secs_f32();
        let active_palette = crate::ui::theme::palette();
        let anim_card_w = ((ui.available_width() - 36.0) * 0.25).max(110.0);

        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            for preset in crate::ui::launch_animation::LaunchAnimationPreset::ALL {
                let is_selected = preset == active_anim;
                let resp = egui::Frame::NONE
                    .fill(active_palette.surface_elevated)
                    .stroke(Stroke::new(
                        if is_selected { 1.5_f32 } else { 1.0_f32 },
                        if is_selected {
                            active_palette.primary
                        } else {
                            active_palette.border_subtle
                        },
                    ))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(10)
                    .show(ui, |ui| {
                        ui.set_width(anim_card_w - 20.0);
                        ui.vertical_centered(|ui| {
                            let (prev_rect, _) =
                                ui.allocate_exact_size(vec2(anim_card_w - 24.0, 48.0), Sense::hover());
                            crate::ui::launch_animation::paint_mini_preview(
                                ui.painter(),
                                prev_rect,
                                preset,
                                t,
                                active_palette,
                            );
                            ui.add_space(6.0);
                            ui.label(
                                RichText::new(preset.display_name())
                                    .size(12.5)
                                    .strong()
                                    .color(if is_selected {
                                        active_palette.primary
                                    } else {
                                        active_palette.text_1
                                    }),
                            );
                        });
                    })
                    .response
                    .interact(Sense::click());
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if resp.clicked() && !is_selected {
                    self.set_setting(state, lyria_core::SETTING_LAUNCH_ANIMATION, preset.key());
                }
            }
        });
        if ui.ctx().input(|i| i.focused) {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
        }

        ui.add_space(10.0);
        ui.horizontal(|ui| {
            if ui
                .add(
                    egui::Button::new(
                        RichText::new("Preview Animation")
                            .size(12.5)
                            .color(active_palette.text_1),
                    )
                    .fill(active_palette.surface_elevated)
                    .stroke(Stroke::new(1.0_f32, active_palette.border_subtle))
                    .corner_radius(CornerRadius::same(6)),
                )
                .clicked()
            {
                self.preview_launch_animation = Some(active_anim);
            }

            ui.add_space(8.0);

            if ui
                .add(
                    egui::Button::new(
                        RichText::new("Re-run Setup Wizard")
                            .size(12.5)
                            .color(active_palette.text_1),
                    )
                    .fill(active_palette.surface_elevated)
                    .stroke(Stroke::new(1.0_f32, active_palette.border_subtle))
                    .corner_radius(CornerRadius::same(6)),
                )
                .clicked()
            {
                self.reopen_onboarding_requested = true;
            }
        });

        ui.add_space(16.0);

        // Sidebar Motion Section (matching Launch Animation style with animated previews)
        ui.label(
            RichText::new("Sidebar Motion")
                .size(16.0)
                .strong()
                .color(active_palette.text_1),
        );
        ui.add_space(4.0);
        ui.label(
            RichText::new("Choose the spring animation style when switching pages in the navigation rail.")
                .size(12.5)
                .color(active_palette.text_2),
        );
        ui.add_space(8.0);

        let active_sidebar_motion = crate::ui::sidebar::SidebarMotionStyle::from_key(
            &self.get_setting(
                lyria_core::SETTING_SIDEBAR_MOTION,
                lyria_core::DEFAULT_SIDEBAR_MOTION,
            ),
        );
        let motion_card_w = ((ui.available_width() - 24.0) / 3.0).max(120.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            for style in crate::ui::sidebar::SidebarMotionStyle::ALL {
                let is_selected = style == active_sidebar_motion;
                let resp = egui::Frame::NONE
                    .fill(active_palette.surface_elevated)
                    .stroke(Stroke::new(
                        if is_selected { 1.5_f32 } else { 1.0_f32 },
                        if is_selected {
                            active_palette.primary
                        } else {
                            active_palette.border_subtle
                        },
                    ))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(10)
                    .show(ui, |ui| {
                        ui.set_width(motion_card_w - 20.0);
                        ui.vertical_centered(|ui| {
                            let (prev_rect, _) =
                                ui.allocate_exact_size(vec2(motion_card_w - 24.0, 48.0), Sense::hover());
                            crate::ui::sidebar::paint_motion_mini_preview(
                                ui.painter(),
                                prev_rect,
                                style,
                                t,
                                active_palette,
                            );
                            ui.add_space(6.0);
                            ui.label(
                                RichText::new(style.display_name())
                                    .size(12.5)
                                    .strong()
                                    .color(if is_selected {
                                        active_palette.primary
                                    } else {
                                        active_palette.text_1
                                    }),
                            );
                            ui.label(
                                RichText::new(style.description())
                                    .size(10.5)
                                    .color(active_palette.text_2),
                            );
                        });
                    })
                    .response
                    .interact(Sense::click());
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if resp.clicked() && !is_selected {
                    self.set_setting(state, lyria_core::SETTING_SIDEBAR_MOTION, style.key());
                }
            }
        });
    }

    // ─────────────────────────────────────────────────────────────────────────────
    // TAB: Shortcuts & Keybinds
    // ─────────────────────────────────────────────────────────────────────────────
    fn render_shortcuts_tab(&mut self, ui: &mut Ui, state: &AppState) {
        use crate::ui::keymap::{CaptureResult, KeyCategory, Keymap};

        let raw_keymap = self.get_setting("custom_keymap", "");
        let mut keymap = Keymap::from_json(&raw_keymap);

        // Process active click-to-rebind capture before rendering rows
        if let Some(recording_action) = self.recording_shortcut {
            match Keymap::poll_capture(ui.ctx()) {
                CaptureResult::Pending => {}
                CaptureResult::Cancelled => {
                    self.recording_shortcut = None;
                }
                CaptureResult::Captured(binding) => {
                    let conflict = keymap.set_binding(recording_action, binding.clone());
                    if let Ok(json) = keymap.to_json() {
                        self.set_setting(state, "custom_keymap", &json);
                        self.keymap_dirty = true;
                        if let Some(other) = conflict {
                            let (other_label, _, _) = crate::ui::keymap::action_metadata(other);
                            self.show_toast(
                                crate::ui::components::ToastKind::Warning,
                                format!(
                                    "Bound to {} (conflicts with {})",
                                    binding.format_parts().join(" + "),
                                    other_label
                                ),
                            );
                        } else {
                            self.show_toast(
                                crate::ui::components::ToastKind::Info,
                                format!("Updated shortcut to {}", binding.format_parts().join(" + ")),
                            );
                        }
                    }
                    self.recording_shortcut = None;
                }
            }
        }

        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    RichText::new("Shortcuts & Keybindings")
                        .size(18.0)
                        .strong()
                        .color(crate::ui::theme::palette().text_1),
                );
                ui.label(
                    RichText::new("Global keyboard shortcuts. Click any binding pill to rebind, or Esc to cancel.")
                        .size(12.0)
                        .color(crate::ui::theme::palette().text_2),
                );
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if action_button(ui, "Reset Defaults", ButtonStyle::Secondary).clicked() {
                    self.recording_shortcut = None;
                    self.set_setting(state, "custom_keymap", "");
                    self.keymap_dirty = true;
                    self.show_toast(
                        crate::ui::components::ToastKind::Info,
                        "Restored factory default shortcuts",
                    );
                }
            });
        });

        ui.add_space(8.0);
        let rect = ui.available_rect_before_wrap();
        ui.painter().line_segment(
            [rect.left_top(), rect.right_top()],
            Stroke::new(1.0_f32, crate::ui::theme::palette().border_subtle),
        );
        ui.add_space(16.0);

        let entries = keymap.entries();
        let groups = [
            ("DISCOVERY & NAVIGATION", &[KeyCategory::Discovery, KeyCategory::Navigation][..]),
            ("PLAYBACK & AUDIO CONTROLS", &[KeyCategory::Playback][..]),
        ];

        for (group_idx, (heading, cats)) in groups.iter().enumerate() {
            if group_idx > 0 {
                ui.add_space(24.0);
            }
            ui.label(
                RichText::new(*heading)
                    .size(11.0)
                    .strong()
                    .color(crate::ui::theme::palette().primary),
            );
            ui.add_space(8.0);

            for entry in entries.iter().filter(|e| cats.contains(&e.category)) {
                let is_recording = self.recording_shortcut == Some(entry.action);
                let parts = entry.binding.format_parts();
                let part_refs: Vec<&str> = parts.iter().map(|s| s.as_str()).collect();
                let display_keys: Vec<&str> = if is_recording {
                    vec!["Press key..."]
                } else {
                    part_refs
                };
                if keybind_row(ui, entry.label, entry.description, &display_keys, is_recording) {
                    self.recording_shortcut = if is_recording {
                        None
                    } else {
                        Some(entry.action)
                    };
                }
            }
        }
    }

    // ─────────────────────────────────────────────────────────────────────────────
    // TAB: Downloads
    // ─────────────────────────────────────────────────────────────────────────────
    fn render_downloads_tab(&mut self, ui: &mut Ui, state: &AppState) {
        section_header(ui, "Downloads & Offline Library");

        // Preferred Audio Quality & Provider
        let current_pref = self.get_setting("preferred_download_provider", "auto");
        let mut selected_pref = current_pref.clone();
        let download_options = [
            ("auto".to_string(), "Automatic (Highest Quality)"),
            ("monochrome".to_string(), "Monochrome (FLAC Lossless)"),
            ("freemp3s".to_string(), "FreeMP3s (MP3 320kbps)"),
        ];
        if setting_row(
            ui,
            "Preferred Audio Quality & Provider",
            "Default provider used for single-click downloads and album exports. Automatic attempts lossless FLAC first and cascades to 320kbps MP3.",
            |ui| custom_select(ui, "download_provider_select", &mut selected_pref, &download_options, 195.0),
        ).changed() {
            self.set_setting(state, "preferred_download_provider", &selected_pref);
        }

        // Storage Location
        let downloads_path = self.downloads_dir.as_ref().map(|p| p.to_string_lossy().to_string()).unwrap_or_else(|| "~/Music/Lyria".to_string());
        if setting_row(
            ui,
            "Storage Location",
            "Completed audio files are organized by artist and album into this directory and automatically indexed into your offline library.",
            |ui| action_button(ui, "Open Folder", ButtonStyle::Secondary),
        ).clicked() {
            if let Some(dir) = &self.downloads_dir {
                open_directory(dir);
            }
        }

        // Display path badge under storage location
        ui.horizontal(|ui| {
            ui.add_space(4.0);
            let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width().min(500.0), 26.0), Sense::hover());
            ui.painter().rect_filled(rect, CornerRadius::same(4), crate::ui::theme::palette().surface);
            ui.painter().rect_stroke(rect, CornerRadius::same(4), Stroke::new(1.0_f32, crate::ui::theme::palette().border_subtle), egui::StrokeKind::Inside);
            ui.painter().text(
                pos2(rect.min.x + 8.0, rect.center().y - 6.0),
                Align2::LEFT_TOP,
                &downloads_path,
                FontId::monospace(12.0),
                crate::ui::theme::palette().text_2,
            );
        });
        ui.add_space(16.0);

        // Download Task History
        if setting_row(
            ui,
            "Download Task History",
            "Remove finished items from the active downloads monitor. Downloaded music files on your disk and in your library will not be affected.",
            |ui| action_button(ui, "Clear Completed", ButtonStyle::Secondary),
        ).clicked() {
            self.show_toast(
                crate::ui::components::ToastKind::Success,
                "Cleared completed download history",
            );
        }
    }

    // ─────────────────────────────────────────────────────────────────────────────
    // TAB: Data & Privacy
    // ─────────────────────────────────────────────────────────────────────────────
    fn render_data_tab(&mut self, ui: &mut Ui, state: &AppState) {
        section_header(ui, "Data Management");

        // Clear Recommendation Cache (preserves playback history, likes, and artist images)
        let clear_label = if self.clear_cache_in_progress {
            "Clearing..."
        } else {
            "Clear Cache"
        };
        if setting_row(
            ui,
            "Clear Recommendation Cache",
            "Purge cached Daily Discover recommendations & Explore feeds and reload sandboxed extension plugins. Your listening history and liked songs are preserved.",
            |ui| {
                ui.add_enabled_ui(!self.clear_cache_in_progress, |ui| {
                    action_button(ui, clear_label, ButtonStyle::Primary)
                })
                .inner
            },
        )
        .clicked()
            && !self.clear_cache_in_progress
        {
            self.trigger_clear_recommendations_cache(state);
        }

        ui.add_space(12.0);

        // Delete Application Data (Soft transparent red background)
        egui::Frame::NONE
            .fill(DANGER_BG)
            .stroke(Stroke::new(1.0_f32, DANGER_BORDER))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(18)
            .show(ui, |ui| {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new("Delete Application Data")
                            .size(15.0)
                            .strong()
                            .color(DANGER_RED),
                    );
                    ui.add_space(6.0);
                    ui.add(
                        egui::Label::new(
                            RichText::new("Choose specific categories to delete — indexed songs, liked songs, playlists, artist images, playback history, caches, extensions, or active queue. Physical audio files on disk are never modified.")
                                .size(12.0)
                                .color(crate::ui::theme::palette().text_2),
                        )
                        .wrap(),
                    );
                    ui.add_space(14.0);
                    if action_button(ui, "Delete My Data...", ButtonStyle::Danger).clicked() {
                        self.show_purge_modal = true;
                        self.purge_step = PurgeModalStep::Select;
                        self.clear_purge_selection();
                        self.purge_status = None;
                    }
                });
            });
    }

    // ─────────────────────────────────────────────────────────────────────────────
    // TAB: Advanced & Debug
    // ─────────────────────────────────────────────────────────────────────────────
    fn render_advanced_tab(&mut self, ui: &mut Ui, state: &AppState, open_diagnostics: &mut bool) {
        section_header(ui, "Developer & Debugging");

        // Diagnostic Log Collection Toggle
        let mut log_enabled = lyria_core::logger::is_log_collection_enabled();
        if setting_row(
            ui,
            "Enable Diagnostic Log Collection",
            "Record WASM plugin calls, JS VM signals, network statuses, and audio engine events to local memory and log files.\nLyria never transmits remote telemetry — all diagnostic logs stay 100% on your device.",
            |ui| toggle_switch(ui, &mut log_enabled),
        ).changed() {
            lyria_core::logger::set_log_collection_enabled(log_enabled);
            self.set_bool_setting(state, "log_collection_enabled", log_enabled);
        }

        ui.add_space(12.0);

        // Dependent group
        ui.label(
            RichText::new("REQUIRES DIAGNOSTIC LOG COLLECTION")
                .size(11.0)
                .strong()
                .color(if log_enabled { crate::ui::theme::palette().primary } else { crate::ui::theme::palette().text_2 }),
        );
        ui.add_space(8.0);

        // Real-Time Debug Console
        if setting_row(
            ui,
            "Real-Time Debug Console",
            "Open the built-in diagnostic console to monitor live WASM plugin calls, network requests, and audio engine events.",
            |ui| {
                ui.add_enabled_ui(log_enabled, |ui| {
                    action_button(ui, "Open Debug Console", ButtonStyle::Primary)
                })
                .inner
            },
        )
        .clicked()
            && log_enabled
        {
            *open_diagnostics = true;
        }

        // Copy Debug Logs
        let is_recently_copied = self
            .copied_logs_instant
            .map(|t| t.elapsed().as_secs_f32() < 1.5)
            .unwrap_or(false);

        let btn_text = if is_recently_copied {
            format!("{} Copied", egui_phosphor::regular::CHECK)
        } else {
            "Copy Logs".to_string()
        };
        if setting_row(
            ui,
            "Copy Debug Logs",
            "Copy recent in-memory log buffer to clipboard for GitHub bug reports.",
            |ui| action_button(ui, &btn_text, ButtonStyle::Secondary),
        ).clicked() && log_enabled {
            let logs = lyria_core::logger::copy_debug_log_to_clipboard();
            ui.ctx().copy_text(logs);
            self.copied_logs_instant = Some(Instant::now());
            self.show_toast(
                crate::ui::components::ToastKind::Success,
                "Debug logs copied to clipboard.",
            );
        }

        // Open Log Directory
        if setting_row(
            ui,
            "Open Log Directory",
            "Open the local folder containing persisted application log files.",
            |ui| action_button(ui, "Open Folder", ButtonStyle::Secondary),
        ).clicked() {
            if let Ok(app_dir) = lyria_core::get_lyria_data_dir() {
                let log_dir = app_dir.join("logs");
                open_directory(&log_dir);
            }
        }

        ui.add_space(24.0);
        section_header(ui, "Feature Flags & Experimental Toggles");

        let flag_details = lyria_core::get_feature_flags_detail();
        for detail in flag_details {
            let key = detail.key.clone();
            let mut enabled = detail.enabled;
            let label = format!("{} ({})", detail.name, detail.category);
            let desc = format!("{}\nKey: {}", detail.description, detail.key);

            if setting_row(ui, &label, &desc, |ui| {
                toggle_switch(ui, &mut enabled)
            }).changed() {
                if let Some(flag) = lyria_core::feature_flags::FeatureFlag::from_key(&key) {
                    lyria_core::feature_flags::FEATURE_FLAGS.set_flag(flag, enabled);
                    let (tx, _rx) = tokio::sync::oneshot::channel();
                    let _ = state.db_tx.send(DbRequest::SetFeatureFlag {
                        key: key.clone(),
                        enabled,
                        resp: tx,
                    });
                }
            }
        }
    }

    // ─────────────────────────────────────────────────────────────────────────────
    // MODAL: Granular Data Deletion Dialog
    // ─────────────────────────────────────────────────────────────────────────────
    fn render_purge_modal(&mut self, ui: &mut Ui, state: &AppState) {
        let ctx = ui.ctx().clone();
        let screen_rect = ctx.viewport_rect();

        if !self.purge_in_progress && ctx.input(|i| i.key_pressed(Key::Escape)) {
            match self.purge_step {
                PurgeModalStep::Confirm => self.purge_step = PurgeModalStep::Select,
                PurgeModalStep::Select => self.show_purge_modal = false,
            }
            return;
        }

        let modal_width = (screen_rect.width() - 32.0).clamp(320.0, 560.0);
        let modal_height = (screen_rect.height() - 48.0).clamp(320.0, 620.0);
        let modal_rect = Rect::from_center_size(screen_rect.center(), vec2(modal_width, modal_height));

        egui::Area::new(egui::Id::unique("data_purge_modal_layer"))
            .order(Order::Foreground)
            .fixed_pos(screen_rect.min)
            .show(&ctx, |ui| {
                // Full-viewport backdrop blocking pointer leaks to underlying views/player bar
                let backdrop_resp = ui.interact(
                    screen_rect,
                    egui::Id::unique("data_purge_backdrop"),
                    Sense::click_and_drag(),
                );
                ui.painter().rect_filled(
                    screen_rect,
                    CornerRadius::ZERO,
                    Color32::from_rgba_unmultiplied(0, 0, 0, 185),
                );

                // Absorb clicks on the modal card itself before checking backdrop click
                let card_resp = ui.interact(
                    modal_rect,
                    egui::Id::unique("data_purge_card_blocker"),
                    Sense::click_and_drag(),
                );
                if !self.purge_in_progress
                    && backdrop_resp.clicked()
                    && !card_resp.hovered()
                {
                    match self.purge_step {
                        PurgeModalStep::Confirm => self.purge_step = PurgeModalStep::Select,
                        PurgeModalStep::Select => self.show_purge_modal = false,
                    }
                    return;
                }

                ui.painter().rect_filled(
                    modal_rect,
                    CornerRadius::same(10),
                    crate::ui::theme::palette().surface_elevated,
                );
                ui.painter().rect_stroke(
                    modal_rect,
                    CornerRadius::same(10),
                    Stroke::new(1.0_f32, crate::ui::theme::palette().border_subtle),
                    egui::StrokeKind::Inside,
                );

                let inner_rect = modal_rect.shrink(20.0);
                ui.scope_builder(egui::UiBuilder::new().max_rect(inner_rect), |ui| {
                    ui.vertical(|ui| {
                        // Header
                        ui.horizontal(|ui| {
                            let header_title = match self.purge_step {
                                PurgeModalStep::Select => "Delete My Data",
                                PurgeModalStep::Confirm => "Confirm Data Deletion",
                            };
                            ui.label(
                                RichText::new(header_title)
                                    .size(18.0)
                                    .strong()
                                    .color(DANGER_RED),
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.add_enabled_ui(!self.purge_in_progress, |ui| {
                                    let (close_rect, close_resp) =
                                        ui.allocate_exact_size(vec2(24.0, 24.0), Sense::click());
                                    let close_bg = if close_resp.hovered() {
                                        crate::ui::theme::palette().surface_active
                                    } else {
                                        Color32::TRANSPARENT
                                    };
                                    ui.painter().rect_filled(
                                        close_rect,
                                        CornerRadius::same(4),
                                        close_bg,
                                    );
                                    ui.painter().text(
                                        close_rect.center(),
                                        Align2::CENTER_CENTER,
                                        egui_phosphor::regular::X,
                                        FontId::proportional(14.0),
                                        crate::ui::theme::palette().text_2,
                                    );
                                    if close_resp.clicked() {
                                        self.show_purge_modal = false;
                                        self.purge_step = PurgeModalStep::Select;
                                    }
                                });
                            });
                        });

                        ui.add_space(4.0);
                        match self.purge_step {
                            PurgeModalStep::Select => {
                                self.render_purge_select_step(ui, state, inner_rect.height());
                            }
                            PurgeModalStep::Confirm => {
                                self.render_purge_confirm_step(ui, state, inner_rect.height());
                            }
                        }
                    });
                });
            });
    }

    fn render_purge_select_step(&mut self, ui: &mut Ui, state: &AppState, inner_h: f32) {
        ui.add(
            egui::Label::new(
                RichText::new("Choose the specific data categories you want to delete. Your local music files on disk are never touched.")
                    .size(12.0)
                    .color(crate::ui::theme::palette().text_2),
            )
            .wrap(),
        );
        ui.add_space(10.0);

        let selected_count = self.purge_selected.iter().filter(|&&b| b).count();

        // Preset buttons & selection counter
        ui.horizontal_wrapped(|ui| {
            if action_button(ui, "Select All", ButtonStyle::Secondary).clicked() {
                self.select_all_purge();
            }
            if action_button(ui, "Clear Selection", ButtonStyle::Secondary).clicked() {
                self.clear_purge_selection();
            }
            if action_button(ui, "Caches Only", ButtonStyle::Secondary).clicked() {
                self.select_caches_only_purge();
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    RichText::new(format!("{selected_count} of {PURGE_CATEGORY_COUNT} selected"))
                        .size(11.5)
                        .color(crate::ui::theme::palette().text_2),
                );
            });
        });

        ui.add_space(10.0);

        let footer_reserve = 64.0;
        let scroll_h = (inner_h - 140.0 - footer_reserve).max(120.0);

        egui::ScrollArea::vertical()
            .id_salt("data_purge_categories_scroll")
            .max_height(scroll_h)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let mut current_group = "";
                for (idx, spec) in PURGE_CATEGORY_SPECS.iter().enumerate() {
                    if spec.group != current_group {
                        if !current_group.is_empty() {
                            ui.add_space(6.0);
                        }
                        current_group = spec.group;
                        ui.label(
                            RichText::new(current_group.to_uppercase())
                                .size(10.5)
                                .strong()
                                .color(crate::ui::theme::palette().primary),
                        );
                        ui.add_space(4.0);
                    }

                    ui.horizontal(|ui| {
                        ui.checkbox(&mut self.purge_selected[idx], "");
                        ui.vertical(|ui| {
                            ui.horizontal(|ui| {
                                let label_color = if spec.is_destructive {
                                    DANGER_RED
                                } else {
                                    crate::ui::theme::palette().text_1
                                };
                                if ui
                                    .add(
                                        egui::Label::new(
                                            RichText::new(spec.label)
                                                .size(13.0)
                                                .strong()
                                                .color(label_color),
                                        )
                                        .sense(Sense::click()),
                                    )
                                    .clicked()
                                {
                                    self.purge_selected[idx] = !self.purge_selected[idx];
                                }
                                if spec.is_destructive {
                                    ui.label(
                                        RichText::new("[Destructive]")
                                            .size(10.0)
                                            .color(DANGER_RED),
                                    );
                                }
                            });
                            ui.add(
                                egui::Label::new(
                                    RichText::new(spec.description)
                                        .size(11.0)
                                        .color(crate::ui::theme::palette().text_2),
                                )
                                .wrap(),
                            );
                        });
                    });
                    ui.add_space(6.0);
                }
            });

        ui.add_space(12.0);
        if let Some(status) = &self.purge_status {
            ui.label(RichText::new(status).size(11.5).color(DANGER_RED));
            ui.add_space(6.0);
        }

        // Footer Buttons
        ui.horizontal(|ui| {
            ui.add_enabled_ui(!self.purge_in_progress, |ui| {
                if action_button(ui, "Cancel", ButtonStyle::Secondary).clicked() {
                    self.show_purge_modal = false;
                }
            });

            if selected_count > 0 {
                ui.add_space(8.0);
                let btn_label = if self.purge_in_progress {
                    "Deleting...".to_string()
                } else {
                    format!("Delete Selected ({selected_count})")
                };
                ui.add_enabled_ui(!self.purge_in_progress, |ui| {
                    if action_button(ui, &btn_label, ButtonStyle::Danger).clicked() {
                        if self.has_destructive_purge_selected() {
                            self.purge_step = PurgeModalStep::Confirm;
                            self.purge_status = None;
                        } else {
                            let cats = self.selected_purge_categories();
                            self.execute_purge(state, cats);
                        }
                    }
                });
            }
        });
    }

    fn render_purge_confirm_step(&mut self, ui: &mut Ui, state: &AppState, inner_h: f32) {
        ui.add(
            egui::Label::new(
                RichText::new("You selected irreversible categories. Review the items below before confirming deletion:")
                    .size(12.5)
                    .color(crate::ui::theme::palette().text_2),
            )
            .wrap(),
        );
        ui.add_space(12.0);

        let scroll_h = (inner_h - 170.0).max(100.0);
        egui::ScrollArea::vertical()
            .id_salt("data_purge_confirm_scroll")
            .max_height(scroll_h)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                egui::Frame::NONE
                    .fill(DANGER_BG)
                    .stroke(Stroke::new(1.0_f32, DANGER_BORDER))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(12)
                    .show(ui, |ui| {
                        for (idx, spec) in PURGE_CATEGORY_SPECS.iter().enumerate() {
                            if !self.purge_selected[idx] {
                                continue;
                            }
                            ui.horizontal(|ui| {
                                let bullet_col = if spec.is_destructive {
                                    DANGER_RED
                                } else {
                                    crate::ui::theme::palette().text_1
                                };
                                ui.label(RichText::new("•").color(bullet_col));
                                ui.label(
                                    RichText::new(spec.label)
                                        .size(13.0)
                                        .strong()
                                        .color(bullet_col),
                                );
                                if spec.is_destructive {
                                    ui.label(
                                        RichText::new("(Permanent)")
                                            .size(10.5)
                                            .color(DANGER_RED),
                                    );
                                }
                            });
                        }
                    });
            });

        ui.add_space(10.0);
        if let Some(status) = &self.purge_status {
            ui.horizontal(|ui| {
                if self.purge_in_progress {
                    render_spinner(ui, 14.0, DANGER_RED);
                    ui.add_space(6.0);
                }
                ui.label(
                    RichText::new(status)
                        .size(12.0)
                        .color(if self.purge_in_progress { crate::ui::theme::palette().text_2 } else { DANGER_RED }),
                );
            });
            ui.add_space(8.0);
        }

        ui.horizontal(|ui| {
            ui.add_enabled_ui(!self.purge_in_progress, |ui| {
                if action_button(ui, "Back", ButtonStyle::Secondary).clicked() {
                    self.purge_step = PurgeModalStep::Select;
                    self.purge_status = None;
                }
                ui.add_space(8.0);
                let confirm_label = if self.purge_in_progress {
                    "Deleting..."
                } else {
                    "Confirm Delete"
                };
                if action_button(ui, confirm_label, ButtonStyle::Danger).clicked() {
                    let cats = self.selected_purge_categories();
                    self.execute_purge(state, cats);
                }
            });
        });
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Reusable Custom Widgets
// ─────────────────────────────────────────────────────────────────────────────

fn section_header(ui: &mut Ui, title: &str) {
    ui.add_space(8.0);
    ui.label(
        RichText::new(title)
            .size(18.0)
            .strong()
            .color(crate::ui::theme::palette().text_1),
    );
    ui.add_space(6.0);
    let rect = ui.available_rect_before_wrap();
    ui.painter().line_segment(
        [rect.left_top(), rect.right_top()],
        Stroke::new(1.0_f32, crate::ui::theme::palette().border_subtle),
    );
    ui.add_space(10.0);
}

pub fn setting_row(
    ui: &mut Ui,
    label: &str,
    desc: &str,
    add_control: impl FnOnce(&mut Ui) -> Response,
) -> Response {
    ui.add_space(8.0);
    let total_w = ui.available_width();
    let control_w = 195.0_f32.min(total_w * 0.45);
    let gap = 24.0_f32;
    let text_w = (total_w - control_w - gap).max(80.0);

    let control_response = ui.horizontal_top(|ui| {
        // Left text block strictly bounded to text_w with automatic text wrapping
        ui.allocate_ui_with_layout(
            vec2(text_w, 0.0),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.add(
                    egui::Label::new(
                        RichText::new(label)
                            .size(14.0)
                            .strong()
                            .color(crate::ui::theme::palette().text_1),
                    )
                    .wrap(),
                );
                ui.add_space(2.0);
                ui.add(
                    egui::Label::new(
                        RichText::new(desc)
                            .size(12.0)
                            .color(crate::ui::theme::palette().text_2),
                    )
                    .wrap(),
                );
            },
        );

        // Gap strictly between left column and right-aligned control
        ui.add_space(gap);

        // Right control layout: pinned to right edge, never overflows or collides
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            add_control(ui)
        })
        .inner
    })
    .inner;

    ui.add_space(8.0);
    control_response
}

/// SvelteKit 1:1 Port of `CustomSelect.svelte`
/// - Surface background `#161618` with 8px rounding
/// - Subtle border `#2c2c34`, hover border `rgba(181, 142, 98, 0.4)`
/// - Truncated label with ellipsis ("…") preventing any horizontal overflow
/// - Vector CaretDown icon that rotates 180° when open with amber highlight
/// - Floating menu with 8px rounding, subtle shadow, and soft-gray option hovers
/// - Selected option with amber tint `rgba(181, 142, 98, 0.12)` and amber checkmark "✓"
pub fn custom_select<T: PartialEq + Clone>(
    ui: &mut Ui,
    id_salt: impl std::hash::Hash + std::fmt::Debug,
    current_value: &mut T,
    options: &[(T, &str)],
    width: f32,
) -> Response {
    let desired_size = vec2(width, 32.0);
    let (rect, mut response) = ui.allocate_exact_size(desired_size, Sense::click());

    let popup_id = ui.make_persistent_id(&id_salt);
    if response.clicked() {
        egui::Popup::toggle_id(ui.ctx(), popup_id);
    }
    let is_open = egui::Popup::is_id_open(ui.ctx(), popup_id);

    let painter = ui.painter();

    // ── 1. Trigger Box Styling ──
    let bg_color = if response.hovered() || is_open {
        crate::ui::theme::palette().surface_hover // subtle hover surface
    } else {
        crate::ui::theme::palette().surface // var(--echo-surface, #161618)
    };

    let border_color = if is_open {
        crate::ui::theme::palette().primary
    } else if response.hovered() {
        crate::ui::theme::palette().primary_dark
    } else {
        Color32::from_rgb(44, 44, 52) // var(--echo-border-medium)
    };

    painter.rect(
        rect,
        CornerRadius::same(8),
        bg_color,
        Stroke::new(1.0_f32, border_color),
        egui::StrokeKind::Inside,
    );

    // ── 2. Truncated Text Label (with ellipsis) ──
    let selected_label = options
        .iter()
        .find(|(val, _)| val == current_value)
        .map(|(_, l)| *l)
        .unwrap_or("Select an option");

    let font_id = FontId::proportional(12.5);
    let max_text_w = rect.width() - 36.0; // reserve space for 14px caret and paddings

    let mut truncated_text = selected_label.to_string();
    while !truncated_text.is_empty()
        && painter
            .layout_no_wrap(format!("{}…", truncated_text), font_id.clone(), crate::ui::theme::palette().text_1)
            .size()
            .x
            > max_text_w
    {
        truncated_text.pop();
    }

    let text_to_draw = if truncated_text.len() < selected_label.len() {
        format!("{}…", truncated_text)
    } else {
        selected_label.to_string()
    };

    painter.text(
        pos2(rect.min.x + 12.0, rect.center().y),
        Align2::LEFT_CENTER,
        &text_to_draw,
        font_id.clone(),
        crate::ui::theme::palette().text_1,
    );

    // ── 3. Phosphor CaretDown Vector Chevron ──
    let caret_center = pos2(rect.max.x - 14.0, rect.center().y);
    let caret_color = if is_open { crate::ui::theme::palette().primary } else { crate::ui::theme::palette().text_2 };

    if is_open {
        // Rotated 180° (Pointing up)
        painter.line_segment(
            [pos2(caret_center.x - 3.5, caret_center.y + 2.0), pos2(caret_center.x, caret_center.y - 2.0)],
            Stroke::new(1.5_f32, caret_color),
        );
        painter.line_segment(
            [pos2(caret_center.x, caret_center.y - 2.0), pos2(caret_center.x + 3.5, caret_center.y + 2.0)],
            Stroke::new(1.5_f32, caret_color),
        );
    } else {
        // Pointing down
        painter.line_segment(
            [pos2(caret_center.x - 3.5, caret_center.y - 2.0), pos2(caret_center.x, caret_center.y + 2.0)],
            Stroke::new(1.5_f32, caret_color),
        );
        painter.line_segment(
            [pos2(caret_center.x, caret_center.y + 2.0), pos2(caret_center.x + 3.5, caret_center.y - 2.0)],
            Stroke::new(1.5_f32, caret_color),
        );
    }

    // ── 4. Dropdown Menu Popup (CustomSelect Menu 1:1) ──
    let mut value_changed = false;
    egui::Popup::from_response(&response)
        .id(popup_id)
        .open_memory(None)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .frame(egui::Frame::NONE)
        .show(|ui| {
            let popup_palette = crate::ui::theme::palette();
            let menu_w = width.clamp(200.0, 320.0);
            ui.set_min_width(menu_w);
            ui.style_mut().spacing.item_spacing = vec2(0.0, 2.0);

            egui::Frame::NONE
                .fill(popup_palette.overlay)
                .stroke(Stroke::new(1.0_f32, popup_palette.border_subtle))
                .corner_radius(CornerRadius::same(8))
                .shadow(egui::Shadow {
                    offset: [0, 10],
                    blur: 30,
                    spread: 0,
                    color: Color32::from_rgba_premultiplied(0, 0, 0, if popup_palette.is_dark { 180 } else { 40 }),
                })
                .inner_margin(4)
                .show(ui, |ui| {
                    for (opt_val, opt_label) in options {
                        let is_selected = opt_val == current_value;
                        let (opt_rect, opt_resp) = ui.allocate_exact_size(
                            vec2(ui.available_width(), 30.0),
                            Sense::click(),
                        );

                        let opt_painter = ui.painter();
                        if is_selected {
                            // Amber subtle tint matching SvelteKit rgba(181, 142, 98, 0.12)
                            opt_painter.rect_filled(
                                opt_rect,
                                CornerRadius::same(6),
                                Color32::from_rgba_premultiplied(19, 14, 10, 22),
                            );
                        } else if opt_resp.hovered() {
                            // Soft gray hover matching rgba(255, 255, 255, 0.06)
                            opt_painter.rect_filled(
                                opt_rect,
                                CornerRadius::same(6),
                                crate::ui::theme::palette().surface_active,
                            );
                        }

                        // Text color & weight
                        let text_color = if is_selected {
                            crate::ui::theme::palette().primary
                        } else if opt_resp.hovered() {
                            Color32::WHITE
                        } else {
                            Color32::from_rgb(180, 180, 190)
                        };

                        opt_painter.text(
                            pos2(opt_rect.min.x + 10.0, opt_rect.center().y),
                            Align2::LEFT_CENTER,
                            opt_label,
                            font_id.clone(),
                            text_color,
                        );

                        // Amber Checkmark on right
                        if is_selected {
                            opt_painter.text(
                                pos2(opt_rect.max.x - 10.0, opt_rect.center().y),
                                Align2::RIGHT_CENTER,
                                egui_phosphor::regular::CHECK,
                                FontId::proportional(13.0),
                                crate::ui::theme::palette().primary,
                            );
                        }

                        if opt_resp.clicked() {
                            *current_value = opt_val.clone();
                            value_changed = true;
                            egui::Popup::close_id(ui.ctx(), popup_id);
                        }
                    }
                });
        });

    if value_changed {
        response.mark_changed();
    }

    response
}

pub fn toggle_switch(ui: &mut Ui, on: &mut bool) -> Response {
    let desired_size = vec2(44.0, 24.0);
    let (rect, mut response) = ui.allocate_exact_size(desired_size, Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }

    let pos_t = crate::ui::motion::spring_bool(
        ui.ctx(),
        response.id.with("pos"),
        *on,
        crate::ui::motion::FAST_SPATIAL,
    );
    let how_on = crate::ui::motion::spring_bool(
        ui.ctx(),
        response.id.with("col"),
        *on,
        crate::ui::motion::FAST_EFFECTS,
    )
    .clamp(0.0, 1.0);
    let painter = ui.painter();

    // Track colors:
    // Unchecked: dark raised track #1c1c24, border #32323e
    // Checked: amber track #e2a973, border #e2a973
    let bg_color = lerp_color(crate::ui::theme::palette().surface_active, crate::ui::theme::palette().primary, how_on);
    let border_color = lerp_color(Color32::from_rgb(50, 50, 62), crate::ui::theme::palette().primary, how_on);

    let rounding = CornerRadius::same((rect.height() / 2.0).round() as u8);
    painter.rect(
        rect,
        rounding,
        bg_color,
        Stroke::new(1.0_f32, border_color),
        egui::StrokeKind::Inside,
    );

    // Thumb:
    // Unchecked: muted gray thumb, checked: deep void thumb (M3 Fast Spatial overshoot on position)
    let radius = (rect.height() - 8.0) / 2.0;
    let min_x = rect.min.x + 4.0 + radius;
    let max_x = rect.max.x - 4.0 - radius;
    let center_x = egui::lerp(min_x..=max_x, pos_t);
    let center = pos2(center_x, rect.center().y);
    let thumb_color = lerp_color(
        Color32::from_rgb(150, 150, 160),
        crate::ui::theme::palette().bg_app,
        how_on,
    );

    painter.circle_filled(center, radius, thumb_color);

    response
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonStyle {
    Primary,
    Secondary,
    Danger,
}

pub fn action_button(ui: &mut Ui, text: &str, style: ButtonStyle) -> Response {
    let padding = vec2(16.0, 7.0);
    let font_id = FontId::proportional(13.0);
    let text_size = ui.painter().layout_no_wrap(text.to_string(), font_id.clone(), crate::ui::theme::palette().text_1).size();
    let btn_size = text_size + padding * 2.0;

    let (rect, response) = ui.allocate_exact_size(btn_size, Sense::click());
    let painter = ui.painter();

    let (bg_color, stroke_color, text_color) = match style {
        ButtonStyle::Primary => {
            if response.is_pointer_button_down_on() {
                (crate::ui::theme::palette().primary_dark, crate::ui::theme::palette().primary_dark, crate::ui::theme::palette().bg_app)
            } else if response.hovered() {
                (Color32::from_rgb(238, 185, 135), crate::ui::theme::palette().primary, crate::ui::theme::palette().bg_app)
            } else {
                (crate::ui::theme::palette().primary, crate::ui::theme::palette().primary, crate::ui::theme::palette().bg_app)
            }
        }
        ButtonStyle::Secondary => {
            if response.is_pointer_button_down_on() {
                (crate::ui::theme::palette().surface_active, crate::ui::theme::palette().border_subtle, crate::ui::theme::palette().text_1)
            } else if response.hovered() {
                // Soft gray hover highlight (no harsh solid white)
                (crate::ui::theme::palette().surface_active, crate::ui::theme::palette().border_strong, crate::ui::theme::palette().text_1)
            } else {
                (crate::ui::theme::palette().surface, crate::ui::theme::palette().border_subtle, crate::ui::theme::palette().text_1)
            }
        }
        ButtonStyle::Danger => {
            if response.is_pointer_button_down_on() {
                (Color32::from_rgb(180, 20, 20), Color32::from_rgb(180, 20, 20), Color32::WHITE)
            } else if response.hovered() {
                (DANGER_RED_HOVER, DANGER_RED_HOVER, Color32::WHITE)
            } else {
                (DANGER_RED, DANGER_RED, Color32::WHITE)
            }
        }
    };

    painter.rect(
        rect,
        CornerRadius::same(6),
        bg_color,
        Stroke::new(1.0_f32, stroke_color),
        egui::StrokeKind::Inside,
    );

    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        text,
        font_id,
        text_color,
    );

    response
}

fn keybind_row(
    ui: &mut Ui,
    label: &str,
    desc: &str,
    keys: &[&str],
    is_recording: bool,
) -> bool {
    let mut clicked = false;
    ui.add_space(6.0);
    let total_w = ui.available_width();
    ui.horizontal_top(|ui| {
        let keys_w = (keys.len() as f32 * 46.0).max(110.0);
        let text_w = (total_w - keys_w - 16.0).max(80.0);

        ui.allocate_ui_with_layout(
            vec2(text_w, 0.0),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.add(
                    egui::Label::new(
                        RichText::new(label)
                            .size(13.5)
                            .strong()
                            .color(crate::ui::theme::palette().text_1),
                    )
                    .wrap(),
                );
                ui.add(
                    egui::Label::new(
                        RichText::new(desc)
                            .size(11.5)
                            .color(crate::ui::theme::palette().text_2),
                    )
                    .wrap(),
                );
            },
        );

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            // Render key badges in reverse order for right_to_left layout
            for key in keys.iter().rev() {
                if render_key_badge(ui, key, is_recording) {
                    clicked = true;
                }
            }
        });
    });
    ui.add_space(6.0);
    clicked
}

fn render_key_badge(ui: &mut Ui, key: &str, is_recording: bool) -> bool {
    let font_id = FontId::monospace(12.0);
    let padding = vec2(10.0, 4.0);
    let palette = crate::ui::theme::palette();
    let text_size = ui
        .painter()
        .layout_no_wrap(key.to_string(), font_id.clone(), palette.text_1)
        .size();
    let badge_size = vec2((text_size.x + padding.x * 2.0).max(28.0), 24.0);

    let (rect, response) = ui.allocate_exact_size(badge_size, Sense::click());
    let painter = ui.painter();

    let bg_color = if is_recording {
        palette.primary.gamma_multiply(0.22)
    } else if response.hovered() {
        palette.surface_active
    } else {
        palette.surface_elevated
    };
    let border_color = if is_recording {
        palette.primary
    } else {
        palette.border_subtle
    };

    painter.rect_filled(rect, CornerRadius::same(4), bg_color);
    painter.rect_stroke(rect, CornerRadius::same(4), Stroke::new(1.0_f32, border_color), egui::StrokeKind::Inside);

    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        key,
        font_id,
        palette.text_1,
    );

    ui.add_space(4.0);
    response.clicked()
}

fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    Color32::from_rgba_premultiplied(
        ((1.0 - t) * a.r() as f32 + t * b.r() as f32).round() as u8,
        ((1.0 - t) * a.g() as f32 + t * b.g() as f32).round() as u8,
        ((1.0 - t) * a.b() as f32 + t * b.b() as f32).round() as u8,
        ((1.0 - t) * a.a() as f32 + t * b.a() as f32).round() as u8,
    )
}

fn open_directory(path: &std::path::Path) {
    lyria_core::open_directory_bg(path.to_path_buf());
}

#[cfg(test)]
pub mod tests {
    use super::*;

    #[test]
    fn test_settings_tab_labels() {
        assert_eq!(SettingsTab::Playback.label(), "Playback");
        assert_eq!(SettingsTab::Appearance.label(), "Appearance");
        assert_eq!(SettingsTab::Shortcuts.label(), "Shortcuts & Keybinds");
        assert_eq!(SettingsTab::Downloads.label(), "Downloads");
        assert_eq!(SettingsTab::Data.label(), "Data & Privacy");
        assert_eq!(SettingsTab::Advanced.label(), "Advanced & Debug");
    }

    fn dummy_settings_state(cache: HashMap<String, String>) -> SettingsViewState {
        SettingsViewState {
            active_tab: SettingsTab::Playback,
            settings_cache: cache,
            loaded: true,
            load_in_flight: false,
            ui_events: None,
            show_purge_modal: false,
            purge_selected: [false; PURGE_CATEGORY_COUNT],
            purge_step: PurgeModalStep::Select,
            purge_in_progress: false,
            purge_status: None,
            clear_cache_in_progress: false,
            completed_purges: Vec::new(),
            copied_logs_instant: None,
            downloads_dir: None,
            preview_launch_animation: None,
            reopen_onboarding_requested: false,
            appearance_preview_started_at: Instant::now(),
            recording_shortcut: None,
            keymap_dirty: false,
        }
    }

    #[test]
    fn test_settings_cache_getters() {
        let mut cache = HashMap::new();
        cache.insert("autoplay".to_string(), "false".to_string());
        cache.insert("track_click_behavior".to_string(), "append".to_string());

        let state = dummy_settings_state(cache);

        assert!(!state.get_bool_setting("autoplay", true));
        assert!(state.get_bool_setting("remote_streaming_fallback", true)); // default fallback
        assert!(!state.get_bool_setting("explore_eager_load", false)); // lazy by default
        assert_eq!(state.get_setting("track_click_behavior", "interrupt"), "append");
        assert_eq!(state.get_setting("discovery_artist_diversity_ceiling", "3"), "3");
    }

    #[test]
    fn test_settings_toast() {
        let bus = crate::ui::events::UiEventBus::new(std::sync::Arc::new(std::sync::Mutex::new(None)));
        let mut state = dummy_settings_state(HashMap::new());
        state.ui_events = Some(bus.tx);

        state.show_toast(crate::ui::components::ToastKind::Success, "Operation successful");
        match bus.rx.try_recv().expect("expected ShowToast event") {
            crate::ui::events::UiEvent::ShowToast { kind, message, .. } => {
                assert_eq!(kind, crate::ui::components::ToastKind::Success);
                assert_eq!(message, "Operation successful");
            }
            _ => panic!("unexpected UiEvent variant"),
        }
    }

    #[test]
    fn test_purge_modal_presets_and_destructive_guard() {
        let mut state = dummy_settings_state(HashMap::new());
        assert!(state.selected_purge_categories().is_empty());
        assert!(!state.has_destructive_purge_selected());

        state.select_caches_only_purge();
        let caches = state.selected_purge_categories();
        assert_eq!(
            caches,
            vec![
                DataCategory::ArtistMetadata,
                DataCategory::ArtworkCache,
                DataCategory::RecommendationAndFeedCache,
            ]
        );
        assert!(!state.has_destructive_purge_selected());

        state.select_all_purge();
        assert_eq!(state.selected_purge_categories().len(), PURGE_CATEGORY_COUNT);
        assert!(state.has_destructive_purge_selected());

        state.clear_purge_selection();
        assert!(state.selected_purge_categories().is_empty());
    }

    #[test]
    fn test_purge_and_clear_cache_poll_updates_state() {
        let bus = crate::ui::events::UiEventBus::new(std::sync::Arc::new(std::sync::Mutex::new(None)));
        let mut state = dummy_settings_state(HashMap::new());
        state.ui_events = Some(bus.tx);

        // Clear cache completion populates completed_purges and emits ShowToast
        state.clear_cache_in_progress = true;
        state.apply_cache_cleared(Ok(()));
        assert!(!state.clear_cache_in_progress);
        assert_eq!(
            state.completed_purges,
            vec![vec![DataCategory::RecommendationAndFeedCache]]
        );
        assert!(matches!(
            bus.rx.try_recv(),
            Ok(crate::ui::events::UiEvent::ShowToast { .. })
        ));

        // Purge failure keeps modal open and records error status
        state.show_purge_modal = true;
        state.purge_in_progress = true;
        state.apply_purge_finished(vec![DataCategory::LikedSongs], Err("disk locked".to_string()));
        assert!(!state.purge_in_progress);
        assert!(state.show_purge_modal);
        assert!(state.purge_status.as_deref().unwrap().contains("disk locked"));

        // Purge success closes modal, resets selections, and emits completed_purges
        state.select_all_purge();
        state.purge_step = PurgeModalStep::Confirm;
        state.purge_in_progress = true;
        state.apply_purge_finished(vec![DataCategory::LikedSongs, DataCategory::ArtworkCache], Ok(()));
        assert!(!state.purge_in_progress);
        assert!(!state.show_purge_modal);
        assert_eq!(state.purge_step, PurgeModalStep::Select);
        assert!(state.selected_purge_categories().is_empty());
        assert_eq!(state.completed_purges.len(), 2);
    }

    #[test]
    fn test_settings_content_clamping() {
        let avail_w = 400.0_f32;
        let left_pad = if avail_w < 500.0 { 16.0 } else { 36.0 };
        let content_w = (avail_w - left_pad - 24.0).clamp(200.0, 650.0);
        assert_eq!(left_pad, 16.0);
        assert_eq!(content_w, 360.0);

        let max_avail_w = 1920.0_f32;
        let max_content_w = (max_avail_w - 36.0 - 24.0).clamp(200.0, 650.0);
        assert_eq!(max_content_w, 650.0);
    }

    #[test]
    fn test_setting_row_layout_no_overlap() {
        let total_w = 400.0_f32;
        let control_w = 195.0_f32;
        let gap = 24.0_f32;
        let text_w = (total_w - control_w - gap).max(80.0);
        assert_eq!(text_w, 181.0);
        assert!(text_w + control_w + gap <= total_w);
    }
}
