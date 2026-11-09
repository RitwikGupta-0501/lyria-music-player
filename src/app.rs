use std::sync::atomic::Ordering;
use std::time::Duration;
use egui::{CentralPanel, TopBottomPanel};
use lyria_core::AppState;
use lyria_core::db::DbRequest;
use lyria_core::LocalTrack;

use crate::ui::chrome::render_window_chrome;
use crate::ui::player_bar::render_player_bar;
use crate::ui::queue::render_queue_view;
use crate::ui::theme;
use crate::ui::{ActiveTab, DiagnosticsView, SeekbarState, VirtualizedTrackTable};

pub struct LyriaApp {
    pub state: AppState,
    pub active_tab: ActiveTab,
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

        let queue_len = {
            if let Ok(q) = self.state.queue.lock() {
                q.length()
            } else {
                0
            }
        };

        // 2. Top Window Chrome (CSD Titlebar, Drag handle, Tabs, Controls)
        TopBottomPanel::top("window_chrome")
            .exact_height(34.0)
            .show(ctx, |ui| {
                render_window_chrome(ui, &mut self.active_tab, queue_len);
            });

        // 3. Bottom Player Bar (Metadata, Transport controls, Seekbar, Volume)
        TopBottomPanel::bottom("player_bar")
            .exact_height(68.0)
            .show(ctx, |ui| {
                render_player_bar(
                    ui,
                    &self.state,
                    &mut self.seekbar_state,
                    &mut self.volume,
                    &mut self.is_muted,
                );
            });

        // 4. Central Content Panel (Tab Routing)
        CentralPanel::default().show(ctx, |ui| {
            match self.active_tab {
                ActiveTab::Library => {
                    self.track_table.render(ui, &self.state);
                }
                ActiveTab::Queue => {
                    render_queue_view(ui, &self.state);
                }
                ActiveTab::Diagnostics => {
                    self.diagnostics.render(ui);
                }
            }
        });

        // 5. Adaptive Repaint Scheduling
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
