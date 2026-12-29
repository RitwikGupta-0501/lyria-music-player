pub mod theme;
pub mod motion;
pub mod glass;
pub mod chrome;
pub mod sidebar;
pub mod seekbar;
pub mod player_bar;
pub mod track_table;
pub mod queue;
pub mod right_drawer;
pub mod diagnostics;
pub mod views;
pub mod settings;
pub mod library;
pub mod album_card;
pub mod playlist_card;
pub mod explore;
pub mod downloads;
pub mod home;

pub mod events;
pub mod keymap;
pub mod components;
pub mod extensions;
pub mod launch_animation;
pub mod onboarding;

pub use sidebar::{ActiveTab, SidebarIcons, SidebarMotionStyle, render_sidebar};
pub use chrome::render_window_chrome;
pub use seekbar::SeekbarState;
pub use track_table::VirtualizedTrackTable;
pub use diagnostics::DiagnosticsView;
#[allow(unused_imports)]
pub use settings::{SettingsTab, SettingsViewState};
#[allow(unused_imports)]
pub use library::{LibrarySubTab, LibraryViewState};
#[allow(unused_imports)]
pub use album_card::{AlbumCard, AlbumCardResponse};
pub use playlist_card::PlaylistCard;
#[allow(unused_imports)]
pub use glass::{
    is_ambient_glass_enabled, set_ambient_glass_enabled, collect_glass_surface_shapes,
    paint_glass_surface, GlassFrame, GlassStyle, UiGlassExt,
};
#[allow(unused_imports)]
pub use player_bar::{
    ArtworkCache, FullscreenOverlay, FullscreenOverlayResponse, PlayerBar, PlayerBarIcons,
    PlayerBarResponse, PlayerBarState, render_floating_player_bar,
};
pub use explore::{
    render_explore_view, ExploreIcons, ExploreState, RemoteImageCache,
};
#[allow(unused_imports)]
pub use downloads::{
    render_downloads_view, DownloadsIcons, DownloadsTab, DownloadsViewState,
};
pub use extensions::{
    render_extensions_view, ExtensionsIcons, ExtensionsViewState,
};
#[allow(unused_imports)]
pub use extensions::ExtensionTab;
pub use home::{
    render_home_view, HomeIcons, HomeViewState,
};
#[allow(unused_imports)]
pub use views::render_settings_view;
pub use launch_animation::{LaunchAnimationPreset, LaunchAnimationState};
pub use onboarding::{OnboardingCompletion, OnboardingState};
pub use right_drawer::{render_right_drawer, RightDrawerState};
