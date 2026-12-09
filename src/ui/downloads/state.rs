use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Instant;

use egui::Context;
use lyria_core::db::queries::{DownloadItemRecord, DownloadJobSummary, DownloadRecord};
use lyria_core::db::DbRequest;
use lyria_core::download::manager::{DownloadEvent, DownloadProgressPayload};
use lyria_core::download::storage::get_default_downloads_dir;
use lyria_core::AppState;
use tokio::sync::{broadcast, oneshot};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DownloadsTab {
    #[default]
    All,
    Active,
    Completed,
    Failed,
}

impl DownloadsTab {
    #[allow(dead_code)]
    pub fn label(&self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Active => "In Progress",
            Self::Completed => "Completed",
            Self::Failed => "Failed",
        }
    }
}

pub struct DownloadsViewState {
    pub active_tab: DownloadsTab,
    pub queue: Vec<DownloadJobSummary>,
    pub progress_map: HashMap<String, DownloadProgressPayload>,
    pub animated_progress: HashMap<String, f32>,
    pub downloads_dir: Option<PathBuf>,
    pub pending_queue_rx: Option<oneshot::Receiver<Result<Vec<DownloadJobSummary>, String>>>,
    pub event_rx: Option<broadcast::Receiver<DownloadEvent>>,
    pub last_poll: Instant,
}

impl DownloadsViewState {
    pub fn new(state: &AppState) -> Self {
        let downloads_dir = get_default_downloads_dir().ok();
        let event_rx = state.download_manager.subscribe_events();

        let mut instance = Self {
            active_tab: DownloadsTab::All,
            queue: Vec::new(),
            progress_map: HashMap::new(),
            animated_progress: HashMap::new(),
            downloads_dir,
            pending_queue_rx: None,
            event_rx,
            last_poll: Instant::now(),
        };

        instance.refresh_queue(state);
        instance
    }

    /// Triggers an asynchronous database query to reload the full download queue.
    pub fn refresh_queue(&mut self, state: &AppState) {
        if self.pending_queue_rx.is_some() {
            return; // In flight
        }
        let (tx, rx) = oneshot::channel();
        if state.db_tx.send(DbRequest::GetDownloadQueue { resp: tx }).is_ok() {
            self.pending_queue_rx = Some(rx);
        }
    }

    /// Polls asynchronous events and db responses. Call this on every frame update.
    pub fn poll(&mut self, state: &AppState, ctx: &Context) {
        let mut needs_queue_refresh = false;

        // 1. Drain broadcast download events (progress and status)
        if let Some(rx) = &mut self.event_rx {
            loop {
                match rx.try_recv() {
                    Ok(DownloadEvent::Progress(payload)) => {
                        self.progress_map.insert(payload.item_id.clone(), payload);
                    }
                    Ok(DownloadEvent::Status(status)) => {
                        if status.status == "completed" || status.status == "failed" {
                            needs_queue_refresh = true;
                        }
                    }
                    Err(broadcast::error::TryRecvError::Empty) => break,
                    Err(broadcast::error::TryRecvError::Lagged(_)) => {
                        needs_queue_refresh = true;
                        break;
                    }
                    Err(broadcast::error::TryRecvError::Closed) => {
                        // Re-subscribe if channel closed
                        self.event_rx = state.download_manager.subscribe_events();
                        break;
                    }
                }
            }
        }

        if needs_queue_refresh {
            self.refresh_queue(state);
        }

        // 2. Check pending database query
        if let Some(mut rx) = self.pending_queue_rx.take() {
            match rx.try_recv() {
                Ok(Ok(queue)) => {
                    self.queue = queue;

                    // If active tab is "Failed" and there are no failed items left, revert to "All"
                    if self.active_tab == DownloadsTab::Failed && self.failed_items().is_empty() {
                        self.active_tab = DownloadsTab::All;
                    }
                }
                Ok(Err(err)) => {
                    tracing::warn!("Failed to retrieve download queue: {err}");
                }
                Err(oneshot::error::TryRecvError::Empty) => {
                    self.pending_queue_rx = Some(rx);
                }
                Err(oneshot::error::TryRecvError::Closed) => {}
            }
        }

        // 3. Smooth progress bar interpolation (60 FPS lerp)
        let dt = self.last_poll.elapsed().as_secs_f32().min(0.1);
        self.last_poll = Instant::now();

        let targets: Vec<(String, f32)> = self
            .active_items()
            .iter()
            .map(|(_, item)| (item.id.clone(), self.calculate_percent(item)))
            .collect();

        let mut animating = false;
        for (item_id, target_pct) in targets {
            let current = self.animated_progress.entry(item_id).or_insert(target_pct);

            let diff = target_pct - *current;
            if diff.abs() > 0.1 {
                animating = true;
                // Exponential moving lerp
                *current += diff * (1.0 - (-12.0 * dt).exp());
            } else {
                *current = target_pct;
            }
        }

        if animating || self.has_active_transfers() {
            ctx.request_repaint();
        }
    }

