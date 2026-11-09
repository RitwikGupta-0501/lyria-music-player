use std::sync::atomic::Ordering;
use std::time::Duration;
use egui::{CentralPanel, SidePanel, TopBottomPanel};
use lyria_core::AppState;
use lyria_core::db::DbRequest;
use lyria_core::LocalTrack;

use crate::ui::player_bar::render_player_bar;
use crate::ui::queue::render_queue_view;
use crate::ui::theme;
use crate::ui::{
    render_downloads_view, render_explore_view, render_extensions_view, render_home_view,
    render_settings_view, render_sidebar, render_window_chrome, ActiveTab, DiagnosticsView,
    SeekbarState, SidebarIcons, VirtualizedTrackTable,
};

pub struct LyriaApp {
    pub state: AppState,
    pub active_tab: ActiveTab,
    pub sidebar_expanded: bool,
    pub sidebar_icons: SidebarIcons,
    pub seekbar_state: SeekbarState,
    pub track_table: VirtualizedTrackTable,
    pub diagnostics: DiagnosticsView,
    pub volume: f32,
    pub is_muted: bool,
    pending_library_rx: Option<tokio::sync::oneshot::Receiver<Result<Vec<LocalTrack>, String>>>,
    library_generation: u64,
}

impl LyriaApp {
    pub fn new(cc: &eframe::CreationContext<'_>, state: AppState) -> Self {
        theme::apply_theme(&cc.egui_ctx);
        let sidebar_icons = SidebarIcons::new(&cc.egui_ctx);

        // Initiate background load of local library tracks
        let (tx, rx) = tokio::sync::oneshot::channel();
        let _ = state.db_tx.send(DbRequest::GetLocalTracks {
            limit: 100_000,
            offset: 0,
            resp: tx,
        });

        Self {
            state,
            active_tab: ActiveTab::Library,
            sidebar_expanded: false,
            sidebar_icons,
            seekbar_state: SeekbarState::default(),
            track_table: VirtualizedTrackTable::default(),
            diagnostics: DiagnosticsView::default(),
            volume: 1.0,
            is_muted: false,
            pending_library_rx: Some(rx),
            library_generation: 1,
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
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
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

        let active_dl_count = self.state.download_manager.active_downloads_count();

        // 2. Navigation Sidebar (Full Height 100vh Left Rail with Cubic Bezier Ease-In-Ease-Out)
        let expand_anim = ctx.animate_bool_with_time_and_easing(
            egui::Id::new("sidebar_expand_anim"),
            self.sidebar_expanded,
            0.20,
            egui::emath::easing::cubic_in_out,
        );
        let sidebar_width = egui::lerp(80.0_f32..=256.0_f32, expand_anim);

        SidePanel::left("navigation_sidebar")
            .exact_width(sidebar_width)
            .resizable(false)
            .frame(
                egui::Frame::none()
                    .fill(egui::Color32::from_rgb(13, 14, 17))
                    .stroke(egui::Stroke::new(1.0_f32, egui::Color32::from_rgba_unmultiplied(255, 255, 255, 18))),
            )
            .show(ctx, |ui| {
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
        TopBottomPanel::top("window_chrome")
            .exact_height(34.0)
            .frame(
                egui::Frame::none()
                    .fill(theme::BG_APP)
                    .stroke(egui::Stroke::new(1.0_f32, theme::BORDER_SUBTLE)),
            )
            .show(ctx, |ui| {
                render_window_chrome(ui, self.active_tab);
            });

        // 4. Bottom Player Bar (Metadata, Transport controls, Seekbar, Volume, Queue)
        TopBottomPanel::bottom("player_bar")
            .exact_height(68.0)
            .frame(
                egui::Frame::none()
                    .fill(theme::BG_APP)
                    .stroke(egui::Stroke::new(1.0_f32, theme::BORDER_SUBTLE)),
            )
            .show(ctx, |ui| {
                render_player_bar(
                    ui,
                    &self.state,
                    &mut self.seekbar_state,
                    &mut self.volume,
                    &mut self.is_muted,
                    &mut self.active_tab,
                );
            });

        // 5. Central Content Panel (Tab Routing)
        CentralPanel::default().show(ctx, |ui| {
            match self.active_tab {
                ActiveTab::Home => {
                    render_home_view(ui, &self.state, self.track_table.len());
                }
                ActiveTab::Explore => {
                    render_explore_view(ui, &self.state);
                }
                ActiveTab::Library => {
                    self.track_table.render(ui, &self.state);
                }
                ActiveTab::Queue => {
                    render_queue_view(ui, &self.state);
                }
                ActiveTab::Downloads => {
                    render_downloads_view(ui, &self.state);
                }
                ActiveTab::Extensions => {
                    render_extensions_view(ui, &self.state);
                }
                ActiveTab::Diagnostics => {
                    self.diagnostics.render(ui);
                }
                ActiveTab::Settings => {
                    render_settings_view(ui, &self.state);
                }
            }
        });

        // 6. Adaptive Repaint Scheduling
        let is_playing = self.state.shared_audio.is_playing.load(Ordering::Relaxed);
        if self.seekbar_state.is_scrubbing {
            ctx.request_repaint(); // 60 FPS during seekbar scrub drag
        } else if is_playing {
            ctx.request_repaint_after(Duration::from_millis(100)); // 10 Hz during audio playback
        }
        // 0 Hz idle when stopped / waiting for user input
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.state.shutdown();
    }
}
