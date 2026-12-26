use std::time::Instant;

use egui::{
    pos2, vec2, Align2, Color32, CornerRadius, FontId, Frame, Margin, RichText, ScrollArea, Sense,
    Stroke, Ui,
};
use lyria_core::audio::AudioCommand;
use lyria_core::lyrics::models::{
    LyricLine, LyricsFormat, LyricsProviderMeta, LyricsQuery, LyricsResult, LyricsSearchResultItem,
};
use lyria_core::AppState;
use tokio::sync::oneshot;

use crate::ui::components::render_spinner;
use crate::ui::theme;

type LyricsFetchReceiver = oneshot::Receiver<(String, Result<Option<LyricsResult>, String>)>;

#[derive(Default)]
pub struct LyricsDrawerState {
    pub current_lyrics: Option<LyricsResult>,
    pub is_loading: bool,
    pub error: Option<String>,
    pub providers: Vec<LyricsProviderMeta>,
    pub providers_loaded: bool,
    pub active_track_key: Option<String>,
    pub target_title: String,
    pub target_artist: String,
    pub target_duration_ms: u64,

    // Auto-scroll / manual scroll pause (4s)
    pub manual_scroll_pause_until: Option<Instant>,
    last_scrolled_line: Option<isize>,
    scroll_offset_y: Option<f32>,
    target_scroll_offset_y: Option<f32>,
    pending_seek_pin: Option<(usize, u64, Instant)>,

    // Manual search state
    pub is_search_open: bool,
    pub search_query: String,
    pub search_results: Vec<LyricsSearchResultItem>,
    pub is_searching: bool,
    pub search_error: Option<String>,
    pub search_provider_override: Option<String>,
    search_debounce_at: Option<Instant>,
    pending_search_query: Option<(String, Option<String>)>,

    // Async channels
    pending_lyrics_rx: Option<LyricsFetchReceiver>,
    pending_providers_rx: Option<oneshot::Receiver<Result<Vec<LyricsProviderMeta>, String>>>,
    pending_search_rx: Option<oneshot::Receiver<Result<Vec<LyricsSearchResultItem>, String>>>,
    pending_apply_rx: Option<oneshot::Receiver<(String, Result<LyricsResult, String>)>>,
}

impl LyricsDrawerState {
    pub fn has_lyrics(&self) -> bool {
        self.current_lyrics.as_ref().is_some_and(|l| {
            !l.lines.is_empty() || l.raw_plain.as_deref().is_some_and(|p| !p.trim().is_empty())
        })
    }

    pub fn is_synced(&self) -> bool {
        self.current_lyrics
            .as_ref()
            .is_some_and(|l| l.format == LyricsFormat::Synced && !l.lines.is_empty())
    }

    pub fn needs_repaint(&self) -> bool {
        let scroll_animating = match (self.scroll_offset_y, self.target_scroll_offset_y) {
            (Some(cur), Some(tgt)) => (cur - tgt).abs() > 0.5,
            _ => false,
        };
        self.is_loading
            || self.is_searching
            || self.pending_lyrics_rx.is_some()
            || self.pending_providers_rx.is_some()
            || self.pending_search_rx.is_some()
            || self.pending_apply_rx.is_some()
            || self.search_debounce_at.is_some()
            || self.manual_scroll_pause_until.is_some()
            || self.pending_seek_pin.is_some()
            || scroll_animating
    }

    pub fn sync_current_track(&mut self, state: &AppState) {
        if !self.providers_loaded && self.pending_providers_rx.is_none() {
            self.fetch_providers(state);
        }

        let track = state
            .queue
            .lock()
            .ok()
            .and_then(|q| q.current_track().cloned());
        let dur_ms = state
            .shared_audio
            .duration_ms
            .load(std::sync::atomic::Ordering::Relaxed);
        self.target_duration_ms = dur_ms;

        let Some(track) = track else {
            self.current_lyrics = None;
            self.active_track_key = None;
            self.target_title.clear();
            self.target_artist.clear();
            self.error = None;
            self.is_loading = false;
            return;
        };

        let artist = track
            .artist
            .clone()
            .unwrap_or_else(|| "Unknown Artist".to_string());
        let title = track.title.clone();
        let key = format!("{}::{}", artist, title);

        self.target_title = title.clone();
        self.target_artist = artist.clone();

        if self.active_track_key.as_deref() != Some(key.as_str()) {
            self.fetch_for_track(state, title, artist, dur_ms, None);
        }
    }

    pub fn fetch_providers(&mut self, state: &AppState) {
        let (tx, rx) = oneshot::channel();
        self.pending_providers_rx = Some(rx);
        let state_clone = state.clone();
        state.tokio_handle.spawn(async move {
            let res = lyria_core::get_lyrics_providers(&state_clone).await;
            let _ = tx.send(res);
            state_clone.wake_ui();
        });
    }

    pub fn fetch_for_track(
        &mut self,
        state: &AppState,
        title: String,
        artist: String,
        duration_ms: u64,
        provider_override: Option<String>,
    ) {
        let key = format!("{}::{}", artist, title);
        self.active_track_key = Some(key.clone());
        self.is_loading = true;
        self.error = None;
        self.last_scrolled_line = None;
        self.scroll_offset_y = None;
        self.target_scroll_offset_y = None;
        self.pending_seek_pin = None;

        let query = LyricsQuery {
            title,
            artist,
            album: None,
            duration_ms: if duration_ms > 0 {
                Some(duration_ms)
            } else {
                None
            },
            isrc: None,
            track_id: None,
        };

        let (tx, rx) = oneshot::channel();
        self.pending_lyrics_rx = Some(rx);
        let state_clone = state.clone();
        state.tokio_handle.spawn(async move {
            let res = lyria_core::get_lyrics(&state_clone, query, provider_override).await;
            let _ = tx.send((key, res));
            state_clone.wake_ui();
        });
    }

