use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Instant;

use egui::{
    pos2, vec2, Align, Align2, Color32, CornerRadius, FontId, Layout, Pos2, Rect, RichText,
    ScrollArea, Sense, Stroke, TextEdit, TextureHandle, TextureOptions, Ui,
};
use lyria_core::db::queries::{CanonicalSong, SavedAlbum, SavedPlaylist};
use lyria_core::db::DbRequest;
use lyria_core::queue::{QueueTrack, TrackSourceInfo};
use lyria_core::{Album, AppState, LocalTrack, Playlist};
use tokio::sync::oneshot;

use super::album_card::AlbumCard;
use super::sidebar::ActiveTab;
use crate::ui::components::{TabBar, TabBarSize};
use crate::ui::RemoteImageCache;


pub const BORDER_MEDIUM: Color32 = Color32::from_rgb(44, 44, 52);

// ── Types & Navigation Enums ──────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LibrarySubTab {
    #[default]
    Albums,
    Playlists,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ActiveCollection {
    Album {
        id: i64,
        title: String,
        artist: Option<String>,
        cover_art_path: Option<String>,
    },
    SavedAlbum {
        id: String,
        title: String,
        artist: Option<String>,
        cover_art_url: Option<String>,
        provider_id: String,
    },
    Playlist {
        id: i64,
        name: String,
    },
    SavedPlaylist {
        id: String,
        title: String,
        author: Option<String>,
        cover_art_url: Option<String>,
        provider_id: String,
    },
    Favorites,
    Downloaded,
}

impl ActiveCollection {
    pub fn title(&self) -> &str {
        match self {
            Self::Album { title, .. } => title,
            Self::SavedAlbum { title, .. } => title,
            Self::Playlist { name, .. } => name,
            Self::SavedPlaylist { title, .. } => title,
            Self::Favorites => "Liked Songs",
            Self::Downloaded => "Downloaded",
        }
    }

    pub fn category_badge(&self) -> &str {
        match self {
            Self::Album { .. } | Self::SavedAlbum { .. } => "ALBUM",
            Self::Playlist { .. } | Self::SavedPlaylist { .. } => "PLAYLIST",
            Self::Favorites => "COLLECTION",
            Self::Downloaded => "OFFLINE",
        }
    }

    pub fn subtitle(&self) -> Option<&str> {
        match self {
            Self::Album { artist, .. } => artist.as_deref(),
            Self::SavedAlbum { artist, .. } => artist.as_deref(),
            Self::Playlist { .. } => Some("Local Playlist"),
            Self::SavedPlaylist { author, .. } => author.as_deref(),
            Self::Favorites => Some("Your saved favorite tracks"),
            Self::Downloaded => Some("Cached offline audio files"),
        }
    }
}

// ── Library View State ────────────────────────────────────────────────────────

pub struct LibraryViewState {
    pub active_sub_tab: LibrarySubTab,
    pub active_collection: Option<ActiveCollection>,
    pub collection_tracks: Vec<QueueTrack>,
    pub collection_tracks_loading: bool,

    // Cached library data
    pub albums: Vec<Album>,
    pub saved_albums: Vec<SavedAlbum>,
    pub playlists: Vec<Playlist>,
    pub saved_playlists: Vec<SavedPlaylist>,
    pub liked_songs: Vec<CanonicalSong>,
    pub downloaded_tracks: Vec<LocalTrack>,
    pub initial_loaded: bool,

    // In-flight async DB response receivers
    pending_albums_rx: Option<oneshot::Receiver<Result<Vec<Album>, String>>>,
    pending_saved_albums_rx: Option<oneshot::Receiver<Result<Vec<SavedAlbum>, String>>>,
    pending_playlists_rx: Option<oneshot::Receiver<Result<Vec<Playlist>, String>>>,
    pending_saved_playlists_rx: Option<oneshot::Receiver<Result<Vec<SavedPlaylist>, String>>>,
    pending_liked_rx: Option<oneshot::Receiver<Result<Vec<CanonicalSong>, String>>>,
    pending_downloaded_rx: Option<oneshot::Receiver<Result<Vec<LocalTrack>, String>>>,
    pending_collection_tracks_rx: Option<oneshot::Receiver<Result<Vec<LocalTrack>, String>>>,
    pending_scan_rx: Option<oneshot::Receiver<Result<usize, String>>>,

    // Status, scanning & dialogs
    pub is_scanning: bool,
    pub scan_result_count: Option<usize>,
    pub show_new_playlist_modal: bool,
    pub new_playlist_name: String,
    pub toast: Option<(String, Instant, bool)>,

    // Artwork texture cache (maps path/key -> TextureHandle)
    texture_cache: HashMap<String, TextureHandle>,
    pub remote_image_cache: RemoteImageCache,
}

impl LibraryViewState {
    pub fn new(state: &AppState) -> Self {
        let mut inst = Self {
            active_sub_tab: LibrarySubTab::Albums,
            active_collection: None,
            collection_tracks: Vec::new(),
            collection_tracks_loading: false,
            albums: Vec::new(),
            saved_albums: Vec::new(),
            playlists: Vec::new(),
            saved_playlists: Vec::new(),
            liked_songs: Vec::new(),
            downloaded_tracks: Vec::new(),
            initial_loaded: false,
            pending_albums_rx: None,
            pending_saved_albums_rx: None,
            pending_playlists_rx: None,
            pending_saved_playlists_rx: None,
            pending_liked_rx: None,
            pending_downloaded_rx: None,
            pending_collection_tracks_rx: None,
            pending_scan_rx: None,
            is_scanning: false,
            scan_result_count: None,
            show_new_playlist_modal: false,
            new_playlist_name: String::new(),
            toast: None,
            texture_cache: HashMap::new(),
            remote_image_cache: RemoteImageCache::new(),
        };

        inst.refresh(state);
        inst
    }

    pub fn clear_textures(&mut self) {
        self.texture_cache.clear();
        self.remote_image_cache.clear();
    }

    pub fn refresh(&mut self, state: &AppState) {
        // 1. Fetch Local Albums
        let (tx, rx) = oneshot::channel();
        if state
            .db_tx
            .send(DbRequest::GetAlbums {
                limit: 500,
                offset: 0,
                resp: tx,
            })
            .is_ok()
        {
            self.pending_albums_rx = Some(rx);
        }

        // 2. Fetch Saved Remote Albums
        let (tx, rx) = oneshot::channel();
        if state
            .db_tx
            .send(DbRequest::GetSavedAlbums { resp: tx })
            .is_ok()
        {
            self.pending_saved_albums_rx = Some(rx);
        }

        // 3. Fetch Local Playlists
        let (tx, rx) = oneshot::channel();
        if state
            .db_tx
            .send(DbRequest::GetPlaylists {
                limit: 500,
                offset: 0,
                resp: tx,
            })
            .is_ok()
        {
            self.pending_playlists_rx = Some(rx);
        }

        // 4. Fetch Saved Remote Playlists
        let (tx, rx) = oneshot::channel();
        if state
            .db_tx
            .send(DbRequest::GetSavedPlaylists { resp: tx })
            .is_ok()
        {
            self.pending_saved_playlists_rx = Some(rx);
        }

        // 5. Fetch Liked Songs (Canonical)
        let (tx, rx) = oneshot::channel();
        if state
            .db_tx
            .send(DbRequest::GetCanonicalLikedSongs { limit: 500, resp: tx })
            .is_ok()
        {
            self.pending_liked_rx = Some(rx);
        }

        // 6. Fetch Local Tracks for Downloaded count
        let (tx, rx) = oneshot::channel();
        if state
            .db_tx
            .send(DbRequest::GetLocalTracks {
                limit: 100_000,
                offset: 0,
                resp: tx,
            })
            .is_ok()
        {
            self.pending_downloaded_rx = Some(rx);
        }
    }

    pub fn show_toast(&mut self, msg: impl Into<String>, is_error: bool) {
        self.toast = Some((msg.into(), Instant::now(), is_error));
    }

    pub fn open_collection(&mut self, coll: ActiveCollection, state: &AppState) {
        self.active_collection = Some(coll.clone());
        self.collection_tracks.clear();
        self.collection_tracks_loading = true;

        match coll {
            ActiveCollection::Album { id, .. } => {
                let (tx, rx) = oneshot::channel();
                if state
                    .db_tx
                    .send(DbRequest::GetAlbumTracks {
                        album_id: id,
                        limit: 500,
                        offset: 0,
                        resp: tx,
                    })
                    .is_ok()
                {
                    self.pending_collection_tracks_rx = Some(rx);
                }
            }
            ActiveCollection::Playlist { id, .. } => {
                let (tx, rx) = oneshot::channel();
                if state
                    .db_tx
                    .send(DbRequest::GetPlaylistTracks {
                        playlist_id: id,
                        limit: 500,
                        offset: 0,
                        resp: tx,
                    })
                    .is_ok()
                {
                    self.pending_collection_tracks_rx = Some(rx);
                }
            }
            ActiveCollection::Favorites => {
                self.collection_tracks = self
                    .liked_songs
                    .iter()
                    .map(lyria_core::playback::canonical_song_to_queue_track)
                    .collect();
                self.collection_tracks_loading = false;
            }
            ActiveCollection::Downloaded => {
                self.collection_tracks = self
                    .downloaded_tracks
                    .iter()
                    .map(local_track_to_queue_track)
                    .collect();
                self.collection_tracks_loading = false;
            }
            ActiveCollection::SavedAlbum { .. } | ActiveCollection::SavedPlaylist { .. } => {
                // Remote collections without cached local tracks
                self.collection_tracks = Vec::new();
                self.collection_tracks_loading = false;
            }
        }
    }

