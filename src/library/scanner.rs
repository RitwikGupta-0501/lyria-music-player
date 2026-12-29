use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::{MetadataOptions, StandardTagKey};
use symphonia::core::probe::Hint;
use tokio::sync::oneshot;
use walkdir::WalkDir;

use crate::db::{DbRequest, TrackData};
use crate::{providers, AppState, LocalTrack};

/// Check if a lowercase file extension is supported by the local library scanner.
#[inline]
pub fn is_supported_audio_extension(ext: &str) -> bool {
    matches!(ext, "mp3" | "flac" | "wav" | "m4a" | "ogg" | "opus")
}

pub fn fuzzy_match_tracks(
    local_track: LocalTrack,
    remote_tracks: Vec<providers::TrackResult>,
) -> Vec<providers::TrackResult> {
    let mut matches = Vec::new();
    let local_title = local_track.title.to_lowercase();
    let local_artist = local_track.artist.unwrap_or_default().to_lowercase();

    for remote in remote_tracks {
        let remote_title = remote.title.to_lowercase();
        let remote_artist = remote.artist.to_lowercase();

        let title_sim = strsim::jaro_winkler(&local_title, &remote_title);
        let artist_sim = strsim::jaro_winkler(&local_artist, &remote_artist);

        if title_sim > 0.85 && artist_sim > 0.85 {
            matches.push(remote);
        }
    }
    matches
}

fn extract_album_cover_to_cache(
    entry_path: &std::path::Path,
    artwork_dir: &std::path::Path,
    album_key: &str,
) -> Option<String> {
    use lofty::file::TaggedFileExt;
    use sha2::{Digest, Sha256};

    let mut file = std::fs::File::open(entry_path).ok()?;
    let tagged = lofty::probe::Probe::new(&mut file)
        .guess_file_type()
        .ok()?
        .read()
        .ok()?;
    let tag = tagged.primary_tag().or_else(|| tagged.first_tag())?;
    let pic = tag.pictures().first()?;
    let ext = match pic.mime_type() {
        Some(lofty::picture::MimeType::Png) => "png",
        _ => "jpg",
    };

    let mut hasher = Sha256::new();
    hasher.update(album_key.as_bytes());
    let digest = hasher.finalize();
    let short_hex: String = digest.iter().take(8).map(|b| format!("{:02x}", b)).collect();
    let dest_path = artwork_dir.join(format!("album_{short_hex}.{ext}"));
    if !dest_path.exists() {
        std::fs::create_dir_all(artwork_dir).ok()?;
        std::fs::write(&dest_path, pic.data()).ok()?;
    }
    Some(dest_path.to_string_lossy().into_owned())
}

pub async fn scan_local_directory(state: &AppState, path: String) -> Result<usize, String> {
    let path_clone = path.clone();
    let artwork_dir = crate::get_lyria_data_dir()
        .ok()
        .map(|d| crate::get_artwork_cache_dir(&d));

    let tracks = tokio::task::spawn_blocking(move || {
        let mut found_tracks = Vec::new();
        let mut extracted_album_covers: std::collections::HashMap<String, Option<String>> =
            std::collections::HashMap::new();
        let cleaner = regex::Regex::new(r"(?i)\s*(?:\[[^\]]*\]|\([^\)]*\))")
            .expect("static regex must compile");

        for entry in WalkDir::new(path_clone).into_iter().filter_map(|e| e.ok()) {
            let entry_path = entry.path();
            if entry_path.is_file() {
                if let Some(ext) = entry_path.extension().and_then(|s| s.to_str()) {
                    let ext = ext.to_lowercase();
                    if is_supported_audio_extension(&ext) {
                        let mut title = entry_path
                            .file_name()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .to_string();
                        let mut artist = None;
                        let mut album = None;
                        let mut genre = None;
                        let mut track_number = None;
                        if let Ok(file) = std::fs::File::open(entry_path) {
                            let mss = MediaSourceStream::new(Box::new(file), Default::default());
                            let mut hint = Hint::new();
                            hint.with_extension(&ext);

                            if let Ok(mut probed) = symphonia::default::get_probe().format(
                                &hint,
                                mss,
                                &FormatOptions::default(),
                                &MetadataOptions::default(),
                            ) {
                                let mut meta_opt = probed.format.metadata().current().cloned();
                                if meta_opt.is_none() {
                                    meta_opt = probed
                                        .metadata
                                        .get()
                                        .as_ref()
                                        .and_then(|m| m.current())
                                        .cloned();
                                }

                                if let Some(metadata) = meta_opt {
                                    for tag in metadata.tags() {
                                        match tag.std_key {
                                            Some(StandardTagKey::TrackTitle) => {
                                                let t = cleaner
                                                    .replace_all(&tag.value.to_string(), "")
                                                    .trim()
                                                    .to_string();
                                                title = if t.is_empty() {
                                                    tag.value.to_string()
                                                } else {
                                                    t
                                                };
                                            }
                                            Some(StandardTagKey::Artist) => {
                                                artist = Some(tag.value.to_string())
                                            }
                                            Some(StandardTagKey::Album) => {
                                                let a = cleaner
                                                    .replace_all(&tag.value.to_string(), "")
                                                    .trim()
                                                    .to_string();
                                                album = Some(if a.is_empty() {
                                                    tag.value.to_string()
                                                } else {
                                                    a
                                                });
                                            }
                                            Some(StandardTagKey::Genre) => {
                                                genre = Some(tag.value.to_string())
                                            }
                                            Some(StandardTagKey::TrackNumber) => {
                                                let val = tag.value.to_string();
                                                if let Ok(num) = val.parse::<i64>() {
                                                    track_number = Some(num);
                                                } else if let Some(num_str) = val.split('/').next()
                                                {
                                                    if let Ok(num) = num_str.parse::<i64>() {
                                                        track_number = Some(num);
                                                    }
                                                }
                                            }
                                            _ => {}
                                        }
                                    }
                                }
                            }
                        }

                        let cover_art_path = artwork_dir.as_deref().and_then(|dir| {
                            let alb_key = format!(
                                "{}::{}",
                                album.as_deref().unwrap_or("Unknown Album").trim().to_lowercase(),
                                artist.as_deref().unwrap_or("Unknown Artist").trim().to_lowercase()
                            );
                            if let Some(cached) = extracted_album_covers.get(&alb_key) {
                                return cached.clone();
                            }
                            let extracted = extract_album_cover_to_cache(entry_path, dir, &alb_key);
                            extracted_album_covers.insert(alb_key, extracted.clone());
                            extracted
                        });

                        found_tracks.push(TrackData {
                            title,
                            artist,
                            album,
                            genre,
                            track_number,
                            file_path: entry_path.to_string_lossy().to_string(),
                            cover_art_path,
                        });
                    }
                }
            }
        }
        found_tracks
    })
    .await
    .map_err(|e| e.to_string())?;

    let (tx, rx) = oneshot::channel();
    state
        .db_tx
        .send(DbRequest::InsertTracks { tracks, resp: tx })
        .map_err(|e| e.to_string())?;
    rx.await.map_err(|e| e.to_string())?
}
