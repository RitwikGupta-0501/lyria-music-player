pub mod collection_pane;
pub mod lyrics_pane;
pub mod queue_pane;

use egui::{vec2, Align2, CornerRadius, FontId, Frame, Margin, Panel, Sense, Stroke, Ui};
use lyria_core::AppState;

use crate::ui::components::{TabBar, TabBarSize};
use crate::ui::library::{ActiveCollection, LibraryViewState};
use crate::ui::theme;

use self::lyrics_pane::LyricsDrawerState;
use self::queue_pane::QueueDrawerState;

pub const RIGHT_DRAWER_WIDTH: f32 = 400.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RightDrawerTab {
    #[default]
    Queue,
    Lyrics,
}

impl RightDrawerTab {
    pub fn id(self) -> &'static str {
        match self {
            Self::Queue => "queue",
            Self::Lyrics => "lyrics",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        match id {
            "queue" => Some(Self::Queue),
            "lyrics" => Some(Self::Lyrics),
            _ => None,
        }
    }
}

pub struct RightDrawerState {
    pub is_open: bool,
    pub active_tab: RightDrawerTab,
    pub queue: QueueDrawerState,
    pub lyrics: LyricsDrawerState,
    last_observed_collection: Option<ActiveCollection>,
    pub current_animated_width: f32,
}

impl Default for RightDrawerState {
    fn default() -> Self {
        Self::new()
    }
}

impl RightDrawerState {
    pub fn new() -> Self {
        Self {
            is_open: false,
            active_tab: RightDrawerTab::Queue,
            queue: QueueDrawerState::default(),
            lyrics: LyricsDrawerState::default(),
            last_observed_collection: None,
            current_animated_width: 0.0,
        }
    }

    pub fn is_queue_active(&self, has_collection: bool) -> bool {
        self.is_open && self.active_tab == RightDrawerTab::Queue && !has_collection
    }

    pub fn is_lyrics_active(&self, has_collection: bool) -> bool {
        self.is_open && self.active_tab == RightDrawerTab::Lyrics && !has_collection
    }

    pub fn toggle_queue(&mut self, library_state: &mut LibraryViewState) {
        let has_collection = library_state.active_collection.is_some();
        if self.is_queue_active(has_collection) {
            self.is_open = false;
        } else {
            library_state.close_collection();
            self.last_observed_collection = None;
            self.active_tab = RightDrawerTab::Queue;
            self.is_open = true;
        }
    }

    pub fn toggle_lyrics(&mut self, library_state: &mut LibraryViewState) {
        let has_collection = library_state.active_collection.is_some();
        if self.is_lyrics_active(has_collection) {
            self.is_open = false;
        } else {
            library_state.close_collection();
            self.last_observed_collection = None;
            self.active_tab = RightDrawerTab::Lyrics;
            self.is_open = true;
        }
    }

    pub fn close(&mut self, library_state: &mut LibraryViewState) {
        self.is_open = false;
        self.lyrics.close_search();
        if library_state.active_collection.is_some() {
            library_state.close_collection();
        }
        self.last_observed_collection = None;
    }

    /// Synchronize drawer open state when Library/Explore opens or closes a collection.
    pub fn sync_collection(&mut self, library_state: &LibraryViewState) {
        if library_state.active_collection != self.last_observed_collection {
            self.last_observed_collection = library_state.active_collection.clone();
            if self.last_observed_collection.is_some() {
                self.is_open = true;
            }
        }
    }

    pub fn poll(&mut self, ctx: &egui::Context, state: &AppState, library_state: &mut LibraryViewState) {
        self.queue.poll(ctx, state, library_state);
        self.lyrics.poll(ctx);
        if self.is_open
            && self.active_tab == RightDrawerTab::Lyrics
            && library_state.active_collection.is_none()
        {
            self.lyrics.sync_current_track(state);
        }
    }

    pub fn needs_repaint(&self, is_playing: bool, has_collection: bool) -> bool {
        if !self.is_open && self.current_animated_width <= 0.5 {
            return false;
        }
        if has_collection {
            return is_playing;
        }
        match self.active_tab {
            RightDrawerTab::Queue => is_playing || self.queue.needs_repaint(),
            RightDrawerTab::Lyrics => is_playing || self.lyrics.needs_repaint(),
        }
    }
}