    pub fn retry_current(&mut self, state: &AppState, provider_override: Option<String>) {
        if self.target_title.is_empty() {
            return;
        }
        self.fetch_for_track(
            state,
            self.target_title.clone(),
            self.target_artist.clone(),
            self.target_duration_ms,
            provider_override,
        );
    }

    pub fn open_search(&mut self, state: &AppState, custom_query: Option<String>) {
        self.is_search_open = true;
        self.search_error = None;
        self.search_query = custom_query.unwrap_or_else(|| {
            if !self.target_title.is_empty() {
                format!("{} {}", self.target_artist, self.target_title)
                    .trim()
                    .to_string()
            } else {
                String::new()
            }
        });
        if !self.search_query.trim().is_empty() {
            self.execute_search(state);
        }
    }

    pub fn close_search(&mut self) {
        self.is_search_open = false;
        self.search_results.clear();
        self.search_error = None;
        self.search_debounce_at = None;
        self.pending_search_query = None;
    }

    pub fn schedule_search(&mut self) {
        self.search_debounce_at = Some(Instant::now());
        self.pending_search_query = Some((
            self.search_query.clone(),
            self.search_provider_override.clone(),
        ));
    }

    pub fn execute_search(&mut self, state: &AppState) {
        let trimmed = self.search_query.trim().to_string();
        self.search_debounce_at = None;
        self.pending_search_query = None;

        if trimmed.is_empty() {
            self.search_results.clear();
            self.is_searching = false;
            return;
        }

        self.is_searching = true;
        self.search_error = None;
        let provider_override = self.search_provider_override.clone();

        let (tx, rx) = oneshot::channel();
        self.pending_search_rx = Some(rx);
        let state_clone = state.clone();
        state.tokio_handle.spawn(async move {
            let res = lyria_core::search_lyrics(&state_clone, trimmed, provider_override).await;
            let _ = tx.send(res);
            state_clone.wake_ui();
        });
    }

    pub fn apply_candidate(&mut self, state: &AppState, candidate: LyricsSearchResultItem) {
        if self.target_title.is_empty() {
            return;
        }
        let key = format!("{}::{}", self.target_artist, self.target_title);
        self.is_loading = true;
        self.error = None;

        let title = self.target_title.clone();
        let artist = self.target_artist.clone();
        let (tx, rx) = oneshot::channel();
        self.pending_apply_rx = Some(rx);
        let state_clone = state.clone();
        state.tokio_handle.spawn(async move {
            let res = lyria_core::apply_selected_lyrics(&state_clone, title, artist, candidate).await;
            let _ = tx.send((key, res));
            state_clone.wake_ui();
        });
    }

    pub fn revert_to_auto(&mut self, state: &AppState) {
        if self.target_title.is_empty() {
            return;
        }
        let title = self.target_title.clone();
        let artist = self.target_artist.clone();
        let dur_ms = self.target_duration_ms;
        let key = format!("{}::{}", artist, title);

        self.active_track_key = Some(key.clone());
        self.current_lyrics = None;
        self.is_loading = true;
        self.error = None;
        self.close_search();

        let (tx, rx) = oneshot::channel();
        self.pending_lyrics_rx = Some(rx);
        let state_clone = state.clone();
        state.tokio_handle.spawn(async move {
            let _ = lyria_core::clear_lyrics_cache(
                &state_clone,
                None,
                Some(title.clone()),
                Some(artist.clone()),
            )
            .await;
            let query = LyricsQuery {
                title,
                artist,
                album: None,
                duration_ms: if dur_ms > 0 { Some(dur_ms) } else { None },
                isrc: None,
                track_id: None,
            };
            let res = lyria_core::get_lyrics(&state_clone, query, None).await;
            let _ = tx.send((key, res));
            state_clone.wake_ui();
        });
    }

    pub fn poll(&mut self, ctx: &egui::Context) {
        if let Some(until) = self.manual_scroll_pause_until {
            if Instant::now() >= until {
                self.manual_scroll_pause_until = None;
            }
        }

        if let Some(mut rx) = self.pending_providers_rx.take() {
            match rx.try_recv() {
                Ok(Ok(metas)) => {
                    self.providers = metas;
                    self.providers_loaded = true;
                    ctx.request_repaint();
                }
                Ok(Err(_)) => {
                    self.providers_loaded = true;
                    ctx.request_repaint();
                }
                Err(oneshot::error::TryRecvError::Empty) => {
                    self.pending_providers_rx = Some(rx);
                }
                Err(oneshot::error::TryRecvError::Closed) => {
                    self.providers_loaded = true;
                }
            }
        }

        if let Some(mut rx) = self.pending_lyrics_rx.take() {
            match rx.try_recv() {
                Ok((key, res)) => {
                    if self.active_track_key.as_deref() == Some(key.as_str()) {
                        self.is_loading = false;
                        match res {
                            Ok(lyrics) => {
                                self.current_lyrics = lyrics;
                                self.error = None;
                            }
                            Err(err) => {
                                self.current_lyrics = None;
                                self.error = Some(err);
                            }
                        }
                        ctx.request_repaint();
                    }
                }
                Err(oneshot::error::TryRecvError::Empty) => {
                    self.pending_lyrics_rx = Some(rx);
                }
                Err(oneshot::error::TryRecvError::Closed) => {
                    self.is_loading = false;
                    self.error = Some("Lyrics task terminated unexpectedly.".to_string());
                    ctx.request_repaint();
                }
            }
        }

        if let Some(mut rx) = self.pending_search_rx.take() {
            match rx.try_recv() {
                Ok(res) => {
                    self.is_searching = false;
                    match res {
                        Ok(items) => {
                            self.search_results = items;
                            self.search_error = None;
                        }
                        Err(err) => {
                            self.search_results.clear();
                            self.search_error = Some(err);
                        }
                    }
                    ctx.request_repaint();
                }
                Err(oneshot::error::TryRecvError::Empty) => {
                    self.pending_search_rx = Some(rx);
                }
                Err(oneshot::error::TryRecvError::Closed) => {
                    self.is_searching = false;
                    self.search_error = Some("Lyrics search terminated unexpectedly.".to_string());
                    ctx.request_repaint();
                }
            }
        }

        if let Some(mut rx) = self.pending_apply_rx.take() {
            match rx.try_recv() {
                Ok((key, res)) => {
                    if self.active_track_key.as_deref() == Some(key.as_str()) {
                        self.is_loading = false;
                        match res {
                            Ok(lyrics) => {
                                self.current_lyrics = Some(lyrics);
                                self.error = None;
                                self.close_search();
                            }
                            Err(err) => {
                                self.error = Some(err);
                            }
                        }
                        ctx.request_repaint();
                    }
                }
                Err(oneshot::error::TryRecvError::Empty) => {
                    self.pending_apply_rx = Some(rx);
                }
                Err(oneshot::error::TryRecvError::Closed) => {
                    self.is_loading = false;
                }
            }
        }
    }
}

