use std::collections::HashMap;
use std::future::Future;
use std::sync::atomic::Ordering;
use std::time::Duration;

use crate::audio::AudioCommand;
use crate::db::canonical::FederatedTrack;
use crate::db::DbRequest;
use crate::providers::{ResolvedTrack, TrackResult};
use crate::queue::{build_audio_load_command_with_headers, QueueTrack, TrackSourceInfo};
use crate::AppState;

pub const STREAM_RESOLVE_TIMEOUT: Duration = Duration::from_secs(15);
pub const FALLBACK_SEARCH_TIMEOUT: Duration = Duration::from_secs(15);

#[derive(Debug, Clone, PartialEq)]
pub enum PlaybackUiEvent {
    ResolvingChanged(Option<String>),
    Error { title: String, message: String },
    Notice(String),
    QueueCleared {
        previous_tracks: Vec<QueueTrack>,
        previous_position: usize,
    },
}

fn is_current_gen(state: &AppState, my_gen: u64) -> bool {
    state.playback_generation.load(Ordering::SeqCst) == my_gen
}

fn set_resolving_state(state: &AppState, track_id: Option<String>) {
    let changed = {
        let Ok(mut guard) = state.resolving_track_id.lock() else {
            return;
        };
        let changed = *guard != track_id;
        *guard = track_id.clone();
        changed
    };
    if changed || track_id.is_some() {
        let _ = state
            .playback_event_tx
            .send(PlaybackUiEvent::ResolvingChanged(track_id));
        state.wake_ui();
    }
}

fn set_resolving_state_if_gen(state: &AppState, my_gen: u64, track_id: Option<String>) -> bool {
    let (changed, is_some) = {
        let Ok(mut guard) = state.resolving_track_id.lock() else {
            return false;
        };
        if state.playback_generation.load(Ordering::SeqCst) != my_gen {
            return false;
        }
        let changed = *guard != track_id;
        *guard = track_id.clone();
        (changed, track_id.is_some())
    };
    if (changed || is_some) && is_current_gen(state, my_gen) {
        let _ = state
            .playback_event_tx
            .send(PlaybackUiEvent::ResolvingChanged(track_id));
        state.wake_ui();
    }
    is_current_gen(state, my_gen)
}

fn emit_playback_error_if_gen(
    state: &AppState,
    my_gen: u64,
    title: impl Into<String>,
    message: impl Into<String>,
) -> bool {
    if !is_current_gen(state, my_gen) {
        return false;
    }
    let message_str = message.into();
    crate::telemetry::record_error("playback", &message_str);
    if !is_current_gen(state, my_gen) {
        return false;
    }
    let _ = state.playback_event_tx.send(PlaybackUiEvent::Error {
        title: title.into(),
        message: message_str,
    });
    state.wake_ui();
    true
}

fn send_audio_load_if_gen(state: &AppState, my_gen: u64, cmd: AudioCommand) -> bool {
    if state.playback_generation.load(Ordering::SeqCst) != my_gen {
        return false;
    }
    state.audio_tx.send(cmd).is_ok()
}

fn update_queue_track_if_gen(state: &AppState, my_gen: u64, updated_track: &QueueTrack) -> bool {
    let Ok(mut q) = state.queue.lock() else {
        return false;
    };
    if state.playback_generation.load(Ordering::SeqCst) != my_gen {
        return false;
    }
    if let Some(t) = q
        .tracks
        .iter_mut()
        .find(|t| t.instance_id == updated_track.instance_id)
    {
        t.source = updated_track.source.clone();
    }
    true
}

fn set_single_track_queue_if_gen(state: &AppState, my_gen: u64, queue_track: QueueTrack) -> bool {
    let Ok(mut q) = state.queue.lock() else {
        return false;
    };
    if state.playback_generation.load(Ordering::SeqCst) != my_gen {
        return false;
    }
    let _ = q.set_queue(vec![queue_track], 0);
    true
}

pub fn build_sanitized_search_query(title: &str, artist: &str) -> String {
    if title.trim().is_empty() {
        return String::new();
    }

    let cleaned_title = crate::db::canonical::clean_title(title);
    let clean_t = if cleaned_title.is_empty() {
        title.trim().to_string()
    } else {
        cleaned_title
    };

    let raw_artist = artist.trim();
    let clean_a = if raw_artist.is_empty()
        || raw_artist.eq_ignore_ascii_case("unknown")
        || raw_artist.eq_ignore_ascii_case("unknown artist")
    {
        String::new()
    } else {
        let cleaned = crate::db::canonical::clean_artist(raw_artist);
        if cleaned.is_empty()
            || cleaned.eq_ignore_ascii_case("unknown")
            || cleaned.eq_ignore_ascii_case("unknown artist")
        {
            String::new()
        } else {
            cleaned
        }
    };

    if clean_a.is_empty() {
        clean_t
    } else {
        format!("{clean_t} {clean_a}")
    }
}

pub fn play_queue_track(state: &AppState, track: &QueueTrack) -> bool {
    let provider_manager = state.provider_manager.clone();
    play_queue_track_with_resolver(state, track, STREAM_RESOLVE_TIMEOUT, move |provider_id, track_id| async move {
        provider_manager
            .resolve(&provider_id, &track_id)
            .await
            .map_err(|e| e.to_string())
    })
}

pub(crate) fn play_queue_track_with_resolver<F, Fut>(
    state: &AppState,
    track: &QueueTrack,
    resolve_timeout: Duration,
    resolver: F,
) -> bool
where
    F: FnOnce(String, String) -> Fut + Send + 'static,
    Fut: Future<Output = Result<ResolvedTrack, String>> + Send + 'static,
{
    let my_gen = state.playback_generation.fetch_add(1, Ordering::SeqCst) + 1;

    match &track.source {
        TrackSourceInfo::Local {
            track_id,
            file_path,
            ..
        } => {
            if file_path.trim().is_empty() {
                if set_resolving_state_if_gen(state, my_gen, None) {
                    emit_playback_error_if_gen(
                        state,
                        my_gen,
                        track.title.clone(),
                        "Local track has an empty file path",
                    );
                }
                return false;
            }

            let Some(cmd) = build_audio_load_command_with_headers(track, None) else {
                if set_resolving_state_if_gen(state, my_gen, None) {
                    emit_playback_error_if_gen(
                        state,
                        my_gen,
                        track.title.clone(),
                        "Failed to build audio load command for local track",
                    );
                }
                return false;
            };

            if !send_audio_load_if_gen(state, my_gen, cmd) {
                return false;
            }
            if !set_resolving_state_if_gen(state, my_gen, None) {
                return false;
            }
            state.wake_ui();

            let state_clone = state.clone();
            let title = track.title.clone();
            let artist = track
                .artist
                .clone()
                .unwrap_or_else(|| "Unknown Artist".to_string());
            let source_id = track_id.to_string();
            state.tokio_handle.spawn(async move {
                if is_current_gen(&state_clone, my_gen) {
                    let _ = crate::record_track_play(
                        &state_clone,
                        title,
                        artist,
                        None,
                        None,
                        None,
                        "local".to_string(),
                        source_id,
                        None,
                    )
                    .await;
                }
            });

            true
        }
        TrackSourceInfo::Remote {
            provider_id,
            remote_track_id,
            stream_url: Some(url),
            cover_art_url,
            duration_ms,
            ..
        } if !url.trim().is_empty() => {
            let Some(cmd) = build_audio_load_command_with_headers(track, None) else {
                if set_resolving_state_if_gen(state, my_gen, None) {
                    emit_playback_error_if_gen(
                        state,
                        my_gen,
                        track.title.clone(),
                        format!("Invalid stream URL: {}", url),
                    );
                }
                return false;
            };

            if !send_audio_load_if_gen(state, my_gen, cmd) {
                return false;
            }
            if !set_resolving_state_if_gen(state, my_gen, None) {
                return false;
            }
            state.wake_ui();

            let state_clone = state.clone();
            let title = track.title.clone();
            let artist = track
                .artist
                .clone()
                .unwrap_or_else(|| "Unknown Artist".to_string());
            let cover_art_url = cover_art_url.clone();
            let provider_id = provider_id.clone();
            let remote_track_id = remote_track_id.clone();
            let duration_ms = *duration_ms;
            state.tokio_handle.spawn(async move {
                if is_current_gen(&state_clone, my_gen) {
                    let _ = crate::record_track_play(
                        &state_clone,
                        title,
                        artist,
                        None,
                        None,
                        cover_art_url,
                        provider_id,
                        remote_track_id,
                        duration_ms,
                    )
                    .await;
                }
            });

            true
        }
        TrackSourceInfo::Remote {
            provider_id,
            remote_track_id,
            quality_hint,
            cover_art_url,
            duration_ms,
            ..
        } => {
            if provider_id.trim().is_empty()
                || provider_id == "local"
                || remote_track_id.trim().is_empty()
                || remote_track_id.contains("::")
            {
                if set_resolving_state_if_gen(state, my_gen, None) {
                    emit_playback_error_if_gen(
                        state,
                        my_gen,
                        track.title.clone(),
                        format!(
                            "Cannot resolve remote track '{}' on provider '{}'",
                            remote_track_id, provider_id
                        ),
                    );
                }
                return false;
            }

            if !set_resolving_state_if_gen(state, my_gen, Some(track.instance_id.clone())) {
                return false;
            }

            let state_clone = state.clone();
            let track_clone = track.clone();
            let provider_id = provider_id.clone();
            let remote_track_id = remote_track_id.clone();
            let orig_quality_hint = quality_hint.clone();
            let cover_art_url = cover_art_url.clone();
            let orig_duration_ms = *duration_ms;

            state.tokio_handle.spawn(async move {
                if !is_current_gen(&state_clone, my_gen) {
                    return;
                }

                let resolve_res = tokio::time::timeout(
                    resolve_timeout,
                    resolver(provider_id.clone(), remote_track_id.clone()),
                )
                .await;

                if !is_current_gen(&state_clone, my_gen) {
                    return;
                }

                match resolve_res {
                    Ok(Ok(resolved)) => {
                        let final_duration_ms = resolved.duration_ms.or(orig_duration_ms);
                        let mut updated_track = track_clone.clone();
                        updated_track.source = TrackSourceInfo::Remote {
                            provider_id: provider_id.clone(),
                            remote_track_id: remote_track_id.clone(),
                            stream_url: Some(resolved.stream_url.clone()),
                            quality_hint: resolved.quality_hint.clone().or(orig_quality_hint),
                            cover_art_url: cover_art_url.clone(),
                            duration_ms: final_duration_ms,
                        };

                        let headers: Option<HashMap<String, String>> = resolved.headers.clone();
                        let Some(cmd) = build_audio_load_command_with_headers(&updated_track, headers)
                        else {
                            if set_resolving_state_if_gen(&state_clone, my_gen, None) {
                                emit_playback_error_if_gen(
                                    &state_clone,
                                    my_gen,
                                    updated_track.title,
                                    format!("Resolved stream URL is invalid: {}", resolved.stream_url),
                                );
                            }
                            return;
                        };

                        if !send_audio_load_if_gen(&state_clone, my_gen, cmd) {
                            return;
                        }
                        if !update_queue_track_if_gen(&state_clone, my_gen, &updated_track) {
                            return;
                        }
                        if !set_resolving_state_if_gen(&state_clone, my_gen, None) {
                            return;
                        }
                        state_clone.wake_ui();

                        if !is_current_gen(&state_clone, my_gen) {
                            return;
                        }
                        let (res_tx, _res_rx) = tokio::sync::oneshot::channel();
                        let _ = state_clone.db_tx.send(DbRequest::RecordResolutionResult {
                            provider_id: provider_id.clone(),
                            success: true,
                            resp: res_tx,
                        });

                        if !is_current_gen(&state_clone, my_gen) {
                            return;
                        }
                        let artist = updated_track
                            .artist
                            .clone()
                            .unwrap_or_else(|| "Unknown Artist".to_string());
                        let _ = crate::record_track_play(
                            &state_clone,
                            updated_track.title,
                            artist,
                            None,
                            None,
                            cover_art_url,
                            provider_id,
                            remote_track_id,
                            final_duration_ms,
                        )
                        .await;
                    }
                    Ok(Err(err_msg)) => {
                        if !set_resolving_state_if_gen(&state_clone, my_gen, None) {
                            return;
                        }
                        if !emit_playback_error_if_gen(
                            &state_clone,
                            my_gen,
                            track_clone.title,
                            err_msg,
                        ) {
                            return;
                        }
                        if !is_current_gen(&state_clone, my_gen) {
                            return;
                        }
                        let (res_tx, _res_rx) = tokio::sync::oneshot::channel();
                        let _ = state_clone.db_tx.send(DbRequest::RecordResolutionResult {
                            provider_id,
                            success: false,
                            resp: res_tx,
                        });
                    }
                    Err(_timeout) => {
                        let msg = format!(
                            "Stream resolution timed out after {}s",
                            resolve_timeout.as_secs()
                        );
                        if !set_resolving_state_if_gen(&state_clone, my_gen, None) {
                            return;
                        }
                        if !emit_playback_error_if_gen(
                            &state_clone,
                            my_gen,
                            track_clone.title,
                            msg,
                        ) {
                            return;
                        }
                        if !is_current_gen(&state_clone, my_gen) {
                            return;
                        }
                        let (res_tx, _res_rx) = tokio::sync::oneshot::channel();
                        let _ = state_clone.db_tx.send(DbRequest::RecordResolutionResult {
                            provider_id,
                            success: false,
                            resp: res_tx,
                        });
                    }
                }
            });

            true
        }
    }
}

