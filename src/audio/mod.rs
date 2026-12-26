pub mod opus_decoder;
use rodio::{OutputStream, OutputStreamHandle, Sink, Source};
use std::sync::mpsc::Receiver;
use std::thread;
use std::time::Duration;

pub mod media_controls;
pub mod symphonia_source;
pub mod hls;

use symphonia_source::{SymphoniaSource, TrackedSource};
use media_controls::OSMediaControls;
use crate::db::DbRequest;
use rubato::SincInterpolationType;

#[derive(Debug, Default)]
pub struct SharedAudioState {
    pub position_ms: std::sync::atomic::AtomicU64,
    pub duration_ms: std::sync::atomic::AtomicU64,
    pub is_playing: std::sync::atomic::AtomicBool,
}

impl SharedAudioState {
    pub fn new() -> Self {
        Self::default()
    }
}

#[derive(Debug, Clone)]
pub enum AudioEvent {
    TrackEnded,
    TrackAdvanced,
    DeviceDisconnected,
    Error(String),
}

pub struct AudioEngineConfig {
    pub output_rate: u32,
    pub interpolation: SincInterpolationType,
    pub sinc_len: usize,
}

impl Clone for AudioEngineConfig {
    fn clone(&self) -> Self {
        Self {
            output_rate: self.output_rate,
            interpolation: match self.interpolation {
                SincInterpolationType::Linear => SincInterpolationType::Linear,
                SincInterpolationType::Quadratic => SincInterpolationType::Quadratic,
                SincInterpolationType::Cubic => SincInterpolationType::Cubic,
                SincInterpolationType::Nearest => SincInterpolationType::Nearest,
            },
            sinc_len: self.sinc_len,
        }
    }
}

#[derive(serde::Serialize, Clone)]
pub struct PlayerSync {
    pub state: String,
    pub position: f64,
    pub duration: f64,
    pub track: String,
}