/// O(log N) binary search matching `lyrics.svelte.ts`.
pub fn active_line_index(lines: &[LyricLine], cur_ms: u64) -> Option<usize> {
    if lines.is_empty() {
        return None;
    }
    let mut low = 0usize;
    let mut high = lines.len() - 1;
    let mut active: Option<usize> = None;

    while low <= high {
        let mid = low + (high - low) / 2;
        if lines[mid].time_ms <= cur_ms {
            active = Some(mid);
            low = mid + 1;
        } else if mid == 0 {
            break;
        } else {
            high = mid - 1;
        }
    }
    active
}

/// Exact 1:1 port of SvelteKit `LyricsView.svelte` (`variant="drawer"`).
pub fn render_lyrics_pane(
    ui: &mut Ui,
    state: &AppState,
    lyrics_state: &mut LyricsDrawerState,
) {
    // Trigger debounced manual search
    if let Some(deb_at) = lyrics_state.search_debounce_at {
        if deb_at.elapsed().as_millis() >= 300 {
            lyrics_state.execute_search(state);
        }
    }

    if lyrics_state.is_search_open {
        render_lyrics_search_panel(ui, state, lyrics_state);
        return;
    }

    let palette = theme::palette();

    if lyrics_state.is_loading {
        ui.vertical_centered(|ui| {
            ui.add_space((ui.available_height() * 0.36).max(40.0));
            render_spinner(ui, 28.0, palette.primary);
            ui.add_space(12.0);
            ui.label(
                RichText::new("Fetching lyrics...")
                    .size(14.5)
                    .color(palette.text_2),
            );
        });
        return;
    }

    if let Some(err) = lyrics_state.error.clone() {
        ui.vertical_centered(|ui| {
            ui.add_space((ui.available_height() * 0.3).max(40.0));
            ui.label(
                RichText::new(egui_phosphor::light::MICROPHONE_STAGE)
                    .size(36.0)
                    .color(palette.text_2),
            );
            ui.add_space(10.0);
            ui.label(
                RichText::new("Unable to Load Lyrics")
                    .size(16.5)
                    .strong()
                    .color(palette.text_1),
            );
            ui.add_space(6.0);
            ui.add_sized(
                vec2(300.0, 0.0),
                egui::Label::new(RichText::new(err).size(13.0).color(palette.text_2)).wrap(),
            );
            ui.add_space(16.0);
            ui.horizontal(|ui| {
                ui.add_space(((ui.available_width() - 250.0) * 0.5).max(0.0));
                if render_pill_button(
                    ui,
                    &format!("{}  Retry", egui_phosphor::regular::ARROW_CLOCKWISE),
                ) {
                    lyrics_state.retry_current(state, None);
                }
                ui.add_space(8.0);
                if render_pill_button(
                    ui,
                    &format!(
                        "{}  Search Manually",
                        egui_phosphor::bold::MAGNIFYING_GLASS
                    ),
                ) {
                    lyrics_state.open_search(state, None);
                }
            });
        });
        return;
    }

    if !lyrics_state.has_lyrics() {
        let is_instrumental = lyrics_state
            .current_lyrics
            .as_ref()
            .is_some_and(|l| l.instrumental);
        let subtitle = if !lyrics_state.target_title.is_empty() {
            format!("{} — {}", lyrics_state.target_artist, lyrics_state.target_title)
        } else {
            "Play a track to load lyrics".to_string()
        };

        ui.vertical_centered(|ui| {
            ui.add_space((ui.available_height() * 0.28).max(40.0));
            ui.label(
                RichText::new(egui_phosphor::thin::MICROPHONE_STAGE)
                    .size(40.0)
                    .color(palette.text_2),
            );
            ui.add_space(12.0);
            ui.label(
                RichText::new(if is_instrumental {
                    "Instrumental Track"
                } else {
                    "No Lyrics Available"
                })
                .size(16.5)
                .strong()
                .color(palette.text_1),
            );
            ui.add_space(6.0);
            ui.add_sized(
                vec2(300.0, 0.0),
                egui::Label::new(RichText::new(subtitle).size(13.0).color(palette.text_2)).wrap(),
            );
            ui.add_space(16.0);

            if render_pill_button(
                ui,
                &format!(
                    "{}  Search Lyrics Manually",
                    egui_phosphor::bold::MAGNIFYING_GLASS
                ),
            ) {
                lyrics_state.open_search(state, None);
            }

            let enabled_providers: Vec<_> = lyrics_state
                .providers
                .iter()
                .filter(|p| p.status == "enabled")
                .cloned()
                .collect();
            if !enabled_providers.is_empty() {
                ui.add_space(20.0);
                ui.label(
                    RichText::new("TRY SEARCHING WITH:")
                        .size(11.0)
                        .color(palette.text_2),
                );
                ui.add_space(8.0);
                let active_pid = lyrics_state
                    .current_lyrics
                    .as_ref()
                    .map(|l| l.provider_id.clone());
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                    for p in enabled_providers {
                        let label = p.name.replace(" Lyrics Provider", "");
                        let is_active = active_pid.as_deref() == Some(p.id.as_str());
                        if render_provider_pill(ui, &label, is_active) {
                            lyrics_state.retry_current(state, Some(p.id));
                        }
                    }
                });
            }
        });
        return;
    }

    if lyrics_state.is_synced() {
        render_synced_lyrics(ui, state, lyrics_state);
    } else {
        render_plain_lyrics(ui, state, lyrics_state);
    }
}

fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let ch = |x: u8, y: u8| ((x as f32) + (y as f32 - x as f32) * t).round().clamp(0.0, 255.0) as u8;
    Color32::from_rgba_unmultiplied(ch(a.r(), b.r()), ch(a.g(), b.g()), ch(a.b(), b.b()), ch(a.a(), b.a()))
}

fn build_lyric_layout_job(
    text: &str,
    font_size: f32,
    focus_t: f32,
    is_past: bool,
    palette: theme::ThemePalette,
    wrap_width: f32,
) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = wrap_width.max(40.0);

    let dim_upcoming = palette.text_2;
    let dim_past = Color32::from_rgba_unmultiplied(
        palette.text_2.r(),
        palette.text_2.g(),
        palette.text_2.b(),
        100,
    );
    let base_inactive = if is_past { dim_past } else { dim_upcoming };
    let color = lerp_color(base_inactive, palette.text_1, focus_t);
    job.append(
        text,
        0.0,
        egui::TextFormat {
            font_id: FontId::proportional(font_size),
            color,
            ..Default::default()
        },
    );

    job
}

fn render_synced_lyrics(
    ui: &mut Ui,
    state: &AppState,
    lyrics_state: &mut LyricsDrawerState,
) {
    let palette = theme::palette();
    let cur_ms = state
        .shared_audio
        .position_ms
        .load(std::sync::atomic::Ordering::Relaxed);
    let lines = lyrics_state
        .current_lyrics
        .as_ref()
        .map(|l| l.lines.clone())
        .unwrap_or_default();
    let provider_name = lyrics_state
        .current_lyrics
        .as_ref()
        .map(|l| l.provider_name.clone());

    // Optimistic seek pin so clicking a line immediately highlights that exact line while remote audio buffers
    let mut active_idx = active_line_index(&lines, cur_ms);
    if let Some((pinned_idx, target_ms, clicked_at)) = lyrics_state.pending_seek_pin {
        let close_enough = cur_ms.abs_diff(target_ms) <= 600;
        let expired = clicked_at.elapsed().as_secs_f32() >= 2.5;
        if close_enough || expired {
            lyrics_state.pending_seek_pin = None;
        } else if pinned_idx < lines.len() {
            active_idx = Some(pinned_idx);
        }
    }

    let viewport_h = ui.available_height().max(240.0);
    let top_pad = (viewport_h * 0.25).clamp(48.0, 220.0);
    let bottom_pad = (viewport_h * 0.40).clamp(120.0, 320.0);
    let time_secs = ui.input(|i| i.time);
    let dt = ui.input(|i| i.predicted_dt).clamp(0.001, 0.05);

    let scroll_delta = ui.input(|i| i.smooth_scroll_delta.y);
    let container_rect = ui.available_rect_before_wrap();
    let pointer_in_lyrics = ui.input(|i| {
        i.pointer
            .hover_pos()
            .is_some_and(|p| container_rect.contains(p))
    });
    if pointer_in_lyrics && scroll_delta.abs() > 1.0 {
        lyrics_state.manual_scroll_pause_until =
            Some(Instant::now() + std::time::Duration::from_secs(4));
        lyrics_state.target_scroll_offset_y = None;
    }

    let is_paused = lyrics_state
        .manual_scroll_pause_until
        .is_some_and(|until| Instant::now() < until);

    // Smoothly ease scroll_offset_y toward target_scroll_offset_y when auto-scrolling
    if !is_paused {
        if let (Some(cur), Some(tgt)) = (
            lyrics_state.scroll_offset_y,
            lyrics_state.target_scroll_offset_y,
        ) {
            let diff = tgt - cur;
            if diff.abs() > 0.5 {
                let factor = 1.0 - (-10.0 * dt).exp();
                lyrics_state.scroll_offset_y = Some(cur + diff * factor);
                ui.ctx().request_repaint();
            } else {
                lyrics_state.scroll_offset_y = Some(tgt);
            }
        }
    }

    let mut seek_target: Option<(usize, u64)> = None;
    let mut open_search_clicked = false;
    let mut active_line_rel_center_y: Option<f32> = None;

    let mut scroll_area = ScrollArea::vertical()
        .id_salt("right_drawer_lyrics_scroll")
        .auto_shrink([false, false]);
    if !is_paused {
        if let Some(offset_y) = lyrics_state.scroll_offset_y {
            scroll_area = scroll_area.vertical_scroll_offset(offset_y.max(0.0));
        }
    }

    let scroll_output = scroll_area.show(ui, |ui| {
        let content_top = ui.cursor().top();
        Frame::NONE
            .inner_margin(Margin::symmetric(24, 16))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.add_space(top_pad);

                // Instrumental intro (>= 6s)
                if let Some(first) = lines.first() {
                    if first.time_ms >= 6000 {
                        let is_intro_active = cur_ms < first.time_ms;
                        if render_instrumental_break(ui, is_intro_active, time_secs) {
                            seek_target = Some((0, 0));
                        }
                        ui.add_space(16.0);
                    }
                }

                for (idx, line) in lines.iter().enumerate() {
                    let is_active = active_idx == Some(idx);
                    let is_past = active_idx.is_some_and(|a| idx < a);
                    let text = if line.text.trim().is_empty() {
                        "♪"
                    } else {
                        line.text.as_str()
                    };

                    // Smooth per-line focus animation (0.0 -> 1.0 over 220ms)
                    let focus_t = ui.ctx().animate_value_with_time(
                        ui.scope_id().with(("lyric_focus", idx)),
                        if is_active { 1.0 } else { 0.0 },
                        0.22,
                    );
                    let font_size = 18.0_f32 + 3.0_f32 * focus_t;

                    let avail_w = ui.available_width().max(40.0);
                    let pad_x = 8.0_f32;
                    let pad_y = 6.0_f32;
                    let job = build_lyric_layout_job(
                        text,
                        font_size,
                        focus_t,
                        is_past,
                        *palette,
                        (avail_w - pad_x * 2.0).max(40.0),
                    );
                    let galley = ui.painter().layout_job(job);
                    let row_h = (galley.size().y + pad_y * 2.0).max(28.0);
                    let (rect, resp) =
                        ui.allocate_exact_size(vec2(avail_w, row_h), Sense::click());

                    // Paint hover background BEHIND text (fixes bug #1 where rect covered text)
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        ui.painter().rect_filled(
                            rect,
                            CornerRadius::same(8),
                            palette.surface_hover,
                        );
                    }

                    // Paint galley text cleanly on top of hover background
                    ui.painter().galley(
                        pos2(rect.left() + pad_x, rect.top() + pad_y),
                        galley,
                        palette.text_1,
                    );

                    if resp.clicked() {
                        lyrics_state.manual_scroll_pause_until = None;
                        lyrics_state.pending_seek_pin =
                            Some((idx, line.time_ms, Instant::now()));
                        seek_target = Some((idx, line.time_ms));
                    }

                    if is_active {
                        active_line_rel_center_y = Some(rect.center().y - content_top);
                    }

                    // Instrumental break between lines (>= 7s)
                    if let Some(next_line) = lines.get(idx + 1) {
                        let gap_ms = next_line.time_ms.saturating_sub(line.time_ms);
                        if gap_ms >= 7000 {
                            let break_start = line.time_ms + 2500;
                            let is_break_active =
                                cur_ms >= break_start && cur_ms < next_line.time_ms;
                            ui.add_space(10.0);
                            if render_instrumental_break(ui, is_break_active, time_secs) {
                                seek_target = Some((idx, break_start));
                            }
                        }
                    }

                    ui.add_space(10.0);
                }

                if let Some(pname) = provider_name {
                    ui.add_space(18.0);
                    if render_lyrics_footer(ui, &pname) {
                        open_search_clicked = true;
                    }
                }

                ui.add_space(bottom_pad);
            });
    });

    // Update scroll targets cleanly from measured ScrollArea geometry
    if is_paused {
        lyrics_state.scroll_offset_y = Some(scroll_output.state.clamped_offset().y);
    } else if let Some(rel_center_y) = active_line_rel_center_y {
        let max_scroll = (scroll_output.content_size.y - viewport_h).max(0.0);
        let desired = (rel_center_y - viewport_h * 0.5).clamp(0.0, max_scroll);
        if lyrics_state.scroll_offset_y.is_none() {
            lyrics_state.scroll_offset_y = Some(desired);
        }
        lyrics_state.target_scroll_offset_y = Some(desired);
        lyrics_state.last_scrolled_line = active_idx.map(|i| i as isize);
    }

    // Floating "Sync with playback" pill when user manually scrolls
    if is_paused && active_idx.is_some() {
        let pill_center = pos2(container_rect.center().x, container_rect.bottom() - 38.0);
        let pill_rect = egui::Rect::from_center_size(pill_center, vec2(174.0, 34.0));
        let pill_resp = ui.interact(
            pill_rect,
            ui.scope_id().with("lyrics_sync_pill"),
            Sense::click(),
        );
        if pill_resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let bg = if pill_resp.hovered() {
            palette.surface_hover
        } else {
            palette.surface_elevated
        };
        ui.painter().rect(
            pill_rect,
            CornerRadius::same(17),
            bg,
            Stroke::new(1.0_f32, palette.border_medium),
            egui::StrokeKind::Inside,
        );
        ui.painter().text(
            pill_rect.center(),
            Align2::CENTER_CENTER,
            format!("{}  Sync with playback", egui_phosphor::fill::SPARKLE),
            FontId::proportional(12.5),
            palette.text_1,
        );
        if pill_resp.clicked() {
            lyrics_state.manual_scroll_pause_until = None;
            lyrics_state.last_scrolled_line = None;
        }
    }

    if let Some((_idx, target_ms)) = seek_target {
        if let Ok(tx) = state.audio_tx.lock() {
            let _ = tx.send(AudioCommand::Seek(target_ms as f64 / 1000.0));
        }
        lyrics_state.last_scrolled_line = None;
    }

    if open_search_clicked {
        lyrics_state.open_search(state, None);
    }
}

