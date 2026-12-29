#[cfg(target_os = "windows")]
use raw_window_handle::HasWindowHandle;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use egui::{CentralPanel, Panel};
use lyria_core::{AppEventReceivers, AppState};

use crate::ui::events::{UiEvent, UiEventBus, UiEventSender};
use crate::ui::queue::render_queue_view;
use crate::ui::theme;
use crate::ui::{
    render_downloads_view, render_explore_view, render_extensions_view, render_home_view,
    render_right_drawer, render_sidebar, render_window_chrome, ActiveTab, ArtworkCache,
    DiagnosticsView, DownloadsIcons, DownloadsViewState, ExploreIcons, ExploreState,
    ExtensionsIcons, ExtensionsViewState, HomeIcons, HomeViewState, LaunchAnimationPreset,
    LaunchAnimationState, LibraryViewState, OnboardingCompletion, OnboardingState,
    PlayerBarIcons, PlayerBarState, RemoteImageCache, RightDrawerState, SeekbarState,
    SettingsViewState, SidebarIcons, SidebarMotionStyle, VirtualizedTrackTable,
    render_floating_player_bar,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppMode {
    Onboarding,
    Launching,
    Ready,
}

pub struct LyriaApp {
    pub state: AppState,
    event_receivers: AppEventReceivers,
    ui_event_tx: UiEventSender,
    ui_event_rx: crossbeam_channel::Receiver<UiEvent>,
    pub active_tab: ActiveTab,
    pub sidebar_expanded: bool,
    pub sidebar_icons: SidebarIcons,
    pub player_icons: PlayerBarIcons,
    pub artwork_cache: ArtworkCache,
    pub player_bar_state: PlayerBarState,
    pub seekbar_state: SeekbarState,
    pub track_table: VirtualizedTrackTable,
    pub library_state: LibraryViewState,
    pub right_drawer_state: RightDrawerState,
    diagnostics_open: Arc<AtomicBool>,
    diagnostics_view: Arc<Mutex<DiagnosticsView>>,
    diagnostics_icon: Option<Arc<egui::IconData>>,
    pub settings_state: SettingsViewState,
    pub keymap: crate::ui::keymap::Keymap,
    pub home_icons: HomeIcons,
    pub home_state: HomeViewState,
    pub explore_icons: ExploreIcons,
    pub explore_state: ExploreState,
    pub explore_image_cache: RemoteImageCache,
    pub extensions_icons: ExtensionsIcons,
    pub extensions_state: ExtensionsViewState,
    pub downloads_icons: DownloadsIcons,
    pub downloads_state: DownloadsViewState,
    pub volume: f32,
    pub is_muted: bool,
    library_loading: bool,
    library_generation: u64,
    pub toasts: crate::ui::components::ToastManager,
    last_cleared_queue: Option<(Vec<lyria_core::queue::QueueTrack>, usize)>,
    resolving_track_id: Option<String>,
    pub app_mode: AppMode,
    app_icon_texture: Option<egui::TextureHandle>,
    launch_animation: Option<LaunchAnimationState>,
    onboarding_state: Option<OnboardingState>,
    onboarding_scan_in_flight: bool,
}

impl LyriaApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        state: AppState,
        event_receivers: AppEventReceivers,
    ) -> Self {
        theme::init_fonts(&cc.egui_ctx);
        theme::apply_theme(
            &cc.egui_ctx,
            theme::ThemeId::from_key(&state.startup_config.app_theme),
        );
        let ui_bus = UiEventBus::new(state.ui_wake_callback.clone());
        let ui_event_tx = ui_bus.tx;
        let ui_event_rx = ui_bus.rx;

        let sidebar_icons = SidebarIcons::new(&cc.egui_ctx);
        let player_icons = PlayerBarIcons::new(&cc.egui_ctx);
        let artwork_cache = ArtworkCache::default();
        let player_bar_state = PlayerBarState::new(&state, &ui_event_tx);
        let settings_state = SettingsViewState::new(&state, &ui_event_tx);
        let home_icons = HomeIcons::new(&cc.egui_ctx);
        let home_state = HomeViewState::new(&state, &ui_event_tx);
        let library_state = LibraryViewState::new(&state, &ui_event_tx);
        let explore_icons = ExploreIcons::new(&cc.egui_ctx);
        let mut explore_state = ExploreState::default();
        explore_state.set_ui_events(&ui_event_tx);
        let explore_image_cache = RemoteImageCache::default();
        let extensions_icons = ExtensionsIcons::new(&cc.egui_ctx);
        let extensions_state = ExtensionsViewState::new(&state, &ui_event_tx);
        let downloads_icons = DownloadsIcons::new(&cc.egui_ctx);
        let downloads_state = DownloadsViewState::new(&state, &ui_event_tx);
        let mut right_drawer_state = RightDrawerState::new();
        right_drawer_state.queue.set_ui_events(&ui_event_tx);
        right_drawer_state.lyrics.set_ui_events(&ui_event_tx);

        // Initiate background load of local library tracks via WAL read pool + UiEvent
        {
            let state_clone = state.clone();
            let ev_tx = ui_event_tx.clone();
            state.tokio_handle.spawn(async move {
                let res = lyria_core::get_local_tracks(&state_clone, 100_000, 0).await;
                ev_tx.send(UiEvent::LibraryLoaded(res));
            });
        }

        // Attach OS media controls (MPRIS / SMTC / NowPlaying) now that the window handle exists
        #[cfg(target_os = "windows")]
        let hwnd = cc.window_handle().ok().and_then(|h| match h.as_raw() {
            raw_window_handle::RawWindowHandle::Win32(win32) => Some(win32.hwnd.get()),
            _ => None,
        });
        #[cfg(not(target_os = "windows"))]
        let hwnd: Option<isize> = None;

        let ui_ctx = cc.egui_ctx.clone();
        let ui_callback: lyria_core::audio::MediaUiCallback = std::sync::Arc::new(move |action| {
            match action {
                lyria_core::audio::MediaUiAction::Repaint => {
                    ui_ctx.request_repaint();
                }
                lyria_core::audio::MediaUiAction::Focus => {
                    ui_ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                    ui_ctx.request_repaint();
                }
                lyria_core::audio::MediaUiAction::Close => {
                    ui_ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        });
        let wake_ctx = cc.egui_ctx.clone();
        state.set_ui_wake_callback(std::sync::Arc::new(move || {
            wake_ctx.request_repaint();
        }));

        let _ = state.audio_tx.send(lyria_core::audio::AudioCommand::AttachMediaControls {
            hwnd,
            state: state.clone(),
            ui_callback: Some(ui_callback),
        });

        let resolving_track_id = state
            .resolving_track_id
            .lock()
            .ok()
            .and_then(|g| g.clone());

        let icon_img = image::load_from_memory(include_bytes!("../assets/icons/icon.png")).ok();
        let diagnostics_icon = icon_img.as_ref().map(|img| {
            let rgba = img.to_rgba8();
            let (width, height) = rgba.dimensions();
            Arc::new(egui::IconData {
                rgba: rgba.into_raw(),
                width,
                height,
            })
        });
        let app_icon_texture = icon_img.as_ref().map(|img| {
            let rgba = img.to_rgba8();
            let size = [rgba.width() as usize, rgba.height() as usize];
            let color_image = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
            cc.egui_ctx.load_texture("lyria_app_icon", color_image, egui::TextureOptions::LINEAR)
        });

        let active_tab = match state.startup_config.default_start_tab.as_str() {
            "home" => ActiveTab::Home,
            "explore" => ActiveTab::Explore,
            _ => ActiveTab::Library,
        };

        let anim_preset = LaunchAnimationPreset::from_key(&state.startup_config.launch_animation);
        let (app_mode, launch_animation, onboarding_state) = if !state.startup_config.onboarding_completed {
            (
                AppMode::Onboarding,
                None,
                Some(
                    OnboardingState::new(&state, &settings_state.settings_cache, false)
                        .with_ui_events(&ui_event_tx),
                ),
            )
        } else if anim_preset != LaunchAnimationPreset::None {
            (
                AppMode::Launching,
                Some(LaunchAnimationState::new(anim_preset)),
                None,
            )
        } else {
            (AppMode::Ready, None, None)
        };

        Self {
            state,
            event_receivers,
            ui_event_tx,
            ui_event_rx,
            active_tab,
            sidebar_expanded: false,
            sidebar_icons,
            player_icons,
            artwork_cache,
            player_bar_state,
            seekbar_state: SeekbarState::default(),
            track_table: VirtualizedTrackTable::default(),
            library_state,
            right_drawer_state,
            diagnostics_open: Arc::new(AtomicBool::new(false)),
            diagnostics_view: Arc::new(Mutex::new(DiagnosticsView::default())),
            diagnostics_icon,
            settings_state,
            keymap: crate::ui::keymap::Keymap::defaults(),
            home_icons,
            home_state,
            explore_icons,
            explore_state,
            explore_image_cache,
            extensions_icons,
            extensions_state,
            downloads_icons,
            downloads_state,
            volume: 1.0,
            is_muted: false,
            library_loading: true,
            library_generation: 1,
            toasts: crate::ui::components::ToastManager::default(),
            last_cleared_queue: None,
            resolving_track_id,
            app_mode,
            app_icon_texture,
            launch_animation,
            onboarding_state,
            onboarding_scan_in_flight: false,
        }
    }

    fn dispatch_global_shortcuts(&mut self, ctx: &egui::Context) {
        use crate::ui::keymap::KeyAction;
        use lyria_core::audio::AudioCommand;

        let Some(action) = self.keymap.poll_action(ctx) else {
            return;
        };

        match action {
            KeyAction::PlayPause => {
                let is_playing = self
                    .state
                    .shared_audio
                    .is_playing
                    .load(std::sync::atomic::Ordering::Relaxed);
                let cmd = if is_playing {
                    AudioCommand::Pause
                } else {
                    AudioCommand::Play
                };
                let _ = self.state.audio_tx.send(cmd);
            }
            KeyAction::SeekBack | KeyAction::SeekForward => {
                let pos_secs = self
                    .state
                    .shared_audio
                    .position_ms
                    .load(std::sync::atomic::Ordering::Relaxed) as f64
                    / 1000.0;
                let duration_secs = self
                    .state
                    .shared_audio
                    .duration_ms
                    .load(std::sync::atomic::Ordering::Relaxed) as f64
                    / 1000.0;
                let delta = if action == KeyAction::SeekBack {
                    -5.0
                } else {
                    5.0
                };
                let target = if duration_secs > 0.0 {
                    (pos_secs + delta).clamp(0.0, duration_secs)
                } else {
                    (pos_secs + delta).max(0.0)
                };
                let _ = self.state.audio_tx.send(AudioCommand::Seek(target));
            }
            KeyAction::PrevTrack => {
                lyria_core::playback::skip_prev_in_queue(&self.state);
            }
            KeyAction::NextTrack => {
                lyria_core::playback::skip_next_in_queue(&self.state);
            }
            KeyAction::VolumeUp | KeyAction::VolumeDown => {
                let delta = if action == KeyAction::VolumeUp {
                    0.05
                } else {
                    -0.05
                };
                let new_vol = (self.volume + delta).clamp(0.0, 1.0);
                self.volume = new_vol;
                if action == KeyAction::VolumeUp && self.is_muted {
                    self.is_muted = false;
                    let _ = self.state.audio_tx.send(AudioCommand::SetMute(false));
                }
                let _ = self.state.audio_tx.send(AudioCommand::SetVolume(new_vol));
            }
            KeyAction::ToggleShuffle => {
                let current_shuffle = self
                    .state
                    .queue
                    .lock()
                    .ok()
                    .map(|q| q.mode == lyria_core::queue::QueueMode::Shuffle)
                    .unwrap_or(false);
                let _ = lyria_core::playback::set_shuffle(&self.state, !current_shuffle);
            }
            KeyAction::CycleRepeat => {
                lyria_core::playback::cycle_repeat_mode(&self.state);
            }
            KeyAction::RefreshRecommendations => {
                self.home_state.refresh_all(&self.state);
                if self.active_tab == ActiveTab::Explore {
                    self.explore_state.refresh_feed(&self.state, true);
                }
            }
            KeyAction::Search => {
                // Reserved for the dedicated Command Palette (Ctrl+K).
                tracing::debug!("Command Palette shortcut triggered (reserved)");
            }
            KeyAction::Escape => {
                if self.player_bar_state.fullscreen_open {
                    self.player_bar_state.fullscreen_open = false;
                } else if self.right_drawer_state.is_open {
                    self.right_drawer_state.close(&mut self.library_state);
                }
            }
        }
        ctx.request_repaint();
    }

    #[allow(dead_code)]
    pub fn refresh_library(&mut self) {
        self.library_loading = true;
        let state_clone = self.state.clone();
        let ev_tx = self.ui_event_tx.clone();
        self.state.tokio_handle.spawn(async move {
            let res = lyria_core::get_local_tracks(&state_clone, 100_000, 0).await;
            ev_tx.send(UiEvent::LibraryLoaded(res));
        });
    }
}

impl eframe::App for LyriaApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();

        // 0. Drain playback UI events (stream resolution status & error toasts)
        let mut had_playback_event = false;
        while let Ok(event) = self.event_receivers.playback_event_rx.try_recv() {
            had_playback_event = true;
            match event {
                lyria_core::PlaybackUiEvent::ResolvingChanged(id) => {
                    self.resolving_track_id = id;
                }
                lyria_core::PlaybackUiEvent::Error { title, message } => {
                    let formatted = if title.trim().is_empty() {
                        message
                    } else {
                        format!("{title}: {message}")
                    };
                    self.toasts.error(formatted);
                }
                lyria_core::PlaybackUiEvent::Notice(msg) => {
                    self.toasts.info(msg);
                }
                lyria_core::PlaybackUiEvent::QueueCleared {
                    previous_tracks,
                    previous_position,
                } => {
                    self.last_cleared_queue = Some((previous_tracks, previous_position));
                    self.toasts.show_with_action(
                        crate::ui::components::ToastKind::Info,
                        "Cleared queue",
                        Some(crate::ui::components::ToastAction::UndoClearQueue),
                    );
                }
            }
        }
        if had_playback_event {
            ctx.request_repaint();
        }

        // 0b. Drain audio engine events (device disconnects, decode/seek errors, track transitions)
        let mut had_audio_event = false;
        while let Ok(event) = self.event_receivers.audio_event_rx.try_recv() {
            had_audio_event = true;
            match event {
                lyria_core::audio::AudioEvent::DeviceDisconnected => {
                    tracing::warn!("Audio output device disconnected");
                    lyria_core::telemetry::record_error("audio", "Audio output device disconnected");
                    self.toasts.error("Audio output device disconnected");
                }
                lyria_core::audio::AudioEvent::Error(msg) => {
                    tracing::warn!("Audio engine error: {msg}");
                    lyria_core::telemetry::record_error("audio", &msg);
                    self.toasts.error(format!("Audio error: {msg}"));
                }
                lyria_core::audio::AudioEvent::TrackAdvanced => {
                    lyria_core::playback::on_track_advanced(&self.state);
                }
                lyria_core::audio::AudioEvent::TrackEnded => {
                    lyria_core::playback::on_track_ended(&self.state);
                }
            }
        }
        if had_audio_event {
            ctx.request_repaint();
        }

        // 1. Drain unified UI event bus (event-driven async completions)
        let mut had_ui_event = false;
        while let Ok(ev) = self.ui_event_rx.try_recv() {
            had_ui_event = true;
            match ev {
                UiEvent::LibraryLoaded(Ok(tracks)) => {
                    self.library_loading = false;
                    self.library_generation += 1;
                    self.track_table.set_tracks(tracks, self.library_generation);
                }
                UiEvent::LibraryLoaded(Err(e)) => {
                    self.library_loading = false;
                    tracing::warn!("Failed to load local tracks: {e}");
                }
                UiEvent::OnboardingScanFinished(Ok(count)) => {
                    self.onboarding_scan_in_flight = false;
                    self.library_state.refresh(&self.state);
                    self.refresh_library();
                    self.toasts.success(format!("Indexed {count} local track(s)"));
                }
                UiEvent::OnboardingScanFinished(Err(e)) => {
                    self.onboarding_scan_in_flight = false;
                    self.toasts.error(format!("Folder scan failed: {e}"));
                }
                UiEvent::PlayerLikesLoaded(Ok(songs)) => {
                    for s in songs {
                        self.player_bar_state.liked_keys.insert(s.canonical_key);
                    }
                }
                UiEvent::PlayerLikesLoaded(Err(e)) => {
                    tracing::warn!("Failed to query liked songs: {e}");
                }
                UiEvent::OnboardingFolderPicked { is_cache, result } => {
                    if let Some(ref mut ob) = self.onboarding_state {
                        ob.apply_folder_pick(is_cache, result);
                    }
                }
                UiEvent::DownloadQueueLoaded(Ok(queue)) => {
                    self.downloads_state.queue_refresh_in_flight = false;
                    self.downloads_state.queue = queue;
                    if self.downloads_state.active_tab == crate::ui::DownloadsTab::Failed
                        && self.downloads_state.failed_items().is_empty()
                    {
                        self.downloads_state.active_tab = crate::ui::DownloadsTab::All;
                    }
                }
                UiEvent::DownloadQueueLoaded(Err(err)) => {
                    self.downloads_state.queue_refresh_in_flight = false;
                    tracing::warn!("Failed to retrieve download queue: {err}");
                }
                UiEvent::QueueSaved(Ok(_)) => {
                    self.right_drawer_state.queue.is_saving = false;
                    self.right_drawer_state.queue.show_save_modal = false;
                    self.right_drawer_state.queue.save_error = None;
                    self.library_state.refresh(&self.state);
                    self.library_state.show_toast(
                        crate::ui::components::ToastKind::Success,
                        "Queue saved as playlist",
                    );
                }
                UiEvent::QueueSaved(Err(err)) => {
                    self.right_drawer_state.queue.is_saving = false;
                    self.right_drawer_state.queue.save_error = Some(err.clone());
                    self.toasts.error(format!("Failed to save queue: {err}"));
                }
                UiEvent::SettingsLoaded(res) => {
                    self.settings_state.apply_settings_loaded(res);
                    let raw = self.settings_state.get_setting("custom_keymap", "");
                    self.keymap = crate::ui::keymap::Keymap::from_json(&raw);
                }
                UiEvent::SettingsCacheCleared(res) => {
                    self.settings_state.apply_cache_cleared(res);
                }
                UiEvent::SettingsPurgeFinished { categories, result } => {
                    self.settings_state.apply_purge_finished(categories, result);
                }
                UiEvent::HomeLocalLoaded(res) => {
                    self.home_state.apply_local_loaded(res);
                }
                UiEvent::HomeRadiosLoaded(res) => {
                    self.home_state.apply_radios_loaded(res);
                }
                UiEvent::HomeHorizonsLoaded(res) => {
                    self.home_state.apply_horizons_loaded(res);
                }
                UiEvent::HomeDiscoverLoaded(res) => {
                    self.home_state.apply_discover_loaded(res);
                }
                UiEvent::HomeExtensionShelvesLoaded(shelves) => {
                    self.home_state.apply_extension_shelves_loaded(shelves);
                }
                UiEvent::LyricsProvidersLoaded(res) => {
                    self.right_drawer_state.lyrics.apply_providers_loaded(res);
                }
                UiEvent::LyricsLoaded { key, result } => {
                    self.right_drawer_state.lyrics.apply_lyrics_loaded(key, result);
                }
                UiEvent::LyricsSearchLoaded(res) => {
                    self.right_drawer_state.lyrics.apply_search_loaded(res);
                }
                UiEvent::LyricsApplied { key, result } => {
                    match &result {
                        Ok(_) => self.toasts.success("Lyrics applied"),
                        Err(e) => self.toasts.error(format!("Failed to apply lyrics: {e}")),
                    }
                    self.right_drawer_state.lyrics.apply_candidate_result(key, result);
                }
                UiEvent::ExtensionsLoaded(res) => {
                    self.extensions_state.apply_providers_loaded(res);
                }
                UiEvent::ExtensionsSynced(res) => {
                    self.extensions_state.apply_providers_synced(&self.state, res);
                }
                UiEvent::ExtensionPathPicked(path) => {
                    self.extensions_state.apply_path_picked(&self.state, path);
                }
                UiEvent::ExtensionImported(res) => {
                    self.extensions_state.apply_imported(&self.state, res);
                }
                UiEvent::ExtensionDeleted(res) => {
                    self.extensions_state.apply_deleted(&self.state, res);
                }
                UiEvent::ExtensionSettingsSaved(res) => {
                    self.extensions_state.apply_settings_saved(&self.state, res);
                }
                UiEvent::ExtensionSearchLoaded(res) => {
                    self.extensions_state.apply_search_loaded(res);
                }
                UiEvent::ExploreFeedLoaded { gen, result } => {
                    self.explore_state.apply_feed_loaded(gen, result);
                }
                UiEvent::ExploreChartLoaded { tab, gen, result } => {
                    self.explore_state.apply_chart_loaded(tab, gen, result);
                }
                UiEvent::ExploreCategoryLoaded { gen, result } => {
                    self.explore_state.apply_category_loaded(gen, result);
                }
                UiEvent::ExploreSavedLoaded { albums, playlists } => {
                    self.explore_state.apply_saved_loaded(albums, playlists);
                }
                UiEvent::ExploreSearchLoaded { gen, result } => {
                    self.explore_state.apply_search_loaded(gen, result);
                }
                UiEvent::ExploreSearchCategoryLoaded { gen, filter, result } => {
                    self.explore_state
                        .apply_search_category_loaded(gen, filter, result);
                }
                UiEvent::LibraryAlbumsLoaded(res) => {
                    self.library_state.apply_albums_loaded(res);
                }
                UiEvent::LibrarySavedAlbumsLoaded(res) => {
                    self.library_state.apply_saved_albums_loaded(res);
                }
                UiEvent::LibraryPlaylistsLoaded(res) => {
                    self.library_state.apply_playlists_loaded(res);
                }
                UiEvent::LibrarySavedPlaylistsLoaded(res) => {
                    self.library_state.apply_saved_playlists_loaded(res);
                }
                UiEvent::LibraryLikedLoaded(res) => {
                    self.library_state.apply_liked_loaded(res);
                }
                UiEvent::LibraryDownloadedLoaded(res) => {
                    self.library_state.apply_downloaded_loaded(res);
                }
                UiEvent::LibraryCollectionTracksLoaded(res) => {
                    self.library_state.apply_collection_tracks_loaded(res);
                }
                UiEvent::LibraryScanFinished(res) => {
                    self.library_state.apply_scan_finished(&self.state, res);
                }
                UiEvent::ShowToast { kind, message, action } => {
                    self.toasts.show_with_action(kind, message, action);
                }
            }
        }
        if had_ui_event {
            ctx.request_repaint();
        }

        // Poll downloads & settings async events & telemetry
        self.downloads_state.poll(&self.state, &ctx);
        self.settings_state.poll_pending();
        if !self.settings_state.completed_purges.is_empty() {
            let purges = std::mem::take(&mut self.settings_state.completed_purges);
            for cats in purges {
                self.apply_purged_categories(&cats);
            }
            ctx.request_repaint();
        }

        if self.settings_state.loaded {
            let pagination_mode = self.settings_state.get_setting(
                lyria_core::SETTING_SEARCH_PAGINATION_MODE,
                lyria_core::DEFAULT_SEARCH_PAGINATION_MODE,
            );
            self.explore_state.search_pagination_infinite = pagination_mode == "infinite";
        }

        if self.settings_state.loaded
            && !self.explore_state.is_initialized
            && !self.explore_state.is_loading
            && self.explore_state.feed_error.is_none()
            && self.settings_state.get_bool_setting("explore_eager_load", false)
        {
            self.explore_state.refresh_feed(&self.state, false);
        }
        if self.explore_state.has_in_flight() {
            self.explore_state.poll(&ctx);
        }

        let active_dl_count = self.state.download_manager.active_downloads_count();

        // Register ambient glass setting & sync active theme for this frame
        let is_glassy = self.settings_state.get_bool_setting("glassy_ui", false)
            || self.settings_state.get_bool_setting("glassy_player_bar", false);
        crate::ui::glass::set_ambient_glass_enabled(&ctx, is_glassy);

        if self.settings_state.loaded && self.app_mode != AppMode::Onboarding {
            let desired_theme = theme::ThemeId::from_key(
                &self.settings_state.get_setting(
                    lyria_core::SETTING_APP_THEME,
                    lyria_core::DEFAULT_APP_THEME,
                ),
            );
            if desired_theme != theme::active_theme_id() {
                theme::apply_theme(&ctx, desired_theme);
            }
        }
        if let Some(preset) = self.settings_state.preview_launch_animation.take() {
            self.launch_animation = Some(LaunchAnimationState::preview(preset));
            ctx.request_repaint();
        }
        if self.settings_state.reopen_onboarding_requested {
            self.settings_state.reopen_onboarding_requested = false;
            self.onboarding_state = Some(
                OnboardingState::new(&self.state, &self.settings_state.settings_cache, true)
                    .with_ui_events(&self.ui_event_tx),
            );
            self.app_mode = AppMode::Onboarding;
            ctx.request_repaint();
        }
        if self.settings_state.keymap_dirty {
            self.settings_state.keymap_dirty = false;
            let raw = self.settings_state.get_setting("custom_keymap", "");
            self.keymap = crate::ui::keymap::Keymap::from_json(&raw);
        }

        if self.app_mode == AppMode::Ready && self.settings_state.recording_shortcut.is_none() {
            self.dispatch_global_shortcuts(&ctx);
        }

        let palette = theme::palette();

        // Top Window Chrome always renders so frameless CSD drag/close stay usable in every mode
        Panel::top("window_chrome")
            .exact_size(34.0)
            .frame(
                egui::Frame::NONE
                    .fill(palette.bg_app)
                    .stroke(egui::Stroke::new(1.0_f32, palette.border_subtle)),
            )
            .show(ui, |ui| {
                render_window_chrome(ui, self.active_tab);
            });

        if self.app_mode == AppMode::Onboarding {
            let mut finished_onboarding: Option<OnboardingCompletion> = None;
            CentralPanel::default()
                .frame(egui::Frame::NONE.fill(palette.bg_app))
                .show(ui, |ui| {
                    if let Some(ref mut ob) = self.onboarding_state {
                        finished_onboarding = ob.render(ui, &self.state, self.app_icon_texture.as_ref());
                    }
                });
            if let Some(completion) = finished_onboarding {
                self.finish_onboarding(completion);
            }
            return;
        }

        // 2. Navigation Sidebar (Full Height 100vh Left Rail with M3 Expressive Spatial Spring)
        let expand_anim = crate::ui::motion::spring_bool(
            &ctx,
            egui::Id::unique("sidebar_expand_anim"),
            self.sidebar_expanded,
            crate::ui::motion::DEFAULT_SPATIAL,
        );
        let sidebar_width = egui::lerp(80.0_f32..=256.0_f32, expand_anim).max(76.0);
        let expand_alpha = expand_anim.clamp(0.0, 1.0);

        Panel::left("navigation_sidebar")
            .exact_size(sidebar_width)
            .resizable(false)
            .frame(
                egui::Frame::NONE
                    .fill(palette.base)
                    .stroke(egui::Stroke::new(1.0_f32, palette.border_subtle)),
            )
            .show(ui, |ui| {
                let sidebar_motion = SidebarMotionStyle::from_key(
                    &self.settings_state.get_setting(
                        lyria_core::SETTING_SIDEBAR_MOTION,
                        &self.state.startup_config.sidebar_motion,
                    ),
                );
                render_sidebar(
                    ui,
                    &self.sidebar_icons,
                    &mut self.active_tab,
                    &mut self.sidebar_expanded,
                    expand_alpha,
                    active_dl_count,
                    sidebar_motion,
                );
            });

        // 3. Poll & Render Right Drawer (400px Queue / Lyrics / Collection Detail) before CentralPanel
        self.right_drawer_state
            .poll(&ctx, &self.state, &mut self.library_state);
        render_right_drawer(
            ui,
            &self.state,
            &mut self.right_drawer_state,
            &mut self.library_state,
        );

        // 4. Central Content Panel (Tab Routing)
        let mut open_diagnostics_requested = false;
        CentralPanel::default().show(ui, |ui| {
            match self.active_tab {
                ActiveTab::Home => {
                    self.home_state.ensure_initialized(&self.state);
                    render_home_view(
                        ui,
                        &self.state,
                        &mut self.home_state,
                        &self.home_icons,
                        &mut self.explore_image_cache,
                        &mut self.active_tab,
                    );
                }
                ActiveTab::Explore => {
                    render_explore_view(
                        ui,
                        &self.state,
                        &mut self.explore_state,
                        &self.explore_icons,
                        &mut self.explore_image_cache,
                    );
                }
                ActiveTab::Library => {
                    self.library_state.render(ui, &self.state, &mut self.active_tab);
                }
                ActiveTab::Queue => {
                    render_queue_view(ui, &self.state);
                }
                ActiveTab::Downloads => {
                    let track_click_behavior = self
                        .settings_state
                        .get_setting("track_click_behavior", "interrupt");
                    render_downloads_view(
                        ui,
                        &self.state,
                        &mut self.downloads_state,
                        &self.downloads_icons,
                        &track_click_behavior,
                    );
                }
                ActiveTab::Extensions => {
                    render_extensions_view(
                        ui,
                        &self.state,
                        &mut self.extensions_state,
                        &self.extensions_icons,
                    );
                }
                ActiveTab::Settings => {
                    self.settings_state
                        .render(ui, &self.state, &mut open_diagnostics_requested);
                }
            }
        });

        if open_diagnostics_requested {
            let was_open = self.diagnostics_open.swap(true, Ordering::AcqRel);
            if was_open {
                ctx.send_viewport_cmd_to(
                    crate::ui::diagnostics::diagnostics_viewport_id(),
                    egui::ViewportCommand::Focus,
                );
            }
            ctx.request_repaint();
        }

        if self.diagnostics_open.load(Ordering::Acquire) {
            let open_flag = Arc::clone(&self.diagnostics_open);
            let view = Arc::clone(&self.diagnostics_view);
            let builder = crate::ui::diagnostics::diagnostics_viewport_builder(
                self.diagnostics_icon.clone(),
            );

            ctx.show_viewport_deferred(
                crate::ui::diagnostics::diagnostics_viewport_id(),
                builder,
                move |ui, class| {
                    if ui.ctx().input(|i| i.viewport().close_requested()) {
                        open_flag.store(false, Ordering::Release);
                        ui.ctx().request_repaint_of(egui::ViewportId::ROOT);
                        return;
                    }

                    let render_body = |ui: &mut egui::Ui| {
                        if let Ok(mut guard) = view.lock() {
                            guard.render(ui);
                        }
                    };

                    if class == egui::ViewportClass::EmbeddedWindow {
                        render_body(ui);
                    } else {
                        CentralPanel::default()
                            .frame(
                                egui::Frame::NONE
                                    .fill(theme::palette().bg_app)
                                    .inner_margin(egui::Margin::same(8)),
                            )
                            .show(ui, render_body);
                    }
                },
            );
        }

        // 5. Floating Capsule Player Bar (SvelteKit 1:1 Port)
        let has_collection = self.library_state.active_collection.is_some();
        let drawer_actions = render_floating_player_bar(
            &ctx,
            &self.state,
            &self.player_icons,
            &mut self.artwork_cache,
            &mut self.explore_image_cache,
            &mut self.player_bar_state,
            &mut self.seekbar_state,
            &mut self.volume,
            &mut self.is_muted,
            &mut self.active_tab,
            sidebar_width,
            self.right_drawer_state.current_animated_width,
            self.right_drawer_state.is_queue_active(has_collection),
            self.right_drawer_state.is_lyrics_active(has_collection),
        );
        if drawer_actions.queue_clicked {
            self.right_drawer_state.toggle_queue(&mut self.library_state);
            ctx.request_repaint();
        }
        if drawer_actions.lyrics_toggled {
            self.right_drawer_state.toggle_lyrics(&mut self.library_state);
            ctx.request_repaint();
        }

        if self.resolving_track_id.is_some() {
            let screen_rect = ctx.viewport_rect();
            let pill_pos = egui::Pos2::new(
                sidebar_width + (screen_rect.width() - sidebar_width) / 2.0,
                screen_rect.bottom() - 114.0,
            );
            egui::Area::new(egui::Id::unique("playback_resolving_pill"))
                .order(egui::Order::Foreground)
                .fixed_pos(pill_pos)
                .pivot(egui::Align2::CENTER_BOTTOM)
                .show(&ctx, |ui| {
                    egui::Frame::NONE
                        .fill(palette.overlay)
                        .corner_radius(egui::CornerRadius::same(12))
                        .stroke(egui::Stroke::new(1.0_f32, palette.primary))
                        .inner_margin(egui::Margin::symmetric(12, 6))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 8.0;
                                let (spinner_rect, _) = ui.allocate_exact_size(
                                    egui::vec2(14.0, 14.0),
                                    egui::Sense::hover(),
                                );
                                crate::ui::components::paint_spinner(
                                    ui.painter(),
                                    spinner_rect.center(),
                                    14.0,
                                    palette.primary,
                                    ui.input(|i| i.time),
                                );
                                ui.label(
                                    egui::RichText::new("Resolving stream...")
                                        .size(12.0)
                                        .color(palette.text_1),
                                );
                            });
                        });
                });
        }

        for act in crate::ui::components::ToastContainer::render(&ctx, &mut self.toasts) {
            match act {
                crate::ui::components::TriggeredToastAction::Copy(text) => {
                    ctx.copy_text(text);
                    self.toasts.info("Copied error to clipboard");
                }
                crate::ui::components::TriggeredToastAction::UndoClearQueue => {
                    if let Some((tracks, pos)) = self.last_cleared_queue.take() {
                        if lyria_core::playback::restore_queue(&self.state, tracks, pos) {
                            self.toasts.success("Queue restored");
                        }
                    }
                }
            }
        }

        // Foreground Launch Animation Overlay (boot or Settings preview)
        let app_ready = !self.library_loading
            && (self.active_tab != ActiveTab::Home || self.home_state.phase1_loaded);
        if let Some(ref mut anim) = self.launch_animation {
            anim.render(&ctx, self.app_icon_texture.as_ref(), app_ready);
            if anim.finished {
                self.launch_animation = None;
                if self.app_mode == AppMode::Launching {
                    self.app_mode = AppMode::Ready;
                }
            }
        }

        // 6. Adaptive Repaint Scheduling
        let is_playing = self.state.shared_audio.is_playing.load(Ordering::Relaxed);
        if self.seekbar_state.is_scrubbing || self.player_bar_state.volume_scrubbing {
            ctx.request_repaint(); // 60 FPS during seekbar scrub drag or volume scrub
        } else if self.downloads_state.has_active_transfers() {
            ctx.request_repaint(); // 60 FPS smooth progress bar interpolation during active transfers
        } else if self.library_loading
            || self.onboarding_scan_in_flight
            || !self.settings_state.loaded
            || self.settings_state.has_in_flight()
            || self.library_state.has_in_flight()
            || self.explore_state.has_in_flight()
            || self.extensions_state.has_in_flight()
            || self.resolving_track_id.is_some()
            || self.right_drawer_state.needs_repaint(is_playing, self.library_state.active_collection.is_some())
        {
            ctx.request_repaint_after(Duration::from_millis(50)); // Repaint when async DB or stream resolution is in flight
        } else if is_playing {
            ctx.request_repaint_after(Duration::from_millis(100)); // 10 Hz during audio playback
        }
        // 0 Hz idle when stopped / waiting for user input
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.diagnostics_open.store(false, Ordering::Release);
        self.state.shutdown();
    }
}