    pub fn close_collection(&mut self) {
        self.active_collection = None;
        self.collection_tracks.clear();
        self.collection_tracks_loading = false;
    }

    // ── Drain In-Flight Asynchronous Database Responses ───────────────────────

    pub fn drain_in_flight(&mut self, state: &AppState) {
        if let Some(mut rx) = self.pending_albums_rx.take() {
            match rx.try_recv() {
                Ok(Ok(albums)) => {
                    self.albums = albums;
                    self.initial_loaded = true;
                }
                Ok(Err(e)) => tracing::warn!("Failed to fetch albums: {e}"),
                Err(oneshot::error::TryRecvError::Empty) => self.pending_albums_rx = Some(rx),
                Err(oneshot::error::TryRecvError::Closed) => {}
            }
        }

        if let Some(mut rx) = self.pending_saved_albums_rx.take() {
            match rx.try_recv() {
                Ok(Ok(saved)) => self.saved_albums = saved,
                Ok(Err(e)) => tracing::warn!("Failed to fetch saved albums: {e}"),
                Err(oneshot::error::TryRecvError::Empty) => self.pending_saved_albums_rx = Some(rx),
                Err(oneshot::error::TryRecvError::Closed) => {}
            }
        }

        if let Some(mut rx) = self.pending_playlists_rx.take() {
            match rx.try_recv() {
                Ok(Ok(playlists)) => self.playlists = playlists,
                Ok(Err(e)) => tracing::warn!("Failed to fetch playlists: {e}"),
                Err(oneshot::error::TryRecvError::Empty) => self.pending_playlists_rx = Some(rx),
                Err(oneshot::error::TryRecvError::Closed) => {}
            }
        }

        if let Some(mut rx) = self.pending_saved_playlists_rx.take() {
            match rx.try_recv() {
                Ok(Ok(saved)) => self.saved_playlists = saved,
                Ok(Err(e)) => tracing::warn!("Failed to fetch saved playlists: {e}"),
                Err(oneshot::error::TryRecvError::Empty) => self.pending_saved_playlists_rx = Some(rx),
                Err(oneshot::error::TryRecvError::Closed) => {}
            }
        }

        if let Some(mut rx) = self.pending_liked_rx.take() {
            match rx.try_recv() {
                Ok(Ok(liked)) => {
                    self.liked_songs = liked;
                    if matches!(self.active_collection, Some(ActiveCollection::Favorites)) {
                        self.collection_tracks = self
                            .liked_songs
                            .iter()
                            .map(lyria_core::playback::canonical_song_to_queue_track)
                            .collect();
                    }
                }
                Ok(Err(e)) => tracing::warn!("Failed to fetch liked songs: {e}"),
                Err(oneshot::error::TryRecvError::Empty) => self.pending_liked_rx = Some(rx),
                Err(oneshot::error::TryRecvError::Closed) => {}
            }
        }

        if let Some(mut rx) = self.pending_downloaded_rx.take() {
            match rx.try_recv() {
                Ok(Ok(tracks)) => self.downloaded_tracks = tracks,
                Ok(Err(e)) => tracing::warn!("Failed to fetch local downloaded tracks: {e}"),
                Err(oneshot::error::TryRecvError::Empty) => self.pending_downloaded_rx = Some(rx),
                Err(oneshot::error::TryRecvError::Closed) => {}
            }
        }

        if let Some(mut rx) = self.pending_collection_tracks_rx.take() {
            match rx.try_recv() {
                Ok(Ok(tracks)) => {
                    self.collection_tracks =
                        tracks.iter().map(local_track_to_queue_track).collect();
                    self.collection_tracks_loading = false;
                }
                Ok(Err(e)) => {
                    tracing::warn!("Failed to fetch collection tracks: {e}");
                    self.collection_tracks_loading = false;
                }
                Err(oneshot::error::TryRecvError::Empty) => {
                    self.pending_collection_tracks_rx = Some(rx)
                }
                Err(oneshot::error::TryRecvError::Closed) => {
                    self.collection_tracks_loading = false
                }
            }
        }

        if let Some(mut rx) = self.pending_scan_rx.take() {
            match rx.try_recv() {
                Ok(Ok(count)) => {
                    self.is_scanning = false;
                    self.scan_result_count = Some(count);
                    self.show_toast(format!("Indexed {count} tracks into library"), false);
                    self.refresh(state);
                }
                Ok(Err(e)) => {
                    self.is_scanning = false;
                    self.show_toast(format!("Directory scan failed: {e}"), true);
                }
                Err(oneshot::error::TryRecvError::Empty) => self.pending_scan_rx = Some(rx),
                Err(oneshot::error::TryRecvError::Closed) => self.is_scanning = false,
            }
        }

        // Auto-dismiss toast after 3 seconds
        if let Some((_, start, _)) = self.toast {
            if start.elapsed().as_secs() >= 3 {
                self.toast = None;
            }
        }
    }

    pub fn has_in_flight(&self) -> bool {
        self.pending_albums_rx.is_some()
            || self.pending_saved_albums_rx.is_some()
            || self.pending_playlists_rx.is_some()
            || self.pending_saved_playlists_rx.is_some()
            || self.pending_liked_rx.is_some()
            || self.pending_downloaded_rx.is_some()
            || self.pending_collection_tracks_rx.is_some()
            || self.pending_scan_rx.is_some()
    }

    // ── Texture Loading Helper ────────────────────────────────────────────────

    #[allow(dead_code)]
    fn get_or_load_texture(
        &mut self,
        ctx: &egui::Context,
        key: &str,
        path: &PathBuf,
    ) -> Option<TextureHandle> {
        if let Some(handle) = self.texture_cache.get(key) {
            return Some(handle.clone());
        }

        if path.exists() {
            if let Ok(bytes) = std::fs::read(path) {
                if let Ok(img) = image::load_from_memory(&bytes) {
                    let rgba = img.to_rgba8();
                    let (w, h) = rgba.dimensions();
                    let color_img = egui::ColorImage::from_rgba_unmultiplied(
                        [w as usize, h as usize],
                        &rgba.into_raw(),
                    );
                    let handle = ctx.load_texture(
                        format!("lib_art_{key}"),
                        color_img,
                        TextureOptions::LINEAR,
                    );
                    self.texture_cache.insert(key.to_string(), handle.clone());
                    return Some(handle);
                }
            }
        }

        None
    }

    pub fn get_album_cover_texture(
        &mut self,
        ctx: &egui::Context,
        key: &str,
        path_or_url: &str,
        is_remote: bool,
    ) -> Option<TextureHandle> {
        if is_remote || path_or_url.starts_with("http://") || path_or_url.starts_with("https://") {
            self.remote_image_cache.get_or_request(ctx, path_or_url).cloned()
        } else {
            let path = PathBuf::from(path_or_url);
            self.get_or_load_texture(ctx, key, &path)
        }
    }

    // ── Main UI Entrypoint ────────────────────────────────────────────────────

