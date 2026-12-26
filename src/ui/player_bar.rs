use std::collections::HashSet;
use egui::{
    emath::lerp, pos2, vec2, Align2, Color32, CornerRadius, FontId, Id, Pos2, Rect, Sense, Stroke,
    TextureHandle, TextureOptions,
};
use lofty::file::TaggedFileExt;
use lyria_core::AppState;
use lyria_core::audio::AudioCommand;
use lyria_core::db::canonical::make_canonical_key;
use lyria_core::db::DbRequest;
use lyria_core::queue::{QueueMode, QueueTrack, RepeatMode, TrackSourceInfo};
use super::glass::{paint_glass_surface, GlassStyle};
use super::seekbar::{format_timestamp, SeekbarState};
use super::sidebar::ActiveTab;


#[inline]
pub fn format_playback_time(cur_secs: f64, dur_secs: f64) -> String {
    let cur = cur_secs.max(0.0) as u64;
    let dur = dur_secs.max(0.0) as u64;
    format!("{:02}:{:02} / {:02}:{:02}", cur / 60, cur % 60, dur / 60, dur % 60)
}

// ── Phosphor Vector Icons Loaded from 96x96 RGBA PNGs ──

#[derive(Clone, Copy)]
pub struct PlayerBarIcons {
    pub play: &'static str,
    pub pause: &'static str,
    pub skip_back: &'static str,
    pub skip_forward: &'static str,
    pub shuffle: &'static str,
    pub repeat: &'static str,
    pub repeat_once: &'static str,
    pub speaker_high: &'static str,
    pub speaker_x: &'static str,
    pub corners_out: &'static str,
    pub corners_in: &'static str,
    pub microphone_bold: &'static str,
    pub microphone_fill: &'static str,
    pub list_numbers: &'static str,
    pub heart_bold: &'static str,
    pub heart_fill: &'static str,
    pub download: &'static str,
    pub check_circle: &'static str,
}

impl Default for PlayerBarIcons {
    fn default() -> Self {
        Self {
            play: egui_phosphor::regular::PLAY,
            pause: egui_phosphor::regular::PAUSE,
            skip_back: egui_phosphor::regular::SKIP_BACK,
            skip_forward: egui_phosphor::regular::SKIP_FORWARD,
            shuffle: egui_phosphor::regular::SHUFFLE,
            repeat: egui_phosphor::regular::REPEAT,
            repeat_once: egui_phosphor::regular::REPEAT_ONCE,
            speaker_high: egui_phosphor::regular::SPEAKER_HIGH,
            speaker_x: egui_phosphor::regular::SPEAKER_X,
            corners_out: egui_phosphor::regular::CORNERS_OUT,
            corners_in: egui_phosphor::regular::CORNERS_IN,
            microphone_bold: egui_phosphor::regular::MICROPHONE_STAGE,
            microphone_fill: egui_phosphor::regular::MICROPHONE_STAGE,
            list_numbers: egui_phosphor::regular::LIST_NUMBERS,
            heart_bold: egui_phosphor::regular::HEART,
            heart_fill: egui_phosphor::regular::HEART,
            download: egui_phosphor::regular::DOWNLOAD_SIMPLE,
            check_circle: egui_phosphor::regular::CHECK_CIRCLE,
        }
    }
}

impl PlayerBarIcons {
    pub fn new(_ctx: &egui::Context) -> Self {
        Self::default()
    }
}

// ── Artwork Cache ──

pub struct ArtworkCache {
    current_key: Option<String>,
    pub texture: Option<TextureHandle>,
    tx: std::sync::mpsc::Sender<(String, egui::ColorImage)>,
    rx: std::sync::mpsc::Receiver<(String, egui::ColorImage)>,
}

impl Default for ArtworkCache {
    fn default() -> Self {
        let (tx, rx) = std::sync::mpsc::channel();
        Self {
            current_key: None,
            texture: None,
            tx,
            rx,
        }
    }
}

impl ArtworkCache {
    pub fn clear(&mut self) {
        self.current_key = None;
        self.texture = None;
        while self.rx.try_recv().is_ok() {}
    }