impl LyriaApp {
    fn finish_onboarding(&mut self, completion: OnboardingCompletion) {
        self.onboarding_state = None;
        self.app_mode = AppMode::Ready;

        if completion.skipped && completion.is_rerun {
            return;
        }

        // Single settings write path updates local cache, SQLite, and runtime state together
        for (key, value) in &completion.settings_to_save {
            self.settings_state.set_setting(&self.state, key, value);
        }

        if completion.skipped {
            return;
        }

        let target_cache_dir = completion
            .cache_dir
            .as_deref()
            .map(std::path::PathBuf::from)
            .or_else(|| lyria_core::default_cache_dir().ok());
        if let Some(dir) = target_cache_dir {
            lyria_core::set_active_cache_dir(dir);
        }

        self.active_tab = completion.start_tab;
        if self.active_tab == ActiveTab::Home {
            self.home_state.ensure_initialized(&self.state);
        }

        let state_clone = self.state.clone();
        let music_folder = completion.music_folder;
        let ev_tx = self.ui_event_tx.clone();
        if music_folder.is_some() {
            self.onboarding_scan_in_flight = true;
        }

        self.state.tokio_handle.spawn(async move {
            lyria_core::warmup_all_eligible_providers(&state_clone).await;

            if let Some(folder) = music_folder {
                let res = lyria_core::scan_local_directory(&state_clone, folder).await;
                ev_tx.send(UiEvent::OnboardingScanFinished(res));
            }
        });
    }