pub fn play_federated_track(state: &AppState, track: &FederatedTrack) -> bool {
    let search_pm = state.provider_manager.clone();
    let resolve_pm = state.provider_manager.clone();
    play_federated_track_with_provider(
        state,
        track,
        FALLBACK_SEARCH_TIMEOUT,
        STREAM_RESOLVE_TIMEOUT,
        move |provider_id, query| async move {
            search_pm
                .search(&provider_id, &query)
                .await
                .map_err(|e| e.to_string())
        },
        move |provider_id, track_id| async move {
            resolve_pm
                .resolve(&provider_id, &track_id)
                .await
                .map_err(|e| e.to_string())
        },
    )
}

pub(crate) fn play_federated_track_with_provider<SF, SFut, RF, RFut>(
    state: &AppState,
    track: &FederatedTrack,
    search_timeout: Duration,
    resolve_timeout: Duration,
    searcher: SF,
    resolver: RF,
) -> bool
where
    SF: FnOnce(String, String) -> SFut + Send + 'static,
    SFut: Future<Output = Result<Vec<TrackResult>, String>> + Send + 'static,
    RF: FnOnce(String, String) -> RFut + Send + 'static,
    RFut: Future<Output = Result<ResolvedTrack, String>> + Send + 'static,
{
    // Tier 1: Local source with existing file
    if let Some(local_source) = track.sources.iter().find(|s| match s {
        TrackSourceInfo::Local { file_path, .. } => {
            !file_path.trim().is_empty() && std::path::Path::new(file_path).exists()
        }
        _ => false,
    }) {
        let queue_track = QueueTrack {
            instance_id: uuid::Uuid::new_v4().to_string(),
            title: track.title.clone(),
            artist: Some(track.artist.clone()),
            track_number: Some(1),
            source: local_source.clone(),
        };
        if let Ok(mut q) = state.queue.lock() {
            let _ = q.set_queue(vec![queue_track.clone()], 0);
        }
        return play_queue_track_with_resolver(state, &queue_track, resolve_timeout, resolver);
    }

    // Tier 2: Remote source (non-`::`)
    if let Some(remote_source) = track.sources.iter().find(|s| match s {
        TrackSourceInfo::Remote {
            provider_id,
            remote_track_id,
            stream_url,
            ..
        } => {
            !provider_id.trim().is_empty()
                && provider_id != "local"
                && (stream_url
                    .as_deref()
                    .is_some_and(|u| !u.trim().is_empty())
                    || (!remote_track_id.trim().is_empty() && !remote_track_id.contains("::")))
        }
        _ => false,
    }) {
        let queue_track = QueueTrack {
            instance_id: uuid::Uuid::new_v4().to_string(),
            title: track.title.clone(),
            artist: Some(track.artist.clone()),
            track_number: Some(1),
            source: remote_source.clone(),
        };
        if let Ok(mut q) = state.queue.lock() {
            let _ = q.set_queue(vec![queue_track.clone()], 0);
        }
        return play_queue_track_with_resolver(state, &queue_track, resolve_timeout, resolver);
    }

    // Tier 3: Optional Fallback Provider Search
    let my_gen = state.playback_generation.fetch_add(1, Ordering::SeqCst) + 1;
    let resolving_key = if track.canonical_key.trim().is_empty() {
        track.title.clone()
    } else {
        track.canonical_key.clone()
    };
    if !set_resolving_state_if_gen(state, my_gen, Some(resolving_key)) {
        return false;
    }

    let state_clone = state.clone();
    let track_title = track.title.clone();
    let track_artist = track.artist.clone();
    let track_album = track.album.clone();
    let track_cover_art_url = track.cover_art_url.clone();
    let track_duration_ms = track.duration_ms;

    state.tokio_handle.spawn(async move {
        if !is_current_gen(&state_clone, my_gen) {
            return;
        }

        let fallback_enabled = {
            let (tx, rx) = tokio::sync::oneshot::channel();
            if state_clone
                .db_tx
                .send(DbRequest::GetSetting {
                    key: "remote_streaming_fallback".to_string(),
                    resp: tx,
                })
                .is_ok()
            {
                match rx.await {
                    Ok(Ok(Some(v))) => {
                        let trimmed = v.trim();
                        !(trimmed.eq_ignore_ascii_case("false") || trimmed == "0")
                    }
                    _ => true,
                }
            } else {
                true
            }
        };

        if !is_current_gen(&state_clone, my_gen) {
            return;
        }

        if !fallback_enabled {
            if set_resolving_state_if_gen(&state_clone, my_gen, None) {
                emit_playback_error_if_gen(
                    &state_clone,
                    my_gen,
                    track_title,
                    "No playable source available and remote streaming fallback is disabled",
                );
            }
            return;
        }

        let provider_id = crate::resolve_effective_remote_provider(&state_clone).await;
        if !is_current_gen(&state_clone, my_gen) {
            return;
        }

        let query = build_sanitized_search_query(&track_title, &track_artist);
        if query.is_empty() {
            if set_resolving_state_if_gen(&state_clone, my_gen, None) {
                emit_playback_error_if_gen(
                    &state_clone,
                    my_gen,
                    track_title,
                    "Cannot search remote fallback: empty track title",
                );
            }
            return;
        }

        let search_res =
            tokio::time::timeout(search_timeout, searcher(provider_id.clone(), query)).await;

        if !is_current_gen(&state_clone, my_gen) {
            return;
        }

        let matched = match search_res {
            Ok(Ok(results)) => {
                match results
                    .into_iter()
                    .find(|r| !r.id.trim().is_empty() && !r.id.contains("::"))
                {
                    Some(m) => m,
                    None => {
                        if set_resolving_state_if_gen(&state_clone, my_gen, None) {
                            emit_playback_error_if_gen(
                                &state_clone,
                                my_gen,
                                track_title,
                                "No matching playable remote stream found",
                            );
                        }
                        return;
                    }
                }
            }
            Ok(Err(err_msg)) => {
                if set_resolving_state_if_gen(&state_clone, my_gen, None) {
                    emit_playback_error_if_gen(&state_clone, my_gen, track_title, err_msg);
                }
                return;
            }
            Err(_timeout) => {
                if set_resolving_state_if_gen(&state_clone, my_gen, None) {
                    emit_playback_error_if_gen(
                        &state_clone,
                        my_gen,
                        track_title,
                        format!(
                            "Fallback search timed out after {}s",
                            search_timeout.as_secs()
                        ),
                    );
                }
                return;
            }
        };

        let cand_provider = matched
            .provider_id
            .clone()
            .filter(|p| !p.trim().is_empty() && p != "local")
            .unwrap_or(provider_id);

        let (final_url, resolved_headers, quality_hint, final_duration_ms) = if let Some(url) =
            matched
                .stream_url
                .as_deref()
                .map(str::trim)
                .filter(|u| !u.is_empty())
        {
            (
                url.to_string(),
                None,
                matched
                    .quality_hint
                    .clone()
                    .or_else(|| Some("lossless".to_string())),
                matched.duration_ms.or(track_duration_ms),
            )
        } else {
            let resolve_res = tokio::time::timeout(
                resolve_timeout,
                resolver(cand_provider.clone(), matched.id.clone()),
            )
            .await;

            if !is_current_gen(&state_clone, my_gen) {
                return;
            }

            match resolve_res {
                Ok(Ok(resolved)) => (
                    resolved.stream_url,
                    resolved.headers,
                    resolved
                        .quality_hint
                        .or(matched.quality_hint)
                        .or_else(|| Some("lossless".to_string())),
                    resolved
                        .duration_ms
                        .or(matched.duration_ms)
                        .or(track_duration_ms),
                ),
                Ok(Err(err_msg)) => {
                    if set_resolving_state_if_gen(&state_clone, my_gen, None) {
                        emit_playback_error_if_gen(&state_clone, my_gen, track_title, err_msg);
                    }
                    return;
                }
                Err(_timeout) => {
                    if set_resolving_state_if_gen(&state_clone, my_gen, None) {
                        emit_playback_error_if_gen(
                            &state_clone,
                            my_gen,
                            track_title,
                            format!(
                                "Stream resolution timed out after {}s",
                                resolve_timeout.as_secs()
                            ),
                        );
                    }
                    return;
                }
            }
        };

        let cover_art = matched.cover_art_url.or(track_cover_art_url);
        let queue_track = QueueTrack {
            instance_id: uuid::Uuid::new_v4().to_string(),
            title: track_title.clone(),
            artist: Some(track_artist.clone()),
            track_number: Some(1),
            source: TrackSourceInfo::Remote {
                provider_id: cand_provider.clone(),
                remote_track_id: matched.id.clone(),
                stream_url: Some(final_url.clone()),
                quality_hint,
                cover_art_url: cover_art.clone(),
                duration_ms: final_duration_ms,
            },
        };

        let Some(cmd) = build_audio_load_command_with_headers(&queue_track, resolved_headers) else {
            if set_resolving_state_if_gen(&state_clone, my_gen, None) {
                emit_playback_error_if_gen(
                    &state_clone,
                    my_gen,
                    track_title,
                    format!("Invalid stream URL: {}", final_url),
                );
            }
            return;
        };

        if !send_audio_load_if_gen(&state_clone, my_gen, cmd) {
            return;
        }
        if !set_single_track_queue_if_gen(&state_clone, my_gen, queue_track) {
            return;
        }
        if !set_resolving_state_if_gen(&state_clone, my_gen, None) {
            return;
        }
        state_clone.wake_ui();

        if !is_current_gen(&state_clone, my_gen) {
            return;
        }
        let _ = crate::record_track_play(
            &state_clone,
            track_title,
            track_artist,
            track_album,
            None,
            cover_art,
            cand_provider,
            matched.id,
            final_duration_ms,
        )
        .await;
    });

    true
}

pub fn skip_next_in_queue(state: &AppState) -> bool {
    let next_track = state.queue.lock().ok().and_then(|mut q| q.next().ok().flatten());
    if let Some(track) = next_track {
        play_queue_track(state, &track)
    } else {
        false
    }
}

pub fn skip_prev_in_queue(state: &AppState) -> bool {
    let prev_track = state.queue.lock().ok().and_then(|mut q| q.prev().ok().flatten());
    if let Some(track) = prev_track {
        play_queue_track(state, &track)
    } else {
        false
    }
}

pub fn stop_playback(state: &AppState) -> bool {
    state.playback_generation.fetch_add(1, Ordering::SeqCst);
    set_resolving_state(state, None);

    let sent = {
        state.pending_stop_acks.fetch_add(1, Ordering::SeqCst);
        let ok = state.audio_tx.send(AudioCommand::Stop).is_ok();
        if !ok {
            let _ = state.pending_stop_acks.try_update(
                Ordering::SeqCst,
                Ordering::SeqCst,
                |n| n.checked_sub(1),
            );
        }
        ok
    };

    state.wake_ui();
    sent
}