    pub fn update(&mut self, ctx: &egui::Context, track: Option<&QueueTrack>) {
        while let Ok((key, color_image)) = self.rx.try_recv() {
            if self.current_key.as_deref() == Some(&key) {
                self.texture = Some(ctx.load_texture("player_art", color_image, TextureOptions::LINEAR));
                ctx.request_repaint();
            }
        }

        let key_ref = track.and_then(|t| match &t.source {
            TrackSourceInfo::Local { file_path, .. } => Some(file_path.as_str()),
            TrackSourceInfo::Remote { stream_url, .. } => stream_url.as_deref(),
        });

        if key_ref != self.current_key.as_deref() {
            self.current_key = key_ref.map(|s| s.to_string());
            self.texture = None;

            if let Some(t) = track {
                if let TrackSourceInfo::Local { file_path, .. } = &t.source {
                    let path = file_path.clone();
                    let key_str = path.clone();
                    let tx = self.tx.clone();
                    tokio::task::spawn_blocking(move || {
                        if let Ok(mut file) = std::fs::File::open(&path) {
                            if let Ok(probe) = lofty::probe::Probe::new(&mut file).guess_file_type() {
                                if let Ok(tagged) = probe.read() {
                                    if let Some(tag) = tagged.primary_tag().or_else(|| tagged.first_tag()) {
                                        if let Some(pic) = tag.pictures().first() {
                                            if let Ok(img) = image::load_from_memory(pic.data()) {
                                                let rgba = img.to_rgba8();
                                                let (w, h) = rgba.dimensions();
                                                let color_image = egui::ColorImage::from_rgba_unmultiplied(
                                                    [w as usize, h as usize],
                                                    &rgba.into_raw(),
                                                );
                                                let _ = tx.send((key_str, color_image));
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    });
                }
            }
        }
    }
}

// ── Player Bar State ──

pub struct PlayerBarState {
    pub fullscreen_open: bool,
    pub liked_keys: HashSet<String>,
    pub pending_likes_rx: Option<tokio::sync::oneshot::Receiver<Result<Vec<lyria_core::db::queries::CanonicalSong>, String>>>,
    pub volume_scrubbing: bool,
    pub last_play_click: Option<std::time::Instant>,
    pub cached_track_id: Option<String>,
    pub cached_canonical_key: Option<String>,
    pub cached_title_trunc: Option<(String, f32, String)>,
}

impl PlayerBarState {
    pub fn new(state: &AppState) -> Self {
        let (tx, rx) = tokio::sync::oneshot::channel();
        let _ = state.db_tx.send(DbRequest::GetCanonicalLikedSongs {
            limit: 50_000,
            resp: tx,
        });

        Self {
            fullscreen_open: false,
            liked_keys: HashSet::new(),
            pending_likes_rx: Some(rx),
            volume_scrubbing: false,
            last_play_click: None,
            cached_track_id: None,
            cached_canonical_key: None,
            cached_title_trunc: None,
        }
    }

    pub fn poll_likes(&mut self) {
        if let Some(mut rx) = self.pending_likes_rx.take() {
            match rx.try_recv() {
                Ok(Ok(songs)) => {
                    for s in songs {
                        self.liked_keys.insert(s.canonical_key);
                    }
                }
                Ok(Err(e)) => {
                    tracing::warn!("Failed to query liked songs: {e}");
                }
                Err(tokio::sync::oneshot::error::TryRecvError::Empty) => {
                    self.pending_likes_rx = Some(rx);
                }
                Err(tokio::sync::oneshot::error::TryRecvError::Closed) => {}
            }
        }
    }
}

// ── Independent PlayerBar Component ──────────────────────────────────────────

pub struct PlayerBar<'a> {
    pub icons: &'a PlayerBarIcons,
    pub track: Option<&'a QueueTrack>,
    pub cover_texture: Option<&'a TextureHandle>,
    pub is_playing: bool,
    pub current_secs: f64,
    pub duration_secs: f64,
    pub volume: f32,
    pub is_muted: bool,
    pub repeat_mode: RepeatMode,
    pub shuffle_enabled: bool,
    pub queue_len: usize,
    pub is_liked: bool,
    pub is_downloaded: bool,
    pub is_queue_active: bool,
    pub is_lyrics_active: bool,
    pub is_fullscreen_active: bool,
    pub sidebar_width: f32,
    pub right_drawer_width: f32,
    pub is_glassy: Option<bool>,
}

#[derive(Debug, Clone, Default)]
pub struct PlayerBarResponse {
    pub play_pause_clicked: bool,
    pub seek_to_sec: Option<f64>,
    pub prev_clicked: bool,
    pub next_clicked: bool,
    pub repeat_clicked: bool,
    pub shuffle_clicked: bool,
    pub like_clicked: bool,
    pub download_clicked: bool,
    pub volume_changed: Option<f32>,
    pub mute_toggled: bool,
    pub queue_clicked: bool,
    pub lyrics_toggled: bool,
    pub fullscreen_toggled: bool,
}

impl<'a> PlayerBar<'a> {
    pub fn new(icons: &'a PlayerBarIcons) -> Self {
        Self {
            icons,
            track: None,
            cover_texture: None,
            is_playing: false,
            current_secs: 0.0,
            duration_secs: 0.0,
            volume: 1.0,
            is_muted: false,
            repeat_mode: RepeatMode::Off,
            shuffle_enabled: false,
            queue_len: 0,
            is_liked: false,
            is_downloaded: false,
            is_queue_active: false,
            is_lyrics_active: false,
            is_fullscreen_active: false,
            sidebar_width: 200.0,
            right_drawer_width: 0.0,
            is_glassy: None,
        }
    }

    pub fn track(mut self, track: Option<&'a QueueTrack>) -> Self {
        self.track = track;
        self
    }

    pub fn cover_texture(mut self, texture: Option<&'a TextureHandle>) -> Self {
        self.cover_texture = texture;
        self
    }

    pub fn playing(mut self, is_playing: bool) -> Self {
        self.is_playing = is_playing;
        self
    }

    pub fn progress(mut self, current_secs: f64, duration_secs: f64) -> Self {
        self.current_secs = current_secs;
        self.duration_secs = duration_secs;
        self
    }

    pub fn volume(mut self, volume: f32, is_muted: bool) -> Self {
        self.volume = volume;
        self.is_muted = is_muted;
        self
    }

    pub fn repeat_mode(mut self, repeat_mode: RepeatMode) -> Self {
        self.repeat_mode = repeat_mode;
        self
    }

    pub fn shuffle(mut self, shuffle: bool) -> Self {
        self.shuffle_enabled = shuffle;
        self
    }

    pub fn queue_len(mut self, queue_len: usize) -> Self {
        self.queue_len = queue_len;
        self
    }

    pub fn liked(mut self, is_liked: bool) -> Self {
        self.is_liked = is_liked;
        self
    }

    pub fn downloaded(mut self, is_downloaded: bool) -> Self {
        self.is_downloaded = is_downloaded;
        self
    }

    pub fn queue_active(mut self, active: bool) -> Self {
        self.is_queue_active = active;
        self
    }

    pub fn lyrics_active(mut self, active: bool) -> Self {
        self.is_lyrics_active = active;
        self
    }

    pub fn fullscreen_active(mut self, active: bool) -> Self {
        self.is_fullscreen_active = active;
        self
    }

    pub fn sidebar_width(mut self, width: f32) -> Self {
        self.sidebar_width = width;
        self
    }

    pub fn right_drawer_width(mut self, width: f32) -> Self {
        self.right_drawer_width = width;
        self
    }

    #[allow(dead_code)]
    pub fn glassy(mut self, is_glassy: bool) -> Self {
        self.is_glassy = Some(is_glassy);
        self
    }

    #[allow(dead_code)]
    pub fn glassy_auto(mut self, ctx: &egui::Context) -> Self {
        self.is_glassy = Some(super::glass::is_ambient_glass_enabled(ctx));
        self
    }

    pub fn show(
        self,
        ctx: &egui::Context,
        bar_state: &mut PlayerBarState,
        seekbar_state: &mut SeekbarState,
    ) -> PlayerBarResponse {
        let mut response = PlayerBarResponse::default();
        let has_track = self.track.is_some();
        let is_playing = self.is_playing;
        let current_secs = self.current_secs;
        let duration_secs = self.duration_secs;
        let icons = self.icons;

        // Fluid Width Animation: 340px idle → 720px active (cubic easing)
        let expand_anim = ctx.animate_bool_with_time_and_easing(
            Id::unique("player_pill_expand"),
            has_track,
            0.45,
            egui::emath::easing::cubic_out,
        );

        let screen_rect = ctx.viewport_rect();
        let available_w = (screen_rect.width() - self.sidebar_width - self.right_drawer_width).max(200.0);
        let center_x = self.sidebar_width + available_w / 2.0;
        let bottom_y = screen_rect.bottom() - 32.0; // 32px (2rem) above window bottom
        let pill_h = 72.0_f32;

        let target_w = lerp(340.0_f32..=720.0_f32, expand_anim).min(available_w - 32.0);
        let pill_rect = Rect::from_center_size(
            pos2(center_x, bottom_y - pill_h / 2.0),
            vec2(target_w, pill_h),
        );

        let is_glassy = self.is_glassy.unwrap_or_else(|| super::glass::is_ambient_glass_enabled(ctx));

        // 1. Unified Foreground Layer Painter (Deep shadows + Liquid Glass Capsule)
        let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, Id::unique("player_pill_layer")));
        let pill_style = GlassStyle::player_pill(is_glassy, has_track, is_playing);
        paint_glass_surface(&painter, pill_rect, &pill_style);

        // 2. Interactive Area for Capsule Controls
        egui::Area::new(Id::unique("player_pill_area"))
            .order(egui::Order::Foreground)
            .fixed_pos(pill_rect.min)
            .show(ctx, |ui| {
                ui.set_min_size(pill_rect.size());
                ui.set_max_size(pill_rect.size());

                // Full white (255) when playing ensures GPU bilinear downsampled lines reach crisp ~85% brightness (matching SvelteKit)
                let ctrl_alpha = if is_playing { 255 } else { 120 };

                // 5. Fitts's Law Top-Edge Seek Bar (Runs directly along the top curve)
                if has_track {
                    let seek_track_inset = 32.0_f32;
                    let seek_w = (pill_rect.width() - seek_track_inset * 2.0).max(40.0);
                    let seek_hitbox = Rect::from_min_max(
                        pos2(pill_rect.left() + seek_track_inset, pill_rect.top() - 6.0),
                        pos2(pill_rect.right() - seek_track_inset, pill_rect.top() + 10.0),
                    );

                    let seek_resp = ui.interact(seek_hitbox, ui.scope_id().with("top_seek"), Sense::click_and_drag());
                    let is_seek_active = seek_resp.hovered() || seek_resp.dragged() || seekbar_state.is_scrubbing;
                    let seek_hover_anim = ctx.animate_bool_with_time_and_easing(
                        ui.scope_id().with("seek_anim"),
                        is_seek_active,
                        0.2,
                        egui::emath::easing::cubic_out,
                    );

                    let current_display_secs = if seekbar_state.is_scrubbing {
                        seekbar_state.scrub_time_secs
                    } else {
                        current_secs
                    };

                    let progress = if duration_secs > 0.0 {
                        (current_display_secs / duration_secs).clamp(0.0, 1.0) as f32
                    } else {
                        0.0
                    };

                    // Scrub interaction
                    if seek_resp.drag_started() {
                        seekbar_state.is_scrubbing = true;
                    }
                    if seekbar_state.is_scrubbing {
                        if let Some(pointer) = seek_resp.interact_pointer_pos() {
                            let frac = ((pointer.x - seek_hitbox.left()) / seek_w).clamp(0.0, 1.0) as f64;
                            seekbar_state.scrub_time_secs = frac * duration_secs;
                        }
                        if seek_resp.drag_stopped() || !ctx.input(|i| i.pointer.primary_down()) {
                            seekbar_state.is_scrubbing = false;
                            response.seek_to_sec = Some(seekbar_state.scrub_time_secs);
                        }
                    } else if seek_resp.clicked() {
                        if let Some(pointer) = seek_resp.interact_pointer_pos() {
                            let frac = ((pointer.x - seek_hitbox.left()) / seek_w).clamp(0.0, 1.0) as f64;
                            let target = frac * duration_secs;
                            response.seek_to_sec = Some(target);
                        }
                    }

                    // Paint Seek Rail
                    let rail_h = lerp(2.0_f32..=4.0_f32, seek_hover_anim);
                    let rail_rect = Rect::from_center_size(
                        pos2(pill_rect.center().x, pill_rect.top() + 1.0),
                        vec2(seek_w, rail_h),
                    );
                    painter.rect_filled(
                        rail_rect,
                        rail_h / 2.0,
                        Color32::from_rgba_unmultiplied(255, 255, 255, 22),
                    );

                    // Paint Seek Fill with Amber Glow (Bright radiant gold when playing, muted bronze when paused)
                    let fill_w = seek_w * progress;
                    let fill_rect = Rect::from_min_max(rail_rect.min, pos2(rail_rect.left() + fill_w, rail_rect.bottom()));
                    let (seek_fill_color, has_seek_glow) = if is_playing {
                        (crate::ui::theme::palette().seek_playing, true) // SvelteKit --pill-accent-bg playing (#f5cb99)
                    } else {
                        (crate::ui::theme::palette().seek_paused, false) // SvelteKit --pill-accent-bg paused (#a88258)
                    };

                    if has_seek_glow && fill_w > 1.0 {
                        let fill_glow_rect = fill_rect.expand2(vec2(0.0, 2.0));
                        painter.rect_filled(
                            fill_glow_rect,
                            rail_h,
                            Color32::from_rgba_unmultiplied(crate::ui::theme::palette().primary_glow.r(), crate::ui::theme::palette().primary_glow.g(), crate::ui::theme::palette().primary_glow.b(), 55),
                        );
                    }
                    painter.rect_filled(fill_rect, rail_h / 2.0, seek_fill_color);

                    // Paint Seek Thumb (Scales up on hover)
                    let thumb_radius = lerp(0.0_f32..=5.0_f32, seek_hover_anim);
                    if thumb_radius > 0.5 {
                        let thumb_center = pos2(rail_rect.left() + fill_w, rail_rect.center().y);
                        let halo_color = if is_playing {
                            Color32::from_rgba_unmultiplied(crate::ui::theme::palette().primary_glow.r(), crate::ui::theme::palette().primary_glow.g(), crate::ui::theme::palette().primary_glow.b(), (seek_hover_anim * 110.0) as u8)
                        } else {
                            Color32::from_rgba_unmultiplied(200, 150, 95, (seek_hover_anim * 80.0) as u8)
                        };
                        let thumb_color = if is_playing {
                            Color32::from_rgba_unmultiplied(255, 225, 175, (seek_hover_anim * 255.0) as u8)
                        } else {
                            Color32::from_rgba_unmultiplied(215, 175, 130, (seek_hover_anim * 255.0) as u8)
                        };
                        // Ambient halo
                        painter.circle_filled(thumb_center, thumb_radius + 2.5, halo_color);
                        // Solid thumb
                        painter.circle_filled(thumb_center, thumb_radius, thumb_color);
                    }

                    let active_pointer_x = if seekbar_state.is_scrubbing {
                        ctx.input(|i| i.pointer.hover_pos().or(i.pointer.latest_pos())).map(|p| p.x)
                    } else if seek_resp.hovered() {
                        seek_resp.hover_pos().map(|p| p.x)
                    } else {
                        None
                    };

                    if let Some(cursor_x) = active_pointer_x {
                        let hover_frac = ((cursor_x - seek_hitbox.left()) / seek_w).clamp(0.0, 1.0) as f64;
                        let hover_secs = hover_frac * duration_secs;
                        let tip_text = format_timestamp(hover_secs);

                        let font = FontId::proportional(11.0);
                        let text_color = Color32::from_rgb(255, 235, 205);
                        let galley = ui.painter().layout_no_wrap(tip_text, font.clone(), text_color);

                        let text_w = galley.size().x;
                        let tip_pad_x = 10.0_f32;
                        let tip_w = (text_w + tip_pad_x * 2.0).max(48.0_f32);
                        let tip_h = 22.0_f32;

                        let tip_center_x = cursor_x.clamp(
                            pill_rect.left() + tip_w / 2.0 + 12.0,
                            pill_rect.right() - tip_w / 2.0 - 12.0,
                        );
                        let tip_center_y = pill_rect.top() + 21.0;
                        let tip_rect = Rect::from_center_size(pos2(tip_center_x, tip_center_y), vec2(tip_w, tip_h));

                        let tip_painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, Id::unique("seek_hover_tip")));

                        // Drop shadow
                        let tip_shadow = tip_rect.translate(vec2(0.0, 2.0));
                        tip_painter.rect_filled(tip_shadow, CornerRadius::same(6), Color32::from_rgba_unmultiplied(0, 0, 0, 130));

                        // Background & amber border
                        tip_painter.rect_filled(tip_rect, CornerRadius::same(6), Color32::from_rgba_unmultiplied(16, 16, 20, 250));
                        tip_painter.rect_stroke(
                            tip_rect,
                            CornerRadius::same(6),
                            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(crate::ui::theme::palette().primary_glow.r(), crate::ui::theme::palette().primary_glow.g(), crate::ui::theme::palette().primary_glow.b(), 180)),
                            egui::StrokeKind::Inside,
                        );

                        // Upward pointer notch pointing to cursor on rail
                        let notch_x = cursor_x.clamp(tip_rect.left() + 6.0, tip_rect.right() - 6.0);
                        let notch_top = pos2(notch_x, tip_rect.top() - 3.0);
                        let notch_left = pos2(notch_x - 3.5, tip_rect.top());
                        let notch_right = pos2(notch_x + 3.5, tip_rect.top());
                        tip_painter.add(egui::Shape::convex_polygon(
                            vec![notch_top, notch_right, notch_left],
                            Color32::from_rgba_unmultiplied(crate::ui::theme::palette().primary_glow.r(), crate::ui::theme::palette().primary_glow.g(), crate::ui::theme::palette().primary_glow.b(), 200),
                            Stroke::NONE,
                        ));

                        // Guaranteed single line text
                        tip_painter.galley(
                            pos2(tip_rect.center().x - text_w / 2.0, tip_rect.center().y - galley.size().y / 2.0),
                            galley,
                            text_color,
                        );
                    }
                }

                // 6. Left Flank: Album Artwork, Title, Like & Download, Timestamp
                if expand_anim > 0.05 {
                    let flank_alpha = (expand_anim * 255.0) as u8;
                    let flank_left = pill_rect.left() + 24.0;
                    let flank_right = pill_rect.center().x - 120.0;

                    if flank_right > flank_left + 60.0 {
                        // Album Artwork
                        let art_rect = Rect::from_center_size(pos2(flank_left + 22.0, pill_rect.center().y), vec2(44.0, 44.0));
                        painter.rect_filled(art_rect, 8.0, Color32::from_rgba_unmultiplied(24, 24, 30, flank_alpha));
                        painter.rect_stroke(art_rect, 8.0, Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, (flank_alpha as f32 * 0.12) as u8)), egui::StrokeKind::Inside);

                        if let Some(tex) = self.cover_texture {
                            let tint = if is_playing {
                                Color32::from_rgba_unmultiplied(255, 255, 255, flank_alpha)
                            } else {
                                Color32::from_rgba_unmultiplied(160, 160, 165, (flank_alpha as f32 * 0.7) as u8)
                            };
                            painter.image(
                                tex.id(),
                                art_rect.shrink(1.0),
                                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                                tint,
                            );
                        } else {
                            // Sleek disc placeholder icon
                            paint_icon(
                                &painter,
                                icons.repeat,
                                Rect::from_center_size(art_rect.center(), vec2(18.0, 18.0)),
                                if is_playing {
                                    Color32::from_rgba_unmultiplied(240, 240, 245, (flank_alpha as f32 * 0.75) as u8)
                                } else {
                                    Color32::from_rgba_unmultiplied(140, 140, 150, (flank_alpha as f32 * 0.35) as u8)
                                },
                            );
                        }

                        // Metadata Column
                        let text_x = art_rect.right() + 10.0;
                        let title_str = self.track.map(|t| t.title.as_str()).unwrap_or("Lyria Idle");

                        // Row 1: Title + Like button + Download button
                        let row1_y = pill_rect.center().y - 12.0;

                        let buttons_w = 60.0_f32;
                        let title_max_w = (flank_right - text_x - buttons_w).max(40.0);
                        let clipped_title = if let Some((cached_raw, cached_w, cached_trunc)) = &bar_state.cached_title_trunc {
                            if cached_raw == title_str && (*cached_w - title_max_w).abs() < 0.5 {
                                cached_trunc.as_str()
                            } else {
                                let trunc = truncate_text(title_str, title_max_w, 14.5);
                                bar_state.cached_title_trunc = Some((title_str.to_string(), title_max_w, trunc));
                                bar_state.cached_title_trunc.as_ref().unwrap().2.as_str()
                            }
                        } else {
                            let trunc = truncate_text(title_str, title_max_w, 14.5);
                            bar_state.cached_title_trunc = Some((title_str.to_string(), title_max_w, trunc));
                            bar_state.cached_title_trunc.as_ref().unwrap().2.as_str()
                        };

                        let palette = crate::ui::theme::palette();
                        let title_color = if is_playing {
                            Color32::from_rgba_unmultiplied(palette.text_1.r(), palette.text_1.g(), palette.text_1.b(), flank_alpha)
                        } else {
                            Color32::from_rgba_unmultiplied(palette.text_3.r(), palette.text_3.g(), palette.text_3.b(), flank_alpha)
                        };

                        painter.text(
                            pos2(text_x, row1_y),
                            Align2::LEFT_CENTER,
                            clipped_title,
                            FontId::proportional(14.5),
                            title_color,
                        );

                        let buttons_x = text_x + (flank_right - text_x).min(title_max_w + 8.0);

                        // Micro Like Button (26x26 circular)
                        let like_rect = Rect::from_center_size(pos2(buttons_x + 13.0, row1_y), vec2(26.0, 26.0));
                        let like_resp = ui.interact(like_rect, ui.scope_id().with("like_btn"), Sense::click());
                        if like_resp.clicked() {
                            response.like_clicked = true;
                        }

                        let (like_tex, like_color, like_size, is_like_fill) = if self.is_liked {
                            (
                                icons.heart_fill,
                                Color32::from_rgba_unmultiplied(crate::ui::theme::palette().primary_glow.r(), crate::ui::theme::palette().primary_glow.g(), crate::ui::theme::palette().primary_glow.b(), flank_alpha),
                                vec2(18.0, 18.0),
                                true,
                            )
                        } else if like_resp.hovered() {
                            (
                                icons.heart_bold,
                                Color32::WHITE,
                                vec2(18.0, 18.0),
                                false,
                            )
                        } else {
                            (
                                icons.heart_bold,
                                Color32::from_rgba_unmultiplied(
                                    255,
                                    255,
                                    255,
                                    (flank_alpha as f32 * (ctrl_alpha as f32 / 255.0) * 0.75) as u8,
                                ),
                                vec2(17.0, 17.0),
                                false,
                            )
                        };
                        if is_like_fill {
                            paint_icon_fill(
                                &painter,
                                like_tex,
                                Rect::from_center_size(like_rect.center(), like_size),
                                like_color,
                            );
                        } else {
                            paint_icon(
                                &painter,
                                like_tex,
                                Rect::from_center_size(like_rect.center(), like_size),
                                like_color,
                            );
                        }

                        // Micro Download Indicator / Button (26x26 circular)
                        let dl_rect = Rect::from_center_size(pos2(buttons_x + 43.0, row1_y), vec2(26.0, 26.0));
                        let dl_resp = ui.interact(dl_rect, ui.scope_id().with("dl_btn"), Sense::click());
                        if dl_resp.clicked() {
                            response.download_clicked = true;
                        }

                        if !self.is_downloaded {
                            let dl_bg = if dl_resp.hovered() {
                                Color32::from_rgba_unmultiplied(255, 255, 255, 25)
                            } else {
                                Color32::from_rgba_unmultiplied(255, 255, 255, 12)
                            };
                            painter.circle_filled(dl_rect.center(), 13.0, dl_bg);
                            painter.circle_stroke(
                                dl_rect.center(),
                                13.0,
                                Stroke::new(
                                    1.0_f32,
                                    if dl_resp.hovered() {
                                        Color32::from_rgba_unmultiplied(crate::ui::theme::palette().primary_glow.r(), crate::ui::theme::palette().primary_glow.g(), crate::ui::theme::palette().primary_glow.b(), 115)
                                    } else {
                                        Color32::from_rgba_unmultiplied(255, 255, 255, 20)
                                    },
                                ),
                            );
                        }

                        let (dl_tex, dl_color, dl_icon_size) = if self.is_downloaded {
                            (icons.check_circle, Color32::from_rgba_unmultiplied(52, 211, 153, flank_alpha), vec2(20.0, 20.0))
                        } else if dl_resp.hovered() {
                            (icons.download, Color32::WHITE, vec2(14.0, 14.0))
                        } else {
                            (icons.download, Color32::from_rgba_unmultiplied(255, 255, 255, (flank_alpha as f32 * (ctrl_alpha as f32 / 255.0)) as u8), vec2(14.0, 14.0))
                        };
                        paint_icon(&painter, dl_tex, Rect::from_center_size(dl_rect.center(), dl_icon_size), dl_color);

                        // Row 2: Timestamp: 0:24 / 3:45 (Brightens dynamically when playing)
                        let row2_y = pill_rect.center().y + 11.0;
                        let time_str = format_playback_time(current_secs, duration_secs);
                        let time_color = if is_playing {
                            Color32::from_rgba_unmultiplied(157, 155, 167, flank_alpha) // SvelteKit --echo-text-2 (#9d9ba7)
                        } else {
                            Color32::from_rgba_unmultiplied(110, 108, 122, flank_alpha) // SvelteKit --echo-text-3 (#6e6c7a)
                        };
                        painter.text(
                            pos2(text_x, row2_y),
                            Align2::LEFT_CENTER,
                            time_str,
                            FontId::proportional(11.0),
                            time_color,
                        );
                    }
                }

                // 7. Center Section: 5 Transport Controls
                let center_x = pill_rect.center().x;
                let center_y = pill_rect.center().y;

                // Button 1: Shuffle
                let shuffle_rect = Rect::from_center_size(pos2(center_x - 86.0, center_y), vec2(34.0, 34.0));
                let shuffle_resp = ui.interact(shuffle_rect, ui.scope_id().with("pb_shuffle"), Sense::click());
                if shuffle_resp.clicked() {
                    response.shuffle_clicked = true;
                }
                paint_ctrl_btn(&painter, shuffle_rect, shuffle_resp.hovered());
                let shuffle_tint = if self.shuffle_enabled {
                    crate::ui::theme::palette().primary_glow
                } else if shuffle_resp.hovered() {
                    crate::ui::theme::palette().text_1
                } else {
                    let t = crate::ui::theme::palette().text_1;
                    Color32::from_rgba_unmultiplied(t.r(), t.g(), t.b(), ctrl_alpha)
                };
                paint_icon(&painter, icons.shuffle, Rect::from_center_size(shuffle_rect.center(), vec2(17.5, 17.5)), shuffle_tint);
                if self.shuffle_enabled {
                    painter.circle_filled(pos2(shuffle_rect.center().x, shuffle_rect.bottom() - 4.0), 2.0, crate::ui::theme::palette().primary_glow);
                }

                // Button 2: Skip Previous
                let prev_rect = Rect::from_center_size(pos2(center_x - 46.0, center_y), vec2(34.0, 34.0));
                let prev_resp = ui.interact(prev_rect, ui.scope_id().with("pb_prev"), Sense::click());
                if prev_resp.clicked() {
                    response.prev_clicked = true;
                }
                paint_ctrl_btn(&painter, prev_rect, prev_resp.hovered());
                let prev_tint = if prev_resp.hovered() {
                    crate::ui::theme::palette().text_1
                } else {
                    let t = crate::ui::theme::palette().text_1;
                    Color32::from_rgba_unmultiplied(t.r(), t.g(), t.b(), ctrl_alpha)
                };
                paint_icon(&painter, icons.skip_back, Rect::from_center_size(prev_rect.center(), vec2(21.0, 21.0)), prev_tint);

                // Button 3: Large Prominent Play/Pause Button (44x44 circular) with press squish & spring bounce
                let play_btn_rect = Rect::from_center_size(pos2(center_x, center_y), vec2(44.0, 44.0));
                let play_resp = ui.interact(play_btn_rect, ui.scope_id().with("pb_play_pause"), Sense::click());
                if play_resp.clicked() && has_track {
                    bar_state.last_play_click = Some(std::time::Instant::now());
                    response.play_pause_clicked = true;
                }

                let is_down = play_resp.is_pointer_button_down_on() && has_track;
                let mut click_scale = 1.0_f32;

                if is_down {
                    click_scale = 0.86;
                } else if let Some(click_time) = bar_state.last_play_click {
                    let elapsed = click_time.elapsed().as_secs_f32();
                    let bounce_dur = 0.36_f32;
                    if elapsed < bounce_dur {
                        ctx.request_repaint(); // Smooth 60/120Hz continuous bounce animation
                        let t = elapsed / bounce_dur;
                        // Damped elastic spring bounce: starts compressed, snaps back, overshoots to ~1.11, settles at 1.0
                        let envelope = 1.0 - t;
                        let freq = 15.0_f32;
                        click_scale = 1.0 - 0.14 * envelope * (t * freq).cos();
                    } else {
                        bar_state.last_play_click = None;
                    }
                }

                let hover_scale = if play_resp.hovered() && has_track && !is_down { 1.05 } else { 1.0 };
                let total_scale = click_scale * hover_scale;
                let play_btn_radius = 22.0_f32 * total_scale;
                let icon_dim = 21.5_f32 * total_scale;

                let (play_top_color, play_bottom_color, play_icon_tex) = if !has_track {
                    (crate::ui::theme::palette().play_btn_idle_top, crate::ui::theme::palette().play_btn_idle_bottom, icons.play)
                } else if is_playing {
                    // SvelteKit pill-accent-bg playing: linear-gradient(180deg, #f5cb99 0%, #b58e62 100%)
                    (crate::ui::theme::palette().play_btn_playing_top, crate::ui::theme::palette().play_btn_playing_bottom, icons.pause)
                } else {
                    // SvelteKit pill-accent-bg paused: linear-gradient(180deg, #a88258 0%, #6e5232 100%)
                    (crate::ui::theme::palette().play_btn_paused_top, crate::ui::theme::palette().play_btn_paused_bottom, icons.play)
                };

                // Expanding ripple wave on click
                if let Some(click_time) = bar_state.last_play_click {
                    let elapsed = click_time.elapsed().as_secs_f32();
                    if elapsed < 0.36 {
                        let pulse_progress = elapsed / 0.36;
                        let ring_radius = play_btn_radius + pulse_progress * 18.0;
                        let ring_alpha = ((1.0 - pulse_progress) * 140.0) as u8;
                        painter.circle_stroke(
                            play_btn_rect.center(),
                            ring_radius,
                            Stroke::new(1.5_f32, Color32::from_rgba_unmultiplied(crate::ui::theme::palette().primary_glow.r(), crate::ui::theme::palette().primary_glow.g(), crate::ui::theme::palette().primary_glow.b(), ring_alpha)),
                        );
                    }
                }

                // True vertical gradient disk matching SvelteKit linear-gradient
                paint_gradient_circle(
                    &painter,
                    play_btn_rect.center(),
                    play_btn_radius,
                    play_top_color,
                    play_bottom_color,
                );

                paint_icon(
                    &painter,
                    play_icon_tex,
                    Rect::from_center_size(play_btn_rect.center(), vec2(icon_dim, icon_dim)),
                    crate::ui::theme::palette().accent_on_primary,
                );

                // Button 4: Skip Next
                let next_rect = Rect::from_center_size(pos2(center_x + 46.0, center_y), vec2(34.0, 34.0));
                let next_resp = ui.interact(next_rect, ui.scope_id().with("pb_next"), Sense::click());
                if next_resp.clicked() {
                    response.next_clicked = true;
                }
                paint_ctrl_btn(&painter, next_rect, next_resp.hovered());
                let next_tint = if next_resp.hovered() {
                    crate::ui::theme::palette().text_1
                } else {
                    let t = crate::ui::theme::palette().text_1;
                    Color32::from_rgba_unmultiplied(t.r(), t.g(), t.b(), ctrl_alpha)
                };
                paint_icon(&painter, icons.skip_forward, Rect::from_center_size(next_rect.center(), vec2(21.0, 21.0)), next_tint);

                // Button 5: Repeat Mode Cycle (Off -> All -> One)
                let repeat_rect = Rect::from_center_size(pos2(center_x + 86.0, center_y), vec2(34.0, 34.0));
                let repeat_resp = ui.interact(repeat_rect, ui.scope_id().with("pb_repeat"), Sense::click());
                if repeat_resp.clicked() {
                    response.repeat_clicked = true;
                }
                paint_ctrl_btn(&painter, repeat_rect, repeat_resp.hovered());

                let is_repeat_active = self.repeat_mode != RepeatMode::Off;
                let repeat_tint = if is_repeat_active {
                    crate::ui::theme::palette().primary_glow
                } else if repeat_resp.hovered() {
                    crate::ui::theme::palette().text_1
                } else {
                    let t = crate::ui::theme::palette().text_1;
                    Color32::from_rgba_unmultiplied(t.r(), t.g(), t.b(), ctrl_alpha)
                };
                let repeat_tex = if self.repeat_mode == RepeatMode::One { icons.repeat_once } else { icons.repeat };
                paint_icon(&painter, repeat_tex, Rect::from_center_size(repeat_rect.center(), vec2(17.5, 17.5)), repeat_tint);
                if is_repeat_active {
                    painter.circle_filled(pos2(repeat_rect.center().x, repeat_rect.bottom() - 4.0), 2.0, crate::ui::theme::palette().primary_glow);
                }

                // 8. Right Flank: Fullscreen, Lyrics, Queue, Volume Slider
                if expand_anim > 0.05 {
                    let flank_alpha = (expand_anim * 255.0) as u8;
                    let right_end = pill_rect.right() - 24.0;
                    let flank_start = pill_rect.center().x + 130.0;

                    if right_end > flank_start + 100.0 {
                        // Volume Control Group (Right-aligned)
                        let vol_slider_w = 56.0_f32;
                        let vol_icon_w = 20.0_f32;
                        let vol_spacing = 6.0_f32;
                        let vol_total_w = vol_icon_w + vol_spacing + vol_slider_w;

                        let vol_group_left = right_end - vol_total_w;
                        let vol_icon_rect = Rect::from_center_size(pos2(vol_group_left + vol_icon_w / 2.0, center_y), vec2(vol_icon_w, vol_icon_w));

                        let mute_resp = ui.interact(vol_icon_rect, ui.scope_id().with("vol_mute_btn"), Sense::click());
                        if mute_resp.clicked() {
                            response.mute_toggled = true;
                        }

                        let vol_icon_tint = if mute_resp.hovered() {
                            Color32::WHITE
                        } else {
                            Color32::from_rgba_unmultiplied(crate::ui::theme::palette().text_1.r(), crate::ui::theme::palette().text_1.g(), crate::ui::theme::palette().text_1.b(), (flank_alpha as f32 * (ctrl_alpha as f32 / 255.0)) as u8)
                        };
                        let vol_tex = if self.is_muted || self.volume <= 0.001 { icons.speaker_x } else { icons.speaker_high };
                        paint_icon(&painter, vol_tex, Rect::from_center_size(vol_icon_rect.center(), vec2(16.0, 16.0)), vol_icon_tint);

                        // Slider Rail
                        let rail_x = vol_icon_rect.right() + vol_spacing;
                        let rail_rect = Rect::from_min_size(pos2(rail_x, center_y - 1.0), vec2(vol_slider_w, 2.0));
                        let vol_rect = Rect::from_min_size(pos2(rail_x, center_y - 10.0), vec2(vol_slider_w, 20.0));
                        let vol_resp = ui.interact(vol_rect, ui.scope_id().with("vol_slider"), Sense::click_and_drag());

                        bar_state.volume_scrubbing = vol_resp.dragged();

                        let is_vol_hovered = vol_resp.hovered() || vol_resp.dragged();

                        // Track background
                        painter.rect_filled(rail_rect, 1.0, crate::ui::theme::palette().border_subtle);

                        // Track filled
                        let cur_vol = if self.is_muted { 0.0 } else { self.volume };
                        let fill_w = vol_slider_w * cur_vol;
                        let fill_rect = Rect::from_min_size(rail_rect.min, vec2(fill_w, 2.0));
                        let vol_fill_color = if is_playing {
                            Color32::from_rgba_unmultiplied(crate::ui::theme::palette().primary_glow.r(), crate::ui::theme::palette().primary_glow.g(), crate::ui::theme::palette().primary_glow.b(), flank_alpha)
                        } else {
                            Color32::from_rgba_unmultiplied(200, 149, 92, flank_alpha)
                        };
                        painter.rect_filled(fill_rect, 1.0, vol_fill_color);

                        // Slider thumb on hover
                        let vol_thumb_anim = ctx.animate_bool_with_time_and_easing(ui.scope_id().with("vol_thumb_anim"), is_vol_hovered, 0.2, egui::emath::easing::cubic_out);
                        if vol_thumb_anim > 0.05 {
                            let thumb_x = rail_rect.left() + vol_slider_w * cur_vol;
                            let thumb_center = pos2(thumb_x, center_y);
                            painter.circle_filled(
                                thumb_center,
                                4.0 * vol_thumb_anim,
                                Color32::from_rgba_unmultiplied(crate::ui::theme::palette().primary_glow.r(), crate::ui::theme::palette().primary_glow.g(), crate::ui::theme::palette().primary_glow.b(), (vol_thumb_anim * 255.0) as u8),
                            );
                        }

                        // Volume drag interaction
                        if vol_resp.dragged() || vol_resp.clicked() {
                            if let Some(pos) = vol_resp.interact_pointer_pos() {
                                let new_vol = ((pos.x - rail_x) / vol_slider_w).clamp(0.0, 1.0);
                                response.volume_changed = Some(new_vol);
                            }
                        }

                        // Right Flank Utility Buttons: Queue, Lyrics, Fullscreen (cleanly spaced to the left of volume group)
                        let queue_center_x = vol_group_left - 24.0;
                        let lyrics_center_x = queue_center_x - 38.0;
                        let fs_center_x = lyrics_center_x - 38.0;

                        // Queue Button
                        let is_queue_active = self.is_queue_active;
                        let queue_rect = Rect::from_center_size(pos2(queue_center_x, center_y), vec2(34.0, 34.0));
                        let queue_resp = ui.interact(queue_rect, ui.scope_id().with("pb_queue"), Sense::click());
                        if queue_resp.clicked() {
                            response.queue_clicked = true;
                        }
                        paint_ctrl_btn(&painter, queue_rect, queue_resp.hovered());
                        let queue_tint = if is_queue_active {
                            crate::ui::theme::palette().primary_glow
                        } else if queue_resp.hovered() {
                            crate::ui::theme::palette().text_1
                        } else {
                            Color32::from_rgba_unmultiplied(crate::ui::theme::palette().text_1.r(), crate::ui::theme::palette().text_1.g(), crate::ui::theme::palette().text_1.b(), (flank_alpha as f32 * (ctrl_alpha as f32 / 255.0)) as u8)
                        };
                        paint_icon(&painter, icons.list_numbers, Rect::from_center_size(queue_rect.center(), vec2(17.5, 17.5)), queue_tint);
                        if self.queue_len > 0 && !is_queue_active {
                            painter.text(
                                pos2(queue_rect.right() - 4.0, queue_rect.top() + 4.0),
                                Align2::CENTER_CENTER,
                                format!("{}", self.queue_len),
                                FontId::proportional(9.0),
                                crate::ui::theme::palette().primary_dark,
                            );
                        }

                        // Lyrics Button
                        let lyrics_rect = Rect::from_center_size(pos2(lyrics_center_x, center_y), vec2(34.0, 34.0));
                        let lyrics_resp = ui.interact(lyrics_rect, ui.scope_id().with("pb_lyrics"), Sense::click());
                        if lyrics_resp.clicked() {
                            response.lyrics_toggled = true;
                        }
                        paint_ctrl_btn(&painter, lyrics_rect, lyrics_resp.hovered());
                        let lyrics_tint = if self.is_lyrics_active {
                            crate::ui::theme::palette().primary_glow
                        } else if lyrics_resp.hovered() {
                            crate::ui::theme::palette().text_1
                        } else {
                            Color32::from_rgba_unmultiplied(crate::ui::theme::palette().text_1.r(), crate::ui::theme::palette().text_1.g(), crate::ui::theme::palette().text_1.b(), (flank_alpha as f32 * (ctrl_alpha as f32 / 255.0)) as u8)
                        };
                        let (lyrics_tex, is_lyrics_fill) = if self.is_lyrics_active { (icons.microphone_fill, true) } else { (icons.microphone_bold, false) };
                        if is_lyrics_fill {
                            paint_icon_fill(&painter, lyrics_tex, Rect::from_center_size(lyrics_rect.center(), vec2(17.5, 17.5)), lyrics_tint);
                        } else {
                            paint_icon(&painter, lyrics_tex, Rect::from_center_size(lyrics_rect.center(), vec2(17.5, 17.5)), lyrics_tint);
                        }

                        // Fullscreen Button
                        let fs_rect = Rect::from_center_size(pos2(fs_center_x, center_y), vec2(34.0, 34.0));
                        let fs_resp = ui.interact(fs_rect, ui.scope_id().with("pb_fullscreen"), Sense::click());
                        if fs_resp.clicked() {
                            response.fullscreen_toggled = true;
                        }
                        paint_ctrl_btn(&painter, fs_rect, fs_resp.hovered());
                        let fs_tint = if fs_resp.hovered() {
                            Color32::WHITE
                        } else {
                            Color32::from_rgba_unmultiplied(crate::ui::theme::palette().text_1.r(), crate::ui::theme::palette().text_1.g(), crate::ui::theme::palette().text_1.b(), (flank_alpha as f32 * (ctrl_alpha as f32 / 255.0)) as u8)
                        };
                        paint_icon(&painter, icons.corners_out, Rect::from_center_size(fs_rect.center(), vec2(17.5, 17.5)), fs_tint);
                    }
                }
            });

        response
    }
}