    fn apply_purged_categories(&mut self, cats: &[lyria_core::db::queries::DataCategory]) {
        use lyria_core::db::queries::DataCategory;

        let mut refresh_library_views = false;
        let mut refresh_home_all = false;
        let mut refresh_home_remote = false;
        let mut clear_image_caches = false;

        for cat in cats {
            match cat {
                DataCategory::LocalLibrary => {
                    self.library_generation += 1;
                    self.track_table.set_tracks(Vec::new(), self.library_generation);
                    self.refresh_library();
                    refresh_library_views = true;
                    refresh_home_all = true;
                }
                DataCategory::LikedSongs => {
                    self.player_bar_state.liked_keys.clear();
                    refresh_library_views = true;
                    refresh_home_all = true;
                }
                DataCategory::Playlists => {
                    self.library_state.active_collection = None;
                    refresh_library_views = true;
                }
                DataCategory::PlaybackHistory => {
                    refresh_library_views = true;
                    refresh_home_all = true;
                }
                DataCategory::ArtistMetadata | DataCategory::ArtworkCache => {
                    clear_image_caches = true;
                    refresh_home_all = true;
                }
                DataCategory::RecommendationAndFeedCache => {
                    self.explore_state = ExploreState::default();
                    self.explore_state.set_ui_events(&self.ui_event_tx);
                    refresh_home_remote = true;
                }
                DataCategory::Extensions => {
                    self.extensions_state.active_provider_path = None;
                    self.extensions_state.search_results.clear();
                    self.extensions_state.load_providers(&self.state);
                }
                DataCategory::Settings => {
                    self.settings_state.reload_settings(&self.state);
                    self.volume = 1.0;
                    self.is_muted = false;
                }
                DataCategory::Queue => {
                    self.seekbar_state = SeekbarState::default();
                    self.player_bar_state.fullscreen_open = false;
                    self.player_bar_state.cached_track_id = None;
                    self.artwork_cache.clear();
                }
            }
        }

        if clear_image_caches {
            self.artwork_cache.clear();
            self.explore_image_cache.clear();
            self.library_state.clear_textures();
            self.extensions_state.cover_cache.clear();
        }
        if refresh_library_views {
            self.library_state.refresh(&self.state);
        }
        if refresh_home_all {
            self.home_state.refresh_all(&self.state);
        } else if refresh_home_remote {
            self.home_state.refresh_remote(&self.state);
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::ui::components::ToastManager;

    #[test]
    fn test_sanitize_toast_text_collapses_whitespace_and_control_chars() {
        let raw = "Track Title:\n  Failed\twith\r\nmultiple   spaces\x00and\x1bctrl";
        assert_eq!(
            ToastManager::sanitize_text(raw, 120),
            "Track Title: Failed with multiple spaces and ctrl"
        );
    }

    #[test]
    fn test_sanitize_toast_text_truncates_at_char_boundary() {
        let raw = "Café — Résumé error message that exceeds the maximum length";
        let truncated = ToastManager::sanitize_text(raw, 20);
        assert_eq!(truncated.chars().count(), 20);
        assert!(truncated.ends_with("..."));
        assert_eq!(truncated, "Café — Résumé err...");

        assert_eq!(ToastManager::sanitize_text("abcdef", 3), "abc");
        assert_eq!(ToastManager::sanitize_text("abc", 3), "abc");
    }
}