/// Maps a [`CanonicalSong`] into a playable [`TrackSourceInfo`] when a valid
/// local file path or non-local remote provider + source ID is available.
pub fn canonical_song_to_source(
    song: &crate::db::queries::CanonicalSong,
    cover_override: Option<String>,
) -> Option<TrackSourceInfo> {
    if let Some(ref fp) = song.local_file_path {
        if !fp.trim().is_empty() {
            return Some(TrackSourceInfo::Local {
                track_id: song.local_track_id.unwrap_or(song.id),
                file_path: fp.clone(),
                album_id: None,
            });
        }
    }

    let provider = song.last_provider_id.trim();
    let source_id = song.last_source_id.trim();
    if !provider.is_empty()
        && provider != "local"
        && !source_id.is_empty()
        && !source_id.contains("::")
    {
        return Some(TrackSourceInfo::Remote {
            provider_id: provider.to_string(),
            remote_track_id: source_id.to_string(),
            stream_url: None,
            quality_hint: None,
            cover_art_url: cover_override.or_else(|| song.cover_art_url.clone()),
            duration_ms: song.duration_ms,
        });
    }

    None
}

/// Converts a [`CanonicalSong`] into a [`QueueTrack`] ready for `play_queue_track`.
/// Orphaned `"local"` entries with no file path receive an empty local path so
/// queue playback surfaces an error instead of passing a local ID to a remote provider.
pub fn canonical_song_to_queue_track(song: &crate::db::queries::CanonicalSong) -> QueueTrack {
    let source = canonical_song_to_source(song, None).unwrap_or_else(|| TrackSourceInfo::Local {
        track_id: song.local_track_id.unwrap_or(song.id),
        file_path: String::new(),
        album_id: None,
    });
    QueueTrack {
        instance_id: uuid::Uuid::new_v4().to_string(),
        title: song.title.clone(),
        artist: Some(song.artist.clone()),
        track_number: None,
        source,
    }
}

/// Converts a [`CanonicalSong`] into a [`FederatedTrack`], preserving an optional
/// resolved cover art override (e.g., extracted local artwork cache).
pub fn canonical_song_to_federated_track(
    song: &crate::db::queries::CanonicalSong,
    cover_override: Option<String>,
) -> FederatedTrack {
    let cover = cover_override.or_else(|| song.cover_art_url.clone());
    let source = canonical_song_to_source(song, cover.clone());
    FederatedTrack {
        canonical_key: song.canonical_key.clone(),
        title: song.title.clone(),
        artist: song.artist.clone(),
        album: song.album.clone(),
        isrc: None,
        cover_art_url: cover,
        duration_ms: song.duration_ms,
        play_count: song.play_count as u64,
        seed_provenance: None,
        sources: source.into_iter().collect(),
        liked: song.liked,
    }
}

fn record_and_emit_playback_error(
    state: &AppState,
    title: impl Into<String>,
    message: impl Into<String>,
) {
    let message_str = message.into();
    tracing::warn!("Playback/queue error: {}", message_str);
    crate::telemetry::record_error("playback", &message_str);
    let _ = state.playback_event_tx.send(PlaybackUiEvent::Error {
        title: title.into(),
        message: message_str,
    });
    state.wake_ui();
}

/// Replaces the queue with a single track at index 0 and starts playback.
pub fn play_now(state: &AppState, track: QueueTrack) -> bool {
    let res = {
        let mut q = state.queue.lock().unwrap_or_else(|e| e.into_inner());
        q.set_queue(vec![track.clone()], 0)
    };
    if let Err(err) = res {
        record_and_emit_playback_error(state, track.title.clone(), err);
        return false;
    }
    play_queue_track(state, &track)
}

/// Replaces the queue with `tracks` starting at `start_index` and starts playback.
pub fn play_list(state: &AppState, tracks: Vec<QueueTrack>, start_index: usize) -> bool {
    let Some(first) = tracks.get(start_index).cloned() else {
        if !tracks.is_empty() {
            record_and_emit_playback_error(
                state,
                "Queue Error",
                format!(
                    "Start index {} out of bounds for queue of length {}",
                    start_index,
                    tracks.len()
                ),
            );
        }
        return false;
    };
    let res = {
        let mut q = state.queue.lock().unwrap_or_else(|e| e.into_inner());
        q.set_queue(tracks, start_index)
    };
    if let Err(err) = res {
        record_and_emit_playback_error(state, first.title.clone(), err);
        return false;
    }
    let started = play_queue_track(state, &first);
    if started {
        queue_next_audio(state);
    }
    started
}

/// Jumps to the track matching `instance_id` inside the existing queue and starts playback.
pub fn play_at_instance_id(state: &AppState, instance_id: &str) -> bool {
    let res = {
        let mut q = state.queue.lock().unwrap_or_else(|e| e.into_inner());
        q.jump_to_instance_id(instance_id.to_string())
    };
    match res {
        Ok(track) => {
            let started = play_queue_track(state, &track);
            if started {
                queue_next_audio(state);
            }
            started
        }
        Err(err) => {
            record_and_emit_playback_error(state, "Queue Error", err);
            false
        }
    }
}

/// Inserts `track` immediately after the current track and plays it (replaces queue if empty).
pub fn play_interrupt(state: &AppState, track: QueueTrack) -> bool {
    let res = {
        let mut q = state.queue.lock().unwrap_or_else(|e| e.into_inner());
        if q.current_track().is_none() {
            q.set_queue(vec![track.clone()], 0)
        } else {
            q.insert_next(track.clone())
                .and_then(|idx| q.jump_to_position(idx).map(|_| ()))
        }
    };
    if let Err(err) = res {
        record_and_emit_playback_error(state, track.title.clone(), err);
        return false;
    }
    play_queue_track(state, &track)
}

/// Inserts `track` immediately after the current track without interrupting playback
/// (starts playback only if the queue was empty).
pub fn play_next(state: &AppState, track: QueueTrack) -> bool {
    let outcome = {
        let mut q = state.queue.lock().unwrap_or_else(|e| e.into_inner());
        if q.current_track().is_none() {
            q.set_queue(vec![track.clone()], 0).map(|()| true)
        } else {
            q.insert_next(track.clone()).map(|_| false)
        }
    };
    match outcome {
        Ok(true) => play_queue_track(state, &track),
        Ok(false) => {
            let _ = state
                .playback_event_tx
                .send(PlaybackUiEvent::Notice(format!("Playing \"{}\" next", track.title)));
            state.wake_ui();
            true
        }
        Err(err) => {
            record_and_emit_playback_error(state, track.title.clone(), err);
            false
        }
    }
}

/// Appends `track` to the end of the queue; starts playback only if the queue was empty.
pub fn enqueue_end(state: &AppState, track: QueueTrack) -> bool {
    let outcome = {
        let mut q = state.queue.lock().unwrap_or_else(|e| e.into_inner());
        let was_empty = q.current_track().is_none();
        q.add_track(track.clone()).map(|()| was_empty)
    };
    match outcome {
        Ok(true) => play_queue_track(state, &track),
        Ok(false) => {
            let _ = state
                .playback_event_tx
                .send(PlaybackUiEvent::Notice(format!("Added \"{}\" to queue", track.title)));
            state.wake_ui();
            true
        }
        Err(err) => {
            record_and_emit_playback_error(state, track.title.clone(), err);
            false
        }
    }
}

/// Clears tracks from the play queue.
///
/// When `keep_playing_on_queue_clear` is enabled and an active track exists,
/// keeps only the active track at index 0 so playback can finish uninterrupted.
/// Emits `PlaybackUiEvent::QueueCleared` with the previous snapshot for Undo.
pub fn clear_queue(state: &AppState) {
    let keep_active = state.keep_playing_on_queue_clear();
    let (res, previous) = {
        let mut q = state.queue.lock().unwrap_or_else(|e| e.into_inner());
        let prev = if !q.tracks.is_empty() {
            Some((q.tracks.clone(), q.current_position))
        } else {
            None
        };
        let r = if keep_active {
            if let Some(active) = q.current_track().cloned() {
                q.set_queue(vec![active], 0)
            } else {
                q.clear()
            }
        } else {
            q.clear()
        };
        (r, prev)
    };
    if let Err(err) = res {
        tracing::warn!("clear_queue failed: {}", err);
        crate::telemetry::record_error("playback", &err);
    } else if let Some((previous_tracks, previous_position)) = previous {
        let _ = state.playback_event_tx.send(PlaybackUiEvent::QueueCleared {
            previous_tracks,
            previous_position,
        });
    }
    state.wake_ui();
}

/// Restores a previously cleared queue snapshot and cursor position.
pub fn restore_queue(state: &AppState, tracks: Vec<QueueTrack>, position: usize) -> bool {
    if tracks.is_empty() {
        return false;
    }
    let clamped_pos = position.min(tracks.len() - 1);
    let res = {
        let mut q = state.queue.lock().unwrap_or_else(|e| e.into_inner());
        q.set_queue(tracks, clamped_pos)
    };
    if let Err(err) = res {
        tracing::warn!("restore_queue failed: {}", err);
        crate::telemetry::record_error("playback", &err);
        return false;
    }
    state.wake_ui();
    true
}

/// Converts an `AudioCommand::Load` into `AudioCommand::QueueNext` for gapless pre-buffering.
fn load_cmd_to_queue_next(cmd: AudioCommand) -> Option<AudioCommand> {
    match cmd {
        AudioCommand::Load {
            source,
            title,
            artist,
            album,
            duration_hint,
        } => Some(AudioCommand::QueueNext {
            source,
            title,
            artist,
            album,
            duration_hint,
        }),
        _ => None,
    }
}

/// Pre-buffers the next track in the queue via `AudioCommand::QueueNext` for gapless transitions.
///
/// Local tracks and remote tracks with a cached `stream_url` are sent immediately.
/// Remote tracks without a cached `stream_url` are resolved asynchronously (guarded by
/// `playback_generation`) and cached back onto the queue item before queueing.
pub fn queue_next_audio(state: &AppState) {
    let next_track = {
        let q = state.queue.lock().unwrap_or_else(|e| e.into_inner());
        q.peek_next()
    };
    let Some(next) = next_track else {
        return;
    };

    let my_gen = state.playback_generation.load(Ordering::SeqCst);
    match &next.source {
        TrackSourceInfo::Local { file_path, .. } => {
            if file_path.trim().is_empty() {
                return;
            }
            if let Some(qcmd) =
                build_audio_load_command_with_headers(&next, None).and_then(load_cmd_to_queue_next)
            {
                let _ = state.audio_tx.send(qcmd);
            }
        }
        TrackSourceInfo::Remote {
            provider_id,
            remote_track_id,
            stream_url: Some(_),
            ..
        } => {
            let _ = (provider_id, remote_track_id);
            if let Some(qcmd) =
                build_audio_load_command_with_headers(&next, None).and_then(load_cmd_to_queue_next)
            {
                let _ = state.audio_tx.send(qcmd);
            }
        }
        TrackSourceInfo::Remote {
            provider_id,
            remote_track_id,
            stream_url: None,
            cover_art_url,
            duration_ms,
            ..
        } => {
            let state_clone = state.clone();
            let provider_id = provider_id.clone();
            let remote_track_id = remote_track_id.clone();
            let cover_art_url = cover_art_url.clone();
            let duration_ms = *duration_ms;
            let mut updated_track = next.clone();
            state.tokio_handle.spawn(async move {
                let resolved = tokio::time::timeout(
                    STREAM_RESOLVE_TIMEOUT,
                    state_clone
                        .provider_manager
                        .resolve(&provider_id, &remote_track_id),
                )
                .await;
                if !is_current_gen(&state_clone, my_gen) {
                    return;
                }
                let Ok(Ok(stream)) = resolved else {
                    tracing::debug!(
                        "Pre-buffer resolve failed for {}:{}",
                        provider_id,
                        remote_track_id
                    );
                    return;
                };
                if stream.stream_url.trim().is_empty() {
                    return;
                }
                updated_track.source = TrackSourceInfo::Remote {
                    provider_id,
                    remote_track_id,
                    stream_url: Some(stream.stream_url),
                    quality_hint: stream.quality_hint,
                    cover_art_url,
                    duration_ms: stream.duration_ms.or(duration_ms),
                };
                if !update_queue_track_if_gen(&state_clone, my_gen, &updated_track) {
                    return;
                }
                if let Some(qcmd) =
                    build_audio_load_command_with_headers(&updated_track, stream.headers)
                        .and_then(load_cmd_to_queue_next)
                {
                    if is_current_gen(&state_clone, my_gen) {
                        let _ = state_clone.audio_tx.send(qcmd);
                    }
                }
            });
        }
    }
}

