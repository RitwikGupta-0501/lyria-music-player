#[cfg(target_os = "windows")]
use raw_window_handle::HasWindowHandle;
use std::sync::atomic::Ordering;
use std::time::Duration;
use egui::{CentralPanel, Panel};
use lyria_core::AppState;
use lyria_core::db::DbRequest;
use lyria_core::LocalTrack;

use crate::ui::queue::render_queue_view;
use crate::ui::theme;
use crate::ui::{
    render_downloads_view, render_explore_view, render_extensions_view, render_home_view,
    render_sidebar, render_window_chrome, ActiveTab, ArtworkCache,
    DiagnosticsView, DownloadsIcons, DownloadsViewState, ExploreIcons, ExploreState,
    ExtensionsIcons, ExtensionsViewState, HomeIcons, HomeViewState, LibraryViewState,
    PlayerBarIcons, PlayerBarState, RemoteImageCache, SeekbarState, SettingsViewState,
    SidebarIcons, VirtualizedTrackTable, render_floating_player_bar,
};

pub struct LyriaApp {
    pub state: AppState,
    pub active_tab: ActiveTab,
    pub sidebar_expanded: bool,
    pub sidebar_icons: SidebarIcons,
    pub player_icons: PlayerBarIcons,
    pub artwork_cache: ArtworkCache,
    pub player_bar_state: PlayerBarState,
    pub seekbar_state: SeekbarState,
    pub track_table: VirtualizedTrackTable,
    pub library_state: LibraryViewState,
    pub diagnostics: DiagnosticsView,
    pub settings_state: SettingsViewState,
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
    pending_library_rx: Option<tokio::sync::oneshot::Receiver<Result<Vec<LocalTrack>, String>>>,
    library_generation: u64,
    playback_toast: Option<(String, std::time::Instant, bool)>,
    resolving_track_id: Option<String>,
}

fn sanitize_toast_text(raw: &str, max_chars: usize) -> String {
    let cleaned: String = raw
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let collapsed = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    let char_count = collapsed.chars().count();
    if char_count <= max_chars {
        collapsed
    } else if max_chars <= 3 {
        collapsed.chars().take(max_chars).collect()
    } else {
        let prefix: String = collapsed.chars().take(max_chars - 3).collect();
        format!("{prefix}...")
    }
}

impl LyriaApp {
    pub fn new(cc: &eframe::CreationContext<'_>, state: AppState) -> Self {
        theme::apply_theme(&cc.egui_ctx);
        let sidebar_icons = SidebarIcons::new(&cc.egui_ctx);
        let player_icons = PlayerBarIcons::new(&cc.egui_ctx);
        let artwork_cache = ArtworkCache::default();
        let player_bar_state = PlayerBarState::new(&state);
        let settings_state = SettingsViewState::new(&state);
        let home_icons = HomeIcons::new(&cc.egui_ctx);
        let home_state = HomeViewState::new(&state);
        let library_state = LibraryViewState::new(&state);
        let explore_icons = ExploreIcons::new(&cc.egui_ctx);
        let explore_state = ExploreState::default();
        let explore_image_cache = RemoteImageCache::default();
        let extensions_icons = ExtensionsIcons::new(&cc.egui_ctx);
        let extensions_state = ExtensionsViewState::new(&state);
        let downloads_icons = DownloadsIcons::new(&cc.egui_ctx);
        let downloads_state = DownloadsViewState::new(&state);

        // Initiate background load of local library tracks
        let (tx, rx) = tokio::sync::oneshot::channel();
        let _ = state.db_tx.send(DbRequest::GetLocalTracks {
            limit: 100_000,
            offset: 0,
            resp: tx,
        });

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

        if let Ok(tx) = state.audio_tx.lock() {
            let _ = tx.send(lyria_core::audio::AudioCommand::AttachMediaControls {
                hwnd,
                state: state.clone(),
                ui_callback: Some(ui_callback),
            });
        }

        let resolving_track_id = state
            .resolving_track_id
            .lock()
            .ok()
            .and_then(|g| g.clone());

        Self {
            state,
            active_tab: ActiveTab::Library,
            sidebar_expanded: false,
            sidebar_icons,
            player_icons,
            artwork_cache,
            player_bar_state,
            seekbar_state: SeekbarState::default(),
            track_table: VirtualizedTrackTable::default(),
            library_state,
            diagnostics: DiagnosticsView::default(),
            settings_state,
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
            pending_library_rx: Some(rx),
            library_generation: 1,
            playback_toast: None,
            resolving_track_id,
        }
    }

    #[allow(dead_code)]
    pub fn refresh_library(&mut self) {
        let (tx, rx) = tokio::sync::oneshot::channel();
        if self.state.db_tx.send(DbRequest::GetLocalTracks {
            limit: 100_000,
            offset: 0,
            resp: tx,
        }).is_ok() {
            self.pending_library_rx = Some(rx);
        }
    }
}

