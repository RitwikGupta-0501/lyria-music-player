use crossbeam_channel::{Receiver, Sender};
use lyria_core::db::queries::{
    CanonicalSong, DataCategory, DownloadJobSummary, SavedAlbum, SavedPlaylist,
};
use lyria_core::lyrics::models::{LyricsProviderMeta, LyricsResult, LyricsSearchResultItem};
use lyria_core::providers::recommendations::{
    AdjacentHorizonPayload, FederatedShelfResult, HomeLocalShelves, RadioMixCard,
};
use lyria_core::providers::TrackResult;
use lyria_core::{Album, LocalTrack, Playlist, ProviderInfo};
use lyria_core::UiWakeCallback;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use crate::ui::explore::state::{
    CategoryHubPayload, ChartTab, ExploreFeedPayload, SearchFilter, SearchResultsFeedData,
};

/// Unified UI-layer event bus for async task completions.
///
/// Keeps `lyria_core` UI-agnostic while replacing per-field `oneshot::Receiver`
/// polling loops with a single `try_recv()` drain + `wake_ui()` wakeup per frame.
pub enum UiEvent {
    LibraryLoaded(Result<Vec<LocalTrack>, String>),
    OnboardingScanFinished(Result<usize, String>),
    OnboardingFolderPicked {
        is_cache: bool,
        result: Option<Result<PathBuf, String>>,
    },
    PlayerLikesLoaded(Result<Vec<CanonicalSong>, String>),
    DownloadQueueLoaded(Result<Vec<DownloadJobSummary>, String>),
    QueueSaved(Result<i64, String>),
    SettingsLoaded(Result<HashMap<String, String>, String>),
    SettingsCacheCleared(Result<(), String>),
    SettingsPurgeFinished {
        categories: Vec<DataCategory>,
        result: Result<(), String>,
    },
    HomeLocalLoaded(Result<HomeLocalShelves, String>),
    HomeRadiosLoaded(Result<Vec<RadioMixCard>, String>),
    HomeHorizonsLoaded(Result<Vec<AdjacentHorizonPayload>, String>),
    HomeDiscoverLoaded(FederatedShelfResult),
    HomeExtensionShelvesLoaded(Vec<crate::ui::home::state::HomeExtensionShelf>),
    LyricsProvidersLoaded(Result<Vec<LyricsProviderMeta>, String>),
    LyricsLoaded {
        key: String,
        result: Result<Option<LyricsResult>, String>,
    },
    LyricsSearchLoaded(Result<Vec<LyricsSearchResultItem>, String>),
    LyricsApplied {
        key: String,
        result: Result<LyricsResult, String>,
    },
    ExtensionsLoaded(Result<Vec<ProviderInfo>, String>),
    ExtensionsSynced(Result<(), String>),
    ExtensionPathPicked(Option<String>),
    ExtensionImported(Result<ProviderInfo, String>),
    ExtensionDeleted(Result<(), String>),
    ExtensionSettingsSaved(Result<(), String>),
    ExtensionSearchLoaded(Result<Vec<TrackResult>, String>),
    ExploreFeedLoaded {
        gen: u64,
        result: Result<ExploreFeedPayload, String>,
    },
    ExploreChartLoaded {
        tab: ChartTab,
        gen: u64,
        result: Result<Vec<TrackResult>, String>,
    },
    ExploreCategoryLoaded {
        gen: u64,
        result: Result<CategoryHubPayload, String>,
    },
    ExploreSavedLoaded {
        albums: HashSet<String>,
        playlists: HashSet<String>,
    },
    ExploreSearchLoaded {
        gen: u64,
        result: Result<SearchResultsFeedData, String>,
    },
    ExploreSearchCategoryLoaded {
        gen: u64,
        filter: SearchFilter,
        result: Result<(SearchResultsFeedData, Option<String>), String>,
    },
    LibraryAlbumsLoaded(Result<Vec<Album>, String>),
    LibrarySavedAlbumsLoaded(Result<Vec<SavedAlbum>, String>),
    LibraryPlaylistsLoaded(Result<Vec<Playlist>, String>),
    LibrarySavedPlaylistsLoaded(Result<Vec<SavedPlaylist>, String>),
    LibraryLikedLoaded(Result<Vec<CanonicalSong>, String>),
    LibraryDownloadedLoaded(Result<Vec<LocalTrack>, String>),
    LibraryCollectionTracksLoaded(Result<Vec<LocalTrack>, String>),
    LibraryScanFinished(Result<usize, String>),
    ShowToast {
        kind: crate::ui::components::ToastKind,
        message: String,
        action: Option<crate::ui::components::ToastAction>,
    },
}

#[derive(Clone)]
pub struct UiEventSender {
    tx: Sender<UiEvent>,
    wake_cb: Arc<Mutex<Option<UiWakeCallback>>>,
}

impl UiEventSender {
    pub fn send(&self, event: UiEvent) {
        let _ = self.tx.send(event);
        if let Ok(guard) = self.wake_cb.lock() {
            if let Some(ref cb) = *guard {
                cb();
            }
        }
    }
}

pub struct UiEventBus {
    pub tx: UiEventSender,
    pub rx: Receiver<UiEvent>,
}

impl UiEventBus {
    pub fn new(wake_cb: Arc<Mutex<Option<UiWakeCallback>>>) -> Self {
        let (tx, rx) = crossbeam_channel::unbounded();
        Self {
            tx: UiEventSender { tx, wake_cb },
            rx,
        }
    }
}