/// Applies the configured `queue_completion_behavior` when the queue reaches its terminus.
pub fn apply_queue_completion_behavior(state: &AppState) {
    let behavior = state.queue_completion_behavior();
    let mut q = state.queue.lock().unwrap_or_else(|e| e.into_inner());
    match behavior {
        "collapse_idle" => {
            let _ = q.clear();
        }
        "pause_end" => {
            // Leave cursor on the last track, stopped.
        }
        _ => {
            // "retain_stopped": reset cursor to start while preserving the queue.
            q.current_position = 0;
        }
    }
    drop(q);
    state.wake_ui();
}

/// Called when the audio engine seamlessly advances into a pre-buffered `QueueNext` track.
pub fn on_track_advanced(state: &AppState) {
    let advanced = {
        let mut q = state.queue.lock().unwrap_or_else(|e| e.into_inner());
        q.next()
    };
    if let Err(ref err) = advanced {
        tracing::warn!("on_track_advanced queue cursor advance failed: {}", err);
        crate::telemetry::record_error("playback", err);
    }
    queue_next_audio(state);
    state.wake_ui();
}

/// Called when the audio engine drains completely with no pre-buffered track remaining.
pub fn on_track_ended(state: &AppState) {
    let (seed, next_track) = {
        let mut q = state.queue.lock().unwrap_or_else(|e| e.into_inner());
        let seed = q.current_track().cloned();
        let next = match q.next() {
            Ok(n) => n,
            Err(err) => {
                tracing::warn!("on_track_ended queue advance failed: {}", err);
                crate::telemetry::record_error("playback", &err);
                None
            }
        };
        (seed, next)
    };

    if let Some(next) = next_track {
        play_queue_track(state, &next);
        queue_next_audio(state);
        return;
    }

    if state.autoplay() {
        if let Some(seed_track) = seed {
            let state_clone = state.clone();
            let my_gen = state.playback_generation.load(Ordering::SeqCst);
            state.tokio_handle.spawn(async move {
                let res =
                    crate::queue::autoplay::resolve_autoplay_next_track(&state_clone, &seed_track)
                        .await;
                if !is_current_gen(&state_clone, my_gen) {
                    return;
                }
                match res {
                    Ok(Some(track)) => {
                        let jumped = {
                            let mut q = state_clone
                                .queue
                                .lock()
                                .unwrap_or_else(|e| e.into_inner());
                            if q.add_track(track.clone()).is_ok() {
                                q.jump_to_instance_id(track.instance_id.clone()).ok()
                            } else {
                                None
                            }
                        };
                        if let Some(target) = jumped {
                            play_queue_track(&state_clone, &target);
                            queue_next_audio(&state_clone);
                        } else {
                            apply_queue_completion_behavior(&state_clone);
                        }
                    }
                    Ok(None) | Err(_) => {
                        apply_queue_completion_behavior(&state_clone);
                    }
                }
            });
            return;
        }
    }

    apply_queue_completion_behavior(state);
}

/// Removes a track by `instance_id` from the queue.
pub fn remove_from_queue(state: &AppState, instance_id: &str) -> Result<(), String> {
    let res = {
        let mut q = state.queue.lock().unwrap_or_else(|e| e.into_inner());
        q.remove_track(instance_id)
    };
    if let Err(ref err) = res {
        tracing::warn!("remove_from_queue failed: {}", err);
        crate::telemetry::record_error("playback", err);
    }
    state.wake_ui();
    res
}

/// Reorders a track inside the queue.
pub fn reorder_queue(state: &AppState, from: usize, to: usize) -> Result<(), String> {
    let res = {
        let mut q = state.queue.lock().unwrap_or_else(|e| e.into_inner());
        q.reorder(from, to)
    };
    if let Err(ref err) = res {
        tracing::warn!("reorder_queue failed: {}", err);
        crate::telemetry::record_error("playback", err);
    }
    state.wake_ui();
    res
}

/// Enables or disables shuffle mode.
pub fn set_shuffle(state: &AppState, enabled: bool) -> Result<(), String> {
    let res = {
        let mut q = state.queue.lock().unwrap_or_else(|e| e.into_inner());
        q.set_shuffle(enabled)
    };
    if let Err(ref err) = res {
        tracing::warn!("set_shuffle failed: {}", err);
        crate::telemetry::record_error("playback", err);
    }
    state.wake_ui();
    res
}

/// Regenerates the shuffle order for the current queue.
pub fn reshuffle_queue(state: &AppState) -> Result<(), String> {
    let res = {
        let mut q = state.queue.lock().unwrap_or_else(|e| e.into_inner());
        q.regenerate_shuffle_order()
    };
    if let Err(ref err) = res {
        tracing::warn!("reshuffle_queue failed: {}", err);
        crate::telemetry::record_error("playback", err);
    }
    state.wake_ui();
    res
}

/// Cycles repeat mode (`Off -> All -> One -> Off`) and returns the new mode.
pub fn cycle_repeat_mode(state: &AppState) -> crate::queue::RepeatMode {
    let next = {
        let mut q = state.queue.lock().unwrap_or_else(|e| e.into_inner());
        let next = match q.repeat_mode {
            crate::queue::RepeatMode::Off => crate::queue::RepeatMode::All,
            crate::queue::RepeatMode::All => crate::queue::RepeatMode::One,
            crate::queue::RepeatMode::One => crate::queue::RepeatMode::Off,
        };
        q.repeat_mode = next;
        next
    };
    state.wake_ui();
    next
}

/// Applies the user's configured `track_click_behavior` setting from `AppState`.
pub fn play_single_track(state: &AppState, track: QueueTrack) -> bool {
    play_single_track_with_behavior(state, track, state.track_click_behavior())
}