// ── FullscreenOverlay Component ──────────────────────────────────────────────

pub struct FullscreenOverlay<'a> {
    pub icons: &'a PlayerBarIcons,
    pub track: Option<&'a QueueTrack>,
    pub cover_texture: Option<&'a TextureHandle>,
    pub is_playing: bool,
    pub current_secs: f64,
    pub duration_secs: f64,
}

#[derive(Debug, Clone, Default)]
pub struct FullscreenOverlayResponse {
    pub close_clicked: bool,
    pub play_pause_clicked: bool,
    pub prev_clicked: bool,
    pub next_clicked: bool,
}

impl<'a> FullscreenOverlay<'a> {
    pub fn new(icons: &'a PlayerBarIcons) -> Self {
        Self {
            icons,
            track: None,
            cover_texture: None,
            is_playing: false,
            current_secs: 0.0,
            duration_secs: 0.0,
        }
    }

    pub fn track(mut self, track: Option<&'a QueueTrack>) -> Self {
        self.track = track;
        self
    }

    pub fn cover_texture(mut self, texture: Option<&'a TextureHandle>) -> Self {
        self.cover_texture = texture;
        self
    }

    pub fn playing(mut self, is_playing: bool) -> Self {
        self.is_playing = is_playing;
        self
    }

    pub fn progress(mut self, current_secs: f64, duration_secs: f64) -> Self {
        self.current_secs = current_secs;
        self.duration_secs = duration_secs;
        self
    }