fn render_plain_lyrics(
    ui: &mut Ui,
    state: &AppState,
    lyrics_state: &mut LyricsDrawerState,
) {
    let palette = theme::palette();
    let raw = lyrics_state
        .current_lyrics
        .as_ref()
        .and_then(|l| l.raw_plain.clone())
        .unwrap_or_default();
    let provider_name = lyrics_state
        .current_lyrics
        .as_ref()
        .map(|l| l.provider_name.clone());
    let mut open_search_clicked = false;

    ScrollArea::vertical()
        .id_salt("right_drawer_plain_lyrics_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            Frame::NONE
                .inner_margin(Margin::symmetric(24, 24))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.add(
                        egui::Label::new(
                            RichText::new(raw)
                                .size(16.5)
                                .color(palette.text_1),
                        )
                        .wrap(),
                    );
                    if let Some(pname) = provider_name {
                        ui.add_space(28.0);
                        if render_lyrics_footer(ui, &pname) {
                            open_search_clicked = true;
                        }
                    }
                    ui.add_space(120.0);
                });
        });

    if open_search_clicked {
        lyrics_state.open_search(state, None);
    }
}

fn render_lyrics_search_panel(
    ui: &mut Ui,
    state: &AppState,
    lyrics_state: &mut LyricsDrawerState,
) {
    let palette = theme::palette();
    let mut close_search = false;
    let mut run_search = false;
    let mut revert_auto = false;
    let mut selected_candidate: Option<LyricsSearchResultItem> = None;

    ScrollArea::vertical()
        .id_salt("right_drawer_lyrics_search_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            Frame::NONE
                .inner_margin(Margin::symmetric(24, 18))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());

                    // Top bar: Back circle + pill search input
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;
                        let (back_rect, back_resp) =
                            ui.allocate_exact_size(vec2(34.0, 34.0), Sense::click());
                        if back_resp.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        ui.painter().rect(
                            back_rect,
                            CornerRadius::same(17),
                            if back_resp.hovered() {
                                palette.surface_hover
                            } else {
                                palette.surface_elevated
                            },
                            Stroke::new(1.0_f32, palette.border_subtle),
                            egui::StrokeKind::Inside,
                        );
                        ui.painter().text(
                            back_rect.center(),
                            Align2::CENTER_CENTER,
                            egui_phosphor::bold::ARROW_LEFT,
                            FontId::proportional(16.0),
                            palette.text_1,
                        );
                        if back_resp.on_hover_text("Back to lyrics").clicked() {
                            close_search = true;
                        }

                        let input_w = (ui.available_width()).max(120.0);
                        Frame::NONE
                            .fill(palette.surface_elevated)
                            .stroke(Stroke::new(1.0_f32, palette.border_subtle))
                            .corner_radius(CornerRadius::same(18))
                            .inner_margin(Margin::symmetric(12, 7))
                            .show(ui, |ui| {
                                ui.set_width(input_w - 24.0);
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(egui_phosphor::regular::MAGNIFYING_GLASS)
                                            .size(15.0)
                                            .color(palette.text_2),
                                    );
                                    let resp = ui.add(
                                        egui::TextEdit::singleline(&mut lyrics_state.search_query)
                                            .frame(Frame::NONE)
                                            .hint_text("Search title, artist, or tags...")
                                            .desired_width((ui.available_width() - 22.0).max(60.0)),
                                    );
                                    if resp.changed() {
                                        lyrics_state.schedule_search();
                                    }
                                    if resp.lost_focus()
                                        && ui.input(|i| i.key_pressed(egui::Key::Enter))
                                    {
                                        run_search = true;
                                    }
                                    if !lyrics_state.search_query.is_empty()
                                        && ui
                                            .add(
                                                egui::Button::new(
                                                    RichText::new(egui_phosphor::bold::X)
                                                        .size(12.0)
                                                        .color(palette.text_2),
                                                )
                                                .fill(Color32::TRANSPARENT)
                                                .stroke(Stroke::NONE),
                                            )
                                            .clicked()
                                    {
                                        lyrics_state.search_query.clear();
                                        lyrics_state.search_results.clear();
                                    }
                                });
                            });
                    });

                    ui.add_space(12.0);

                    // Provider filter pills
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                        let is_all = lyrics_state.search_provider_override.is_none();
                        if render_provider_pill(ui, "All Providers", is_all) {
                            lyrics_state.search_provider_override = None;
                            run_search = true;
                        }
                        let providers: Vec<_> = lyrics_state
                            .providers
                            .iter()
                            .filter(|p| p.status == "enabled")
                            .cloned()
                            .collect();
                        for p in providers {
                            let label = p.name.replace(" Lyrics Provider", "");
                            let active =
                                lyrics_state.search_provider_override.as_deref() == Some(p.id.as_str());
                            if render_provider_pill(ui, &label, active) {
                                lyrics_state.search_provider_override = Some(p.id);
                                run_search = true;
                            }
                        }
                    });

                    ui.add_space(12.0);

                    // Context banner: "For: Artist — Title" + "Reset to auto"
                    Frame::NONE
                        .fill(palette.surface_elevated)
                        .stroke(Stroke::new(1.0_f32, palette.border_subtle))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::symmetric(12, 8))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new("FOR:")
                                        .size(10.5)
                                        .color(palette.text_2),
                                );
                                if lyrics_state.current_lyrics.is_some() {
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            let link = ui.add(
                                                egui::Button::new(
                                                    RichText::new("Reset to auto")
                                                        .size(11.5)
                                                        .underline()
                                                        .color(palette.text_2),
                                                )
                                                .fill(Color32::TRANSPARENT)
                                                .stroke(Stroke::NONE),
                                            );
                                            if link.clicked() {
                                                revert_auto = true;
                                            }
                                            ui.with_layout(
                                                egui::Layout::left_to_right(egui::Align::Center),
                                                |ui| {
                                                    ui.add(
                                                        egui::Label::new(
                                                            RichText::new(format!(
                                                                "{} — {}",
                                                                lyrics_state.target_artist,
                                                                lyrics_state.target_title
                                                            ))
                                                            .size(12.0)
                                                            .strong()
                                                            .color(palette.text_1),
                                                        )
                                                        .truncate(),
                                                    );
                                                },
                                            );
                                        },
                                    );
                                } else {
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(format!(
                                                "{} — {}",
                                                lyrics_state.target_artist,
                                                lyrics_state.target_title
                                            ))
                                            .size(12.0)
                                            .strong()
                                            .color(palette.text_1),
                                        )
                                        .truncate(),
                                    );
                                }
                            });
                        });

                    ui.add_space(14.0);

                    // Results state
                    if lyrics_state.is_searching {
                        ui.vertical_centered(|ui| {
                            ui.add_space(36.0);
                            render_spinner(ui, 26.0, palette.primary);
                            ui.add_space(10.0);
                            ui.label(
                                RichText::new("Searching lyrics providers...")
                                    .size(13.5)
                                    .color(palette.text_2),
                            );
                        });
                    } else if let Some(ref err) = lyrics_state.search_error {
                        ui.vertical_centered(|ui| {
                            ui.add_space(36.0);
                            ui.label(
                                RichText::new("Search Error")
                                    .size(15.0)
                                    .strong()
                                    .color(palette.text_1),
                            );
                            ui.add_space(6.0);
                            ui.add_sized(
                                vec2(300.0, 0.0),
                                egui::Label::new(
                                    RichText::new(err).size(12.5).color(palette.text_2),
                                )
                                .wrap(),
                            );
                            ui.add_space(12.0);
                            if render_pill_button(
                                ui,
                                &format!("{}  Retry", egui_phosphor::regular::ARROW_CLOCKWISE),
                            ) {
                                run_search = true;
                            }
                        });
                    } else if lyrics_state.search_results.is_empty() {
                        ui.vertical_centered(|ui| {
                            ui.add_space(36.0);
                            ui.label(
                                RichText::new(egui_phosphor::thin::MICROPHONE_STAGE)
                                    .size(34.0)
                                    .color(palette.text_2),
                            );
                            ui.add_space(10.0);
                            ui.label(
                                RichText::new("No Lyrics Found")
                                    .size(15.0)
                                    .strong()
                                    .color(palette.text_1),
                            );
                            ui.add_space(4.0);
                            ui.label(
                                RichText::new("Try simplifying your query.")
                                    .size(12.5)
                                    .color(palette.text_2),
                            );
                        });
                    } else {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(format!(
                                    "MATCHES ({})",
                                    lyrics_state.search_results.len()
                                ))
                                .size(11.0)
                                .strong()
                                .color(palette.text_2),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.label(
                                        RichText::new("CLICK TO APPLY & PIN")
                                            .size(10.5)
                                            .color(palette.text_3),
                                    );
                                },
                            );
                        });
                        ui.add_space(8.0);

                        let playing_dur_ms = lyrics_state.target_duration_ms;
                        for cand in &lyrics_state.search_results {
                            if render_candidate_card(ui, cand, playing_dur_ms) {
                                selected_candidate = Some(cand.clone());
                            }
                            ui.add_space(8.0);
                        }
                    }

                    ui.add_space(120.0);
                });
        });

    if close_search {
        lyrics_state.close_search();
    } else if revert_auto {
        lyrics_state.revert_to_auto(state);
    } else if let Some(cand) = selected_candidate {
        lyrics_state.apply_candidate(state, cand);
    } else if run_search {
        lyrics_state.execute_search(state);
    }
}