pub fn collection_drawer_title(coll: &ActiveCollection) -> &'static str {
    match coll {
        ActiveCollection::Album { .. } | ActiveCollection::SavedAlbum { .. } => "Album Details",
        ActiveCollection::Playlist { .. } | ActiveCollection::SavedPlaylist { .. } => {
            "Playlist Details"
        }
        ActiveCollection::Favorites => "Liked Songs",
        ActiveCollection::Downloaded => "Downloaded",
    }
}

/// Renders the exact SvelteKit `RightDrawer.svelte` (`400px` animated `Panel::right`).
pub fn render_right_drawer(
    ui: &mut Ui,
    state: &AppState,
    drawer_state: &mut RightDrawerState,
    library_state: &mut LibraryViewState,
) {
    let ctx = ui.ctx().clone();
    drawer_state.sync_collection(library_state);

    let has_collection = library_state.active_collection.is_some();
    let target_open = drawer_state.is_open || has_collection;

    let open_anim = crate::ui::motion::spring_bool(
        &ctx,
        egui::Id::unique("right_drawer_open_anim"),
        target_open,
        crate::ui::motion::DEFAULT_SPATIAL,
    );
    let animated_width = egui::lerp(0.0_f32..=RIGHT_DRAWER_WIDTH, open_anim).max(0.0);
    drawer_state.current_animated_width = animated_width;

    if animated_width <= 1.0 && !target_open {
        return;
    }

    let palette = theme::palette();

    Panel::right("right_drawer")
        .exact_size(animated_width)
        .resizable(false)
        .frame(
            Frame::NONE
                .fill(palette.base)
                .stroke(Stroke::new(1.0_f32, palette.border_subtle)),
        )
        .show(ui, |ui| {
            // Clip contents to animated width so inner 400px layout slides smoothly without wrapping
            let clip_rect = ui.max_rect();
            ui.set_clip_rect(clip_rect);

            let (content_rect, _) = ui.allocate_exact_size(
                vec2(RIGHT_DRAWER_WIDTH, clip_rect.height().max(0.0)),
                Sense::hover(),
            );
            let mut inner_ui = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(content_rect)
                    .layout(egui::Layout::top_down(egui::Align::Min)),
            );

            // Escape closes manual lyrics search first
            if target_open
                && !has_collection
                && drawer_state.active_tab == RightDrawerTab::Lyrics
                && drawer_state.lyrics.is_search_open
                && ctx.input(|i| i.key_pressed(egui::Key::Escape))
            {
                drawer_state.lyrics.close_search();
            }

            let mut close_requested = false;

            // 1. Drawer Header (RightDrawer.svelte: padding 24px, border-bottom 1px)
            Frame::NONE
                .inner_margin(Margin::same(24))
                .show(&mut inner_ui, |ui| {
                    ui.set_width(RIGHT_DRAWER_WIDTH - 48.0);
                    ui.horizontal(|ui| {
                        if let Some(ref coll) = library_state.active_collection {
                            ui.label(
                                egui::RichText::new(collection_drawer_title(coll).to_uppercase())
                                    .size(16.0)
                                    .strong()
                                    .color(palette.primary_dark),
                            );
                        } else {
                            let tabs = [
                                (RightDrawerTab::Queue.id(), "Up Next"),
                                (RightDrawerTab::Lyrics.id(), "Lyrics"),
                            ];
                            if let Some(clicked_id) =
                                TabBar::new(&tabs, drawer_state.active_tab.id())
                                    .size(TabBarSize::Md)
                                    .show(ui)
                            {
                                if let Some(tab) = RightDrawerTab::from_id(clicked_id) {
                                    drawer_state.active_tab = tab;
                                }
                            }
                        }

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;

                            // Close Button (32×32 circular)
                            if render_header_icon_btn(
                                ui,
                                "right_drawer_close_btn",
                                egui_phosphor::bold::X,
                                18.0,
                                false,
                                "Close",
                            ) {
                                close_requested = true;
                            }

                            // Lyrics Search Toggle Button (only on Lyrics tab when no collection is open)
                            if !has_collection && drawer_state.active_tab == RightDrawerTab::Lyrics {
                                let active = drawer_state.lyrics.is_search_open;
                                let tooltip = if active {
                                    "Close search (Esc)"
                                } else {
                                    "Search other lyrics"
                                };
                                if render_header_icon_btn(
                                    ui,
                                    "right_drawer_lyrics_search_btn",
                                    if active {
                                        egui_phosphor::bold::MAGNIFYING_GLASS
                                    } else {
                                        egui_phosphor::regular::MAGNIFYING_GLASS
                                    },
                                    16.0,
                                    active,
                                    tooltip,
                                ) {
                                    if active {
                                        drawer_state.lyrics.close_search();
                                    } else {
                                        drawer_state.lyrics.open_search(state, None);
                                    }
                                }
                            }
                        });
                    });
                });

            // 1px bottom divider below header
            let sep_y = inner_ui.cursor().top();
            let sep_rect = inner_ui.max_rect();
            inner_ui.painter().line_segment(
                [egui::pos2(sep_rect.left(), sep_y), egui::pos2(sep_rect.right(), sep_y)],
                Stroke::new(1.0_f32, palette.border_subtle),
            );
            inner_ui.add_space(1.0);

            // 2. Drawer Body
            let active_coll = library_state.active_collection.clone();
            if let Some(coll) = active_coll {
                collection_pane::render_collection_pane(
                    &mut inner_ui,
                    state,
                    library_state,
                    coll,
                );
            } else {
                match drawer_state.active_tab {
                    RightDrawerTab::Queue => {
                        queue_pane::render_queue_pane(
                            &mut inner_ui,
                            state,
                            &mut drawer_state.queue,
                        );
                    }
                    RightDrawerTab::Lyrics => {
                        lyrics_pane::render_lyrics_pane(
                            &mut inner_ui,
                            state,
                            &mut drawer_state.lyrics,
                        );
                    }
                }
            }

            if close_requested {
                drawer_state.close(library_state);
            }
        });

    // Render queue modals (Confirm Clear / Save as Playlist) above the drawer
    queue_pane::render_queue_modals(&ctx, state, &mut drawer_state.queue);
}