    pub fn show(self, ctx: &egui::Context) -> FullscreenOverlayResponse {
        let mut response = FullscreenOverlayResponse::default();
        let screen = ctx.viewport_rect();
        let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, Id::unique("fullscreen_player_overlay")));

        // Dimmed background
        painter.rect_filled(screen, CornerRadius::ZERO, Color32::from_rgba_unmultiplied(9, 10, 13, 250));

        egui::Area::new(Id::unique("fullscreen_playback_overlay_area"))
            .order(egui::Order::Tooltip)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                ui.set_min_size(screen.size());
                ui.set_max_size(screen.size());

                // Exit Button in Top-Right
                let exit_rect = Rect::from_center_size(pos2(screen.right() - 48.0, screen.top() + 48.0), vec2(40.0, 40.0));
                let exit_resp = ui.interact(exit_rect, ui.scope_id().with("exit_fs_btn"), Sense::click());
                if exit_resp.clicked() || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                    response.close_clicked = true;
                }
                paint_ctrl_btn(&painter, exit_rect, exit_resp.hovered());
                paint_icon(&painter, self.icons.corners_in, Rect::from_center_size(exit_rect.center(), vec2(20.0, 20.0)), Color32::WHITE);

                // Center Artwork (240x240)
                let center_x = screen.center().x;
                let art_rect = Rect::from_center_size(pos2(center_x, screen.center().y - 80.0), vec2(240.0, 240.0));
                painter.rect_filled(art_rect, 20.0, crate::ui::theme::palette().surface_elevated);
                painter.rect_stroke(art_rect, 20.0, Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 30)), egui::StrokeKind::Inside);

                if let Some(tex) = self.cover_texture {
                    painter.image(
                        tex.id(),
                        art_rect.shrink(1.0),
                        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                        Color32::WHITE,
                    );
                }

                // Title & Artist
                let title = self.track.map(|t| t.title.as_str()).unwrap_or("Lyria Idle");
                let artist = self.track.and_then(|t| t.artist.as_deref()).unwrap_or("Unknown Artist");

                painter.text(
                    pos2(center_x, art_rect.bottom() + 32.0),
                    Align2::CENTER_CENTER,
                    title,
                    FontId::proportional(26.0),
                    crate::ui::theme::palette().text_1,
                );
                painter.text(
                    pos2(center_x, art_rect.bottom() + 60.0),
                    Align2::CENTER_CENTER,
                    artist,
                    FontId::proportional(15.0),
                    crate::ui::theme::palette().text_2,
                );

                // Overlay Transport Row
                let controls_y = art_rect.bottom() + 110.0;

                // Previous
                let prev_rect = Rect::from_center_size(pos2(center_x - 60.0, controls_y), vec2(40.0, 40.0));
                let prev_resp = ui.interact(prev_rect, ui.scope_id().with("fs_prev"), Sense::click());
                if prev_resp.clicked() {
                    response.prev_clicked = true;
                }
                paint_ctrl_btn(&painter, prev_rect, prev_resp.hovered());
                paint_icon(&painter, self.icons.skip_back, Rect::from_center_size(prev_rect.center(), vec2(24.0, 24.0)), Color32::WHITE);

                // Play/Pause
                let play_rect = Rect::from_center_size(pos2(center_x, controls_y), vec2(56.0, 56.0));
                let play_resp = ui.interact(play_rect, ui.scope_id().with("fs_play"), Sense::click());
                if play_resp.clicked() {
                    response.play_pause_clicked = true;
                }
                let (fs_play_top, fs_play_bottom) = if self.is_playing {
                    painter.circle_filled(play_rect.center(), 38.0, Color32::from_rgba_unmultiplied(crate::ui::theme::palette().primary_glow.r(), crate::ui::theme::palette().primary_glow.g(), crate::ui::theme::palette().primary_glow.b(), 30));
                    painter.circle_filled(play_rect.center(), 32.0, Color32::from_rgba_unmultiplied(crate::ui::theme::palette().primary_glow.r(), crate::ui::theme::palette().primary_glow.g(), crate::ui::theme::palette().primary_glow.b(), 70));
                    (crate::ui::theme::palette().primary_glow, crate::ui::theme::palette().primary_dark)
                } else {
                    (Color32::from_rgb(168, 130, 88), Color32::from_rgb(110, 82, 50))
                };
                paint_gradient_circle(&painter, play_rect.center(), 28.0, fs_play_top, fs_play_bottom);
                let play_tex = if self.is_playing { self.icons.pause } else { self.icons.play };
                paint_icon(&painter, play_tex, Rect::from_center_size(play_rect.center(), vec2(26.0, 26.0)), crate::ui::theme::palette().accent_on_primary);

                // Next
                let next_rect = Rect::from_center_size(pos2(center_x + 60.0, controls_y), vec2(40.0, 40.0));
                let next_resp = ui.interact(next_rect, ui.scope_id().with("fs_next"), Sense::click());
                if next_resp.clicked() {
                    response.next_clicked = true;
                }
                paint_ctrl_btn(&painter, next_rect, next_resp.hovered());
                paint_icon(&painter, self.icons.skip_forward, Rect::from_center_size(next_rect.center(), vec2(24.0, 24.0)), Color32::WHITE);

                // Timestamp
                let time_str = format_playback_time(self.current_secs, self.duration_secs);
                painter.text(
                    pos2(center_x, controls_y + 48.0),
                    Align2::CENTER_CENTER,
                    time_str,
                    FontId::proportional(12.0),
                    crate::ui::theme::palette().text_2,
                );
            });

        response
    }
}