/// Applies the user's `track_click_behavior` setting when playing a single track
/// from a list view:
/// - `"clear"`: replace the queue with `track` and start playing immediately.
/// - `"append"`: append `track` to the end of the queue; start playing only if empty.
/// - `"interrupt"` (default): insert `track` immediately after the current track and play it.
pub fn play_single_track_with_behavior(
    state: &AppState,
    track: QueueTrack,
    behavior: &str,
) -> bool {
    match behavior.trim() {
        "clear" => play_now(state, track),
        "append" => enqueue_end(state, track),
        _ => play_interrupt(state, track),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;
    use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize};
    use std::sync::{mpsc, Arc, Mutex};
    use tokio::sync::oneshot;

    struct TestEnv {
        state: AppState,
        event_receivers: crate::AppEventReceivers,
        audio_rx: Option<crossbeam_channel::Receiver<AudioCommand>>,
        wake_count: Arc<AtomicUsize>,
        db_path: std::path::PathBuf,
        _temp_dir: tempfile::TempDir,
        rt: Option<tokio::runtime::Runtime>,
    }

    impl Drop for TestEnv {
        fn drop(&mut self) {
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

    fn make_test_app_state(
        rt_handle: tokio::runtime::Handle,
        temp_db_dir: &Path,
    ) -> (
        AppState,
        crate::AppEventReceivers,
        crossbeam_channel::Receiver<AudioCommand>,
        Arc<AtomicUsize>,
        std::path::PathBuf,
    ) {
        let db_path = temp_db_dir.join("test_lyria.db");
        let conn = crate::db::schema::init_db(&db_path).expect("init_db");
        let (db_tx, db_rx) = mpsc::channel();
        let db_thread_handle = crate::db::start_db_thread(conn, db_rx);

        let (audio_tx, audio_rx) = crossbeam_channel::unbounded();
        let shared_audio = Arc::new(crate::audio::SharedAudioState::new());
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
                db_path.clone(),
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

        let state = AppState {
            audio_tx,
            db_tx: db_tx.clone(),
            db_client: crate::db::DbClient::new(db_tx, None),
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
            tokio_handle: rt_handle,
            playback_generation,
            pending_stop_acks,
            resolving_track_id,
            playback_event_tx,
            ui_wake_callback,
            track_click_behavior: Arc::new(std::sync::atomic::AtomicU8::new(0)),
            autoplay: Arc::new(std::sync::atomic::AtomicBool::new(true)),
            keep_playing_on_queue_clear: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            queue_completion_behavior: Arc::new(std::sync::atomic::AtomicU8::new(0)),
            startup_config: crate::StartupConfig::default_with_cache_dir(
                db_path.parent().unwrap_or_else(|| std::path::Path::new(".")).to_path_buf(),
            ),
        };
        let event_receivers = crate::AppEventReceivers {
            playback_event_rx,
            audio_event_rx: crossbeam_channel::bounded(64).1,
        };

        let wake_count = Arc::new(AtomicUsize::new(0));
        let wake_clone = wake_count.clone();
        state.set_ui_wake_callback(Arc::new(move || {
            wake_clone.fetch_add(1, Ordering::SeqCst);
        }));

        (state, event_receivers, audio_rx, wake_count, db_path)
    }

    fn make_env() -> TestEnv {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .expect("build tokio runtime");
        let temp_dir = tempfile::tempdir().expect("tempdir");
        let (state, event_receivers, audio_rx, wake_count, db_path) =
            make_test_app_state(rt.handle().clone(), temp_dir.path());
        TestEnv {
            state,
            event_receivers,
            audio_rx: Some(audio_rx),
            wake_count,
            db_path,
            _temp_dir: temp_dir,
            rt: Some(rt),
        }
    }

    fn wait_until<T, F>(timeout: Duration, mut f: F) -> T
    where
        F: FnMut() -> Option<T>,
    {
        let start = std::time::Instant::now();
        loop {
            if let Some(val) = f() {
                return val;
            }
            if start.elapsed() >= timeout {
                panic!("timed out after {:?} waiting for condition", timeout);
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn set_db_setting(env: &TestEnv, key: &str, value: &str) {
        let (tx, rx) = oneshot::channel();
        env.state
            .db_tx
            .send(DbRequest::SetSetting {
                key: key.to_string(),
                value: value.to_string(),
                resp: tx,
            })
            .unwrap();
        env.rt
            .as_ref()
            .unwrap()
            .block_on(rx)
            .unwrap()
            .unwrap();
    }

    fn open_read_db(db_path: &Path) -> rusqlite::Connection {
        rusqlite::Connection::open(db_path).expect("open test sqlite db")
    }

    fn playback_events_count(db_path: &Path) -> i64 {
        let conn = open_read_db(db_path);
        conn.query_row("SELECT COUNT(*) FROM playback_events", [], |r| r.get(0))
            .unwrap()
    }

    fn drain_ui_events(rx: &crate::AppEventReceivers) -> Vec<PlaybackUiEvent> {
        let mut out = Vec::new();
        while let Ok(ev) = rx.playback_event_rx.try_recv() {
            out.push(ev);
        }
        out
    }

    fn make_local_track(instance_id: &str, track_id: i64, file_path: &str) -> QueueTrack {
        QueueTrack {
            instance_id: instance_id.to_string(),
            title: format!("Local {}", instance_id),
            artist: Some("Local Artist".to_string()),
            track_number: Some(1),
            source: TrackSourceInfo::Local {
                track_id,
                file_path: file_path.to_string(),
                album_id: None,
            },
        }
    }

    fn make_remote_track(
        instance_id: &str,
        provider_id: &str,
        remote_track_id: &str,
        stream_url: Option<&str>,
    ) -> QueueTrack {
        QueueTrack {
            instance_id: instance_id.to_string(),
            title: format!("Remote {}", instance_id),
            artist: Some("Remote Artist".to_string()),
            track_number: Some(1),
            source: TrackSourceInfo::Remote {
                provider_id: provider_id.to_string(),
                remote_track_id: remote_track_id.to_string(),
                stream_url: stream_url.map(|s| s.to_string()),
                quality_hint: Some("high".to_string()),
                cover_art_url: Some("https://img.example.com/c.jpg".to_string()),
                duration_ms: Some(180_000),
            },
        }
    }

    #[test]
    fn test_local_and_preresolved_remote_playback() {
        let env = make_env();
        let audio_rx = env.audio_rx.as_ref().unwrap();

        // Seed stale resolving_track_id to verify local playback clears it.
        *env.state.resolving_track_id.lock().unwrap() = Some("stale-id".to_string());

        let local = make_local_track("loc-1", 101, "/music/test.flac");
        assert!(play_queue_track(&env.state, &local));

        assert_eq!(*env.state.resolving_track_id.lock().unwrap(), None);
        assert!(env.wake_count.load(Ordering::SeqCst) >= 1);

        let events = drain_ui_events(&env.event_receivers);
        assert!(events.contains(&PlaybackUiEvent::ResolvingChanged(None)));

        match audio_rx.recv_timeout(Duration::from_secs(1)).unwrap() {
            AudioCommand::Load {
                source: crate::audio::TrackSource::Local(p),
                title,
                ..
            } => {
                assert_eq!(p, std::path::PathBuf::from("/music/test.flac"));
                assert_eq!(title, "Local loc-1");
            }
            _ => panic!("expected AudioCommand::Load for local track"),
        }

        wait_until(Duration::from_secs(2), || {
            let conn = open_read_db(&env.db_path);
            let count: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM playback_events WHERE provider_id = 'local' AND source_id = '101'",
                    [],
                    |r| r.get(0),
                )
                .ok()?;
            if count >= 1 { Some(()) } else { None }
        });

        let conn = open_read_db(&env.db_path);
        let tel_count: i64 = conn
            .query_row(
                "SELECT play_count FROM song_telemetry WHERE last_provider_id = 'local' AND last_source_id = '101'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(tel_count, 1);

        // Pre-resolved remote track must dispatch directly without calling resolver
        *env.state.resolving_track_id.lock().unwrap() = Some("stale-2".to_string());
        let remote = make_remote_track(
            "rem-1",
            "yt-mock",
            "vid-1",
            Some("https://cdn.example.com/audio.webm"),
        );
        let resolver_called = Arc::new(AtomicBool::new(false));
        let rc = resolver_called.clone();
        assert!(play_queue_track_with_resolver(
            &env.state,
            &remote,
            Duration::from_secs(2),
            move |_, _| async move {
                rc.store(true, Ordering::SeqCst);
                Err("should not be called".to_string())
            },
        ));
        assert!(!resolver_called.load(Ordering::SeqCst));
        assert_eq!(*env.state.resolving_track_id.lock().unwrap(), None);

        match audio_rx.recv_timeout(Duration::from_secs(1)).unwrap() {
            AudioCommand::Load {
                source: crate::audio::TrackSource::Remote(url, headers),
                duration_hint,
                ..
            } => {
                assert_eq!(url.as_str(), "https://cdn.example.com/audio.webm");
                assert!(headers.is_none());
                assert_eq!(duration_hint, Some(180_000));
            }
            _ => panic!("expected AudioCommand::Load for pre-resolved remote track"),
        }

        wait_until(Duration::from_secs(2), || {
            let conn = open_read_db(&env.db_path);
            let count: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM playback_events WHERE provider_id = 'yt-mock' AND source_id = 'vid-1'",
                    [],
                    |r| r.get(0),
                )
                .ok()?;
            if count >= 1 { Some(()) } else { None }
        });

        // Empty local path and invalid pre-resolved URL emit errors and return false
        let bad_local = make_local_track("loc-empty", 102, "   ");
        assert!(!play_queue_track(&env.state, &bad_local));
        let bad_remote = make_remote_track("rem-bad-url", "yt-mock", "vid-2", Some("not a url"));
        assert!(!play_queue_track(&env.state, &bad_remote));
        let errs: Vec<_> = drain_ui_events(&env.event_receivers)
            .into_iter()
            .filter(|e| matches!(e, PlaybackUiEvent::Error { .. }))
            .collect();
        assert_eq!(errs.len(), 2);
    }

    #[test]
    fn test_invalid_remote_id_rejected_without_resolve() {
        let env = make_env();
        let cases = vec![
            ("bad-double-colon", "yt-mock", "artist::title"),
            ("bad-empty-id", "yt-mock", "   "),
            ("bad-local-provider", "local", "vid123"),
            ("bad-empty-provider", "", "vid123"),
        ];

        for (inst, prov, rem_id) in cases {
            *env.state.resolving_track_id.lock().unwrap() = Some("prior".to_string());
            let err_before = crate::telemetry::error_count();
            let wake_before = env.wake_count.load(Ordering::SeqCst);
            let resolver_called = Arc::new(AtomicBool::new(false));
            let rc = resolver_called.clone();

            let track = make_remote_track(inst, prov, rem_id, None);
            let started = play_queue_track_with_resolver(
                &env.state,
                &track,
                Duration::from_secs(2),
                move |_, _| async move {
                    rc.store(true, Ordering::SeqCst);
                    Err("should not run".to_string())
                },
            );

            assert!(!started, "expected false for invalid case {inst}");
            assert!(!resolver_called.load(Ordering::SeqCst));
            assert_eq!(*env.state.resolving_track_id.lock().unwrap(), None);
            assert!(env.wake_count.load(Ordering::SeqCst) > wake_before);

            let err_after = crate::telemetry::error_count();
            assert!(err_after > err_before);

            let log = crate::telemetry::get_error_log();
            assert!(
                log.iter().any(|e| e.category == "playback"
                    && e.message.contains("Cannot resolve remote track")),
                "expected playback telemetry error for {inst}"
            );

            let events = drain_ui_events(&env.event_receivers);
            assert!(events
                .iter()
                .any(|e| matches!(e, PlaybackUiEvent::Error { .. })));
        }
    }

    #[test]
    fn test_async_stream_resolution_and_header_forwarding() {
        let env = make_env();
        let audio_rx = env.audio_rx.as_ref().unwrap();

        let track = make_remote_track("rem-async", "yt-mock", "track-99", None);
        env.state
            .queue
            .lock()
            .unwrap()
            .set_queue(vec![track.clone()], 0)
            .unwrap();

        let mut expected_headers = HashMap::new();
        expected_headers.insert("User-Agent".to_string(), "LyriaAgent/2".to_string());
        expected_headers.insert("X-Auth".to_string(), "tok-xyz".to_string());
        let headers_for_mock = expected_headers.clone();

        let started = play_queue_track_with_resolver(
            &env.state,
            &track,
            Duration::from_secs(2),
            move |prov, id| async move {
                assert_eq!(prov, "yt-mock");
                assert_eq!(id, "track-99");
                Ok(ResolvedTrack {
                    stream_url: "https://media.example.com/stream.m4a".to_string(),
                    quality_hint: Some("flac".to_string()),
                    duration_ms: Some(245_000),
                    headers: Some(headers_for_mock),
                })
            },
        );
        assert!(started);

        match audio_rx.recv_timeout(Duration::from_secs(2)).unwrap() {
            AudioCommand::Load {
                source: crate::audio::TrackSource::Remote(url, headers),
                duration_hint,
                title,
                ..
            } => {
                assert_eq!(url.as_str(), "https://media.example.com/stream.m4a");
                assert_eq!(headers, Some(expected_headers));
                assert_eq!(duration_hint, Some(245_000));
                assert_eq!(title, "Remote rem-async");
            }
            _ => panic!("expected AudioCommand::Load"),
        }

        // Queue track should be updated with resolved URL & metadata, and resolving cleared
        wait_until(Duration::from_secs(2), || {
            if env.state.resolving_track_id.lock().unwrap().is_none() {
                Some(())
            } else {
                None
            }
        });

        {
            let q = env.state.queue.lock().unwrap();
            match &q.tracks[0].source {
                TrackSourceInfo::Remote {
                    stream_url,
                    quality_hint,
                    duration_ms,
                    ..
                } => {
                    assert_eq!(
                        stream_url.as_deref(),
                        Some("https://media.example.com/stream.m4a")
                    );
                    assert_eq!(quality_hint.as_deref(), Some("flac"));
                    assert_eq!(*duration_ms, Some(245_000));
                }
                _ => panic!("expected Remote source"),
            }
        }

        let events = wait_until(Duration::from_secs(2), || {
            let mut collected = Vec::new();
            while let Ok(ev) = env.event_receivers.playback_event_rx.try_recv() {
                collected.push(ev);
            }
            if collected.contains(&PlaybackUiEvent::ResolvingChanged(None)) {
                Some(collected)
            } else {
                None
            }
        });
        assert!(events.contains(&PlaybackUiEvent::ResolvingChanged(Some(
            "rem-async".to_string()
        ))));
        assert!(env.wake_count.load(Ordering::SeqCst) >= 2);

        // Verify DB playback + resolution metrics recorded
        wait_until(Duration::from_secs(2), || {
            let conn = open_read_db(&env.db_path);
            let pb: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM playback_events WHERE provider_id = 'yt-mock' AND source_id = 'track-99'",
                    [],
                    |r| r.get(0),
                )
                .ok()?;
            let res_ok: i64 = conn
                .query_row(
                    "SELECT total_resolutions FROM extension_metrics WHERE provider_id = 'yt-mock'",
                    [],
                    |r| r.get(0),
                )
                .ok()?;
            if pb >= 1 && res_ok >= 1 {
                Some(())
            } else {
                None
            }
        });
    }

    #[test]
    fn test_dropped_audio_rx_returns_early_without_side_effects() {
        // Case A & B: local & pre-resolved remote when audio_rx is already dropped
        {
            let mut env = make_env();
            drop(env.audio_rx.take());
            *env.state.resolving_track_id.lock().unwrap() = Some("sentinel".to_string());

            let local = make_local_track("loc-drop", 201, "/music/drop.mp3");
            assert!(!play_queue_track(&env.state, &local));
            assert_eq!(
                env.state.resolving_track_id.lock().unwrap().as_deref(),
                Some("sentinel")
            );
            assert_eq!(env.wake_count.load(Ordering::SeqCst), 0);
            assert!(drain_ui_events(&env.event_receivers).is_empty());

            let remote = make_remote_track(
                "rem-drop",
                "yt-mock",
                "vid-drop",
                Some("https://cdn.example.com/x.mp3"),
            );
            assert!(!play_queue_track(&env.state, &remote));
            assert_eq!(
                env.state.resolving_track_id.lock().unwrap().as_deref(),
                Some("sentinel")
            );
            assert_eq!(env.wake_count.load(Ordering::SeqCst), 0);
            assert!(drain_ui_events(&env.event_receivers).is_empty());

            std::thread::sleep(Duration::from_millis(50));
            assert_eq!(playback_events_count(&env.db_path), 0);
        }

        // Case C: async remote resolution when audio_rx is dropped before completion
        {
            let mut env = make_env();
            let track = make_remote_track("rem-async-drop", "yt-mock", "vid-async-drop", None);
            env.state
                .queue
                .lock()
                .unwrap()
                .set_queue(vec![track.clone()], 0)
                .unwrap();

            let (gate_tx, gate_rx) = oneshot::channel::<()>();
            let done = Arc::new(AtomicBool::new(false));
            let done_clone = done.clone();

            assert!(play_queue_track_with_resolver(
                &env.state,
                &track,
                Duration::from_secs(2),
                move |_, _| async move {
                    let _ = gate_rx.await;
                    done_clone.store(true, Ordering::SeqCst);
                    Ok(ResolvedTrack {
                        stream_url: "https://cdn.example.com/resolved.mp3".to_string(),
                        quality_hint: None,
                        duration_ms: Some(120_000),
                        headers: None,
                    })
                },
            ));

            // Initial resolving state was emitted synchronously
            assert_eq!(
                drain_ui_events(&env.event_receivers),
                vec![PlaybackUiEvent::ResolvingChanged(Some(
                    "rem-async-drop".to_string()
                ))]
            );
            let wake_after_start = env.wake_count.load(Ordering::SeqCst);
            assert_eq!(wake_after_start, 1);

            // Drop audio_rx while resolution is in flight, then unblock resolver
            drop(env.audio_rx.take());
            let _ = gate_tx.send(());
            wait_until(Duration::from_secs(2), || {
                if done.load(Ordering::SeqCst) {
                    Some(())
                } else {
                    None
                }
            });
            std::thread::sleep(Duration::from_millis(80));

            // Must return early without mutating queue, clearing resolving_track_id, emitting events, or recording DB
            assert_eq!(
                env.state.resolving_track_id.lock().unwrap().as_deref(),
                Some("rem-async-drop")
            );
            assert!(drain_ui_events(&env.event_receivers).is_empty());
            assert_eq!(env.wake_count.load(Ordering::SeqCst), wake_after_start);
            match &env.state.queue.lock().unwrap().tracks[0].source {
                TrackSourceInfo::Remote { stream_url, .. } => assert!(stream_url.is_none()),
                _ => panic!("expected Remote source"),
            }
            assert_eq!(playback_events_count(&env.db_path), 0);
            let conn = open_read_db(&env.db_path);
            let metric_count: i64 = conn
                .query_row("SELECT COUNT(*) FROM extension_metrics", [], |r| r.get(0))
                .unwrap();
            assert_eq!(metric_count, 0);
        }
    }

    #[test]
    fn test_generation_cancellation_guard_and_stop_playback() {
        let mut env = make_env();

        // 1. Slow gen=1 Ok completion superseded by gen=2
        let t1 = make_remote_track("t1", "yt-mock", "id-1", None);
        let t2 = make_remote_track("t2", "yt-mock", "id-2", None);
        env.state
            .queue
            .lock()
            .unwrap()
            .set_queue(vec![t1.clone(), t2.clone()], 0)
            .unwrap();

        let (tx1, rx1) = oneshot::channel::<Result<ResolvedTrack, String>>();
        let (tx2, rx2) = oneshot::channel::<Result<ResolvedTrack, String>>();
        let gen1_started = Arc::new(AtomicBool::new(false));
        let gen1_started_c = gen1_started.clone();
        let gen1_done = Arc::new(AtomicBool::new(false));
        let gen1_done_c = gen1_done.clone();

        assert!(play_queue_track_with_resolver(
            &env.state,
            &t1,
            Duration::from_secs(5),
            move |_, _| async move {
                gen1_started_c.store(true, Ordering::SeqCst);
                let res = rx1.await.unwrap_or_else(|_| Err("dropped".to_string()));
                gen1_done_c.store(true, Ordering::SeqCst);
                res
            },
        ));
        assert_eq!(env.state.playback_generation.load(Ordering::SeqCst), 1);
        assert_eq!(
            env.state.resolving_track_id.lock().unwrap().as_deref(),
            Some("t1")
        );
        // Ensure gen=1 resolver is actually in flight before superseding with gen=2
        wait_until(Duration::from_secs(2), || {
            gen1_started.load(Ordering::SeqCst).then_some(())
        });

        let gen2_started = Arc::new(AtomicBool::new(false));
        let gen2_started_c = gen2_started.clone();
        assert!(play_queue_track_with_resolver(
            &env.state,
            &t2,
            Duration::from_secs(5),
            move |_, _| async move {
                gen2_started_c.store(true, Ordering::SeqCst);
                rx2.await.unwrap_or_else(|_| Err("dropped".to_string()))
            },
        ));
        assert_eq!(env.state.playback_generation.load(Ordering::SeqCst), 2);
        assert_eq!(
            env.state.resolving_track_id.lock().unwrap().as_deref(),
            Some("t2")
        );
        wait_until(Duration::from_secs(2), || {
            gen2_started.load(Ordering::SeqCst).then_some(())
        });
        drain_ui_events(&env.event_receivers);

        // Complete gen=1 with Ok -> must be completely discarded
        tx1.send(Ok(ResolvedTrack {
            stream_url: "https://cdn.example.com/stale1.mp3".to_string(),
            quality_hint: None,
            duration_ms: Some(100_000),
            headers: None,
        }))
        .unwrap();
        wait_until(Duration::from_secs(2), || {
            gen1_done.load(Ordering::SeqCst).then_some(())
        });
        std::thread::sleep(Duration::from_millis(60));

        assert!(env
            .audio_rx
            .as_ref()
            .unwrap()
            .try_recv()
            .is_err());
        assert_eq!(
            env.state.resolving_track_id.lock().unwrap().as_deref(),
            Some("t2")
        );
        assert!(drain_ui_events(&env.event_receivers).is_empty());
        assert_eq!(playback_events_count(&env.db_path), 0);
        match &env.state.queue.lock().unwrap().tracks[0].source {
            TrackSourceInfo::Remote { stream_url, .. } => assert!(stream_url.is_none()),
            _ => panic!("expected Remote"),
        }

        // Complete gen=2 cleanly
        tx2.send(Ok(ResolvedTrack {
            stream_url: "https://cdn.example.com/fresh2.mp3".to_string(),
            quality_hint: None,
            duration_ms: Some(200_000),
            headers: None,
        }))
        .unwrap();
        match env
            .audio_rx
            .as_ref()
            .unwrap()
            .recv_timeout(Duration::from_secs(2))
            .unwrap()
        {
            AudioCommand::Load {
                source: crate::audio::TrackSource::Remote(url, _),
                ..
            } => assert_eq!(url.as_str(), "https://cdn.example.com/fresh2.mp3"),
            _ => panic!("expected gen=2 AudioCommand::Load"),
        }

        // 2. Slow gen=3 Err completion superseded by gen=4
        let (tx3, rx3) = oneshot::channel::<Result<ResolvedTrack, String>>();
        let (tx4, rx4) = oneshot::channel::<Result<ResolvedTrack, String>>();
        let gen3_started = Arc::new(AtomicBool::new(false));
        let gen3_started_c = gen3_started.clone();
        let gen3_done = Arc::new(AtomicBool::new(false));
        let gen3_done_c = gen3_done.clone();

        assert!(play_queue_track_with_resolver(
            &env.state,
            &t1,
            Duration::from_secs(5),
            move |_, _| async move {
                gen3_started_c.store(true, Ordering::SeqCst);
                let res = rx3.await.unwrap_or_else(|_| Err("dropped".to_string()));
                gen3_done_c.store(true, Ordering::SeqCst);
                res
            },
        ));
        wait_until(Duration::from_secs(2), || {
            gen3_started.load(Ordering::SeqCst).then_some(())
        });
        assert!(play_queue_track_with_resolver(
            &env.state,
            &t2,
            Duration::from_secs(5),
            move |_, _| async move { rx4.await.unwrap_or_else(|_| Err("dropped".to_string())) },
        ));
        drain_ui_events(&env.event_receivers);

        tx3.send(Err("stale error should be ignored".to_string()))
            .unwrap();
        wait_until(Duration::from_secs(2), || {
            gen3_done.load(Ordering::SeqCst).then_some(())
        });
        std::thread::sleep(Duration::from_millis(60));

        assert_eq!(
            env.state.resolving_track_id.lock().unwrap().as_deref(),
            Some("t2")
        );
        assert!(drain_ui_events(&env.event_receivers).is_empty());

        // 3. stop_playback bumps generation once & increments pending_stop_acks when audio_rx alive
        let gen_before_stop = env.state.playback_generation.load(Ordering::SeqCst);
        assert!(stop_playback(&env.state));
        let _ = tx4.send(Err("cancelled".to_string()));
        assert_eq!(
            env.state.playback_generation.load(Ordering::SeqCst),
            gen_before_stop + 1
        );
        assert_eq!(env.state.pending_stop_acks.load(Ordering::SeqCst), 1);
        assert_eq!(*env.state.resolving_track_id.lock().unwrap(), None);
        assert!(matches!(
            env.audio_rx
                .as_ref()
                .unwrap()
                .recv_timeout(Duration::from_secs(1))
                .unwrap(),
            AudioCommand::Stop
        ));

        // 4. stop_playback with dropped audio_rx resets pending_stop_acks back to 0
        env.state.pending_stop_acks.store(0, Ordering::SeqCst);
        drop(env.audio_rx.take());
        let gen_before_drop_stop = env.state.playback_generation.load(Ordering::SeqCst);
        assert!(!stop_playback(&env.state));
        assert_eq!(
            env.state.playback_generation.load(Ordering::SeqCst),
            gen_before_drop_stop + 1
        );
        assert_eq!(env.state.pending_stop_acks.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn test_resolve_error_and_timeout_emission() {
        let env = make_env();
        let track = make_remote_track("rem-err", "yt-mock", "err-1", None);

        // Error case
        let err_before = crate::telemetry::error_count();
        let wake_before = env.wake_count.load(Ordering::SeqCst);
        assert!(play_queue_track_with_resolver(
            &env.state,
            &track,
            Duration::from_secs(2),
            |_, _| async { Err("upstream 503 failure".to_string()) },
        ));

        let err_ev = wait_until(Duration::from_secs(2), || {
            drain_ui_events(&env.event_receivers).into_iter().find(|e| {
                matches!(
                    e,
                    PlaybackUiEvent::Error { message, .. } if message.contains("upstream 503 failure")
                )
            })
        });
        assert!(matches!(err_ev, PlaybackUiEvent::Error { title, .. } if title == "Remote rem-err"));
        assert_eq!(*env.state.resolving_track_id.lock().unwrap(), None);
        assert!(env.wake_count.load(Ordering::SeqCst) > wake_before);
        assert!(crate::telemetry::error_count() > err_before);
        assert!(crate::telemetry::get_error_log()
            .iter()
            .any(|e| e.category == "playback" && e.message.contains("upstream 503 failure")));

        wait_until(Duration::from_secs(2), || {
            let conn = open_read_db(&env.db_path);
            let failed: i64 = conn
                .query_row(
                    "SELECT failed_resolutions FROM extension_metrics WHERE provider_id = 'yt-mock'",
                    [],
                    |r| r.get(0),
                )
                .ok()?;
            if failed >= 1 { Some(()) } else { None }
        });

        // Timeout case
        let err_before_to = crate::telemetry::error_count();
        let wake_before_to = env.wake_count.load(Ordering::SeqCst);
        assert!(play_queue_track_with_resolver(
            &env.state,
            &track,
            Duration::from_millis(30),
            |_, _| async {
                tokio::time::sleep(Duration::from_millis(250)).await;
                Ok(ResolvedTrack {
                    stream_url: "https://late.example.com/a.mp3".to_string(),
                    quality_hint: None,
                    duration_ms: None,
                    headers: None,
                })
            },
        ));

        let to_ev = wait_until(Duration::from_secs(2), || {
            drain_ui_events(&env.event_receivers).into_iter().find(|e| {
                matches!(
                    e,
                    PlaybackUiEvent::Error { message, .. } if message.contains("timed out")
                )
            })
        });
        assert!(matches!(to_ev, PlaybackUiEvent::Error { .. }));
        assert_eq!(*env.state.resolving_track_id.lock().unwrap(), None);
        assert!(env.wake_count.load(Ordering::SeqCst) > wake_before_to);
        assert!(crate::telemetry::error_count() > err_before_to);
        assert!(crate::telemetry::get_error_log()
            .iter()
            .any(|e| e.category == "playback" && e.message.contains("timed out")));
        assert!(env.audio_rx.as_ref().unwrap().try_recv().is_err());
    }

    #[test]
    fn test_build_sanitized_search_query_cases() {
        assert_eq!(build_sanitized_search_query("", "Any Artist"), "");
        assert_eq!(build_sanitized_search_query("   \t ", "Any Artist"), "");
        assert_eq!(
            build_sanitized_search_query("Midnight City", "Unknown"),
            "midnight city"
        );
        assert_eq!(
            build_sanitized_search_query("Midnight City", "Unknown Artist"),
            "midnight city"
        );
        assert_eq!(
            build_sanitized_search_query("Midnight City", ""),
            "midnight city"
        );
        assert_eq!(
            build_sanitized_search_query("My Song (Official Video) [HQ]", "Cool Artist - Topic"),
            "my song cool artist"
        );
    }

    #[test]
    fn test_federated_track_waterfall_and_fallback() {
        use crate::providers::TrackResult;

        let env = make_env();
        let audio_rx = env.audio_rx.as_ref().unwrap();

        // Tier 1: Local source with existing temp file plays locally without search/resolve
        let temp_audio = tempfile::NamedTempFile::new().unwrap();
        let temp_path_str = temp_audio.path().to_string_lossy().to_string();
        let tier1_track = FederatedTrack {
            canonical_key: "key-1".to_string(),
            title: "Local Hit".to_string(),
            artist: "Local Artist".to_string(),
            album: None,
            isrc: None,
            cover_art_url: None,
            duration_ms: Some(150_000),
            play_count: 1,
            seed_provenance: None,
            sources: vec![TrackSourceInfo::Local {
                track_id: 501,
                file_path: temp_path_str.clone(),
                album_id: None,
            }],
            liked: false,
        };
        let s_called = Arc::new(AtomicBool::new(false));
        let r_called = Arc::new(AtomicBool::new(false));
        let (sc, rc) = (s_called.clone(), r_called.clone());
        assert!(play_federated_track_with_provider(
            &env.state,
            &tier1_track,
            Duration::from_secs(2),
            Duration::from_secs(2),
            move |_, _| async move {
                sc.store(true, Ordering::SeqCst);
                Ok(vec![])
            },
            move |_, _| async move {
                rc.store(true, Ordering::SeqCst);
                Err("unused".to_string())
            },
        ));
        assert!(!s_called.load(Ordering::SeqCst));
        assert!(!r_called.load(Ordering::SeqCst));
        match audio_rx.recv_timeout(Duration::from_secs(1)).unwrap() {
            AudioCommand::Load {
                source: crate::audio::TrackSource::Local(p),
                ..
            } => assert_eq!(p, temp_audio.path()),
            _ => panic!("expected Tier 1 local AudioCommand::Load"),
        }

        // Tier 2: Missing local file + non-`::` Remote source uses Remote source & calls resolve
        let tier2_track = FederatedTrack {
            canonical_key: "key-2".to_string(),
            title: "Remote Hit".to_string(),
            artist: "Remote Artist".to_string(),
            album: None,
            isrc: None,
            cover_art_url: None,
            duration_ms: Some(190_000),
            play_count: 1,
            seed_provenance: None,
            sources: vec![
                TrackSourceInfo::Local {
                    track_id: 502,
                    file_path: "/nonexistent/path/missing.flac".to_string(),
                    album_id: None,
                },
                TrackSourceInfo::Remote {
                    provider_id: "yt-tier2".to_string(),
                    remote_track_id: "tier2-id".to_string(),
                    stream_url: None,
                    quality_hint: None,
                    cover_art_url: None,
                    duration_ms: Some(190_000),
                },
            ],
            liked: false,
        };
        let s2_called = Arc::new(AtomicBool::new(false));
        let s2c = s2_called.clone();
        assert!(play_federated_track_with_provider(
            &env.state,
            &tier2_track,
            Duration::from_secs(2),
            Duration::from_secs(2),
            move |_, _| async move {
                s2c.store(true, Ordering::SeqCst);
                Ok(vec![])
            },
            move |prov, id| async move {
                assert_eq!(prov, "yt-tier2");
                assert_eq!(id, "tier2-id");
                Ok(ResolvedTrack {
                    stream_url: "https://cdn.example.com/tier2.mp3".to_string(),
                    quality_hint: None,
                    duration_ms: None,
                    headers: None,
                })
            },
        ));
        assert!(!s2_called.load(Ordering::SeqCst));
        match audio_rx.recv_timeout(Duration::from_secs(2)).unwrap() {
            AudioCommand::Load {
                source: crate::audio::TrackSource::Remote(url, _),
                ..
            } => assert_eq!(url.as_str(), "https://cdn.example.com/tier2.mp3"),
            _ => panic!("expected Tier 2 remote AudioCommand::Load"),
        }

        // Tier 3a: Missing local + `::` remote ID + fallback enabled + custom default provider
        set_db_setting(&env, "remote_streaming_fallback", "true");
        set_db_setting(&env, "default_remote_provider", "custom-wasm");

        let tier3_track = FederatedTrack {
            canonical_key: "key-3".to_string(),
            title: "Fallback Song (Official Video)".to_string(),
            artist: "Fallback Artist - Topic".to_string(),
            album: Some("Fallback Album".to_string()),
            isrc: None,
            cover_art_url: None,
            duration_ms: Some(210_000),
            play_count: 1,
            seed_provenance: None,
            sources: vec![
                TrackSourceInfo::Local {
                    track_id: 503,
                    file_path: "/nonexistent/missing2.mp3".to_string(),
                    album_id: None,
                },
                TrackSourceInfo::Remote {
                    provider_id: "yt-wasm".to_string(),
                    remote_track_id: "artist::title".to_string(),
                    stream_url: None,
                    quality_hint: None,
                    cover_art_url: None,
                    duration_ms: None,
                },
            ],
            liked: false,
        };

        let mut hdrs = HashMap::new();
        hdrs.insert("Referer".to_string(), "https://example.com".to_string());
        let hdrs_clone = hdrs.clone();

        assert!(play_federated_track_with_provider(
            &env.state,
            &tier3_track,
            Duration::from_secs(2),
            Duration::from_secs(2),
            move |prov, query| async move {
                assert_eq!(prov, "custom-wasm");
                assert_eq!(query, "fallback song fallback artist");
                Ok(vec![
                    TrackResult {
                        id: "   ".to_string(),
                        title: "Skip empty".to_string(),
                        artist: "A".to_string(),
                        album: None,
                        cover_art_url: None,
                        stream_url: None,
                        quality_hint: None,
                        duration_ms: None,
                        isrc: None,
                        plays: None,
                        provider_id: None,
                    },
                    TrackResult {
                        id: "bad::candidate".to_string(),
                        title: "Skip ::".to_string(),
                        artist: "A".to_string(),
                        album: None,
                        cover_art_url: None,
                        stream_url: None,
                        quality_hint: None,
                        duration_ms: None,
                        isrc: None,
                        plays: None,
                        provider_id: None,
                    },
                    TrackResult {
                        id: "valid-cand-1".to_string(),
                        title: "Fallback Song".to_string(),
                        artist: "Fallback Artist".to_string(),
                        album: None,
                        cover_art_url: Some("https://img.example.com/fb.jpg".to_string()),
                        stream_url: None,
                        quality_hint: None,
                        duration_ms: Some(212_000),
                        isrc: None,
                        plays: None,
                        provider_id: None,
                    },
                ])
            },
            move |prov, id| async move {
                assert_eq!(prov, "custom-wasm");
                assert_eq!(id, "valid-cand-1");
                Ok(ResolvedTrack {
                    stream_url: "https://cdn.example.com/fallback.opus".to_string(),
                    quality_hint: Some("opus".to_string()),
                    duration_ms: Some(212_000),
                    headers: Some(hdrs_clone),
                })
            },
        ));

        match audio_rx.recv_timeout(Duration::from_secs(2)).unwrap() {
            AudioCommand::Load {
                source: crate::audio::TrackSource::Remote(url, headers),
                duration_hint,
                ..
            } => {
                assert_eq!(url.as_str(), "https://cdn.example.com/fallback.opus");
                assert_eq!(headers, Some(hdrs));
                assert_eq!(duration_hint, Some(212_000));
            }
            _ => panic!("expected Tier 3 AudioCommand::Load"),
        }

        wait_until(Duration::from_secs(2), || {
            let conn = open_read_db(&env.db_path);
            let count: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM playback_events WHERE provider_id = 'custom-wasm' AND source_id = 'valid-cand-1'",
                    [],
                    |r| r.get(0),
                )
                .ok()?;
            if count >= 1 { Some(()) } else { None }
        });

        // Tier 3b: Pre-resolved stream_url in search result skips resolver
        let r3b_called = Arc::new(AtomicBool::new(false));
        let r3b_c = r3b_called.clone();
        assert!(play_federated_track_with_provider(
            &env.state,
            &tier3_track,
            Duration::from_secs(2),
            Duration::from_secs(2),
            |_, _| async {
                Ok(vec![TrackResult {
                    id: "direct-cand".to_string(),
                    title: "Direct".to_string(),
                    artist: "Artist".to_string(),
                    album: None,
                    cover_art_url: None,
                    stream_url: Some("https://cdn.example.com/direct.mp3".to_string()),
                    quality_hint: None,
                    duration_ms: Some(123_000),
                    isrc: None,
                    plays: None,
                    provider_id: Some("override-prov".to_string()),
                }])
            },
            move |_, _| async move {
                r3b_c.store(true, Ordering::SeqCst);
                Err("resolver must be skipped".to_string())
            },
        ));
        match audio_rx.recv_timeout(Duration::from_secs(2)).unwrap() {
            AudioCommand::Load {
                source: crate::audio::TrackSource::Remote(url, headers),
                ..
            } => {
                assert_eq!(url.as_str(), "https://cdn.example.com/direct.mp3");
                assert!(headers.is_none());
            }
            _ => panic!("expected direct AudioCommand::Load"),
        }
        assert!(!r3b_called.load(Ordering::SeqCst));

        // Tier 3c: Invalid pre-resolved URL emits error without mutating queue
        env.state.queue.lock().unwrap().clear().unwrap();
        drain_ui_events(&env.event_receivers);
        assert!(play_federated_track_with_provider(
            &env.state,
            &tier3_track,
            Duration::from_secs(2),
            Duration::from_secs(2),
            |_, _| async {
                Ok(vec![TrackResult {
                    id: "bad-url-cand".to_string(),
                    title: "Bad".to_string(),
                    artist: "Artist".to_string(),
                    album: None,
                    cover_art_url: None,
                    stream_url: Some("not a valid url".to_string()),
                    quality_hint: None,
                    duration_ms: None,
                    isrc: None,
                    plays: None,
                    provider_id: None,
                }])
            },
            |_, _| async { Err("unused".to_string()) },
        ));
        let bad_url_ev = wait_until(Duration::from_secs(2), || {
            drain_ui_events(&env.event_receivers)
                .into_iter()
                .find(|e| matches!(e, PlaybackUiEvent::Error { .. }))
        });
        assert!(matches!(bad_url_ev, PlaybackUiEvent::Error { message, .. } if message.contains("Invalid stream URL")));
        assert_eq!(env.state.queue.lock().unwrap().length(), 0);
        assert_eq!(*env.state.resolving_track_id.lock().unwrap(), None);

        // Tier 3d: remote_streaming_fallback = false emits error without calling search or resolve
        set_db_setting(&env, "remote_streaming_fallback", "false");
        drain_ui_events(&env.event_receivers);
        let s3d_called = Arc::new(AtomicBool::new(false));
        let r3d_called = Arc::new(AtomicBool::new(false));
        let (s3dc, r3dc) = (s3d_called.clone(), r3d_called.clone());
        assert!(play_federated_track_with_provider(
            &env.state,
            &tier3_track,
            Duration::from_secs(2),
            Duration::from_secs(2),
            move |_, _| async move {
                s3dc.store(true, Ordering::SeqCst);
                Ok(vec![])
            },
            move |_, _| async move {
                r3dc.store(true, Ordering::SeqCst);
                Err("unused".to_string())
            },
        ));
        let disabled_ev = wait_until(Duration::from_secs(2), || {
            drain_ui_events(&env.event_receivers)
                .into_iter()
                .find(|e| matches!(e, PlaybackUiEvent::Error { .. }))
        });
        assert!(matches!(
            disabled_ev,
            PlaybackUiEvent::Error { message, .. } if message.contains("fallback is disabled")
        ));
        assert!(!s3d_called.load(Ordering::SeqCst));
        assert!(!r3d_called.load(Ordering::SeqCst));
        assert_eq!(*env.state.resolving_track_id.lock().unwrap(), None);
    }

    #[test]
    fn test_skip_next_and_skip_prev_resolve_remote_tracks() {
        let env = make_env();
        let t1 = make_remote_track("skip-1", "yt-mock", "rem-id-1", None);
        let t2 = make_remote_track("skip-2", "yt-mock", "rem-id-2", None);
        env.state
            .queue
            .lock()
            .unwrap()
            .set_queue(vec![t1, t2], 0)
            .unwrap();

        // Advance to skip-2 -> triggers async resolution for skip-2
        assert!(skip_next_in_queue(&env.state));
        assert_eq!(env.state.queue.lock().unwrap().current_position, 1);
        let mut next_events = Vec::new();
        wait_until(Duration::from_secs(2), || {
            next_events.extend(drain_ui_events(&env.event_receivers));
            if next_events.iter().any(|e| {
                matches!(e, PlaybackUiEvent::ResolvingChanged(Some(id)) if id == "skip-2")
            }) && next_events.iter().any(|e| matches!(e, PlaybackUiEvent::Error { .. }))
            {
                Some(())
            } else {
                None
            }
        });
        assert!(next_events.contains(&PlaybackUiEvent::ResolvingChanged(Some(
            "skip-2".to_string()
        ))));

        // Rewind to skip-1 -> triggers async resolution for skip-1
        assert!(skip_prev_in_queue(&env.state));
        assert_eq!(env.state.queue.lock().unwrap().current_position, 0);
        let mut prev_events = Vec::new();
        wait_until(Duration::from_secs(2), || {
            prev_events.extend(drain_ui_events(&env.event_receivers));
            if prev_events.iter().any(|e| {
                matches!(e, PlaybackUiEvent::ResolvingChanged(Some(id)) if id == "skip-1")
            }) && prev_events.iter().any(|e| matches!(e, PlaybackUiEvent::Error { .. }))
            {
                Some(())
            } else {
                None
            }
        });
        assert!(prev_events.contains(&PlaybackUiEvent::ResolvingChanged(Some(
            "skip-1".to_string()
        ))));

        // At start with RepeatMode::Off, skip_prev returns false
        assert!(!skip_prev_in_queue(&env.state));
    }

    #[test]
    fn test_canonical_song_to_source_and_queue_track() {
        use crate::db::queries::CanonicalSong;

        let local_song = CanonicalSong {
            id: 1,
            canonical_key: "artist::local".to_string(),
            title: "Local Track".to_string(),
            artist: "Artist".to_string(),
            album: Some("Album".to_string()),
            cover_art_url: None,
            play_count: 3,
            last_played_at: None,
            liked: true,
            local_track_id: Some(42),
            local_file_path: Some("/music/track.flac".to_string()),
            last_provider_id: "local".to_string(),
            last_source_id: "42".to_string(),
            duration_ms: Some(180_000),
        };
        let local_qt = canonical_song_to_queue_track(&local_song);
        assert!(matches!(
            local_qt.source,
            TrackSourceInfo::Local { track_id: 42, ref file_path, .. } if file_path == "/music/track.flac"
        ));

        let remote_song = CanonicalSong {
            id: 2,
            canonical_key: "artist::remote".to_string(),
            title: "Remote Track".to_string(),
            artist: "Artist".to_string(),
            album: None,
            cover_art_url: Some("https://img.example/a.jpg".to_string()),
            play_count: 1,
            last_played_at: None,
            liked: true,
            local_track_id: None,
            local_file_path: None,
            last_provider_id: "youtube-wasm".to_string(),
            last_source_id: "vid-99".to_string(),
            duration_ms: Some(210_000),
        };
        let remote_qt = canonical_song_to_queue_track(&remote_song);
        assert!(matches!(
            remote_qt.source,
            TrackSourceInfo::Remote {
                ref provider_id,
                ref remote_track_id,
                stream_url: None,
                duration_ms: Some(210_000),
                ..
            } if provider_id == "youtube-wasm" && remote_track_id == "vid-99"
        ));

        // Orphaned local track (no file_path, provider == "local") must NOT emit a Remote source with numeric ID
        let orphaned_local = CanonicalSong {
            local_file_path: None,
            ..local_song
        };
        assert!(canonical_song_to_source(&orphaned_local, None).is_none());
        let orphaned_qt = canonical_song_to_queue_track(&orphaned_local);
        assert!(matches!(
            orphaned_qt.source,
            TrackSourceInfo::Local { ref file_path, .. } if file_path.is_empty()
        ));
        let orphaned_fed = canonical_song_to_federated_track(&orphaned_local, None);
        assert!(orphaned_fed.sources.is_empty());

        // Invalid canonical-key-like remote source ID is rejected
        let bad_remote = CanonicalSong {
            last_source_id: "artist::title".to_string(),
            ..remote_song
        };
        assert!(canonical_song_to_source(&bad_remote, None).is_none());
    }

    #[test]
    fn test_playback_facade_queue_operations() {
        let env = make_env();
        let t1 = make_local_track("id-1", 1, "/tmp/a.flac");
        let t2 = make_local_track("id-2", 2, "/tmp/b.flac");
        let t3 = make_local_track("id-3", 3, "/tmp/c.flac");

        // play_now replaces queue and plays index 0
        assert!(play_now(&env.state, t1.clone()));
        {
            let q = env.state.queue.lock().unwrap();
            assert_eq!(q.tracks.len(), 1);
            assert_eq!(q.current_position, 0);
            assert_eq!(q.tracks[0].instance_id, "id-1");
        }

        // play_list rejects out-of-bounds start index and emits PlaybackUiEvent::Error
        assert!(!play_list(&env.state, vec![t1.clone(), t2.clone()], 5));
        let events = drain_ui_events(&env.event_receivers);
        assert!(events.iter().any(|e| matches!(e, PlaybackUiEvent::Error { .. })));

        // play_list valid replaces queue and sets cursor
        assert!(play_list(&env.state, vec![t1.clone(), t2.clone(), t3.clone()], 1));
        {
            let q = env.state.queue.lock().unwrap();
            assert_eq!(q.tracks.len(), 3);
            assert_eq!(q.current_position, 1);
        }

        // play_at_instance_id jumps cursor; unknown ID returns false
        assert!(play_at_instance_id(&env.state, "id-3"));
        assert_eq!(env.state.queue.lock().unwrap().current_position, 2);
        assert!(!play_at_instance_id(&env.state, "missing-id"));

        // play_next inserts right after current without jumping
        let t4 = make_local_track("id-4", 4, "/tmp/d.flac");
        assert!(play_next(&env.state, t4));
        {
            let q = env.state.queue.lock().unwrap();
            assert_eq!(q.tracks.len(), 4);
            assert_eq!(q.current_position, 2);
            assert_eq!(q.tracks[3].instance_id, "id-4");
        }

        // play_single_track honors AppState track_click_behavior ("append" vs "clear" vs "interrupt")
        env.state.set_track_click_behavior("append");
        let t5 = make_local_track("id-5", 5, "/tmp/e.flac");
        assert!(play_single_track(&env.state, t5));
        {
            let q = env.state.queue.lock().unwrap();
            assert_eq!(q.tracks.len(), 5);
            assert_eq!(q.tracks[4].instance_id, "id-5");
            assert_eq!(q.current_position, 2);
        }

        env.state.set_track_click_behavior("interrupt");
        let t6 = make_local_track("id-6", 6, "/tmp/f.flac");
        assert!(play_single_track(&env.state, t6));
        {
            let q = env.state.queue.lock().unwrap();
            assert_eq!(q.tracks[q.current_position].instance_id, "id-6");
        }

        env.state.set_track_click_behavior("clear");
        let t7 = make_local_track("id-7", 7, "/tmp/g.flac");
        assert!(play_single_track(&env.state, t7));
        {
            let q = env.state.queue.lock().unwrap();
            assert_eq!(q.tracks.len(), 1);
            assert_eq!(q.tracks[0].instance_id, "id-7");
        }

        // queue mutations
        assert!(play_list(&env.state, vec![t1, t2, t3], 0));
        assert!(reorder_queue(&env.state, 2, 0).is_ok());
        assert_eq!(env.state.queue.lock().unwrap().tracks[0].instance_id, "id-3");
        assert!(remove_from_queue(&env.state, "id-2").is_ok());
        assert_eq!(env.state.queue.lock().unwrap().tracks.len(), 2);
        assert!(set_shuffle(&env.state, true).is_ok());
        assert!(reshuffle_queue(&env.state).is_ok());
        assert_eq!(cycle_repeat_mode(&env.state), crate::queue::RepeatMode::All);
        assert_eq!(cycle_repeat_mode(&env.state), crate::queue::RepeatMode::One);
        assert!(cycle_repeat_mode(&env.state) == crate::queue::RepeatMode::Off);
        clear_queue(&env.state);
        assert!(env.state.queue.lock().unwrap().tracks.is_empty());
    }

    #[test]
    fn test_track_advance_end_completion_and_keep_playing() {
        let env = make_env();
        let t1 = make_local_track("id-1", 1, "/tmp/a.flac");
        let t2 = make_local_track("id-2", 2, "/tmp/b.flac");
        let t3 = make_local_track("id-3", 3, "/tmp/c.flac");

        // Starting a list immediately sends AudioCommand::Load and pre-buffers AudioCommand::QueueNext
        assert!(play_list(&env.state, vec![t1.clone(), t2.clone(), t3.clone()], 0));
        let mut saw_load = false;
        let mut saw_queue_next = false;
        if let Some(ref rx) = env.audio_rx {
            while let Ok(cmd) = rx.try_recv() {
                match cmd {
                    AudioCommand::Load { .. } => saw_load = true,
                    AudioCommand::QueueNext { .. } => saw_queue_next = true,
                    _ => {}
                }
            }
        }
        assert!(saw_load, "expected AudioCommand::Load");
        assert!(saw_queue_next, "expected AudioCommand::QueueNext for track 2");

        // on_track_advanced advances cursor from 0 -> 1 and pre-buffers track 3
        on_track_advanced(&env.state);
        assert_eq!(env.state.queue.lock().unwrap().current_position, 1);
        let mut saw_next_after_adv = false;
        if let Some(ref rx) = env.audio_rx {
            while let Ok(cmd) = rx.try_recv() {
                if matches!(cmd, AudioCommand::QueueNext { .. }) {
                    saw_next_after_adv = true;
                }
            }
        }
        assert!(saw_next_after_adv, "expected QueueNext for track 3");

        // on_track_ended advances from 1 -> 2 and sends Load
        env.state.set_autoplay(false);
        on_track_ended(&env.state);
        assert_eq!(env.state.queue.lock().unwrap().current_position, 2);

        // Completion behavior: pause_end leaves cursor at last track
        env.state.set_queue_completion_behavior("pause_end");
        on_track_ended(&env.state);
        assert_eq!(env.state.queue.lock().unwrap().current_position, 2);

        // Completion behavior: retain_stopped resets cursor to 0
        env.state.set_queue_completion_behavior("retain_stopped");
        on_track_ended(&env.state);
        assert_eq!(env.state.queue.lock().unwrap().current_position, 0);

        // RepeatMode::One keeps playing the current track on end
        env.state.queue.lock().unwrap().repeat_mode = crate::queue::RepeatMode::One;
        on_track_ended(&env.state);
        assert_eq!(env.state.queue.lock().unwrap().current_position, 0);
        env.state.queue.lock().unwrap().repeat_mode = crate::queue::RepeatMode::Off;

        // keep_playing_on_queue_clear keeps active track at index 0
        env.state.set_keep_playing_on_queue_clear(true);
        env.state.queue.lock().unwrap().current_position = 1;
        clear_queue(&env.state);
        {
            let q = env.state.queue.lock().unwrap();
            assert_eq!(q.tracks.len(), 1);
            assert_eq!(q.current_position, 0);
            assert_eq!(q.tracks[0].instance_id, "id-2");
        }

        // collapse_idle clears queue at terminus
        env.state.set_keep_playing_on_queue_clear(false);
        env.state.set_queue_completion_behavior("collapse_idle");
        on_track_ended(&env.state);
        assert!(env.state.queue.lock().unwrap().tracks.is_empty());
    }

    #[test]
    fn test_queue_notices_and_clear_restore_undo() {
        let env = make_env();
        let t1 = make_local_track("u-1", 1, "/tmp/1.flac");
        let t2 = make_local_track("u-2", 2, "/tmp/2.flac");
        let t3 = make_local_track("u-3", 3, "/tmp/3.flac");

        assert!(play_now(&env.state, t1));
        assert!(enqueue_end(&env.state, t2));
        assert!(play_next(&env.state, t3));

        let notices: Vec<String> = drain_ui_events(&env.event_receivers)
            .into_iter()
            .filter_map(|e| match e {
                PlaybackUiEvent::Notice(msg) => Some(msg),
                _ => None,
            })
            .collect();
        assert_eq!(notices.len(), 2);
        assert!(notices[0].contains("Added"));
        assert!(notices[1].contains("next"));

        clear_queue(&env.state);
        assert!(env.state.queue.lock().unwrap().tracks.is_empty());

        let cleared = drain_ui_events(&env.event_receivers)
            .into_iter()
            .find_map(|e| match e {
                PlaybackUiEvent::QueueCleared {
                    previous_tracks,
                    previous_position,
                } => Some((previous_tracks, previous_position)),
                _ => None,
            })
            .expect("expected QueueCleared event");
        assert_eq!(cleared.0.len(), 3);
        assert!(restore_queue(&env.state, cleared.0, cleared.1));
        assert_eq!(env.state.queue.lock().unwrap().tracks.len(), 3);
    }
}