fn render_candidate_card(
    ui: &mut Ui,
    cand: &LyricsSearchResultItem,
    playing_dur_ms: u64,
) -> bool {
    let palette = theme::palette();
    let cand_dur = cand.duration_ms.unwrap_or(0);
    let diff_sec = if playing_dur_ms > 0 && cand_dur > 0 {
        ((cand_dur as i64 - playing_dur_ms as i64) as f64 / 1000.0).round() as i64
    } else {
        0
    };
    let is_exact = playing_dur_ms > 0 && cand_dur > 0 && diff_sec.abs() <= 3;

    let frame = Frame::NONE
        .fill(palette.surface_elevated)
        .stroke(Stroke::new(1.0_f32, palette.border_subtle))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(14, 12));

    let resp = frame
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new(&cand.title)
                    .size(14.5)
                    .strong()
                    .color(palette.text_1),
            );
            let sub = if let Some(ref album) = cand.album {
                format!("{} • {}", cand.artist, album)
            } else {
                cand.artist.clone()
            };
            ui.label(RichText::new(sub).size(12.2).color(palette.text_2));

            if let Some(ref snippet) = cand.preview_text {
                if !snippet.trim().is_empty() {
                    ui.add_space(4.0);
                    ui.add(
                        egui::Label::new(
                            RichText::new(format!("\"{}\"", snippet.trim()))
                                .size(12.0)
                                .italics()
                                .color(palette.text_2),
                        )
                        .wrap(),
                    );
                }
            }

            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let is_synced = cand.format == LyricsFormat::Synced;
                Frame::NONE
                    .fill(if is_synced {
                        palette.surface_hover
                    } else {
                        Color32::TRANSPARENT
                    })
                    .stroke(Stroke::new(
                        1.0_f32,
                        if is_synced {
                            palette.primary
                        } else {
                            palette.border_subtle
                        },
                    ))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::symmetric(7, 2))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(if is_synced { "SYNCED LRC" } else { "PLAIN" })
                                .size(10.0)
                                .strong()
                                .color(if is_synced {
                                    palette.primary
                                } else {
                                    palette.text_2
                                }),
                        );
                    });

                if cand_dur > 0 {
                    let secs = cand_dur / 1000;
                    let dur_text = if playing_dur_ms > 0 && diff_sec != 0 {
                        format!(
                            "{}:{:02} ({:+}s)",
                            secs / 60,
                            secs % 60,
                            diff_sec
                        )
                    } else {
                        format!("{}:{:02}", secs / 60, secs % 60)
                    };
                    let dur_color = if is_exact {
                        palette.success
                    } else {
                        palette.text_2
                    };
                    ui.label(RichText::new(dur_text).size(11.0).color(dur_color));
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new(cand.provider_name.to_uppercase())
                            .size(10.0)
                            .color(palette.text_3),
                    );
                });
            });
        })
        .response;

    let interact = ui.interact(
        resp.rect,
        ui.scope_id().with(&cand.id).with(&cand.provider_id),
        Sense::click(),
    );
    if interact.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        ui.painter().rect_stroke(
            resp.rect,
            CornerRadius::same(10),
            Stroke::new(1.0_f32, palette.primary),
            egui::StrokeKind::Inside,
        );
    }
    interact.clicked()
}