// ── Floating Player Bar Coordinator ──

#[derive(Debug, Clone, Copy, Default)]
pub struct PlayerBarDrawerActions {
    pub queue_clicked: bool,
    pub lyrics_toggled: bool,
}

#[allow(clippy::too_many_arguments)]
pub fn render_floating_player_bar(
    ctx: &egui::Context,
    state: &AppState,
    icons: &PlayerBarIcons,
    artwork_cache: &mut ArtworkCache,
    remote_image_cache: &mut crate::ui::RemoteImageCache,
    bar_state: &mut PlayerBarState,
    seekbar_state: &mut SeekbarState,
    volume: &mut f32,
    is_muted: &mut bool,
    _active_tab: &mut ActiveTab,
    sidebar_width: f32,
    right_drawer_width: f32,
    is_queue_active: bool,
    is_lyrics_active: bool,
) -> PlayerBarDrawerActions {
    bar_state.poll_likes();

    let is_playing = state.shared_audio.is_playing.load(std::sync::atomic::Ordering::Relaxed);
    let pos_ms = state.shared_audio.position_ms.load(std::sync::atomic::Ordering::Relaxed);
    let dur_ms = state.shared_audio.duration_ms.load(std::sync::atomic::Ordering::Relaxed);
    let current_secs = pos_ms as f64 / 1000.0;
    let duration_secs = dur_ms as f64 / 1000.0;

    let (current_track, repeat_mode, shuffle_enabled, queue_len) = {
        if let Ok(q) = state.queue.lock() {
            let track = q.current_track().cloned();
            let track_id = track.as_ref().map(|t| t.instance_id.as_str());
            if track_id != bar_state.cached_track_id.as_deref() {
                bar_state.cached_track_id = track_id.map(|s| s.to_string());
                bar_state.cached_canonical_key = track.as_ref().map(|t| {
                    make_canonical_key(&t.title, t.artist.as_deref().unwrap_or("unknown"))
                });
            }
            (track, q.repeat_mode, q.mode == QueueMode::Shuffle, q.length())
        } else {
            (None, RepeatMode::Off, false, 0)
        }
    };

    let track_ref = current_track.as_ref();
    artwork_cache.update(ctx, track_ref);
    let remote_cover_url = track_ref.and_then(|t| match &t.source {
        TrackSourceInfo::Remote { cover_art_url, .. } => {
            cover_art_url.as_deref().filter(|u| !u.trim().is_empty())
        }
        TrackSourceInfo::Local { .. } => None,
    });
    let cover_texture = if let Some(url) = remote_cover_url {
        remote_image_cache
            .get_or_request(ctx, url)
            .or(artwork_cache.texture.as_ref())
    } else {
        artwork_cache.texture.as_ref()
    };

    let is_liked = bar_state
        .cached_canonical_key
        .as_deref()
        .is_some_and(|k| bar_state.liked_keys.contains(k));
    let is_downloaded = track_ref.is_some_and(|t| matches!(t.source, TrackSourceInfo::Local { .. }));

    // Full-Window Playback Overlay (if open)
    if bar_state.fullscreen_open {
        let fs_resp = FullscreenOverlay::new(icons)
            .track(track_ref)
            .cover_texture(cover_texture)
            .playing(is_playing)
            .progress(current_secs, duration_secs)
            .show(ctx);

        if fs_resp.close_clicked {
            bar_state.fullscreen_open = false;
        }
        if fs_resp.play_pause_clicked {
            if let Ok(tx) = state.audio_tx.lock() {
                if is_playing {
                    let _ = tx.send(AudioCommand::Pause);
                } else {
                    let _ = tx.send(AudioCommand::Play);
                }
            }
        }
        if fs_resp.prev_clicked {
            skip_prev(state);
        }
        if fs_resp.next_clicked {
            skip_next(state);
        }
    }

    // Floating Capsule Component
    let bar_resp = PlayerBar::new(icons)
        .track(track_ref)
        .cover_texture(cover_texture)
        .playing(is_playing)
        .progress(current_secs, duration_secs)
        .volume(*volume, *is_muted)
        .repeat_mode(repeat_mode)
        .shuffle(shuffle_enabled)
        .queue_len(queue_len)
        .liked(is_liked)
        .downloaded(is_downloaded)
        .queue_active(is_queue_active)
        .lyrics_active(is_lyrics_active)
        .fullscreen_active(bar_state.fullscreen_open)
        .sidebar_width(sidebar_width)
        .right_drawer_width(right_drawer_width)
        .show(ctx, bar_state, seekbar_state);

    if bar_resp.play_pause_clicked {
        if let Ok(tx) = state.audio_tx.lock() {
            if is_playing {
                let _ = tx.send(AudioCommand::Pause);
            } else {
                let _ = tx.send(AudioCommand::Play);
            }
        }
    }

    if let Some(target) = bar_resp.seek_to_sec {
        if let Ok(tx) = state.audio_tx.lock() {
            let _ = tx.send(AudioCommand::Seek(target));
        }
    }

    if bar_resp.prev_clicked {
        skip_prev(state);
    }

    if bar_resp.next_clicked {
        skip_next(state);
    }

    if bar_resp.repeat_clicked {
        if let Ok(mut q) = state.queue.lock() {
            q.repeat_mode = match repeat_mode {
                RepeatMode::Off => RepeatMode::All,
                RepeatMode::All => RepeatMode::One,
                RepeatMode::One => RepeatMode::Off,
            };
        }
    }

    if bar_resp.shuffle_clicked {
        if let Ok(mut q) = state.queue.lock() {
            let _ = q.set_shuffle(!shuffle_enabled);
        }
    }

    if bar_resp.like_clicked {
        if let Some(canonical_key) = bar_state.cached_canonical_key.clone() {
            if is_liked {
                bar_state.liked_keys.remove(&canonical_key);
            } else {
                bar_state.liked_keys.insert(canonical_key.clone());
            }
            if let Some(t) = &current_track {
                let (tx, _rx) = tokio::sync::oneshot::channel();
                let _ = state.db_tx.send(DbRequest::ToggleCanonicalLike {
                    canonical_key,
                    title: Some(t.title.clone()),
                    artist: t.artist.clone(),
                    album: None,
                    cover_art_url: match &t.source {
                        TrackSourceInfo::Remote { cover_art_url, .. } => cover_art_url.clone(),
                        _ => None,
                    },
                    provider_id: match &t.source {
                        TrackSourceInfo::Remote { provider_id, .. } => Some(provider_id.clone()),
                        _ => None,
                    },
                    source_id: match &t.source {
                        TrackSourceInfo::Remote { remote_track_id, .. } => Some(remote_track_id.clone()),
                        _ => None,
                    },
                    local_track_id: match &t.source {
                        TrackSourceInfo::Local { track_id, .. } => Some(*track_id),
                        _ => None,
                    },
                    duration_ms: None,
                    resp: tx,
                });
            }
        }
    }

    if bar_resp.download_clicked {
        if let Some(t) = &current_track {
            let dm = state.download_manager.clone();
            let title = t.title.clone();
            let artist = t.artist.clone().unwrap_or_default();
            let native_id = match &t.source {
                TrackSourceInfo::Remote { remote_track_id, .. } => Some(remote_track_id.clone()),
                _ => None,
            };
            let preferred_provider = match &t.source {
                TrackSourceInfo::Remote { provider_id, .. } => Some(provider_id.clone()),
                _ => None,
            };
            tokio::spawn(async move {
                let _ = dm
                    .enqueue_track_download(title, artist, None, None, None, native_id, preferred_provider)
                    .await;
            });
        }
    }

    if let Some(new_vol) = bar_resp.volume_changed {
        *volume = new_vol;
        if *is_muted {
            *is_muted = false;
            if let Ok(tx) = state.audio_tx.lock() {
                let _ = tx.send(AudioCommand::SetMute(false));
            }
        }
        if let Ok(tx) = state.audio_tx.lock() {
            let _ = tx.send(AudioCommand::SetVolume(new_vol));
        }
    }

    if bar_resp.mute_toggled {
        *is_muted = !*is_muted;
        if let Ok(tx) = state.audio_tx.lock() {
            let _ = tx.send(AudioCommand::SetMute(*is_muted));
        }
    }

    if bar_resp.fullscreen_toggled {
        bar_state.fullscreen_open = true;
    }

    PlayerBarDrawerActions {
        queue_clicked: bar_resp.queue_clicked,
        lyrics_toggled: bar_resp.lyrics_toggled,
    }
}