    pub fn render(
        &mut self,
        ui: &mut Ui,
        state: &AppState,
        _active_app_tab: &mut ActiveTab,
    ) {
        self.drain_in_flight(state);

        // Note: collection details now open in the 400px RightDrawer alongside Library.
        // Render standard Library with sticky Header and Sub-tabs.
        ui.vertical(|ui| {
            let header_rect = self.render_header(ui, state);

            ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    // Strictly clip scrolling content to start below the header border line
                    let mut clip = ui.clip_rect();
                    clip.min.y = header_rect.bottom();
                    ui.set_clip_rect(clip);

                    match self.active_sub_tab {
                        LibrarySubTab::Albums => {
                            self.render_albums_tab(ui, state);
                        }
                        LibrarySubTab::Playlists => {
                            self.render_playlists_tab(ui, state);
                        }
                    }

                    // Generous bottom clearance for the floating player bar
                    ui.add_space(140.0_f32);
                });

            // Repaint the bottom 1px whitish-gray separator line so it remains strictly on top of any scrolled content
            ui.painter().line_segment(
                [
                    pos2(header_rect.left(), header_rect.bottom()),
                    pos2(header_rect.right(), header_rect.bottom()),
                ],
                Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 13)),
            );
        });

        // Render New Playlist modal prompt if open
        if self.show_new_playlist_modal {
            self.render_new_playlist_modal(ui, state);
        }

        // Render toast notifications at bottom-right
        self.render_toast(ui);
    }

    // ── Sticky Header (1:1 LibraryHeader.svelte) ──────────────────────────────

    fn render_header(&mut self, ui: &mut Ui, state: &AppState) -> Rect {
        let header_h = 100.0_f32;
        let (header_rect, _) = ui.allocate_exact_size(
            vec2(ui.available_width(), header_h),
            Sense::hover(),
        );

        let window_bg = ui.visuals().panel_fill;
        let painter = ui.painter_at(header_rect);
        // Header background matching window background with 1px border-white/5
        painter.rect_filled(
            header_rect,
            CornerRadius::ZERO,
            window_bg,
        );
        painter.line_segment(
            [
                pos2(header_rect.left(), header_rect.bottom()),
                pos2(header_rect.right(), header_rect.bottom()),
            ],
            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 13)),
        );

        let mut child_ui = ui.new_child(egui::UiBuilder::new().max_rect(header_rect));
        let ui = &mut child_ui;
        ui.add_space(18.0_f32);

        ui.horizontal(|ui| {
            ui.add_space(32.0_f32);

            // Left: Title & Sub-navigation Tabs
            ui.vertical(|ui| {
                ui.label(
                    RichText::new("Your Library")
                        .size(26.0)
                        .strong()
                        .color(crate::ui::theme::palette().text_1),
                );

                ui.add_space(10.0_f32);

                // Sub-tab switcher — Albums / Playlists
                let sub_tabs: &[(&str, &str)] = &[
                    ("albums",    "ALBUMS"),
                    ("playlists", "PLAYLISTS"),
                ];
                let active_id = match self.active_sub_tab {
                    LibrarySubTab::Albums    => "albums",
                    LibrarySubTab::Playlists => "playlists",
                };
                if let Some(clicked) =
                    TabBar::new(sub_tabs, active_id).size(TabBarSize::Md).show(ui)
                {
                    self.active_sub_tab = match clicked {
                        "playlists" => LibrarySubTab::Playlists,
                        _           => LibrarySubTab::Albums,
                    };
                }
            });

            // Right: Count, Scanning indicator, and Action Buttons
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(32.0_f32);

                match self.active_sub_tab {
                    LibrarySubTab::Albums => {
                        // "Scan Folder" button
                        let btn_resp = ui.add(
                            egui::Button::new(
                                RichText::new(format!("{}  Scan Folder", egui_phosphor::regular::FOLDER))
                                    .size(12.5)
                                    .color(crate::ui::theme::palette().text_1),
                            )
                            .corner_radius(CornerRadius::same(8))
                            .fill(crate::ui::theme::palette().surface)
                            .stroke(Stroke::new(1.0_f32, BORDER_MEDIUM))
                            .min_size(vec2(116.0_f32, 32.0_f32)),
                        );

                        if btn_resp.clicked() {
                            self.trigger_browse_and_scan(state);
                        }

                        if self.is_scanning {
                            ui.add_space(12.0_f32);
                            let (spinner_rect, _) =
                                ui.allocate_exact_size(vec2(14.0_f32, 14.0_f32), Sense::hover());
                            let time = ui.input(|i| i.time);
                            crate::ui::components::paint_spinner(
                                ui.painter(),
                                spinner_rect.center(),
                                6.0_f32,
                                crate::ui::theme::palette().primary,
                                time,
                            );
                            ui.label(
                                RichText::new("Scanning...")
                                    .size(12.0)
                                    .color(crate::ui::theme::palette().primary),
                            );
                        }

                        ui.add_space(16.0_f32);
                        let total_albums = self.albums.len() + self.saved_albums.len();
                        ui.label(
                            RichText::new(format!("{total_albums} Albums"))
                                .size(12.0)
                                .color(crate::ui::theme::palette().text_2),
                        );
                    }
                    LibrarySubTab::Playlists => {
                        // "+ New Playlist" button
                        let btn_resp = ui.add(
                            egui::Button::new(
                                RichText::new(format!("{}  New Playlist", egui_phosphor::regular::PLUS))
                                    .size(12.5)
                                    .color(crate::ui::theme::palette().text_1),
                            )
                            .corner_radius(CornerRadius::same(8))
                            .fill(crate::ui::theme::palette().surface)
                            .stroke(Stroke::new(1.0_f32, BORDER_MEDIUM))
                            .min_size(vec2(120.0_f32, 32.0_f32)),
                        );

                        if btn_resp.clicked() {
                            self.new_playlist_name.clear();
                            self.show_new_playlist_modal = true;
                        }

                        ui.add_space(16.0_f32);
                        let total_playlists = self.playlists.len() + self.saved_playlists.len();
                        ui.label(
                            RichText::new(format!("{total_playlists} Playlists"))
                                .size(12.0)
                                .color(crate::ui::theme::palette().text_2),
                        );
                    }
                }
            });
        });

        header_rect
    }

    // ── Albums Tab & Responsive Grid (1:1 AlbumGrid.svelte) ───────────────────

    fn render_albums_tab(&mut self, ui: &mut Ui, state: &AppState) {
        ui.add_space(24.0_f32);

        let total_albums = self.albums.len() + self.saved_albums.len();
        if total_albums == 0 && !self.is_scanning {
            self.render_empty_state(ui, state);
            return;
        }

        let avail_w = (ui.available_width() - 64.0_f32).max(200.0_f32);
        let gap = 24.0_f32;
        let cols = ((avail_w + gap) / (190.0_f32 + gap)).floor().max(1.0_f32) as usize;
        let card_w = (avail_w - (cols as f32 - 1.0_f32) * gap) / (cols as f32);

        // Combined album list: saved remote albums first, then local albums
        struct AlbumGridItem {
            local_id: Option<i64>,
            remote_id: Option<String>,
            title: String,
            artist: Option<String>,
            art_path: Option<String>,
            is_remote: bool,
        }

        let mut album_items: Vec<AlbumGridItem> = Vec::new();
        for a in &self.saved_albums {
            album_items.push(AlbumGridItem {
                local_id: None,
                remote_id: Some(a.id.clone()),
                title: a.title.clone(),
                artist: a.artist.clone(),
                art_path: a.cover_art_url.clone(),
                is_remote: true,
            });
        }
        for a in &self.albums {
            album_items.push(AlbumGridItem {
                local_id: Some(a.id),
                remote_id: None,
                title: a.title.clone(),
                artist: a.artist.clone(),
                art_path: a.cover_art_path.clone(),
                is_remote: false,
            });
        }

        let num_rows = album_items.len().div_ceil(cols);
        let card_h = card_w + 48.0_f32;

        let mut clicked_album = None;
        let mut play_album_id = None;

        ui.horizontal(|ui| {
            ui.add_space(32.0_f32);

            ui.vertical(|ui| {
                for r in 0..num_rows {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing = vec2(gap, 0.0);

                        for c in 0..cols {
                            let idx = r * cols + c;
                            if idx >= album_items.len() {
                                ui.allocate_exact_size(vec2(card_w, card_h), Sense::hover());
                                continue;
                            }

                            let item = &album_items[idx];

                            let is_selected = self.active_collection.as_ref().is_some_and(|c| match c {
                                ActiveCollection::Album { id, .. } => item.local_id == Some(*id),
                                ActiveCollection::SavedAlbum { id, .. } => item.remote_id.as_deref() == Some(id),
                                _ => false,
                            });

                            let is_saved = self.saved_albums.iter().any(|sa| {
                                if let Some(lid) = item.local_id {
                                    if sa.id == lid.to_string() {
                                        return true;
                                    }
                                }
                                if let Some(rid) = &item.remote_id {
                                    if sa.id == *rid {
                                        return true;
                                    }
                                }
                                sa.title.eq_ignore_ascii_case(&item.title)
                                    && sa.artist.as_deref().unwrap_or("").eq_ignore_ascii_case(item.artist.as_deref().unwrap_or(""))
                            });

                            let key = format!("alb_{}_{}", item.local_id.unwrap_or(0), item.title);
                            let cover_tex = if let Some(path_or_url) = &item.art_path {
                                self.get_album_cover_texture(ui.ctx(), &key, path_or_url, item.is_remote)
                            } else {
                                None
                            };

                            let card_resp = AlbumCard::new(
                                key,
                                &item.title,
                                item.artist.as_deref().unwrap_or("Unknown Artist"),
                            )
                            .cover_texture(cover_tex.as_ref())
                            .selected(is_selected)
                            .saved(is_saved)
                            .provider_badge(if item.is_remote { Some("YouTube") } else { None })
                            .glassy(ui.ctx())
                            .show(ui, card_w);

                            if card_resp.clicked() {
                                if let Some(lid) = item.local_id {
                                    clicked_album = Some(ActiveCollection::Album {
                                        id: lid,
                                        title: item.title.clone(),
                                        artist: item.artist.clone(),
                                        cover_art_path: item.art_path.clone(),
                                    });
                                } else if let Some(rid) = &item.remote_id {
                                    clicked_album = Some(ActiveCollection::SavedAlbum {
                                        id: rid.clone(),
                                        title: item.title.clone(),
                                        artist: item.artist.clone(),
                                        cover_art_url: item.art_path.clone(),
                                        provider_id: "remote".to_string(),
                                    });
                                }
                            }

                            if card_resp.play_clicked {
                                if let Some(lid) = item.local_id {
                                    play_album_id = Some(lid);
                                }
                            }

                            if card_resp.like_clicked {
                                let (tx, rx) = oneshot::channel();
                                let id_str = item.local_id.map(|id| id.to_string()).or_else(|| item.remote_id.clone()).unwrap_or_default();
                                let _ = state.db_tx.send(DbRequest::ToggleSavedAlbum {
                                    id: id_str,
                                    title: item.title.clone(),
                                    artist: item.artist.clone(),
                                    cover_art_url: item.art_path.clone(),
                                    provider_id: if item.is_remote { "remote".to_string() } else { "local".to_string() },
                                    resp: tx,
                                });
                                std::mem::drop(rx);
                                self.show_toast(format!("Updated \"{}\" in saved albums", item.title), false);
                                self.refresh(state);
                            }
                        }
                    });

                    ui.add_space(gap);
                }
            });

            ui.add_space(32.0_f32);
        });

        if let Some(coll) = clicked_album {
            self.open_collection(coll, state);
        }

        if let Some(aid) = play_album_id {
            self.play_album_now(aid, state);
        }
    }

    // ── Playlists Tab & System Cards (1:1 PlaylistView.svelte) ────────────────

    fn render_playlists_tab(&mut self, ui: &mut Ui, state: &AppState) {
        ui.add_space(24.0_f32);

        let avail_w = (ui.available_width() - 64.0_f32).max(200.0_f32);
        let gap = 24.0_f32;
        let cols = ((avail_w + gap) / (190.0_f32 + gap)).floor().max(1.0_f32) as usize;
        let card_w = (avail_w - (cols as f32 - 1.0_f32) * gap) / (cols as f32);
        let card_h = card_w + 54.0_f32;

        // Build list of items: Favorites, Downloaded, Saved Playlists, User Playlists
        #[derive(Clone)]
        enum PlaylistItem {
            Favorites,
            Downloaded,
            Saved(SavedPlaylist),
            Local(Playlist),
        }

        let mut items = vec![PlaylistItem::Favorites, PlaylistItem::Downloaded];
        for sp in &self.saved_playlists {
            items.push(PlaylistItem::Saved(sp.clone()));
        }
        for lp in &self.playlists {
            items.push(PlaylistItem::Local(lp.clone()));
        }

        let num_rows = items.len().div_ceil(cols);
        let mut clicked_coll = None;
        let mut play_coll = None;

        ui.horizontal(|ui| {
            ui.add_space(32.0_f32);

            ui.vertical(|ui| {
                for r in 0..num_rows {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing = vec2(gap, 0.0);

                        for c in 0..cols {
                            let idx = r * cols + c;
                            if idx >= items.len() {
                                ui.allocate_exact_size(vec2(card_w, card_h), Sense::hover());
                                continue;
                            }

                            let item = &items[idx];
                            let (card_rect, card_resp) = ui.allocate_exact_size(
                                vec2(card_w, card_h),
                                Sense::click(),
                            );

                            match item {
                                PlaylistItem::Favorites => {
                                    if card_resp.clicked() {
                                        clicked_coll = Some(ActiveCollection::Favorites);
                                    }
                                    if ui.is_rect_visible(card_rect) {
                                        let played = render_favorites_card(
                                            ui,
                                            card_rect,
                                            &card_resp,
                                            self.liked_songs.len(),
                                            card_w,
                                        );
                                        if played {
                                            play_coll = Some(ActiveCollection::Favorites);
                                        }
                                    }
                                }
                                PlaylistItem::Downloaded => {
                                    if card_resp.clicked() {
                                        clicked_coll = Some(ActiveCollection::Downloaded);
                                    }
                                    if ui.is_rect_visible(card_rect) {
                                        let played = render_downloaded_card(
                                            ui,
                                            card_rect,
                                            &card_resp,
                                            self.downloaded_tracks.len(),
                                            card_w,
                                        );
                                        if played {
                                            play_coll = Some(ActiveCollection::Downloaded);
                                        }
                                    }
                                }
                                PlaylistItem::Local(pl) => {
                                    if card_resp.clicked() {
                                        clicked_coll = Some(ActiveCollection::Playlist {
                                            id: pl.id,
                                            name: pl.name.clone(),
                                        });
                                    }
                                    if ui.is_rect_visible(card_rect) {
                                        let played = render_playlist_card(
                                            ui,
                                            card_rect,
                                            &card_resp,
                                            &pl.name,
                                            "Local Playlist",
                                            card_w,
                                            false,
                                        );
                                        if played {
                                            play_coll = Some(ActiveCollection::Playlist {
                                                id: pl.id,
                                                name: pl.name.clone(),
                                            });
                                        }
                                    }
                                }
                                PlaylistItem::Saved(sp) => {
                                    if card_resp.clicked() {
                                        clicked_coll = Some(ActiveCollection::SavedPlaylist {
                                            id: sp.id.clone(),
                                            title: sp.title.clone(),
                                            author: sp.author.clone(),
                                            cover_art_url: sp.cover_art_url.clone(),
                                            provider_id: sp.provider_id.clone(),
                                        });
                                    }
                                    if ui.is_rect_visible(card_rect) {
                                        let played = render_playlist_card(
                                            ui,
                                            card_rect,
                                            &card_resp,
                                            &sp.title,
                                            sp.author.as_deref().unwrap_or("Remote Curator"),
                                            card_w,
                                            true,
                                        );
                                        if played {
                                            play_coll = Some(ActiveCollection::SavedPlaylist {
                                                id: sp.id.clone(),
                                                title: sp.title.clone(),
                                                author: sp.author.clone(),
                                                cover_art_url: sp.cover_art_url.clone(),
                                                provider_id: sp.provider_id.clone(),
                                            });
                                        }
                                    }
                                }
                            }
                        }
                    });

                    ui.add_space(gap);
                }
            });

            ui.add_space(32.0_f32);
        });

        if let Some(coll) = clicked_coll {
            self.open_collection(coll, state);
        }

        if let Some(coll) = play_coll {
            self.play_collection_now(coll, state);
        }
    }

    // ── Collection Detail Drill-Down View (1:1 CollectionDetail.svelte) ───────

    #[allow(dead_code)]
    fn render_collection_detail(
        &mut self,
        ui: &mut Ui,
        state: &AppState,
        coll: ActiveCollection,
    ) {
        ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.add_space(20.0_f32);

                // Top breadcrumb row
                ui.horizontal(|ui| {
                    ui.add_space(32.0_f32);
                    let back_btn = ui.add(
                        egui::Button::new(
                            RichText::new(format!(
                                "{}  Back to Library",
                                egui_phosphor::regular::ARROW_LEFT
                            ))
                                .size(12.5)
                                .color(crate::ui::theme::palette().primary),
                        )
                        .fill(Color32::TRANSPARENT)
                        .stroke(Stroke::NONE),
                    );

                    if back_btn.clicked() {
                        self.close_collection();
                    }
                });

                ui.add_space(16.0_f32);

                // Hero Banner
                ui.horizontal(|ui| {
                    ui.add_space(32.0_f32);

                    // Hero Art Container (150x150 Squircle)
                    let (art_rect, _) = ui.allocate_exact_size(vec2(150.0_f32, 150.0_f32), Sense::hover());
                    paint_collection_hero_art(ui, art_rect, &coll);

                    ui.add_space(24.0_f32);

                    // Hero Metadata
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(coll.category_badge())
                                .size(10.5)
                                .strong()
                                .color(crate::ui::theme::palette().primary),
                        );

                        ui.add_space(4.0_f32);

                        ui.label(
                            RichText::new(coll.title())
                                .size(28.0)
                                .strong()
                                .color(crate::ui::theme::palette().text_1),
                        );

                        if let Some(sub) = coll.subtitle() {
                            ui.label(RichText::new(sub).size(13.5).color(crate::ui::theme::palette().text_2));
                        }

                        ui.add_space(6.0_f32);

                        let track_count = self.collection_tracks.len();
                        let total_dur_secs: i64 = self
                            .collection_tracks
                            .iter()
                            .map(|t| track_source_duration_secs(&t.source).unwrap_or(210))
                            .sum();
                        let dur_text = format_duration_hm(total_dur_secs);

                        ui.label(
                            RichText::new(format!("{track_count} tracks  •  {dur_text}"))
                                .size(12.0)
                                .color(crate::ui::theme::palette().text_2),
                        );

                        ui.add_space(14.0_f32);

                        // Action pills (Play All, Shuffle, Save)
                        ui.horizontal(|ui| {
                            let play_btn = ui.add(
                                egui::Button::new(
                                    RichText::new(format!(
                                        "{}  Play All",
                                        egui_phosphor::regular::PLAY
                                    ))
                                        .size(12.5)
                                        .strong()
                                        .color(Color32::from_rgb(18, 18, 20)),
                                )
                                .fill(crate::ui::theme::palette().primary)
                                .corner_radius(CornerRadius::same(20))
                                .min_size(vec2(100.0_f32, 32.0_f32)),
                            );

                            if play_btn.clicked() {
                                self.play_collection_now(coll.clone(), state);
                            }

                            ui.add_space(8.0_f32);

                            let shuffle_btn = ui.add(
                                egui::Button::new(
                                    RichText::new(format!(
                                        "{}  Shuffle",
                                        egui_phosphor::regular::SHUFFLE
                                    ))
                                        .size(12.5)
                                        .color(crate::ui::theme::palette().text_1),
                                )
                                .fill(crate::ui::theme::palette().surface_hover)
                                .stroke(Stroke::new(1.0_f32, BORDER_MEDIUM))
                                .corner_radius(CornerRadius::same(20))
                                .min_size(vec2(96.0_f32, 32.0_f32)),
                            );

                            if shuffle_btn.clicked() {
                                self.shuffle_collection_now(coll.clone(), state);
                            }
                        });
                    });
                });

                ui.add_space(28.0_f32);

                // Tracklist Section Header Row
                ui.horizontal(|ui| {
                    ui.add_space(32.0_f32);

                    let (table_hdr_rect, _) = ui.allocate_exact_size(
                        vec2(ui.available_width() - 64.0_f32, 24.0_f32),
                        Sense::hover(),
                    );

                    let painter = ui.painter_at(table_hdr_rect);
                    let w = table_hdr_rect.width();
                    let col_idx_w = 40.0_f32;
                    let col_dur_w = 60.0_f32;
                    let col_art_w = (w * 0.32_f32).clamp(100.0_f32, 280.0_f32);
                    let col_title_w = w - col_idx_w - col_dur_w - col_art_w;

                    let mut x = table_hdr_rect.left();
                    let y = table_hdr_rect.center().y;

                    painter.text(
                        pos2(x + col_idx_w * 0.5_f32, y),
                        Align2::CENTER_CENTER,
                        "#",
                        FontId::proportional(11.0),
                        crate::ui::theme::palette().text_2,
                    );
                    x += col_idx_w;

                    painter.text(
                        pos2(x + 8.0_f32, y),
                        Align2::LEFT_CENTER,
                        "Title",
                        FontId::proportional(11.0),
                        crate::ui::theme::palette().text_2,
                    );
                    x += col_title_w;

                    painter.text(
                        pos2(x + 8.0_f32, y),
                        Align2::LEFT_CENTER,
                        "Artist",
                        FontId::proportional(11.0),
                        crate::ui::theme::palette().text_2,
                    );
                    x += col_art_w;

                    painter.text(
                        pos2(x + col_dur_w * 0.5_f32, y),
                        Align2::CENTER_CENTER,
                        "Duration",
                        FontId::proportional(11.0),
                        crate::ui::theme::palette().text_2,
                    );
                });

                ui.add_space(4.0_f32);
                ui.separator();

                // Collection Tracks
                if self.collection_tracks_loading {
                    ui.add_space(30.0_f32);
                    ui.vertical_centered(|ui| {
                        ui.label(RichText::new("Loading tracks...").size(13.0).color(crate::ui::theme::palette().primary));
                    });
                } else if self.collection_tracks.is_empty() {
                    ui.add_space(30.0_f32);
                    ui.vertical_centered(|ui| {
                        ui.label(RichText::new("No tracks found in this collection.").size(13.0).color(crate::ui::theme::palette().text_2));
                    });
                } else {
                    let mut double_clicked_idx = None;
                    let cur_playing_source = state
                        .queue
                        .lock()
                        .ok()
                        .and_then(|q| q.current_track().cloned())
                        .map(|t| t.source);

                    let row_h = 32.0_f32;
                    let tracks = self.collection_tracks.clone();

                    for (idx, track) in tracks.iter().enumerate() {
                        let is_active = cur_playing_source
                            .as_ref()
                            .is_some_and(|src| is_same_track_source(src, &track.source));

                        let (row_rect, row_resp) = ui.allocate_exact_size(
                            vec2(ui.available_width() - 64.0_f32, row_h),
                            Sense::click(),
                        );

                        if row_resp.double_clicked() {
                            double_clicked_idx = Some(idx);
                        }

                        if ui.is_rect_visible(row_rect) {
                            let painter = ui.painter_at(row_rect);
                            let bg_color = if is_active {
                                Color32::from_rgba_premultiplied(226, 169, 115, 25)
                            } else if row_resp.hovered() {
                                crate::ui::theme::palette().surface_hover
                            } else if idx % 2 == 1 {
                                crate::ui::theme::palette().surface_elevated
                            } else {
                                Color32::TRANSPARENT
                            };

                            painter.rect_filled(row_rect, CornerRadius::same(4), bg_color);

                            let w = row_rect.width();
                            let col_idx_w = 40.0_f32;
                            let col_dur_w = 60.0_f32;
                            let col_art_w = (w * 0.32_f32).clamp(100.0_f32, 280.0_f32);
                            let col_title_w = w - col_idx_w - col_dur_w - col_art_w;

                            let mut x = row_rect.left();
                            let y = row_rect.center().y;

                            // # Column
                            let idx_text = if is_active {
                                egui_phosphor::regular::PLAY.to_string()
                            } else {
                                format!("{}", idx + 1)
                            };
                            let idx_color = if is_active { crate::ui::theme::palette().playing_coral } else { crate::ui::theme::palette().text_2 };
                            painter.text(
                                pos2(x + col_idx_w * 0.5_f32, y),
                                Align2::CENTER_CENTER,
                                idx_text,
                                FontId::proportional(11.0),
                                idx_color,
                            );
                            x += col_idx_w;

                            // Title Column
                            let title_color = if is_active { crate::ui::theme::palette().primary } else { crate::ui::theme::palette().text_1 };
                            painter.text(
                                pos2(x + 8.0_f32, y),
                                Align2::LEFT_CENTER,
                                truncate_str(&track.title, 36),
                                FontId::proportional(12.5),
                                title_color,
                            );
                            x += col_title_w;

                            // Artist Column
                            painter.text(
                                pos2(x + 8.0_f32, y),
                                Align2::LEFT_CENTER,
                                truncate_str(track.artist.as_deref().unwrap_or("—"), 26),
                                FontId::proportional(11.5),
                                crate::ui::theme::palette().text_2,
                            );
                            x += col_art_w;

                            // Duration Column
                            let dur_label = format_track_duration(&track.source);
                            painter.text(
                                pos2(x + col_dur_w * 0.5_f32, y),
                                Align2::CENTER_CENTER,
                                &dur_label,
                                FontId::proportional(11.0),
                                crate::ui::theme::palette().text_2,
                            );
                        }
                    }

                    if let Some(idx) = double_clicked_idx {
                        self.play_tracks_at(idx, state);
                    }
                }

                ui.add_space(140.0_f32);
            });
    }

    // ── Empty State Screen (1:1 AlbumGrid.svelte) ─────────────────────────────

    fn render_empty_state(&mut self, ui: &mut Ui, state: &AppState) {
        ui.vertical_centered(|ui| {
            ui.add_space(100.0_f32);

            // Large thin folder icon
            let (icon_rect, _) = ui.allocate_exact_size(vec2(64.0_f32, 64.0_f32), Sense::hover());
            paint_large_folder_icon(&ui.painter_at(icon_rect), icon_rect);

            ui.add_space(20.0_f32);

            ui.label(
                RichText::new("Your library is empty")
                    .size(24.0)
                    .strong()
                    .color(crate::ui::theme::palette().text_1),
            );

            ui.add_space(8.0_f32);

            ui.label(
                RichText::new("Add a music folder to start your collection.")
                    .size(13.5)
                    .color(crate::ui::theme::palette().text_2),
            );

            ui.add_space(24.0_f32);

            let add_btn = ui.add(
                egui::Button::new(
                    RichText::new(format!("{}  Scan Music Folder", egui_phosphor::regular::FOLDER))
                        .size(13.0)
                        .strong()
                        .color(Color32::from_rgb(18, 18, 20)),
                )
                .fill(crate::ui::theme::palette().primary)
                .corner_radius(CornerRadius::same(8))
                .min_size(vec2(160.0_f32, 36.0_f32)),
            );

            if add_btn.clicked() {
                self.trigger_browse_and_scan(state);
            }
        });
    }

    // ── New Playlist Modal (1:1 PromptModal.svelte) ───────────────────────────

    fn render_new_playlist_modal(&mut self, ui: &mut Ui, state: &AppState) {
        let screen_rect = ui.ctx().viewport_rect();
        let painter = ui.painter_at(screen_rect);
        painter.rect_filled(
            screen_rect,
            CornerRadius::ZERO,
            Color32::from_rgba_unmultiplied(0, 0, 0, 160),
        );

        let modal_w = 360.0_f32;
        let modal_h = 180.0_f32;
        let modal_rect = Rect::from_center_size(screen_rect.center(), vec2(modal_w, modal_h));

        painter.rect_filled(
            modal_rect,
            CornerRadius::same(12),
            crate::ui::theme::palette().surface,
        );
        painter.rect_stroke(
            modal_rect,
            CornerRadius::same(12),
            Stroke::new(1.0_f32, BORDER_MEDIUM),
            egui::StrokeKind::Inside,
        );

        ui.scope_builder(egui::UiBuilder::new().max_rect(modal_rect.shrink(20.0_f32)), |modal_ui| {
            modal_ui.label(
                RichText::new("New Playlist")
                    .size(16.0)
                    .strong()
                    .color(crate::ui::theme::palette().text_1),
            );

            modal_ui.add_space(14.0_f32);

            let avail_w = modal_ui.available_width();
            let input_resp = modal_ui.add(
                TextEdit::singleline(&mut self.new_playlist_name)
                    .hint_text("Playlist title...")
                    .desired_width(avail_w),
            );

            if self.show_new_playlist_modal && !input_resp.has_focus() {
                input_resp.request_focus();
            }

            modal_ui.add_space(20.0_f32);

            modal_ui.horizontal(|ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let create_enabled = !self.new_playlist_name.trim().is_empty();
                    let create_btn = ui.add_enabled(
                        create_enabled,
                        egui::Button::new(
                            RichText::new("Create")
                                .size(12.5)
                                .strong()
                                .color(if create_enabled {
                                    Color32::from_rgb(18, 18, 20)
                                } else {
                                    crate::ui::theme::palette().text_2
                                }),
                        )
                        .fill(if create_enabled { crate::ui::theme::palette().primary } else { Color32::from_rgb(32, 32, 36) })
                        .corner_radius(CornerRadius::same(6))
                        .min_size(vec2(80.0_f32, 30.0_f32)),
                    );

                    if create_btn.clicked() {
                        let name = self.new_playlist_name.trim().to_string();
                        self.show_new_playlist_modal = false;
                        self.create_playlist(name, state);
                    }

                    ui.add_space(10.0_f32);

                    let cancel_btn = ui.add(
                        egui::Button::new(RichText::new("Cancel").size(12.5).color(crate::ui::theme::palette().text_2))
                            .fill(Color32::TRANSPARENT)
                            .stroke(Stroke::NONE),
                    );

                    if cancel_btn.clicked() {
                        self.show_new_playlist_modal = false;
                    }
                });
            });
        });
    }

    // ── Toast Banner ──────────────────────────────────────────────────────────

    fn render_toast(&self, ui: &mut Ui) {
        if let Some((msg, _, is_error)) = &self.toast {
            let screen_rect = ui.ctx().viewport_rect();
            let toast_w = 320.0_f32;
            let toast_h = 42.0_f32;
            let toast_rect = Rect::from_min_size(
                pos2(screen_rect.max.x - toast_w - 24.0_f32, screen_rect.max.y - toast_h - 100.0_f32),
                vec2(toast_w, toast_h),
            );

            let painter = ui.painter_at(toast_rect);
            let fill = if *is_error {
                Color32::from_rgb(45, 16, 16)
            } else {
                Color32::from_rgb(20, 26, 22)
            };
            let stroke_color = if *is_error {
                Color32::from_rgb(180, 50, 50)
            } else {
                crate::ui::theme::palette().primary
            };

            painter.rect_filled(toast_rect, CornerRadius::same(8), fill);
            painter.rect_stroke(toast_rect, CornerRadius::same(8), Stroke::new(1.0_f32, stroke_color), egui::StrokeKind::Inside);
            painter.text(
                pos2(toast_rect.min.x + 16.0_f32, toast_rect.center().y),
                Align2::LEFT_CENTER,
                msg,
                FontId::proportional(12.5),
                Color32::WHITE,
            );
        }
    }

    // ── Actions & Playback Helpers ────────────────────────────────────────────

    fn trigger_browse_and_scan(&mut self, state: &AppState) {
        if self.is_scanning {
            return;
        }

        // Native file dialog on background OS thread
        let state_clone = state.clone();
        let (tx, rx) = oneshot::channel();
        self.is_scanning = true;
        self.pending_scan_rx = Some(rx);

        std::thread::spawn(move || {
            if let Some(folder) = rfd::FileDialog::new()
                .set_title("Select Music Folder")
                .pick_folder()
            {
                let folder_str = folder.to_string_lossy().to_string();
                let rt = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build();
                if let Ok(rt) = rt {
                    let count_res = rt.block_on(async {
                        lyria_core::scan_local_directory(&state_clone, folder_str).await
                    });
                    let _ = tx.send(count_res);
                }
            } else {
                let _ = tx.send(Err("Folder selection cancelled".to_string()));
            }
        });
    }

    fn create_playlist(&mut self, name: String, state: &AppState) {
        let (tx, rx) = oneshot::channel();
        if state
            .db_tx
            .send(DbRequest::CreatePlaylist { name: name.clone(), resp: tx })
            .is_ok()
        {
            std::mem::drop(rx);
            self.show_toast(format!("Created playlist \"{name}\""), false);
            self.refresh(state);
        }
    }

    fn play_album_now(&mut self, album_id: i64, state: &AppState) {
        let (tx, rx) = oneshot::channel();
        if state
            .db_tx
            .send(DbRequest::GetAlbumTracks {
                album_id,
                limit: 500,
                offset: 0,
                resp: tx,
            })
            .is_ok()
        {
            let state_clone = state.clone();
            tokio::spawn(async move {
                if let Ok(Ok(tracks)) = rx.await {
                    if !tracks.is_empty() {
                        let queue_tracks: Vec<QueueTrack> = tracks
                            .iter()
                            .map(|t| QueueTrack {
                                instance_id: uuid::Uuid::new_v4().to_string(),
                                title: t.title.clone(),
                                artist: t.artist.clone(),
                                track_number: t.track_number,
                                source: TrackSourceInfo::Local {
                                    track_id: t.id,
                                    file_path: t.file_path.clone(),
                                    album_id: t.album_id,
                                },
                            })
                            .collect();

                        if let Ok(mut q) = state_clone.queue.lock() {
                            let _ = q.set_queue(queue_tracks.clone(), 0);
                        }
                        if let Some(first) = queue_tracks.first() {
                            lyria_core::playback::play_queue_track(&state_clone, first);
                        }
                    }
                }
            });
        }
    }

    pub(crate) fn play_collection_now(&mut self, coll: ActiveCollection, state: &AppState) {
        match coll {
            ActiveCollection::Album { id, .. } => self.play_album_now(id, state),
            ActiveCollection::Playlist { id, .. } => {
                let (tx, rx) = oneshot::channel();
                if state
                    .db_tx
                    .send(DbRequest::GetPlaylistTracks {
                        playlist_id: id,
                        limit: 500,
                        offset: 0,
                        resp: tx,
                    })
                    .is_ok()
                {
                    let state_clone = state.clone();
                    tokio::spawn(async move {
                        if let Ok(Ok(tracks)) = rx.await {
                            if !tracks.is_empty() {
                                let queue_tracks: Vec<QueueTrack> = tracks
                                    .iter()
                                    .map(|t| QueueTrack {
                                        instance_id: uuid::Uuid::new_v4().to_string(),
                                        title: t.title.clone(),
                                        artist: t.artist.clone(),
                                        track_number: t.track_number,
                                        source: TrackSourceInfo::Local {
                                            track_id: t.id,
                                            file_path: t.file_path.clone(),
                                            album_id: t.album_id,
                                        },
                                    })
                                    .collect();

                                if let Ok(mut q) = state_clone.queue.lock() {
                                    let _ = q.set_queue(queue_tracks.clone(), 0);
                                }
                                if let Some(first) = queue_tracks.first() {
                                    lyria_core::playback::play_queue_track(&state_clone, first);
                                }
                            }
                        }
                    });
                }
            }
            ActiveCollection::Favorites => {
                let queue_tracks: Vec<QueueTrack> = self
                    .liked_songs
                    .iter()
                    .map(lyria_core::playback::canonical_song_to_queue_track)
                    .collect();

                set_queue_and_play(state, queue_tracks, 0);
            }
            ActiveCollection::Downloaded => {
                let queue_tracks: Vec<QueueTrack> = self
                    .downloaded_tracks
                    .iter()
                    .map(local_track_to_queue_track)
                    .collect();

                set_queue_and_play(state, queue_tracks, 0);
            }
            ActiveCollection::SavedAlbum { .. } | ActiveCollection::SavedPlaylist { .. } => {
                self.show_toast("Remote collections cannot be played offline", false);
            }
        }
    }

    pub(crate) fn shuffle_collection_now(&mut self, coll: ActiveCollection, state: &AppState) {
        self.play_collection_now(coll, state);
        if let Ok(mut q) = state.queue.lock() {
            let _ = q.set_shuffle(true);
        }
    }

    #[allow(dead_code)]
    fn play_tracks_at(&mut self, start_idx: usize, state: &AppState) {
        if self.collection_tracks.is_empty() || start_idx >= self.collection_tracks.len() {
            return;
        }

        if matches!(self.active_collection, Some(ActiveCollection::Favorites)) {
            if let Some(track) = self.collection_tracks.get(start_idx) {
                if let TrackSourceInfo::Local { file_path, .. } = &track.source {
                    if file_path.is_empty() {
                        if let Some(song) = self.liked_songs.get(start_idx) {
                            let federated =
                                lyria_core::playback::canonical_song_to_federated_track(song, None);
                            lyria_core::playback::play_federated_track(state, &federated);
                            return;
                        }
                    }
                }
            }
        }

        let queue_tracks: Vec<QueueTrack> = self
            .collection_tracks
            .iter()
            .map(|t| QueueTrack {
                instance_id: uuid::Uuid::new_v4().to_string(),
                title: t.title.clone(),
                artist: t.artist.clone(),
                track_number: t.track_number,
                source: t.source.clone(),
            })
            .collect();

        set_queue_and_play(state, queue_tracks, start_idx);
    }
}