impl eframe::App for LyriaApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();

        // 0. Drain playback UI events (stream resolution status & error toasts)
        let mut had_playback_event = false;
        while let Ok(event) = self.state.playback_event_rx.try_recv() {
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
                    let sanitized = sanitize_toast_text(&formatted, 120);
                    self.playback_toast = Some((sanitized, std::time::Instant::now(), true));
                }
            }
        }
        if had_playback_event {
            ctx.request_repaint();
        }

        // 1. Drain in-flight asynchronous database responses
        if let Some(mut rx) = self.pending_library_rx.take() {
            match rx.try_recv() {
                Ok(Ok(tracks)) => {
                    self.library_generation += 1;
                    self.track_table.set_tracks(tracks, self.library_generation);
                }
                Ok(Err(e)) => {
                    tracing::warn!("Failed to load local tracks: {e}");
                }
                Err(tokio::sync::oneshot::error::TryRecvError::Empty) => {
                    self.pending_library_rx = Some(rx); // Still loading
                }
                Err(tokio::sync::oneshot::error::TryRecvError::Closed) => {}
            }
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

        // Register ambient glass setting for this frame
        let is_glassy = self.settings_state.get_bool_setting("glassy_ui", false)
            || self.settings_state.get_bool_setting("glassy_player_bar", false);
        crate::ui::glass::set_ambient_glass_enabled(&ctx, is_glassy);

        // 2. Navigation Sidebar (Full Height 100vh Left Rail with Cubic Bezier Ease-In-Ease-Out)
        let expand_anim = ctx.animate_bool_with_time_and_easing(
            egui::Id::unique("sidebar_expand_anim"),
            self.sidebar_expanded,
            0.20,
            egui::emath::easing::cubic_in_out,
        );
        let sidebar_width = egui::lerp(80.0_f32..=256.0_f32, expand_anim);

        Panel::left("navigation_sidebar")
            .exact_size(sidebar_width)
            .resizable(false)
            .frame(
                egui::Frame::NONE
                    .fill(egui::Color32::from_rgb(13, 14, 17))
                    .stroke(egui::Stroke::new(1.0_f32, egui::Color32::from_rgba_unmultiplied(255, 255, 255, 18))),
            )
            .show(ui, |ui| {
                render_sidebar(
                    ui,
                    &self.sidebar_icons,
                    &mut self.active_tab,
                    &mut self.sidebar_expanded,
                    expand_anim,
                    active_dl_count,
                );
            });

        // 3. Top Window Chrome (CSD Titlebar, Drag handle, Controls)
        Panel::top("window_chrome")
            .exact_size(34.0)
            .frame(
                egui::Frame::NONE
                    .fill(theme::BG_APP)
                    .stroke(egui::Stroke::new(1.0_f32, theme::BORDER_SUBTLE)),
            )
            .show(ui, |ui| {
                render_window_chrome(ui, self.active_tab);
            });

        // 4. Central Content Panel (Tab Routing)
        CentralPanel::default().show(ui, |ui| {
            match self.active_tab {
                ActiveTab::Home => {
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
                ActiveTab::Diagnostics => {
                    self.diagnostics.render(ui, &mut self.active_tab);
                }
                ActiveTab::Settings => {
                    self.settings_state.render(ui, &self.state, &mut self.active_tab);
                }
            }
        });

        // 5. Floating Capsule Player Bar (SvelteKit 1:1 Port)
        render_floating_player_bar(
            &ctx,
            &self.state,
            &self.player_icons,
            &mut self.artwork_cache,
            &mut self.player_bar_state,
            &mut self.seekbar_state,
            &mut self.volume,
            &mut self.is_muted,
            &mut self.active_tab,
            sidebar_width,
        );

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
                        .fill(theme::ECHO_OVERLAY)
                        .corner_radius(egui::CornerRadius::same(12))
                        .stroke(egui::Stroke::new(1.0_f32, theme::ACCENT_AMBER))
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
                                    theme::ACCENT_AMBER,
                                    ui.input(|i| i.time),
                                );
                                ui.label(
                                    egui::RichText::new("Resolving stream...")
                                        .size(12.0)
                                        .color(theme::TEXT_PRIMARY),
                                );
                            });
                        });
                });
        }

        crate::ui::components::ToastContainer::render(&ctx, &mut self.playback_toast);

        // 6. Adaptive Repaint Scheduling
        let is_playing = self.state.shared_audio.is_playing.load(Ordering::Relaxed);
        if self.seekbar_state.is_scrubbing || self.player_bar_state.volume_scrubbing {
            ctx.request_repaint(); // 60 FPS during seekbar scrub drag or volume scrub
        } else if self.downloads_state.has_active_transfers() {
            ctx.request_repaint(); // 60 FPS smooth progress bar interpolation during active transfers
        } else if self.pending_library_rx.is_some()
            || !self.settings_state.loaded
            || self.settings_state.has_in_flight()
            || self.library_state.has_in_flight()
            || self.explore_state.has_in_flight()
            || self.home_state.has_in_flight()
            || self.resolving_track_id.is_some()
        {
            ctx.request_repaint_after(Duration::from_millis(50)); // Repaint when async DB or stream resolution is in flight
        } else if is_playing {
            ctx.request_repaint_after(Duration::from_millis(100)); // 10 Hz during audio playback
        }
        // 0 Hz idle when stopped / waiting for user input
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.state.shutdown();
    }
}

impl LyriaApp {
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
    use super::sanitize_toast_text;

    #[test]
    fn test_sanitize_toast_text_collapses_whitespace_and_control_chars() {
        let raw = "Track Title:\n  Failed\twith\r\nmultiple   spaces\x00and\x1bctrl";
        assert_eq!(
            sanitize_toast_text(raw, 120),
            "Track Title: Failed with multiple spaces and ctrl"
        );
    }

    #[test]
    fn test_sanitize_toast_text_truncates_at_char_boundary() {
        let raw = "Café — Résumé error message that exceeds the maximum length";
        let truncated = sanitize_toast_text(raw, 20);
        assert_eq!(truncated.chars().count(), 20);
        assert!(truncated.ends_with("..."));
        assert_eq!(truncated, "Café — Résumé err...");

        assert_eq!(sanitize_toast_text("abcdef", 3), "abc");
        assert_eq!(sanitize_toast_text("abc", 3), "abc");
    }
}