// ── Helpers ──

// ── Precomputed Trigonometric Lookup Table for 64 Circle Segments ──

#[allow(clippy::excessive_precision, clippy::approx_constant)]
pub const UNIT_CIRCLE_64: [(f32, f32); 65] = [
    (1.00000000_f32, 0.00000000_f32),
    (0.99518473_f32, 0.09801714_f32),
    (0.98078528_f32, 0.19509032_f32),
    (0.95694034_f32, 0.29028468_f32),
    (0.92387953_f32, 0.38268343_f32),
    (0.88192126_f32, 0.47139674_f32),
    (0.83146961_f32, 0.55557023_f32),
    (0.77301045_f32, 0.63439328_f32),
    (0.70710678_f32, 0.70710678_f32),
    (0.63439328_f32, 0.77301045_f32),
    (0.55557023_f32, 0.83146961_f32),
    (0.47139674_f32, 0.88192126_f32),
    (0.38268343_f32, 0.92387953_f32),
    (0.29028468_f32, 0.95694034_f32),
    (0.19509032_f32, 0.98078528_f32),
    (0.09801714_f32, 0.99518473_f32),
    (0.00000000_f32, 1.00000000_f32),
    (-0.09801714_f32, 0.99518473_f32),
    (-0.19509032_f32, 0.98078528_f32),
    (-0.29028468_f32, 0.95694034_f32),
    (-0.38268343_f32, 0.92387953_f32),
    (-0.47139674_f32, 0.88192126_f32),
    (-0.55557023_f32, 0.83146961_f32),
    (-0.63439328_f32, 0.77301045_f32),
    (-0.70710678_f32, 0.70710678_f32),
    (-0.77301045_f32, 0.63439328_f32),
    (-0.83146961_f32, 0.55557023_f32),
    (-0.88192126_f32, 0.47139674_f32),
    (-0.92387953_f32, 0.38268343_f32),
    (-0.95694034_f32, 0.29028468_f32),
    (-0.98078528_f32, 0.19509032_f32),
    (-0.99518473_f32, 0.09801714_f32),
    (-1.00000000_f32, 0.00000000_f32),
    (-0.99518473_f32, -0.09801714_f32),
    (-0.98078528_f32, -0.19509032_f32),
    (-0.95694034_f32, -0.29028468_f32),
    (-0.92387953_f32, -0.38268343_f32),
    (-0.88192126_f32, -0.47139674_f32),
    (-0.83146961_f32, -0.55557023_f32),
    (-0.77301045_f32, -0.63439328_f32),
    (-0.70710678_f32, -0.70710678_f32),
    (-0.63439328_f32, -0.77301045_f32),
    (-0.55557023_f32, -0.83146961_f32),
    (-0.47139674_f32, -0.88192126_f32),
    (-0.38268343_f32, -0.92387953_f32),
    (-0.29028468_f32, -0.95694034_f32),
    (-0.19509032_f32, -0.98078528_f32),
    (-0.09801714_f32, -0.99518473_f32),
    (-0.00000000_f32, -1.00000000_f32),
    (0.09801714_f32, -0.99518473_f32),
    (0.19509032_f32, -0.98078528_f32),
    (0.29028468_f32, -0.95694034_f32),
    (0.38268343_f32, -0.92387953_f32),
    (0.47139674_f32, -0.88192126_f32),
    (0.55557023_f32, -0.83146961_f32),
    (0.63439328_f32, -0.77301045_f32),
    (0.70710678_f32, -0.70710678_f32),
    (0.77301045_f32, -0.63439328_f32),
    (0.83146961_f32, -0.55557023_f32),
    (0.88192126_f32, -0.47139674_f32),
    (0.92387953_f32, -0.38268343_f32),
    (0.95694034_f32, -0.29028468_f32),
    (0.98078528_f32, -0.19509032_f32),
    (0.99518473_f32, -0.09801714_f32),
    (1.00000000_f32, -0.00000000_f32),
];