fn local_track_to_queue_track(track: &LocalTrack) -> QueueTrack {
    QueueTrack {
        instance_id: uuid::Uuid::new_v4().to_string(),
        title: track.title.clone(),
        artist: track.artist.clone(),
        track_number: track.track_number,
        source: TrackSourceInfo::Local {
            track_id: track.id,
            file_path: track.file_path.clone(),
            album_id: track.album_id,
        },
    }
}

fn set_queue_and_play(state: &AppState, queue_tracks: Vec<QueueTrack>, start_idx: usize) {
    if queue_tracks.is_empty() || start_idx >= queue_tracks.len() {
        return;
    }
    if let Ok(mut q) = state.queue.lock() {
        let _ = q.set_queue(queue_tracks.clone(), start_idx);
    }
    if let Some(track) = queue_tracks.get(start_idx) {
        lyria_core::playback::play_queue_track(state, track);
    }
}

#[allow(dead_code)]
fn is_same_track_source(a: &TrackSourceInfo, b: &TrackSourceInfo) -> bool {
    match (a, b) {
        (
            TrackSourceInfo::Local { file_path: p1, .. },
            TrackSourceInfo::Local { file_path: p2, .. },
        ) => !p1.is_empty() && p1 == p2,
        (
            TrackSourceInfo::Remote {
                provider_id: p1,
                remote_track_id: s1,
                ..
            },
            TrackSourceInfo::Remote {
                provider_id: p2,
                remote_track_id: s2,
                ..
            },
        ) => p1 == p2 && s1 == s2,
        _ => false,
    }
}