    /// Whether any transfer is actively running or resolving
    pub fn has_active_transfers(&self) -> bool {
        self.queue.iter().any(|job| {
            job.items.iter().any(|item| {
                matches!(
                    item.status.as_str(),
                    "downloading" | "queued" | "resolving"
                )
            })
        })
    }

    pub fn active_items(&self) -> Vec<(&DownloadRecord, &DownloadItemRecord)> {
        let mut list = Vec::new();
        for job in &self.queue {
            for item in &job.items {
                if matches!(
                    item.status.as_str(),
                    "downloading" | "queued" | "paused" | "resolving"
                ) {
                    list.push((&job.download, item));
                }
            }
        }
        list
    }

    pub fn completed_items(&self) -> Vec<(&DownloadRecord, &DownloadItemRecord)> {
        let mut list = Vec::new();
        for job in &self.queue {
            for item in &job.items {
                if item.status == "completed" {
                    list.push((&job.download, item));
                }
            }
        }
        list
    }

    pub fn failed_items(&self) -> Vec<(&DownloadRecord, &DownloadItemRecord)> {
        let mut list = Vec::new();
        for job in &self.queue {
            for item in &job.items {
                if item.status == "failed" {
                    list.push((&job.download, item));
                }
            }
        }
        list
    }

    pub fn total_count(&self) -> usize {
        self.active_items().len() + self.completed_items().len() + self.failed_items().len()
    }

    pub fn calculate_percent(&self, item: &DownloadItemRecord) -> f32 {
        let live = self.progress_map.get(&item.id);
        let downloaded = live.map(|p| p.downloaded_bytes).unwrap_or(item.downloaded_bytes);
        let total = live.map(|p| p.total_bytes).unwrap_or(item.total_bytes);

        if total == 0 {
            0.0
        } else {
            ((downloaded as f32 / total as f32) * 100.0).clamp(0.0, 100.0)
        }
    }

    pub fn get_animated_percent(&self, item_id: &str, fallback: f32) -> f32 {
        self.animated_progress.get(item_id).copied().unwrap_or(fallback)
    }

    // ── Control Operations ──

    pub fn pause_download(&mut self, state: &AppState, download_id: &str) {
        let dm = state.download_manager.clone();
        let dl_id = download_id.to_string();
        tokio::spawn(async move {
            let _ = dm.pause_download(&dl_id).await;
        });
        self.refresh_queue(state);
    }

    pub fn resume_download(&mut self, state: &AppState, download_id: &str) {
        let dm = state.download_manager.clone();
        let dl_id = download_id.to_string();
        tokio::spawn(async move {
            let _ = dm.resume_download(&dl_id, None).await;
        });
        self.refresh_queue(state);
    }

    pub fn cancel_download(&mut self, state: &AppState, download_id: &str) {
        let dm = state.download_manager.clone();
        let dl_id = download_id.to_string();
        tokio::spawn(async move {
            let _ = dm.cancel_download(&dl_id).await;
        });
        self.refresh_queue(state);
    }

    pub fn retry_item(&mut self, state: &AppState, item_id: &str) {
        let dm = state.download_manager.clone();
        let it_id = item_id.to_string();
        tokio::spawn(async move {
            let _ = dm.retry_download_item(&it_id, None).await;
        });
        self.refresh_queue(state);
    }

    pub fn dismiss_item(&mut self, state: &AppState, item_id: &str) {
        let dm = state.download_manager.clone();
        let it_id = item_id.to_string();
        tokio::spawn(async move {
            let _ = dm.dismiss_download_item(&it_id).await;
        });
        self.refresh_queue(state);
    }

    pub fn retry_all_failed(&mut self, state: &AppState) {
        let dm = state.download_manager.clone();
        tokio::spawn(async move {
            let _ = dm.retry_all_failed(None).await;
        });
        self.refresh_queue(state);
    }

    pub fn clear_completed(&mut self, state: &AppState) {
        let (tx, rx) = oneshot::channel();
        let _ = state.db_tx.send(DbRequest::ClearCompletedDownloads { resp: tx });
        let state_clone = state.clone();
        tokio::spawn(async move {
            let _ = rx.await;
            let (tx2, rx2) = oneshot::channel();
            if state_clone.db_tx.send(DbRequest::GetDownloadQueue { resp: tx2 }).is_ok() {
                let _ = rx2.await;
            }
        });
        self.refresh_queue(state);
    }