fn paint_ctrl_btn(painter: &egui::Painter, rect: Rect, hovered: bool) {
    if hovered {
        let p = crate::ui::theme::palette();
        painter.circle_filled(rect.center(), rect.width() / 2.0, p.surface_hover);
        painter.circle_stroke(rect.center(), rect.width() / 2.0, Stroke::new(1.0_f32, p.border_subtle));
    }
}

pub fn paint_gradient_circle(
    painter: &egui::Painter,
    center: Pos2,
    radius: f32,
    top_color: Color32,
    bottom_color: Color32,
) {
    let mut mesh = egui::Mesh::default();
    mesh.vertices.reserve(131);
    mesh.indices.reserve(576);

    let center_color = Color32::from_rgb(
        ((top_color.r() as u16 + bottom_color.r() as u16) / 2) as u8,
        ((top_color.g() as u16 + bottom_color.g() as u16) / 2) as u8,
        ((top_color.b() as u16 + bottom_color.b() as u16) / 2) as u8,
    );
    // Center vertex (index 0)
    mesh.vertices.push(egui::epaint::Vertex {
        pos: center,
        uv: egui::epaint::WHITE_UV,
        color: center_color,
    });

    let inner_radius = (radius - 0.5_f32).max(0.1_f32);
    let outer_radius = radius + 0.5_f32;

    // 1. Inner solid ring vertices (indices 1..=65)
    for &(cos, sin) in UNIT_CIRCLE_64.iter() {
        let p = pos2(center.x + inner_radius * cos, center.y + inner_radius * sin);
        let t = ((p.y - (center.y - radius)) / (2.0_f32 * radius)).clamp(0.0_f32, 1.0_f32);
        let r = (top_color.r() as f32 * (1.0_f32 - t) + bottom_color.r() as f32 * t).round() as u8;
        let g = (top_color.g() as f32 * (1.0_f32 - t) + bottom_color.g() as f32 * t).round() as u8;
        let b = (top_color.b() as f32 * (1.0_f32 - t) + bottom_color.b() as f32 * t).round() as u8;

        mesh.vertices.push(egui::epaint::Vertex {
            pos: p,
            uv: egui::epaint::WHITE_UV,
            color: Color32::from_rgb(r, g, b),
        });
    }

    // 2. Outer anti-aliasing feathering ring vertices with alpha = 0 (indices 66..=130)
    for &(cos, sin) in UNIT_CIRCLE_64.iter() {
        let p = pos2(center.x + outer_radius * cos, center.y + outer_radius * sin);
        let t = ((p.y - (center.y - radius)) / (2.0_f32 * radius)).clamp(0.0_f32, 1.0_f32);
        let r = (top_color.r() as f32 * (1.0_f32 - t) + bottom_color.r() as f32 * t).round() as u8;
        let g = (top_color.g() as f32 * (1.0_f32 - t) + bottom_color.g() as f32 * t).round() as u8;
        let b = (top_color.b() as f32 * (1.0_f32 - t) + bottom_color.b() as f32 * t).round() as u8;

        mesh.vertices.push(egui::epaint::Vertex {
            pos: p,
            uv: egui::epaint::WHITE_UV,
            color: Color32::from_rgba_unmultiplied(r, g, b, 0),
        });
    }

    // 3. Connect inner fan triangles (0, 1+i, 2+i)
    for i in 0..64 {
        mesh.add_triangle(0, (1 + i) as u32, (2 + i) as u32);
    }

    // 4. Connect outer feathering ring quads
    for i in 0..64 {
        let inner_a = (1 + i) as u32;
        let inner_b = (2 + i) as u32;
        let outer_a = (66 + i) as u32;
        let outer_b = (67 + i) as u32;

        mesh.add_triangle(inner_a, inner_b, outer_b);
        mesh.add_triangle(inner_a, outer_b, outer_a);
    }

    painter.add(egui::Shape::mesh(mesh));
}