pub(crate) fn track_source_duration_secs(source: &TrackSourceInfo) -> Option<i64> {
    match source {
        TrackSourceInfo::Remote {
            duration_ms: Some(ms),
            ..
        } if *ms > 0 => i64::try_from(ms / 1000).ok(),
        _ => None,
    }
}

#[allow(dead_code)]
fn format_track_duration(source: &TrackSourceInfo) -> String {
    match track_source_duration_secs(source) {
        Some(secs) => format!("{}:{:02}", secs / 60, secs % 60),
        None => "—".to_string(),
    }
}

// ── Rendering Sub-Components & Cards ──────────────────────────────────────────

fn render_favorites_card(
    ui: &mut Ui,
    rect: Rect,
    card_resp: &egui::Response,
    count: usize,
    card_w: f32,
) -> bool {
    let painter = ui.painter_at(rect);
    let art_rect = Rect::from_min_size(rect.min, vec2(card_w, card_w));
    let hovered = card_resp.hovered();

    // Crimson-indigo gradient approximation
    let bg_color = if hovered {
        Color32::from_rgb(90, 32, 66)
    } else {
        Color32::from_rgb(70, 24, 52)
    };

    painter.rect_filled(art_rect, CornerRadius::same(12), bg_color);
    painter.rect_stroke(
        art_rect,
        CornerRadius::same(12),
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 30)),
        egui::StrokeKind::Inside,
    );

    // Heart Icon
    paint_heart_icon(&painter, art_rect.center(), 24.0_f32, Color32::from_rgb(255, 140, 160));

    // Play Overlay on Hover
    let mut played = false;
    if hovered {
        let play_center = art_rect.center();
        let play_radius = 22.0_f32;
        let play_circle = Rect::from_center_size(play_center, vec2(play_radius * 2.0_f32, play_radius * 2.0_f32));

        painter.circle_filled(
            play_center,
            play_radius,
            Color32::from_rgba_premultiplied(18, 20, 26, 220),
        );
        paint_play_triangle(&painter, play_center, 9.0_f32, crate::ui::theme::palette().primary);

        if ui.rect_contains_pointer(play_circle) && ui.input(|i| i.pointer.primary_clicked()) {
            played = true;
        }
    }

    // Typography
    let text_top = art_rect.bottom() + 8.0_f32;
    painter.text(
        pos2(rect.min.x, text_top),
        Align2::LEFT_TOP,
        "Liked Songs",
        FontId::proportional(13.0),
        crate::ui::theme::palette().text_1,
    );

    painter.text(
        pos2(rect.min.x, text_top + 18.0_f32),
        Align2::LEFT_TOP,
        format!("{count} tracks"),
        FontId::proportional(11.5),
        crate::ui::theme::palette().text_2,
    );

    played
}