    pub fn open_downloads_folder(&self) {
        if let Some(path) = &self.downloads_dir {
            let _ = std::fs::create_dir_all(path);
            let path_str = path.to_string_lossy().to_string();
            #[cfg(target_os = "linux")]
            let _ = std::process::Command::new("xdg-open").arg(&path_str).spawn();
            #[cfg(target_os = "windows")]
            let _ = std::process::Command::new("explorer").arg(&path_str).spawn();
            #[cfg(target_os = "macos")]
            let _ = std::process::Command::new("open").arg(&path_str).spawn();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::downloads::cards::{format_bytes, format_speed};

    fn make_test_item(id: &str, status: &str, downloaded: u64, total: u64) -> DownloadItemRecord {
        DownloadItemRecord {
            id: id.to_string(),
            download_id: "dl-1".to_string(),
            track_title: "Test Track".to_string(),
            artist: "Test Artist".to_string(),
            album: Some("Test Album".to_string()),
            track_number: Some(1),
            provider_id: Some("monochrome".to_string()),
            download_url: None,
            dest_file_path: Some("/music/test.flac".to_string()),
            temp_file_path: None,
            total_bytes: total,
            downloaded_bytes: downloaded,
            status: status.to_string(),
            error_message: if status == "failed" { Some("Network error".to_string()) } else { None },
            retry_count: 0,
            created_at: None,
            updated_at: None,
            native_id: None,
        }
    }

    fn make_test_job(id: &str, items: Vec<DownloadItemRecord>) -> DownloadJobSummary {
        DownloadJobSummary {
            download: DownloadRecord {
                id: id.to_string(),
                entity_type: "track".to_string(),
                entity_id: None,
                title: "Test Job".to_string(),
                artist: "Test Artist".to_string(),
                album: None,
                total_items: items.len() as u32,
                completed_items: items.iter().filter(|i| i.status == "completed").count() as u32,
                status: "active".to_string(),
                created_at: None,
                updated_at: None,
            },
            items,
        }
    }

    #[test]
    fn test_tab_labels() {
        assert_eq!(DownloadsTab::All.label(), "All");
        assert_eq!(DownloadsTab::Active.label(), "In Progress");
        assert_eq!(DownloadsTab::Completed.label(), "Completed");
        assert_eq!(DownloadsTab::Failed.label(), "Failed");
    }

    #[test]
    fn test_format_helpers() {
        assert_eq!(format_bytes(0), "0 MB");
        assert_eq!(format_bytes(500 * 1024), "0.5 MB");
        assert_eq!(format_bytes(10 * 1024 * 1024), "10.0 MB");
        assert_eq!(format_bytes(1500 * 1024 * 1024), "1.46 GB");

        assert_eq!(format_speed(0), "0 KB/s");
        assert_eq!(format_speed(512 * 1024), "512 KB/s");
        assert_eq!(format_speed(3 * 1024 * 1024), "3.0 MB/s");
    }

    #[test]
    fn test_item_partitioning() {
        let items = vec![
            make_test_item("item-1", "downloading", 50, 100),
            make_test_item("item-2", "completed", 100, 100),
            make_test_item("item-3", "failed", 10, 100),
            make_test_item("item-4", "paused", 20, 100),
        ];

        let job = make_test_job("dl-1", items);
        let mut state = DownloadsViewState {
            active_tab: DownloadsTab::All,
            queue: vec![job],
            progress_map: HashMap::new(),
            animated_progress: HashMap::new(),
            downloads_dir: None,
            pending_queue_rx: None,
            event_rx: None,
            last_poll: Instant::now(),
        };

        assert_eq!(state.active_items().len(), 2); // downloading and paused
        assert_eq!(state.completed_items().len(), 1);
        assert_eq!(state.failed_items().len(), 1);
        assert_eq!(state.total_count(), 4);
        assert!(state.has_active_transfers());

        // Test percentage calculation
        let dl_item = &state.queue[0].items[0];
        assert_eq!(state.calculate_percent(dl_item), 50.0);

        // Test live progress overlay
        state.progress_map.insert(
            "item-1".to_string(),
            DownloadProgressPayload {
                item_id: "item-1".to_string(),
                download_id: "dl-1".to_string(),
                downloaded_bytes: 75,
                total_bytes: 100,
                speed_bytes_per_sec: 1024 * 1024,
            },
        );
        assert_eq!(state.calculate_percent(dl_item), 75.0);
    }
}