fn render_header_icon_btn(
    ui: &mut Ui,
    _id: &str,
    icon: &str,
    icon_size: f32,
    active: bool,
    tooltip: &str,
) -> bool {
    let palette = theme::palette();
    let (rect, resp) = ui.allocate_exact_size(vec2(32.0, 32.0), Sense::click());
    let hovered = resp.hovered();

    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    let bg = if active {
        palette.surface_elevated
    } else if hovered {
        palette.surface_hover
    } else {
        egui::Color32::TRANSPARENT
    };

    let border = if active {
        Stroke::new(1.0_f32, palette.border_medium)
    } else {
        Stroke::NONE
    };

    ui.painter()
        .rect(rect, CornerRadius::same(16), bg, border, egui::StrokeKind::Inside);

    let tint = if active || hovered {
        palette.text_1
    } else {
        palette.text_2
    };
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        icon,
        FontId::proportional(icon_size),
        tint,
    );

    resp.on_hover_text(tooltip).clicked()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_right_drawer_toggle_state_machine() {
        let mut drawer = RightDrawerState::new();

        assert!(!drawer.is_open);
        assert!(!drawer.is_queue_active(false));
        assert!(!drawer.is_lyrics_active(false));

        drawer.active_tab = RightDrawerTab::Queue;
        drawer.is_open = true;
        assert!(drawer.is_queue_active(false));
        assert!(!drawer.is_lyrics_active(false));

        drawer.active_tab = RightDrawerTab::Lyrics;
        assert!(drawer.is_lyrics_active(false));
        assert!(!drawer.is_queue_active(false));

        // When a collection is active, neither Queue nor Lyrics tab is highlighted
        assert!(!drawer.is_queue_active(true));
        assert!(!drawer.is_lyrics_active(true));

        assert_eq!(RightDrawerTab::from_id("queue"), Some(RightDrawerTab::Queue));
        assert_eq!(RightDrawerTab::from_id("lyrics"), Some(RightDrawerTab::Lyrics));
        assert_eq!(RightDrawerTab::from_id("unknown"), None);
        assert_eq!(
            collection_drawer_title(&ActiveCollection::Favorites),
            "Liked Songs"
        );
        assert_eq!(
            collection_drawer_title(&ActiveCollection::Downloaded),
            "Downloaded"
        );
    }
}