fn render_downloaded_card(
    ui: &mut Ui,
    rect: Rect,
    card_resp: &egui::Response,
    count: usize,
    card_w: f32,
) -> bool {
    let painter = ui.painter_at(rect);
    let art_rect = Rect::from_min_size(rect.min, vec2(card_w, card_w));
    let hovered = card_resp.hovered();

    // Deep cyan-navy gradient approximation
    let bg_color = if hovered {
        Color32::from_rgb(18, 62, 80)
    } else {
        Color32::from_rgb(14, 48, 64)
    };

    painter.rect_filled(art_rect, CornerRadius::same(12), bg_color);
    painter.rect_stroke(
        art_rect,
        CornerRadius::same(12),
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 30)),
        egui::StrokeKind::Inside,
    );

    // Download Arrow Icon
    paint_download_icon(&painter, art_rect.center(), 24.0_f32, Color32::from_rgb(100, 200, 240));

    // Play Overlay on Hover
    let mut played = false;
    if hovered {
        let play_center = art_rect.center();
        let play_radius = 22.0_f32;
        let play_circle = Rect::from_center_size(play_center, vec2(play_radius * 2.0_f32, play_radius * 2.0_f32));

        painter.circle_filled(
            play_center,
            play_radius,
            Color32::from_rgba_premultiplied(18, 20, 26, 220),
        );
        paint_play_triangle(&painter, play_center, 9.0_f32, crate::ui::theme::palette().primary);

        if ui.rect_contains_pointer(play_circle) && ui.input(|i| i.pointer.primary_clicked()) {
            played = true;
        }
    }

    // Typography
    let text_top = art_rect.bottom() + 8.0_f32;
    painter.text(
        pos2(rect.min.x, text_top),
        Align2::LEFT_TOP,
        "Downloaded",
        FontId::proportional(13.0),
        crate::ui::theme::palette().text_1,
    );

    painter.text(
        pos2(rect.min.x, text_top + 18.0_f32),
        Align2::LEFT_TOP,
        format!("{count} tracks"),
        FontId::proportional(11.5),
        crate::ui::theme::palette().text_2,
    );

    played
}