fn render_instrumental_break(ui: &mut Ui, active: bool, time_secs: f64) -> bool {
    let palette = theme::palette();
    let (rect, resp) = ui.allocate_exact_size(vec2(52.0, 22.0), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        ui.painter()
            .rect_filled(rect, CornerRadius::same(11), palette.surface_hover);
    }
    for i in 0..3 {
        let dot_x = rect.left() + 14.0 + i as f32 * 12.0;
        let (r, color) = if active {
            let phase = ((time_secs - i as f64 * 0.2) / 1.4) * std::f64::consts::TAU;
            let pulse = (0.5 - 0.5 * phase.cos()) as f32;
            let alpha = (130.0 + pulse * 125.0) as u8;
            let c = palette.text_1;
            (
                2.6 + pulse * 1.4,
                Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), alpha),
            )
        } else {
            let c = palette.text_2;
            (
                2.8,
                Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), 100),
            )
        };
        ui.painter()
            .circle_filled(pos2(dot_x, rect.center().y), r, color);
    }
    resp.on_hover_text("Jump to section").clicked()
}

fn render_lyrics_footer(ui: &mut Ui, provider_name: &str) -> bool {
    let palette = theme::palette();
    let mut clicked = false;
    ui.vertical_centered(|ui| {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 5.0;
            ui.label(
                RichText::new(format!("LYRICS PROVIDED BY {}", provider_name.to_uppercase()))
                    .size(11.0)
                    .color(palette.text_2),
            );
            ui.label(RichText::new("•").size(11.0).color(palette.text_3));
            let btn = ui.add(
                egui::Button::new(
                    RichText::new("WRONG LYRICS?")
                        .size(11.0)
                        .underline()
                        .color(palette.text_2),
                )
                .fill(Color32::TRANSPARENT)
                .stroke(Stroke::NONE),
            );
            if btn.clicked() {
                clicked = true;
            }
        });
    });
    clicked
}