pub fn paint_icon(
    painter: &egui::Painter,
    glyph: &str,
    rect: Rect,
    tint: Color32,
) {
    let size = rect.width().min(rect.height());
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        glyph,
        FontId::proportional(size),
        tint,
    );
}

pub fn paint_icon_fill(
    painter: &egui::Painter,
    glyph: &str,
    rect: Rect,
    tint: Color32,
) {
    let size = rect.width().min(rect.height());
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        glyph,
        FontId::new(size, egui::FontFamily::Name("phosphor-fill".into())),
        tint,
    );
}

fn truncate_text(text: &str, max_width: f32, font_size: f32) -> String {
    let approx_char_w = font_size * 0.55;
    let max_chars = (max_width / approx_char_w).max(4.0) as usize;
    if text.chars().count() > max_chars {
        let truncated: String = text.chars().take(max_chars.saturating_sub(3)).collect();
        format!("{truncated}...")
    } else {
        text.to_string()
    }
}

// ── Queue & Navigation Callbacks ──

pub fn play_queue_track(state: &AppState, track: &QueueTrack) {
    lyria_core::playback::play_queue_track(state, track);
}

pub fn skip_next(state: &AppState) {
    lyria_core::playback::skip_next_in_queue(state);
}

pub fn skip_prev(state: &AppState) {
    lyria_core::playback::skip_prev_in_queue(state);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_player_bar_response_defaults() {
        let resp = PlayerBarResponse::default();
        assert!(!resp.play_pause_clicked);
        assert_eq!(resp.seek_to_sec, None);
        assert!(!resp.prev_clicked);
        assert!(!resp.next_clicked);
        assert!(!resp.repeat_clicked);
        assert!(!resp.shuffle_clicked);
        assert!(!resp.like_clicked);
        assert!(!resp.download_clicked);
        assert_eq!(resp.volume_changed, None);
        assert!(!resp.mute_toggled);
        assert!(!resp.queue_clicked);
        assert!(!resp.lyrics_toggled);
        assert!(!resp.fullscreen_toggled);
    }

    #[test]
    fn test_fullscreen_overlay_response_defaults() {
        let resp = FullscreenOverlayResponse::default();
        assert!(!resp.close_clicked);
        assert!(!resp.play_pause_clicked);
        assert!(!resp.prev_clicked);
        assert!(!resp.next_clicked);
    }

    #[test]
    fn test_play_button_bounce_curve() {
        let bounce_dur = 0.36_f32;
        let compute_scale = |elapsed: f32| -> f32 {
            let t = elapsed / bounce_dur;
            let envelope = 1.0 - t;
            let freq = 15.0_f32;
            1.0 - 0.14 * envelope * (t * freq).cos()
        };

        // At t = 0 (release), compressed at 0.86
        let scale_0 = compute_scale(0.0);
        assert!((scale_0 - 0.86).abs() < 1e-4);

        // Peak overshoot occurs around ~75ms (half-period)
        let scale_mid = compute_scale(0.075);
        assert!(scale_mid > 1.05);

        // At end, settles close to 1.0
        let scale_end = compute_scale(bounce_dur);
        assert!((scale_end - 1.0).abs() < 1e-4);
    }

    #[test]
    fn test_truncate_text_helpers() {
        let text = "Never Gonna Give You Up";
        let res = truncate_text(text, 1000.0, 13.0);
        assert_eq!(res, text);

        let truncated = truncate_text(text, 40.0, 13.0);
        assert!(truncated.ends_with("..."));
    }

    #[test]
    fn test_format_playback_time() {
        assert_eq!(format_playback_time(0.0, 0.0), "00:00 / 00:00");
        assert_eq!(format_playback_time(65.0, 215.0), "01:05 / 03:35");
        assert_eq!(format_playback_time(3605.0, 7200.0), "60:05 / 120:00");
    }

    #[test]
    fn test_unit_circle_continuity() {
        assert_eq!(UNIT_CIRCLE_64.len(), 65);
        let first = UNIT_CIRCLE_64[0];
        let last = UNIT_CIRCLE_64[64];
        assert!((first.0 - last.0).abs() < 1e-5);
        assert!((first.1 - last.1).abs() < 1e-5);
    }

    #[test]
    fn test_player_bar_glassy_builder() {
        // PlayerBar defaults to is_glassy: None (samples ambient context at show time)
        let ctx = egui::Context::default();
        let icons = PlayerBarIcons::new(&ctx);
        let bar = PlayerBar::new(&icons);
        assert_eq!(bar.is_glassy, None);

        let bar_glassy = bar.glassy(true);
        assert_eq!(bar_glassy.is_glassy, Some(true));

        crate::ui::glass::set_ambient_glass_enabled(&ctx, true);
        let bar_auto = PlayerBar::new(&icons).glassy_auto(&ctx);
        assert_eq!(bar_auto.is_glassy, Some(true));

        crate::ui::glass::set_ambient_glass_enabled(&ctx, false);
        let bar_auto_off = PlayerBar::new(&icons).glassy_auto(&ctx);
        assert_eq!(bar_auto_off.is_glassy, Some(false));
    }
}