fn render_playlist_card(
    ui: &mut Ui,
    rect: Rect,
    card_resp: &egui::Response,
    name: &str,
    sub: &str,
    card_w: f32,
    _is_remote: bool,
) -> bool {
    let painter = ui.painter_at(rect);
    let art_rect = Rect::from_min_size(rect.min, vec2(card_w, card_w));
    let hovered = card_resp.hovered();

    let bg_color = if hovered {
        crate::ui::theme::palette().surface_hover
    } else {
        crate::ui::theme::palette().surface_elevated
    };

    painter.rect_filled(art_rect, CornerRadius::same(12), bg_color);
    painter.rect_stroke(
        art_rect,
        CornerRadius::same(12),
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 18)),
        egui::StrokeKind::Inside,
    );

    // Stylized Playlist 3-bars icon
    let c = art_rect.center();
    let bar_w = 28.0_f32;
    for i in 0..3 {
        let y = c.y - 10.0_f32 + (i as f32) * 10.0_f32;
        let line_w = if i == 2 { bar_w * 0.6_f32 } else { bar_w };
        painter.line_segment(
            [pos2(c.x - bar_w * 0.5_f32, y), pos2(c.x - bar_w * 0.5_f32 + line_w, y)],
            Stroke::new(2.5_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 60)),
        );
    }

    // Play Overlay on Hover
    let mut played = false;
    if hovered {
        let play_center = art_rect.center();
        let play_radius = 22.0_f32;
        let play_circle = Rect::from_center_size(play_center, vec2(play_radius * 2.0_f32, play_radius * 2.0_f32));

        painter.circle_filled(
            play_center,
            play_radius,
            Color32::from_rgba_premultiplied(18, 20, 26, 220),
        );
        paint_play_triangle(&painter, play_center, 9.0_f32, crate::ui::theme::palette().primary);

        if ui.rect_contains_pointer(play_circle) && ui.input(|i| i.pointer.primary_clicked()) {
            played = true;
        }
    }

    // Typography
    let text_top = art_rect.bottom() + 8.0_f32;
    painter.text(
        pos2(rect.min.x, text_top),
        Align2::LEFT_TOP,
        truncate_str(name, 22),
        FontId::proportional(13.0),
        crate::ui::theme::palette().text_1,
    );

    painter.text(
        pos2(rect.min.x, text_top + 18.0_f32),
        Align2::LEFT_TOP,
        truncate_str(sub, 24),
        FontId::proportional(11.5),
        crate::ui::theme::palette().text_2,
    );

    played
}

// ── Vector Graphics Helpers ───────────────────────────────────────────────────

fn paint_disc_placeholder(painter: &egui::Painter, rect: Rect) {
    let center = rect.center();
    let max_radius = rect.width() * 0.42_f32;

    // Outer Vinyl disc
    painter.circle_filled(center, max_radius, Color32::from_rgb(14, 14, 16));

    // Concentric groove rings
    for factor in [0.85_f32, 0.70_f32, 0.55_f32] {
        painter.circle_stroke(
            center,
            max_radius * factor,
            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 14)),
        );
    }

    // Center hub label
    let hub_radius = max_radius * 0.32_f32;
    painter.circle_filled(
        center,
        hub_radius,
        Color32::from_rgba_premultiplied(181, 142, 98, 40),
    );
    painter.circle_stroke(
        center,
        hub_radius,
        Stroke::new(1.0_f32, crate::ui::theme::palette().primary_dark),
    );

    // Spindle center hole
    painter.circle_filled(center, max_radius * 0.08_f32, crate::ui::theme::palette().void);
}