fn render_pill_button(ui: &mut Ui, label: &str) -> bool {
    let palette = theme::palette();
    let resp = ui.add(
        egui::Button::new(RichText::new(label).size(12.5).color(palette.text_1))
            .fill(palette.surface_elevated)
            .stroke(Stroke::new(1.0_f32, palette.border_subtle))
            .corner_radius(CornerRadius::same(18))
            .min_size(vec2(0.0, 32.0)),
    );
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.clicked()
}

fn render_provider_pill(ui: &mut Ui, label: &str, active: bool) -> bool {
    let palette = theme::palette();
    let resp = ui.add(
        egui::Button::new(
            RichText::new(label)
                .size(11.5)
                .color(if active {
                    palette.primary
                } else {
                    palette.text_2
                }),
        )
        .fill(if active {
            palette.surface_hover
        } else {
            palette.surface_elevated
        })
        .stroke(Stroke::new(
            1.0_f32,
            if active {
                palette.primary
            } else {
                palette.border_subtle
            },
        ))
        .corner_radius(CornerRadius::same(14)),
    );
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.clicked()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(time_ms: u64, text: &str) -> LyricLine {
        LyricLine {
            time_ms,
            text: text.to_string(),
            end_time_ms: None,
        }
    }

    #[test]
    fn test_active_line_binary_search() {
        assert_eq!(active_line_index(&[], 1000), None);

        let lines = vec![
            line(2000, "first"),
            line(5000, "second"),
            line(9000, "third"),
        ];
        assert_eq!(active_line_index(&lines, 0), None);
        assert_eq!(active_line_index(&lines, 1999), None);
        assert_eq!(active_line_index(&lines, 2000), Some(0));
        assert_eq!(active_line_index(&lines, 4999), Some(0));
        assert_eq!(active_line_index(&lines, 5000), Some(1));
        assert_eq!(active_line_index(&lines, 8999), Some(1));
        assert_eq!(active_line_index(&lines, 9000), Some(2));
        assert_eq!(active_line_index(&lines, 99_999), Some(2));
    }
}