#[derive(Clone)]
pub enum TrackSource {
    Local(std::path::PathBuf),
    Remote(url::Url, Option<std::collections::HashMap<String, String>>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaUiAction {
    Repaint,
    Focus,
    Close,
}

pub type MediaUiCallback = std::sync::Arc<dyn Fn(MediaUiAction) + Send + Sync>;

pub enum AudioCommand {
    Load {
        source: TrackSource,
        title: String,
        artist: Option<String>,
        album: Option<String>,
        duration_hint: Option<u64>,
    },
    QueueNext {
        source: TrackSource,
        title: String,
        artist: Option<String>,
        album: Option<String>,
        duration_hint: Option<u64>,
    },
    Play,
    Pause,
    Stop,
    Seek(f64),
    SetVolume(f32),
    SetMute(bool),
    SyncState,
    AttachMediaControls {
        hwnd: Option<isize>,
        state: crate::AppState,
        ui_callback: Option<MediaUiCallback>,
    },
    Quit,
}

/// Dispatches an OS media control event (`souvlaki::MediaControlEvent`) into audio, queue, and UI handlers.
pub(crate) fn handle_media_control_event(
    event: souvlaki::MediaControlEvent,
    shared_audio: &SharedAudioState,
    app_state: Option<&crate::AppState>,
    queue: &std::sync::Mutex<crate::queue::QueueState>,
    audio_tx: &std::sync::Mutex<std::sync::mpsc::Sender<AudioCommand>>,
    ui_callback: Option<&MediaUiCallback>,
) {
    use souvlaki::{MediaControlEvent, SeekDirection};
    use std::sync::atomic::Ordering;

    const PREV_RESTART_THRESHOLD_MS: u64 = 3_000;

    let mut notify_repaint = false;

    match event {
        MediaControlEvent::Play => {
            if let Ok(tx) = audio_tx.lock() {
                let _ = tx.send(AudioCommand::Play);
                notify_repaint = true;
            }
        }
        MediaControlEvent::Pause => {
            if let Ok(tx) = audio_tx.lock() {
                let _ = tx.send(AudioCommand::Pause);
                notify_repaint = true;
            }
        }
        MediaControlEvent::Toggle => {
            let cmd = if shared_audio.is_playing.load(Ordering::Relaxed) {
                AudioCommand::Pause
            } else {
                AudioCommand::Play
            };
            if let Ok(tx) = audio_tx.lock() {
                let _ = tx.send(cmd);
                notify_repaint = true;
            }
        }
        MediaControlEvent::Stop => {
            if let Some(state) = app_state {
                crate::queue::playback::stop_playback(state);
                notify_repaint = true;
            } else if let Ok(tx) = audio_tx.lock() {
                let _ = tx.send(AudioCommand::Stop);
                notify_repaint = true;
            }
        }
        MediaControlEvent::Next => {
            let skipped = if let Some(state) = app_state {
                crate::queue::playback::skip_next_in_queue(state)
            } else {
                crate::queue::skip_next_in_queue(queue, audio_tx)
            };
            if skipped {
                notify_repaint = true;
            }
        }
        MediaControlEvent::Previous => {
            let pos_ms = shared_audio.position_ms.load(Ordering::Relaxed);
            let dur_ms = shared_audio.duration_ms.load(Ordering::Relaxed);
            if pos_ms > PREV_RESTART_THRESHOLD_MS && dur_ms > 0 {
                if let Ok(tx) = audio_tx.lock() {
                    let _ = tx.send(AudioCommand::Seek(0.0));
                    notify_repaint = true;
                }
            } else {
                let skipped = if let Some(state) = app_state {
                    crate::queue::playback::skip_prev_in_queue(state)
                } else {
                    crate::queue::skip_prev_in_queue(queue, audio_tx)
                };
                if skipped {
                    notify_repaint = true;
                } else if dur_ms > 0 {
                    if let Ok(tx) = audio_tx.lock() {
                        let _ = tx.send(AudioCommand::Seek(0.0));
                        notify_repaint = true;
                    }
                }
            }
        }
        MediaControlEvent::SeekBy(direction, delta) => {
            let cur_sec = shared_audio.position_ms.load(Ordering::Relaxed) as f64 / 1000.0;
            let dur_sec = shared_audio.duration_ms.load(Ordering::Relaxed) as f64 / 1000.0;
            let raw_target = match direction {
                SeekDirection::Forward => cur_sec + delta.as_secs_f64(),
                SeekDirection::Backward => cur_sec - delta.as_secs_f64(),
            };
            let target = if dur_sec > 0.0 {
                raw_target.clamp(0.0, dur_sec)
            } else {
                raw_target.max(0.0)
            };
            if let Ok(tx) = audio_tx.lock() {
                let _ = tx.send(AudioCommand::Seek(target));
                notify_repaint = true;
            }
        }
        MediaControlEvent::SetPosition(pos) => {
            let dur_sec = shared_audio.duration_ms.load(Ordering::Relaxed) as f64 / 1000.0;
            let raw_target = pos.0.as_secs_f64();
            let target = if dur_sec > 0.0 {
                raw_target.clamp(0.0, dur_sec)
            } else {
                raw_target.max(0.0)
            };
            if let Ok(tx) = audio_tx.lock() {
                let _ = tx.send(AudioCommand::Seek(target));
                notify_repaint = true;
            }
        }
        MediaControlEvent::Raise => {
            if let Some(cb) = ui_callback {
                cb(MediaUiAction::Focus);
            }
        }
        MediaControlEvent::Quit => {
            if let Some(cb) = ui_callback {
                cb(MediaUiAction::Close);
            } else if let Ok(tx) = audio_tx.lock() {
                let _ = tx.send(AudioCommand::Quit);
            }
        }
        _ => {}
    }

    if notify_repaint {
        if let Some(cb) = ui_callback {
            cb(MediaUiAction::Repaint);
        }
    }
}

fn recreate_sink(
    audio_output: &mut Option<(OutputStream, OutputStreamHandle)>,
    events_tx: Option<&crossbeam_channel::Sender<AudioEvent>>,
) -> Option<Sink> {
    if let Some((_, handle)) = audio_output.as_ref() {
        if let Ok(new_sink) = Sink::try_new(handle) {
            return Some(new_sink);
        }
    }

    match OutputStream::try_default() {
        Ok((new_stream, new_handle)) => {
            match Sink::try_new(&new_handle) {
                Ok(new_sink) => {
                    *audio_output = Some((new_stream, new_handle));
                    Some(new_sink)
                }
                Err(e) => {
                    tracing::error!("Failed to create audio sink on new output device: {}", e);
                    *audio_output = None;
                    if let Some(tx) = events_tx {
                        let _ = tx.send(AudioEvent::DeviceDisconnected);
                    }
                    None
                }
            }
        }
        Err(e) => {
            tracing::error!("Failed to acquire default audio output device: {}", e);
            *audio_output = None;
            if let Some(tx) = events_tx {
                let _ = tx.send(AudioEvent::DeviceDisconnected);
            }
            None
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn start_audio_thread(
    rx: Receiver<AudioCommand>,
    shared_audio: std::sync::Arc<SharedAudioState>,
    events_tx: Option<crossbeam_channel::Sender<AudioEvent>>,
    reqwest_client: reqwest::Client,
    runtime_handle: tokio::runtime::Handle,
    db_tx: std::sync::mpsc::Sender<DbRequest>,
    playback_generation: std::sync::Arc<std::sync::atomic::AtomicU64>,
    pending_stop_acks: std::sync::Arc<std::sync::atomic::AtomicU64>,
) -> thread::JoinHandle<()> {
    thread::spawn(move || {
        let mut audio_output: Option<(OutputStream, OutputStreamHandle)> = OutputStream::try_default().ok();
        let mut sink: Option<Sink> = audio_output.as_ref().and_then(|(_, handle)| Sink::try_new(handle).ok());
        if sink.is_none() {
            tracing::warn!("No default audio output device available on startup. Entering recovery mode.");
            if let Some(ref tx) = events_tx {
                let _ = tx.send(AudioEvent::DeviceDisconnected);
            }
        }
        
        let output_rate = runtime_handle.block_on(async {
            let (tx, rx) = tokio::sync::oneshot::channel();
            if db_tx.send(DbRequest::GetSetting { key: "output_sample_rate".to_string(), resp: tx }).is_ok() {
                if let Ok(Ok(Some(val))) = rx.await {
                    return val.parse().unwrap_or(48000u32);
                }
            }
            48000u32
        });
        
        let interpolation = runtime_handle.block_on(async {
            let (tx, rx) = tokio::sync::oneshot::channel();
            if db_tx.send(DbRequest::GetSetting { key: "resampling_quality".to_string(), resp: tx }).is_ok() {
                if let Ok(Ok(Some(val))) = rx.await {
                    return match val.as_str() {
                        "linear" => SincInterpolationType::Linear,
                        _ => SincInterpolationType::Cubic,
                    };
                }
            }
            SincInterpolationType::Cubic
        });
        
        let sinc_len = runtime_handle.block_on(async {
            let (tx, rx) = tokio::sync::oneshot::channel();
            if db_tx.send(DbRequest::GetSetting { key: "sinc_len".to_string(), resp: tx }).is_ok() {
                if let Ok(Ok(Some(val))) = rx.await {
                    return val.parse().unwrap_or(128usize);
                }
            }
            128usize
        });
        
        let audio_config = AudioEngineConfig { output_rate, interpolation, sinc_len };

        let mut current_track_source: Option<TrackSource> = None;
        let mut current_track_path = String::new();
        let mut current_duration: f64 = 0.0;
        let mut current_volume: f32 = 1.0;
        let mut is_muted: bool = false;
        let mut seek_offset: f64 = 0.0;
        let mut sink_pos_baseline: f64 = 0.0;
        let mut is_seeking = false;
        let mut is_loading = false;
        let mut seek_generation: u64 = 0;
        let (seek_tx, seek_rx) = std::sync::mpsc::channel::<(u64, f64, Result<SymphoniaSource, String>, bool)>();
        let (advance_tx, advance_rx) = std::sync::mpsc::channel::<()>();

        struct QueuedTrackMeta {
            source: TrackSource,
            title: String,
            artist: Option<String>,
            album: Option<String>,
            duration_sec: f64,
            track_path: String,
        }
        let mut queued_tracks: std::collections::VecDeque<QueuedTrackMeta> = std::collections::VecDeque::new();

        enum LoadRequest {
            Load {
                gen: u64,
                source: TrackSource,
                title: String,
                artist: Option<String>,
                album: Option<String>,
                duration_hint: Option<u64>,
            },
            QueueNext {
                gen: u64,
                source: TrackSource,
                title: String,
                artist: Option<String>,
                album: Option<String>,
                duration_hint: Option<u64>,
            },
        }

        enum LoadResponse {
            Load {
                gen: u64,
                source: TrackSource,
                title: String,
                artist: Option<String>,
                album: Option<String>,
                duration_hint: Option<u64>,
                res: Result<SymphoniaSource, String>,
            },
            QueueNext {
                gen: u64,
                source: TrackSource,
                title: String,
                artist: Option<String>,
                album: Option<String>,
                duration_hint: Option<u64>,
                res: Result<SymphoniaSource, String>,
            },
        }

        let (load_req_tx, load_req_rx) = std::sync::mpsc::channel::<LoadRequest>();
        let (load_res_tx, load_res_rx) = std::sync::mpsc::channel::<LoadResponse>();

        let reqwest_client_clone = reqwest_client.clone();
        let runtime_handle_clone = runtime_handle.clone();
        let audio_config_clone = audio_config.clone();

        thread::spawn(move || {
            while let Ok(req) = load_req_rx.recv() {
                match req {
                    LoadRequest::Load { gen, source, title, artist, album, duration_hint } => {
                        let res = match &source {
                            TrackSource::Local(path) => {
                                SymphoniaSource::from_path(path, audio_config_clone.clone()).map_err(|e| e.to_string())
                            },
                            TrackSource::Remote(url, headers) => {
                                if url.path().ends_with(".m3u8") {
                                    SymphoniaSource::from_hls(url.clone(), reqwest_client_clone.clone(), runtime_handle_clone.clone(), audio_config_clone.clone()).map_err(|e| e.to_string())
                                } else {
                                    SymphoniaSource::from_url(url.clone(), reqwest_client_clone.clone(), runtime_handle_clone.clone(), headers.clone(), audio_config_clone.clone()).map_err(|e| e.to_string())
                                }
                            }
                        };
                        let _ = load_res_tx.send(LoadResponse::Load { gen, source, title, artist, album, duration_hint, res });
                    }
                    LoadRequest::QueueNext { gen, source, title, artist, album, duration_hint } => {
                        let res = match &source {
                            TrackSource::Local(path) => {
                                SymphoniaSource::from_path(path, audio_config_clone.clone()).map_err(|e| e.to_string())
                            },
                            TrackSource::Remote(url, headers) => {
                                if url.path().ends_with(".m3u8") {
                                    SymphoniaSource::from_hls(url.clone(), reqwest_client_clone.clone(), runtime_handle_clone.clone(), audio_config_clone.clone()).map_err(|e| e.to_string())
                                } else {
                                    SymphoniaSource::from_url(url.clone(), reqwest_client_clone.clone(), runtime_handle_clone.clone(), headers.clone(), audio_config_clone.clone()).map_err(|e| e.to_string())
                                }
                            }
                        };
                        let _ = load_res_tx.send(LoadResponse::QueueNext { gen, source, title, artist, album, duration_hint, res });
                    }
                }
            }
        });

        let mut media_controls: Option<OSMediaControls> = None;
        let mut current_meta: Option<(String, Option<String>, Option<String>)> = None;
        let mut last_media_state: Option<(String, u64)> = None;

        let get_active_pos = |sink: &Option<Sink>, baseline: f64, offset: f64| -> f64 {
            let raw = sink.as_ref().map_or(0.0, |s| s.get_pos().as_secs_f64());
            (raw - baseline + offset).max(0.0)
        };

        let emit_sync =
            |mc: &Option<OSMediaControls>,
             last_media_state: &mut Option<(String, u64)>,
             force_media_push: bool,
             state: &str,
             pos: f64,
             _track: &str,
             duration: f64| {
                let is_playing = state == "Playing";
                shared_audio.is_playing.store(is_playing, std::sync::atomic::Ordering::Release);
                let dur_ms = (duration * 1000.0) as u64;
                let pos_ms = ((pos * 1000.0) as u64).min(dur_ms.max(1));
                shared_audio.duration_ms.store(dur_ms, std::sync::atomic::Ordering::Release);
                shared_audio.position_ms.store(pos_ms, std::sync::atomic::Ordering::Release);

                if let Some(ref controls) = mc {
                    let should_push = force_media_push
                        || match last_media_state {
                            Some((prev_state, prev_pos)) => {
                                prev_state != state || pos_ms.abs_diff(*prev_pos) >= 1000
                            }
                            None => true,
                        };
                    if should_push {
                        if state == "Stopped" {
                            controls.set_stopped();
                        } else {
                            controls.set_playback(is_playing, Some(pos_ms));
                        }
                        *last_media_state = Some((state.to_string(), pos_ms));
                    }
                }
            };

        loop {
            // Drain completed async load operations
            while let Ok(res) = load_res_rx.try_recv() {
                match res {
                    LoadResponse::Load { gen, source, title, artist, album, duration_hint, res } => {
                        if gen == seek_generation {
                            match res {
                                Ok(src) => {
                                    is_loading = false;
                                    let hint_sec = duration_hint.map(|ms| ms as f64 / 1000.0).filter(|&d| d > 0.0);
                                    let probed_sec = src.total_duration().map(|d| d.as_secs_f64()).filter(|&d| d > 0.0);
                                    
                                    current_duration = match &source {
                                        TrackSource::Remote(..) => {
                                            hint_sec.or(probed_sec).unwrap_or(0.0)
                                        }
                                        TrackSource::Local(..) => {
                                            probed_sec.or(hint_sec).unwrap_or(0.0)
                                        }
                                    };
                                    
                                    let adv_tx = advance_tx.clone();
                                    let tracked = TrackedSource::new(src, move || {
                                        let _ = adv_tx.send(());
                                    });
                                    if let Some(s) = &sink {
                                        s.append(tracked);
                                        s.play();
                                    }

                                    current_meta = Some((title.clone(), artist.clone(), album.clone()));
                                    if let Some(ref mc) = media_controls {
                                        mc.update_metadata(
                                            &title,
                                            artist.as_deref().unwrap_or("Unknown Artist"),
                                            album.as_deref().unwrap_or("Unknown Album"),
                                            Some(Duration::from_secs_f64(current_duration)),
                                        );
                                    }
                                    let initial_state = if sink.is_some() { "Playing" } else { "Paused" };
                                    emit_sync(
                                        &media_controls,
                                        &mut last_media_state,
                                        true,
                                        initial_state,
                                        0.0,
                                        &current_track_path,
                                        current_duration,
                                    );
                                }
                                Err(e) => {
                                    is_loading = false;
                                    tracing::error!("Audio load failed: {e}");
                                    if let Some(ref tx) = events_tx {
                                        let _ = tx.send(AudioEvent::Error(e));
                                    }
                                    current_track_path.clear();
                                    current_track_source = None;
                                    current_meta = None;
                                    emit_sync(
                                        &media_controls,
                                        &mut last_media_state,
                                        true,
                                        "Stopped",
                                        0.0,
                                        "",
                                        0.0,
                                    );
                                }
                            }
                        } else {
                            // Stale load response — generation has advanced (e.g. seek or new load)
                            is_loading = false;
                        }
                    }
                    LoadResponse::QueueNext { gen, source, title, artist, album, duration_hint, res } => {
                        tracing::info!(
                            "[QUEUE NEXT RX] Received: result_gen={gen}  current_seek_gen={seek_generation}  match={}",
                            gen == seek_generation
                        );
                        if gen == seek_generation {
                            let seg_path = match &source {
                                TrackSource::Local(path) => path.to_string_lossy().to_string(),
                                TrackSource::Remote(url, _) => url.to_string(),
                            };
                            match res {
                                Ok(src) => {
                                    tracing::info!("[QUEUE NEXT RX] gen={gen} accepted — appending to sink: {seg_path}");
                                    let hint_sec = duration_hint.map(|ms| ms as f64 / 1000.0).filter(|&d| d > 0.0);
                                    let probed_sec = src.total_duration().map(|d| d.as_secs_f64()).filter(|&d| d > 0.0);
                                    let seg_duration = match &source {
                                        TrackSource::Remote(..) => hint_sec.or(probed_sec).unwrap_or(0.0),
                                        TrackSource::Local(..) => probed_sec.or(hint_sec).unwrap_or(0.0),
                                    };

                                    queued_tracks.push_back(QueuedTrackMeta {
                                        source: source.clone(),
                                        title,
                                        artist,
                                        album,
                                        duration_sec: seg_duration,
                                        track_path: seg_path,
                                    });

                                    let adv_tx = advance_tx.clone();
                                    let tracked = TrackedSource::new(src, move || {
                                        let _ = adv_tx.send(());
                                    });
                                    if let Some(s) = &sink { s.append(tracked); }
                                }
                                Err(e) => {
                                    tracing::error!("Audio queue_next failed: {e}");
                                    if let Some(ref tx) = events_tx {
                                        let _ = tx.send(AudioEvent::Error(e));
                                    }
                                }
                            }
                        } else {
                            tracing::info!("[QUEUE NEXT RX] gen={gen} is STALE (current={seek_generation}) — discarding queued audio");
                        }
                    }
                }
            }

            // Drain completed async seek operations
            while let Ok((gen, _seek_pos, res, was_paused)) = seek_rx.try_recv() {
                tracing::info!(
                    "[SEEK RX] Received seek result: result_gen={gen}  current_seek_gen={seek_generation}  match={}",
                    gen == seek_generation
                );
                if gen == seek_generation {
                    is_seeking = false;
                    match res {
                        Ok(src) => {
                            tracing::info!("[SEEK RX] gen={gen} OK — recreating sink and appending seeked source");
                            if let Some(s) = &sink {
                                s.stop();
                            }
                            sink = recreate_sink(&mut audio_output, events_tx.as_ref());
                            if let Some(s) = &sink {
                                if is_muted {
                                    s.set_volume(0.0);
                                } else {
                                    s.set_volume(current_volume);
                                }
                            }
                            sink_pos_baseline = 0.0;

                            let adv_tx = advance_tx.clone();
                            let tracked = TrackedSource::new(src, move || {
                                let _ = adv_tx.send(());
                            });
                            if let Some(s) = &sink {
                                s.append(tracked);
                                if !was_paused {
                                    s.play();
                                    tracing::info!("[SEEK RX] gen={gen} sink.play() called (was playing before seek)");
                                } else {
                                    tracing::info!("[SEEK RX] gen={gen} leaving sink paused (was paused before seek)");
                                }
                            } else {
                                tracing::error!("[SEEK RX] gen={gen} sink is None after recreate — cannot play");
                            }

                            let is_p = sink.as_ref().is_none_or(|s| s.is_paused());
                            let state_str = if is_p {
                                "Paused"
                            } else {
                                "Playing"
                            };
                            let pos = get_active_pos(&sink, sink_pos_baseline, seek_offset);
                            tracing::info!("[SEEK RX] gen={gen} emitting player-sync: state={state_str} pos={pos:.3}s");
                            emit_sync(
                                &media_controls,
                                &mut last_media_state,
                                true,
                                state_str,
                                pos,
                                &current_track_path,
                                current_duration,
                            );
                        }
                        Err(e) => {
                            tracing::error!("[SEEK RX] gen={gen} seek decode FAILED: {e}");
                            eprintln!("Audio seek failed: {e}");
                            if let Some(ref tx) = events_tx {
                                let _ = tx.send(AudioEvent::Error(e));
                            }
                        }
                    }
                } else {
                    tracing::info!("[SEEK RX] gen={gen} is stale (current={seek_generation}) — discarding");
                }
            }

            // Drain gapless track advancement signals from TrackedSource
            while let Ok(()) = advance_rx.try_recv() {
                if let Some(ref tx) = events_tx {
                    let _ = tx.send(AudioEvent::TrackAdvanced);
                }
                if let Some(next_track) = queued_tracks.pop_front() {
                    sink_pos_baseline = sink.as_ref().map_or(0.0, |s| s.get_pos().as_secs_f64());
                    seek_offset = 0.0;
                    current_track_source = Some(next_track.source);
                    current_track_path = next_track.track_path;
                    current_duration = next_track.duration_sec;

                    current_meta = Some((
                        next_track.title.clone(),
                        next_track.artist.clone(),
                        next_track.album.clone(),
                    ));
                    if let Some(ref mc) = media_controls {
                        mc.update_metadata(
                            &next_track.title,
                            next_track.artist.as_deref().unwrap_or("Unknown Artist"),
                            next_track.album.as_deref().unwrap_or("Unknown Album"),
                            Some(Duration::from_secs_f64(current_duration)),
                        );
                    }
                    emit_sync(
                        &media_controls,
                        &mut last_media_state,
                        true,
                        "Playing",
                        0.0,
                        &current_track_path,
                        current_duration,
                    );
                }
            }

            // Track End Detection (Queue completely drained and playback finished)
            let sink_is_empty = sink.as_ref().is_none_or(|s| s.empty());
            if sink_is_empty && !is_seeking && !is_loading && !current_track_path.is_empty() && queued_tracks.is_empty() {
                if let Some(ref tx) = events_tx {
                    let _ = tx.send(AudioEvent::TrackEnded);
                }
                current_track_path.clear();
                current_track_source = None;
                current_meta = None;
                current_duration = 0.0;
                seek_offset = 0.0;
                sink_pos_baseline = 0.0;
                // BUG-06: Emit Stopped so the frontend player bar resets correctly.
                // Without this, playbackState stays "Playing" at 100% forever after queue exhaustion.
                emit_sync(&media_controls, &mut last_media_state, true, "Stopped", 0.0, "", 0.0);
            }

            let wait_time = if !current_track_path.is_empty() && sink.as_ref().is_some_and(|s| !s.is_paused()) {
                Duration::from_millis(50)
            } else {
                Duration::from_millis(500)
            };

            match rx.recv_timeout(wait_time) {
                Ok(cmd) => match cmd {
                    AudioCommand::Load { source, title, artist, album, duration_hint } => {
                        seek_generation += 1;
                        is_seeking = false;
                        queued_tracks.clear();
                        if let Some(s) = &sink {
                            s.stop();
                        }
                        sink = recreate_sink(&mut audio_output, events_tx.as_ref());
                        if let Some(s) = &sink {
                            if is_muted {
                                s.set_volume(0.0);
                            } else {
                                s.set_volume(current_volume);
                            }
                        }
                        seek_offset = 0.0;
                        sink_pos_baseline = 0.0;
                        
                        current_track_source = Some(source.clone());
                        current_track_path = match &source {
                            TrackSource::Local(path) => path.to_string_lossy().to_string(),
                            TrackSource::Remote(url, _) => url.to_string(),
                        };
                        
                        is_loading = true;
                        let _ = load_req_tx.send(LoadRequest::Load {
                            gen: seek_generation,
                            source,
                            title,
                            artist,
                            album,
                            duration_hint,
                        });
                    }
                    AudioCommand::QueueNext { source, title, artist, album, duration_hint } => {
                        let _ = load_req_tx.send(LoadRequest::QueueNext {
                            gen: seek_generation,
                            source,
                            title,
                            artist,
                            album,
                            duration_hint,
                        });
                    }
                    AudioCommand::Play => {
                        if let Some(s) = &sink {
                            s.play();
                        } else {
                            sink = recreate_sink(&mut audio_output, events_tx.as_ref());
                            if let Some(s) = &sink {
                                s.play();
                            }
                        }
                        let pos = get_active_pos(&sink, sink_pos_baseline, seek_offset);
                        let state_str = if sink.is_some() { "Playing" } else { "Paused" };
                        emit_sync(
                            &media_controls,
                            &mut last_media_state,
                            true,
                            state_str,
                            pos,
                            &current_track_path,
                            current_duration,
                        );
                    }
                    AudioCommand::Pause => {
                        if let Some(s) = &sink {
                            s.pause();
                        }
                        let pos = get_active_pos(&sink, sink_pos_baseline, seek_offset);
                        emit_sync(
                            &media_controls,
                            &mut last_media_state,
                            true,
                            "Paused",
                            pos,
                            &current_track_path,
                            current_duration,
                        );
                    }
                    AudioCommand::Stop => {
                        let consumed_ack = pending_stop_acks
                            .try_update(
                                std::sync::atomic::Ordering::SeqCst,
                                std::sync::atomic::Ordering::SeqCst,
                                |n| if n > 0 { Some(n - 1) } else { None },
                            )
                            .is_ok();
                        if !consumed_ack {
                            playback_generation.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                        }
                        seek_generation += 1;
                        is_loading = false;
                        is_seeking = false;
                        queued_tracks.clear();
                        if let Some(s) = &sink {
                            s.stop();
                        }
                        current_track_path.clear();
                        current_track_source = None;
                        current_meta = None;
                        current_duration = 0.0;
                        seek_offset = 0.0;
                        sink_pos_baseline = 0.0;
                        emit_sync(&media_controls, &mut last_media_state, true, "Stopped", 0.0, "", 0.0);
                    }
                    AudioCommand::SyncState => {
                        let state_str = if current_track_path.is_empty() {
                            "Stopped"
                        } else if sink.as_ref().is_none_or(|s| s.is_paused()) {
                            "Paused"
                        } else {
                            "Playing"
                        };
                        let pos = get_active_pos(&sink, sink_pos_baseline, seek_offset);
                        emit_sync(
                            &media_controls,
                            &mut last_media_state,
                            true,
                            state_str,
                            pos,
                            &current_track_path,
                            current_duration,
                        );
                    }
                    AudioCommand::Seek(pos) => {
                        if current_track_path.is_empty() {
                            tracing::info!("[SEEK] Seek({pos:.3}s) ignored — no track loaded");
                            continue;
                        }
                        queued_tracks.clear();
                        seek_generation += 1;
                        is_seeking = true;
                        let gen = seek_generation;
                        let was_paused = sink.as_ref().is_none_or(|s| s.is_paused());
                        tracing::info!(
                            "[SEEK] Command received: pos={pos:.3}s  gen={gen}  was_paused={was_paused}  track={current_track_path}"
                        );
                        if let Some(s) = &sink {
                            s.stop();
                            tracing::info!("[SEEK] Sink stopped");
                        }
                        seek_offset = pos;
                        sink_pos_baseline = 0.0;

                        emit_sync(
                            &media_controls,
                            &mut last_media_state,
                            true,
                            if was_paused { "Paused" } else { "Playing" },
                            pos,
                            &current_track_path,
                            current_duration,
                        );

                        let seek_tx_clone = seek_tx.clone();
                        let source_clone = current_track_source.clone();
                        let client_clone = reqwest_client.clone();
                        let runtime_clone = runtime_handle.clone();
                        let config_clone = audio_config.clone();
                        let seek_pos = Duration::from_secs_f64(pos);

                        tracing::info!("[SEEK] Spawning seek thread for gen={gen} pos={pos:.3}s");
                        thread::spawn(move || {
                            tracing::info!("[SEEK THREAD] gen={gen} starting decode at {pos:.3}s");
                            let res = match &source_clone {
                                Some(TrackSource::Local(path)) => {
                                    tracing::info!("[SEEK THREAD] gen={gen} local path: {path:?}");
                                    SymphoniaSource::from_path_seeked(path, seek_pos, config_clone).map_err(|e| e.to_string())
                                }
                                Some(TrackSource::Remote(url, headers)) => {
                                    tracing::info!("[SEEK THREAD] gen={gen} remote url: {url}");
                                    if url.path().ends_with(".m3u8") {
                                        SymphoniaSource::from_hls_seeked(url.clone(), client_clone, runtime_clone, seek_pos, config_clone).map_err(|e| e.to_string())
                                    } else {
                                        SymphoniaSource::from_url_seeked(url.clone(), client_clone, runtime_clone, seek_pos, headers.clone(), config_clone).map_err(|e| e.to_string())
                                    }
                                }
                                None => Err("No track source".to_string()),
                            };
                            match &res {
                                Ok(_) => tracing::info!("[SEEK THREAD] gen={gen} decode OK — sending result"),
                                Err(e) => tracing::error!("[SEEK THREAD] gen={gen} decode FAILED: {e}"),
                            }
                            let _ = seek_tx_clone.send((gen, pos, res, was_paused));
                        });
                    }
                    AudioCommand::SetVolume(vol) => {
                        current_volume = vol;
                        if !is_muted {
                            if let Some(s) = &sink {
                                s.set_volume(current_volume);
                            }
                        }
                    }
                    AudioCommand::SetMute(muted) => {
                        is_muted = muted;
                        if let Some(s) = &sink {
                            if is_muted {
                                s.set_volume(0.0);
                            } else {
                                s.set_volume(current_volume);
                            }
                        }
                    }
                    AudioCommand::AttachMediaControls {
                        hwnd,
                        state,
                        ui_callback,
                    } => {
                        let controls = OSMediaControls::new(hwnd);
                        let shared_clone = shared_audio.clone();
                        if let Err(err) = controls.attach(move |event| {
                            handle_media_control_event(
                                event,
                                &shared_clone,
                                Some(&state),
                                &state.queue,
                                &state.audio_tx,
                                ui_callback.as_ref(),
                            );
                        }) {
                            tracing::warn!("OS media controls attach deferred/unavailable: {err}");
                        } else {
                            if let Some((ref title, ref artist, ref album)) = current_meta {
                                controls.update_metadata(
                                    title,
                                    artist.as_deref().unwrap_or("Unknown Artist"),
                                    album.as_deref().unwrap_or("Unknown Album"),
                                    Some(Duration::from_secs_f64(current_duration)),
                                );
                            }
                        }
                        media_controls = Some(controls);
                        let state_str = if current_track_path.is_empty() {
                            "Stopped"
                        } else if sink.as_ref().is_none_or(|s| s.is_paused()) {
                            "Paused"
                        } else {
                            "Playing"
                        };
                        let pos = get_active_pos(&sink, sink_pos_baseline, seek_offset);
                        emit_sync(
                            &media_controls,
                            &mut last_media_state,
                            true,
                            state_str,
                            pos,
                            &current_track_path,
                            current_duration,
                        );
                    }
                    AudioCommand::Quit => {
                        break;
                    }
                },
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                    if !sink.as_ref().is_none_or(|s| s.empty()) {
                        let pos = get_active_pos(&sink, sink_pos_baseline, seek_offset);
                        if pos > current_duration && current_duration > 0.0 {
                            current_duration = pos;
                        }
                        let is_playing = sink.as_ref().is_some_and(|s| !s.is_paused());
                        emit_sync(
                            &media_controls,
                            &mut last_media_state,
                            false,
                            if is_playing { "Playing" } else { "Paused" },
                            pos,
                            &current_track_path,
                            current_duration,
                        );
                    }
                }
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                    break;
                }
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// BUG-06: Guards the PlayerSync wire format — every state string the backend
    /// can emit must serialise correctly over the IPC bridge.
    #[test]
    fn player_sync_serializes_stopped_state() {
        let sync = PlayerSync {
            state: "Stopped".to_string(),
            position: 0.0,
            duration: 0.0,
            track: String::new(),
        };
        let json = serde_json::to_string(&sync).unwrap();
        assert!(json.contains("\"state\":\"Stopped\""), "state field missing or wrong");
        assert!(json.contains("\"position\":0.0"), "position field wrong");
        assert!(json.contains("\"track\":\"\""), "track field wrong");
    }

    #[test]
    fn player_sync_serializes_playing_state() {
        let sync = PlayerSync {
            state: "Playing".to_string(),
            position: 42.5,
            duration: 180.0,
            track: "file:///music/test.flac".to_string(),
        };
        let json = serde_json::to_string(&sync).unwrap();
        assert!(json.contains("\"state\":\"Playing\""));
        assert!(json.contains("\"position\":42.5"));
        assert!(json.contains("\"duration\":180.0"));
        assert!(json.contains("\"track\":\"file:///music/test.flac\""));
    }

    #[test]
    fn player_sync_serializes_paused_state() {
        let sync = PlayerSync {
            state: "Paused".to_string(),
            position: 15.0,
            duration: 240.0,
            track: "https://cdn.example.com/stream.opus".to_string(),
        };
        let json = serde_json::to_string(&sync).unwrap();
        assert!(json.contains("\"state\":\"Paused\""));
        assert!(json.contains("\"position\":15.0"));
    }

    fn make_local_queue_track(id: &str) -> crate::queue::QueueTrack {
        crate::queue::QueueTrack {
            instance_id: id.to_string(),
            title: format!("Track {id}"),
            artist: Some("Artist".to_string()),
            track_number: Some(1),
            source: crate::queue::TrackSourceInfo::Local {
                track_id: id.parse().unwrap_or(1),
                file_path: format!("/tmp/{id}.flac"),
                album_id: None,
            },
        }
    }

    #[test]
    fn media_control_previous_restarts_after_three_seconds_and_skips_before() {
        use std::sync::{atomic::Ordering, mpsc, Arc, Mutex};
        use souvlaki::MediaControlEvent;

        let shared = SharedAudioState::new();
        shared.duration_ms.store(180_000, Ordering::Relaxed);

        let mut q = crate::queue::QueueState::new();
        q.set_queue(vec![make_local_queue_track("1"), make_local_queue_track("2")], 1)
            .unwrap();
        let queue = Arc::new(Mutex::new(q));

        let (tx, rx) = mpsc::channel();
        let audio_tx = Arc::new(Mutex::new(tx));

        // > 3.0s into track -> restart current track via Seek(0.0)
        shared.position_ms.store(4_500, Ordering::Relaxed);
        handle_media_control_event(
            MediaControlEvent::Previous,
            &shared,
            None,
            &queue,
            &audio_tx,
            None,
        );
        match rx.try_recv().unwrap() {
            AudioCommand::Seek(pos) => assert_eq!(pos, 0.0),
            _ => panic!("expected Seek(0.0) when position > 3s"),
        }
        assert_eq!(queue.lock().unwrap().current_position, 1);

        // <= 3.0s into track -> skip to previous track in queue
        shared.position_ms.store(1_500, Ordering::Relaxed);
        handle_media_control_event(
            MediaControlEvent::Previous,
            &shared,
            None,
            &queue,
            &audio_tx,
            None,
        );
        match rx.try_recv().unwrap() {
            AudioCommand::Load { title, .. } => assert_eq!(title, "Track 1"),
            _ => panic!("expected Load for Track 1 when position <= 3s"),
        }
        assert_eq!(queue.lock().unwrap().current_position, 0);
    }

    #[test]
    fn media_control_toggle_seek_by_and_ui_callbacks() {
        use std::sync::{atomic::Ordering, mpsc, Arc, Mutex};
        use souvlaki::{MediaControlEvent, MediaPosition, SeekDirection};

        let shared = SharedAudioState::new();
        shared.duration_ms.store(100_000, Ordering::Relaxed);
        shared.position_ms.store(20_000, Ordering::Relaxed);
        shared.is_playing.store(true, Ordering::Relaxed);

        let queue = Arc::new(Mutex::new(crate::queue::QueueState::new()));
        let (tx, rx) = mpsc::channel();
        let audio_tx = Arc::new(Mutex::new(tx));

        let actions = Arc::new(Mutex::new(Vec::new()));
        let actions_clone = actions.clone();
        let cb: MediaUiCallback = Arc::new(move |act| {
            actions_clone.lock().unwrap().push(act);
        });

        handle_media_control_event(MediaControlEvent::Toggle, &shared, None, &queue, &audio_tx, Some(&cb));
        assert!(matches!(rx.try_recv().unwrap(), AudioCommand::Pause));

        handle_media_control_event(
            MediaControlEvent::SeekBy(SeekDirection::Forward, Duration::from_secs(15)),
            &shared,
            None,
            &queue,
            &audio_tx,
            Some(&cb),
        );
        match rx.try_recv().unwrap() {
            AudioCommand::Seek(pos) => assert!((pos - 35.0).abs() < 1e-6),
            _ => panic!("expected Seek(35.0)"),
        }

        handle_media_control_event(
            MediaControlEvent::SetPosition(MediaPosition(Duration::from_secs(250))),
            &shared,
            None,
            &queue,
            &audio_tx,
            Some(&cb),
        );
        match rx.try_recv().unwrap() {
            AudioCommand::Seek(pos) => assert!((pos - 100.0).abs() < 1e-6),
            _ => panic!("expected clamped Seek(100.0)"),
        }

        handle_media_control_event(MediaControlEvent::Raise, &shared, None, &queue, &audio_tx, Some(&cb));
        handle_media_control_event(MediaControlEvent::Quit, &shared, None, &queue, &audio_tx, Some(&cb));

        let recorded = actions.lock().unwrap();
        assert_eq!(
            *recorded,
            vec![
                MediaUiAction::Repaint,
                MediaUiAction::Repaint,
                MediaUiAction::Repaint,
                MediaUiAction::Focus,
                MediaUiAction::Close,
            ]
        );
    }

    struct AudioTestEnv {
        state: crate::AppState,
        audio_rx: Option<std::sync::mpsc::Receiver<AudioCommand>>,
        audio_thread: Option<thread::JoinHandle<()>>,
        _temp_dir: tempfile::TempDir,
        rt: Option<tokio::runtime::Runtime>,
    }

    impl AudioTestEnv {
        fn new(spawn_audio: bool) -> Self {
            use std::sync::atomic::AtomicU64;
            use std::sync::{mpsc, Arc, Mutex};

            let rt = tokio::runtime::Builder::new_multi_thread()
                .worker_threads(2)
                .enable_all()
                .build()
                .unwrap();
            let temp_dir = tempfile::tempdir().unwrap();
            let db_path = temp_dir.path().join("audio_test.db");
            let conn = crate::db::schema::init_db(&db_path).unwrap();
            let (db_tx, db_rx) = mpsc::channel();
            let db_thread_handle = crate::db::start_db_thread(conn, db_rx);

            let (audio_tx, audio_rx) = mpsc::channel();
            let shared_audio = Arc::new(SharedAudioState::new());
            let playback_generation = Arc::new(AtomicU64::new(0));
            let pending_stop_acks = Arc::new(AtomicU64::new(0));
            let resolving_track_id = Arc::new(Mutex::new(None));
            let (playback_event_tx, playback_event_rx) = crossbeam_channel::unbounded();
            let ui_wake_callback = Arc::new(Mutex::new(None));

            let reqwest_client = reqwest::Client::new();
            let sandbox_client = Arc::new(crate::sandbox::SandboxClient::new());
            let provider_manager = Arc::new(crate::providers::ProviderManager::new(
                (*sandbox_client).clone(),
                reqwest_client.clone(),
                db_tx.clone(),
            ));
            let lyrics_manager = Arc::new(crate::lyrics::LyricsManager::new(
                provider_manager.clone(),
                db_tx.clone(),
            ));
            let recommendation_compiler = Arc::new(
                crate::providers::recommendations::RecommendationCompiler::new(
                    provider_manager.clone(),
                    db_path,
                ),
            );
            let download_resolver = Arc::new(crate::download::DownloadResolver::new(Arc::new(
                crate::download::CircuitBreaker::default(),
            )));
            let download_manager = Arc::new(crate::download::DownloadManager::new(
                None,
                reqwest_client.clone(),
                db_tx.clone(),
                provider_manager.clone(),
                download_resolver.clone(),
                1,
            ));

            let (audio_thread, rx_opt) = if spawn_audio {
                let handle = start_audio_thread(
                    audio_rx,
                    shared_audio.clone(),
                    None,
                    reqwest_client.clone(),
                    rt.handle().clone(),
                    db_tx.clone(),
                    playback_generation.clone(),
                    pending_stop_acks.clone(),
                );
                (Some(handle), None)
            } else {
                (None, Some(audio_rx))
            };

            let state = crate::AppState {
                audio_tx: Arc::new(Mutex::new(audio_tx)),
                db_tx,
                provider_manager,
                recommendation_compiler,
                in_flight_recommendation_cancel: Arc::new(Mutex::new(None)),
                audio_thread: Arc::new(Mutex::new(None)),
                db_thread: Arc::new(Mutex::new(Some(db_thread_handle))),
                queue: Arc::new(Mutex::new(crate::queue::QueueState::new())),
                reqwest_client,
                sandbox_client,
                download_resolver,
                download_manager,
                lyrics_manager,
                shared_audio,
                tokio_handle: rt.handle().clone(),
                playback_generation,
                pending_stop_acks,
                resolving_track_id,
                playback_event_tx,
                playback_event_rx,
                ui_wake_callback,
                startup_config: crate::StartupConfig::default_with_cache_dir(
                    temp_dir.path().to_path_buf(),
                ),
            };

            Self {
                state,
                audio_rx: rx_opt,
                audio_thread,
                _temp_dir: temp_dir,
                rt: Some(rt),
            }
        }
    }

    impl Drop for AudioTestEnv {
        fn drop(&mut self) {
            if self.audio_thread.is_some() {
                if let Ok(tx) = self.state.audio_tx.lock() {
                    let _ = tx.send(AudioCommand::Quit);
                }
                if let Some(handle) = self.audio_thread.take() {
                    let _ = handle.join();
                }
            }
            drop(self.audio_rx.take());
            let _ = self.state.db_tx.send(DbRequest::Quit);
            if let Ok(mut lock) = self.state.db_thread.lock() {
                if let Some(handle) = lock.take() {
                    let _ = handle.join();
                }
            }
            if let Some(rt) = self.rt.take() {
                rt.shutdown_timeout(Duration::from_secs(2));
            }
        }
    }

    #[test]
    fn media_control_next_with_app_state_triggers_async_resolution_for_remote_track() {
        use std::sync::{Arc, Mutex};
        use souvlaki::MediaControlEvent;

        let env = AudioTestEnv::new(false);
        let remote_next = crate::queue::QueueTrack {
            instance_id: "rem-next".to_string(),
            title: "Remote Next".to_string(),
            artist: Some("Artist".to_string()),
            track_number: Some(2),
            source: crate::queue::TrackSourceInfo::Remote {
                provider_id: "yt-mock".to_string(),
                remote_track_id: "vid-next".to_string(),
                stream_url: None,
                quality_hint: None,
                cover_art_url: None,
                duration_ms: None,
            },
        };
        env.state
            .queue
            .lock()
            .unwrap()
            .set_queue(vec![make_local_queue_track("loc-0"), remote_next], 0)
            .unwrap();

        let actions = Arc::new(Mutex::new(Vec::new()));
        let actions_c = actions.clone();
        let cb: MediaUiCallback = Arc::new(move |act| {
            actions_c.lock().unwrap().push(act);
        });

        handle_media_control_event(
            MediaControlEvent::Next,
            &env.state.shared_audio,
            Some(&env.state),
            &env.state.queue,
            &env.state.audio_tx,
            Some(&cb),
        );

        assert_eq!(env.state.queue.lock().unwrap().current_position, 1);
        assert_eq!(*actions.lock().unwrap(), vec![MediaUiAction::Repaint]);

        // Verify ResolvingChanged(Some("rem-next")) was emitted and async pipeline ran to completion
        let start = std::time::Instant::now();
        let mut seen_resolving_some = false;
        let mut seen_error = false;
        while start.elapsed() < Duration::from_secs(2) {
            while let Ok(ev) = env.state.playback_event_rx.try_recv() {
                match ev {
                    crate::PlaybackUiEvent::ResolvingChanged(Some(id)) if id == "rem-next" => {
                        seen_resolving_some = true;
                    }
                    crate::PlaybackUiEvent::Error { .. } => {
                        seen_error = true;
                    }
                    _ => {}
                }
            }
            if seen_resolving_some && seen_error {
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
        assert!(
            seen_resolving_some,
            "expected ResolvingChanged(Some(\"rem-next\")) from MediaControlEvent::Next"
        );
        assert!(
            seen_error,
            "expected async resolution completion event for unregistered provider"
        );
    }

    #[test]
    fn media_control_stop_and_raw_audio_stop_generation_acks() {
        use std::sync::{atomic::Ordering, Arc, Mutex};
        use souvlaki::MediaControlEvent;

        let env = AudioTestEnv::new(true);
        *env.state.resolving_track_id.lock().unwrap() = Some("in-flight-id".to_string());

        let actions = Arc::new(Mutex::new(Vec::new()));
        let actions_c = actions.clone();
        let cb: MediaUiCallback = Arc::new(move |act| {
            actions_c.lock().unwrap().push(act);
        });

        assert_eq!(env.state.playback_generation.load(Ordering::SeqCst), 0);
        assert_eq!(env.state.pending_stop_acks.load(Ordering::SeqCst), 0);

        handle_media_control_event(
            MediaControlEvent::Stop,
            &env.state.shared_audio,
            Some(&env.state),
            &env.state.queue,
            &env.state.audio_tx,
            Some(&cb),
        );

        // stop_playback bumps generation once immediately and clears resolving_track_id
        assert_eq!(env.state.playback_generation.load(Ordering::SeqCst), 1);
        assert_eq!(*env.state.resolving_track_id.lock().unwrap(), None);
        assert_eq!(*actions.lock().unwrap(), vec![MediaUiAction::Repaint]);

        // Wait for start_audio_thread to consume the pending_stop_ack
        let start = std::time::Instant::now();
        while env.state.pending_stop_acks.load(Ordering::SeqCst) != 0 {
            if start.elapsed() > Duration::from_secs(3) {
                panic!("timed out waiting for audio thread to consume pending_stop_acks");
            }
            thread::sleep(Duration::from_millis(10));
        }
        // Give audio loop a brief moment to pass the increment branch if it were going to
        thread::sleep(Duration::from_millis(30));
        assert_eq!(
            env.state.playback_generation.load(Ordering::SeqCst),
            1,
            "start_audio_thread must NOT double-bump playback_generation when consuming pending_stop_acks"
        );

        // Raw AudioCommand::Stop with pending_stop_acks == 0 must bump playback_generation once
        {
            let tx = env.state.audio_tx.lock().unwrap();
            tx.send(AudioCommand::Stop).unwrap();
        }
        let start2 = std::time::Instant::now();
        while env.state.playback_generation.load(Ordering::SeqCst) < 2 {
            if start2.elapsed() > Duration::from_secs(3) {
                panic!("timed out waiting for raw AudioCommand::Stop to bump playback_generation");
            }
            thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(env.state.playback_generation.load(Ordering::SeqCst), 2);
        assert_eq!(env.state.pending_stop_acks.load(Ordering::SeqCst), 0);
    }
}