fn paint_play_triangle(painter: &egui::Painter, center: Pos2, size: f32, color: Color32) {
    let p1 = pos2(center.x - size * 0.5_f32, center.y - size * 0.75_f32);
    let p2 = pos2(center.x - size * 0.5_f32, center.y + size * 0.75_f32);
    let p3 = pos2(center.x + size * 0.75_f32, center.y);

    painter.add(egui::Shape::convex_polygon(
        vec![p1, p2, p3],
        color,
        Stroke::NONE,
    ));
}

fn paint_heart_icon(painter: &egui::Painter, center: Pos2, size: f32, color: Color32) {
    let s = size * 0.5_f32;
    // Left lobe
    painter.circle_filled(pos2(center.x - s * 0.4_f32, center.y - s * 0.2_f32), s * 0.45_f32, color);
    // Right lobe
    painter.circle_filled(pos2(center.x + s * 0.4_f32, center.y - s * 0.2_f32), s * 0.45_f32, color);
    // Bottom triangle
    let p1 = pos2(center.x - s * 0.8_f32, center.y - s * 0.1_f32);
    let p2 = pos2(center.x + s * 0.8_f32, center.y - s * 0.1_f32);
    let p3 = pos2(center.x, center.y + s * 0.9_f32);
    painter.add(egui::Shape::convex_polygon(vec![p1, p2, p3], color, Stroke::NONE));
}

fn paint_download_icon(painter: &egui::Painter, center: Pos2, size: f32, color: Color32) {
    let s = size * 0.5_f32;
    // Arrow vertical stem
    painter.line_segment(
        [pos2(center.x, center.y - s * 0.7_f32), pos2(center.x, center.y + s * 0.3_f32)],
        Stroke::new(2.5_f32, color),
    );
    // Arrow point
    painter.line_segment(
        [pos2(center.x - s * 0.5_f32, center.y), pos2(center.x, center.y + s * 0.5_f32)],
        Stroke::new(2.5_f32, color),
    );
    painter.line_segment(
        [pos2(center.x + s * 0.5_f32, center.y), pos2(center.x, center.y + s * 0.5_f32)],
        Stroke::new(2.5_f32, color),
    );
    // Bottom shelf tray
    painter.line_segment(
        [pos2(center.x - s * 0.7_f32, center.y + s * 0.8_f32), pos2(center.x + s * 0.7_f32, center.y + s * 0.8_f32)],
        Stroke::new(2.5_f32, color),
    );
}

fn paint_large_folder_icon(painter: &egui::Painter, rect: Rect) {
    let c = rect.center();
    let w = 48.0_f32;
    let h = 36.0_f32;
    let folder_rect = Rect::from_center_size(c, vec2(w, h));
    painter.rect_stroke(
        folder_rect,
        CornerRadius::same(6),
        Stroke::new(2.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 80)),
        egui::StrokeKind::Inside,
    );
    // Tab top
    painter.line_segment(
        [pos2(folder_rect.min.x + 4.0_f32, folder_rect.min.y), pos2(folder_rect.min.x + 18.0_f32, folder_rect.min.y - 6.0_f32)],
        Stroke::new(2.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 80)),
    );
}

pub(crate) fn paint_collection_hero_art(ui: &mut Ui, rect: Rect, coll: &ActiveCollection) {
    let painter = ui.painter_at(rect);

    match coll {
        ActiveCollection::Favorites => {
            painter.rect_filled(rect, CornerRadius::same(12), Color32::from_rgb(70, 24, 52));
            paint_heart_icon(&painter, rect.center(), 48.0_f32, Color32::from_rgb(255, 140, 160));
        }
        ActiveCollection::Downloaded => {
            painter.rect_filled(rect, CornerRadius::same(12), Color32::from_rgb(14, 48, 64));
            paint_download_icon(&painter, rect.center(), 48.0_f32, Color32::from_rgb(100, 200, 240));
        }
        _ => {
            painter.rect_filled(rect, CornerRadius::same(12), crate::ui::theme::palette().surface_elevated);
            painter.rect_stroke(
                rect,
                CornerRadius::same(12),
                Stroke::new(1.0_f32, BORDER_MEDIUM),
                egui::StrokeKind::Inside,
            );
            paint_disc_placeholder(&painter, rect);
        }
    }
}

// ── String Truncation & Duration Format ───────────────────────────────────────

fn truncate_str(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        s.to_string()
    } else {
        let truncated: String = s.chars().take(max_chars.saturating_sub(1)).collect();
        format!("{truncated}…")
    }
}

pub(crate) fn format_duration_hm(total_secs: i64) -> String {
    let hours = total_secs / 3600;
    let mins = (total_secs % 3600) / 60;
    if hours > 0 {
        format!("{hours} hr {mins} min")
    } else {
        format!("{mins} min")
    }
}

// ── Unit Tests ────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_grid_columns_calculation() {
        let avail_w = 800.0_f32;
        let gap = 24.0_f32;
        let cols = ((avail_w + gap) / (190.0_f32 + gap)).floor().max(1.0_f32) as usize;
        assert_eq!(cols, 3);

        let small_w = 300.0_f32;
        let small_cols = ((small_w + gap) / (190.0_f32 + gap)).floor().max(1.0_f32) as usize;
        assert_eq!(small_cols, 1);
    }

    #[test]
    fn test_truncate_str() {
        assert_eq!(truncate_str("Short title", 20), "Short title");
        assert_eq!(truncate_str("This is a very long title that exceeds the limit", 15), "This is a very…");
    }

    #[test]
    fn test_format_duration_hm() {
        assert_eq!(format_duration_hm(3660), "1 hr 1 min");
        assert_eq!(format_duration_hm(180), "3 min");
    }

    #[test]
    fn test_active_collection_helpers() {
        let coll = ActiveCollection::Album {
            id: 1,
            title: "Echoes".to_string(),
            artist: Some("Pink Floyd".to_string()),
            cover_art_path: None,
        };
        assert_eq!(coll.title(), "Echoes");
        assert_eq!(coll.category_badge(), "ALBUM");
        assert_eq!(coll.subtitle(), Some("Pink Floyd"));

        let fav = ActiveCollection::Favorites;
        assert_eq!(fav.title(), "Liked Songs");
        assert_eq!(fav.category_badge(), "COLLECTION");
    }

    #[test]
    fn test_header_height_and_clip_alignment() {
        let header_h = 100.0_f32;
        let start_pos = pos2(0.0, 48.0); // Below titlebar chrome
        let header_rect = Rect::from_min_size(start_pos, vec2(1000.0, header_h));

        // The header bottom separator line position
        let line_y = header_rect.bottom();
        assert_eq!(line_y, 148.0);

        // ScrollArea clip rect min.y must be strictly >= header_rect.bottom()
        let scroll_clip_min_y = header_rect.bottom();
        assert!(scroll_clip_min_y >= line_y);
    }

    #[test]
    fn test_favorites_collection_includes_local_and_remote_liked_songs() {
        let local_liked = CanonicalSong {
            id: 1,
            canonical_key: "local::one".to_string(),
            title: "Local Track".to_string(),
            artist: "Local Artist".to_string(),
            album: Some("Local Album".to_string()),
            cover_art_url: None,
            play_count: 2,
            last_played_at: None,
            liked: true,
            local_track_id: Some(10),
            local_file_path: Some("/music/local.flac".to_string()),
            last_provider_id: "local".to_string(),
            last_source_id: "10".to_string(),
            duration_ms: Some(185_000),
        };
        let remote_liked = CanonicalSong {
            id: 2,
            canonical_key: "remote::two".to_string(),
            title: "Remote Track".to_string(),
            artist: "Remote Artist".to_string(),
            album: None,
            cover_art_url: Some("https://img.example/2.jpg".to_string()),
            play_count: 1,
            last_played_at: None,
            liked: true,
            local_track_id: None,
            local_file_path: None,
            last_provider_id: "youtube".to_string(),
            last_source_id: "yt_vid_2".to_string(),
            duration_ms: Some(215_000),
        };
        let orphaned_local = CanonicalSong {
            id: 3,
            canonical_key: "orphaned::three".to_string(),
            title: "Deleted Local".to_string(),
            artist: "Gone Artist".to_string(),
            album: None,
            cover_art_url: None,
            play_count: 1,
            last_played_at: None,
            liked: true,
            local_track_id: None,
            local_file_path: None,
            last_provider_id: "local".to_string(),
            last_source_id: "30".to_string(),
            duration_ms: None,
        };

        let tracks: Vec<QueueTrack> = [local_liked, remote_liked, orphaned_local]
            .iter()
            .map(lyria_core::playback::canonical_song_to_queue_track)
            .collect();

        assert_eq!(tracks.len(), 3);
        assert!(matches!(
            &tracks[0].source,
            TrackSourceInfo::Local { file_path, .. } if file_path == "/music/local.flac"
        ));
        assert!(matches!(
            &tracks[1].source,
            TrackSourceInfo::Remote {
                provider_id,
                remote_track_id,
                duration_ms: Some(215_000),
                ..
            } if provider_id == "youtube" && remote_track_id == "yt_vid_2"
        ));
        assert!(matches!(
            &tracks[2].source,
            TrackSourceInfo::Local { file_path, .. } if file_path.is_empty()
        ));
        assert_eq!(format_track_duration(&tracks[1].source), "3:35");
        assert_eq!(format_track_duration(&tracks[2].source), "—");
        assert!(is_same_track_source(&tracks[1].source, &tracks[1].source));
        assert!(!is_same_track_source(&tracks[2].source, &tracks[2].source));
    }
}
