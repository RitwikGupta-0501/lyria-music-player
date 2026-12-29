
pub fn mood_affinity_clause(mood: Option<&str>) -> &'static str {
    match mood {
        Some(m) => match m.trim().to_lowercase().as_str() {
            "deep focus" | "focus" => {
                " AND (LOWER(st.title) LIKE '%focus%' OR LOWER(st.title) LIKE '%ambient%' OR LOWER(st.title) LIKE '%lofi%' OR LOWER(st.title) LIKE '%piano%' OR LOWER(st.title) LIKE '%instrumental%' OR LOWER(st.title) LIKE '%chill%' OR LOWER(st.artist) LIKE '%tycho%' OR LOWER(st.artist) LIKE '%bonobo%' OR LOWER(st.artist) LIKE '%eno%' OR LOWER(st.artist) LIKE '%hopkins%' OR LOWER(st.artist) LIKE '%richter%' OR (strftime('%H', st.last_played_at) >= '09' AND strftime('%H', st.last_played_at) <= '17'))"
            }
            "relax & chill" | "relax" | "chill" => {
                " AND (LOWER(st.title) LIKE '%acoustic%' OR LOWER(st.title) LIKE '%folk%' OR LOWER(st.title) LIKE '%mellow%' OR LOWER(st.title) LIKE '%chill%' OR LOWER(st.title) LIKE '%soul%' OR LOWER(st.title) LIKE '%unwind%' OR LOWER(st.artist) LIKE '%lumineers%' OR LOWER(st.artist) LIKE '%vance joy%' OR LOWER(st.artist) LIKE '%mumford%' OR LOWER(st.artist) LIKE '%lord huron%' OR LOWER(st.artist) LIKE '%khruangbin%' OR (strftime('%H', st.last_played_at) >= '17' AND strftime('%H', st.last_played_at) <= '22'))"
            }
            "energy & drive" | "energy" | "drive" => {
                " AND (LOWER(st.title) LIKE '%energy%' OR LOWER(st.title) LIKE '%drive%' OR LOWER(st.title) LIKE '%pop%' OR LOWER(st.title) LIKE '%rock%' OR LOWER(st.title) LIKE '%beat%' OR LOWER(st.title) LIKE '%sun%' OR LOWER(st.artist) LIKE '%onerepublic%' OR LOWER(st.artist) LIKE '%coldplay%' OR LOWER(st.artist) LIKE '%dragons%' OR LOWER(st.artist) LIKE '%weeknd%' OR LOWER(st.artist) LIKE '%daft%' OR (strftime('%H', st.last_played_at) >= '06' AND strftime('%H', st.last_played_at) <= '12'))"
            }
            "late night drift" | "late night" | "night" => {
                " AND (LOWER(st.title) LIKE '%night%' OR LOWER(st.title) LIKE '%midnight%' OR LOWER(st.title) LIKE '%drift%' OR LOWER(st.title) LIKE '%dark%' OR LOWER(st.title) LIKE '%wave%' OR LOWER(st.title) LIKE '%star%' OR LOWER(st.artist) LIKE '%kendrick%' OR LOWER(st.artist) LIKE '%metro boomin%' OR LOWER(st.artist) LIKE '%sza%' OR LOWER(st.artist) LIKE '%travis%' OR LOWER(st.artist) LIKE '%ocean%' OR (strftime('%H', st.last_played_at) >= '22' OR strftime('%H', st.last_played_at) <= '05'))"
            }
            "commute" => {
                " AND (st.play_count >= 1 OR st.liked = 1)"
            }
            _ => ""
        },
        None => ""
    }
}
use rusqlite::Result as SqlResult;
use serde::{Serialize, Deserialize};
use rusqlite::Connection;
use crate::{Album, LocalTrack, Playlist};
use super::TrackData;

pub fn get_local_tracks(conn: &Connection, limit: u32, offset: u32) -> Result<Vec<LocalTrack>, String> {
    let mut tracks = Vec::new();
    let mut stmt = conn.prepare("SELECT id, title, artist, album_id, genre, track_number, file_path FROM tracks ORDER BY id LIMIT ?1 OFFSET ?2").map_err(|e| e.to_string())?;
    let track_iter = stmt.query_map([&limit, &offset], |row| {
        Ok(LocalTrack {
            id: row.get(0)?,
            title: row.get(1)?,
            artist: row.get(2)?,
            album_id: row.get(3)?,
            genre: row.get(4)?,
            track_number: row.get(5)?,
            file_path: row.get(6)?,
        })
    }).map_err(|e| e.to_string())?;

    for t in track_iter.flatten() {
        tracks.push(t);
    }
    Ok(tracks)
}

pub fn get_albums(conn: &Connection, limit: u32, offset: u32) -> Result<Vec<Album>, String> {
    let mut albums = Vec::new();
    let mut stmt = conn.prepare("SELECT id, title, artist, cover_art_path FROM albums ORDER BY (CASE WHEN title = 'Unknown Album' THEN 1 ELSE 0 END), artist, title LIMIT ?1 OFFSET ?2").map_err(|e| e.to_string())?;
    let album_iter = stmt.query_map([&limit, &offset], |row| {
        Ok(Album {
            id: row.get(0)?,
            title: row.get(1)?,
            artist: row.get(2)?,
            cover_art_path: row.get(3)?,
        })
    }).map_err(|e| e.to_string())?;

    for a in album_iter.flatten() {
        albums.push(a);
    }
    Ok(albums)
}


pub fn get_recent_albums(conn: &Connection, limit: u32) -> Result<Vec<Album>, String> {
    let mut albums = Vec::new();
    let mut stmt = conn.prepare("SELECT id, title, artist, cover_art_path FROM albums WHERE title != 'Unknown Album' ORDER BY id DESC LIMIT ?1").map_err(|e| e.to_string())?;
    let album_iter = stmt.query_map([&limit], |row| {
        Ok(Album {
            id: row.get(0)?,
            title: row.get(1)?,
            artist: row.get(2)?,
            cover_art_path: row.get(3)?,
        })
    }).map_err(|e| e.to_string())?;

    for a in album_iter.flatten() {
        albums.push(a);
    }
    Ok(albums)
}

pub fn get_album_tracks(conn: &Connection, album_id: i64, limit: u32, offset: u32) -> Result<Vec<LocalTrack>, String> {
    let mut tracks = Vec::new();
    let mut stmt = conn.prepare("SELECT id, title, artist, album_id, genre, track_number, file_path FROM tracks WHERE album_id = ?1 ORDER BY track_number LIMIT ?2 OFFSET ?3").map_err(|e| e.to_string())?;
    let track_iter = stmt.query_map([&album_id, &(limit as i64), &(offset as i64)], |row| {
        Ok(LocalTrack {
            id: row.get(0)?,
            title: row.get(1)?,
            artist: row.get(2)?,
            album_id: row.get(3)?,
            genre: row.get(4)?,
            track_number: row.get(5)?,
            file_path: row.get(6)?,
        })
    }).map_err(|e| e.to_string())?;

    for t in track_iter.flatten() {
        tracks.push(t);
    }
    Ok(tracks)
}

pub fn get_playlists(conn: &Connection, limit: u32, offset: u32) -> Result<Vec<Playlist>, String> {
    let mut playlists = Vec::new();
    let mut stmt = conn.prepare("SELECT id, name FROM playlists ORDER BY created_at LIMIT ?1 OFFSET ?2").map_err(|e| e.to_string())?;
    let playlist_iter = stmt.query_map([&limit, &offset], |row| {
        Ok(Playlist {
            id: row.get(0)?,
            name: row.get(1)?,
        })
    }).map_err(|e| e.to_string())?;

    for p in playlist_iter.flatten() {
        playlists.push(p);
    }
    Ok(playlists)
}

pub fn save_queue_as_playlist(
    conn: &mut Connection,
    name: &str,
    tracks: &[crate::queue::QueueTrack],
) -> Result<i64, String> {
    if name.trim().is_empty() {
        return Err("Playlist name cannot be empty".to_string());
    }

    let tx = conn.transaction().map_err(|e| e.to_string())?;

    tx.execute("INSERT INTO playlists (name) VALUES (?1)", [name.trim()])
        .map_err(|e| format!("Failed to create playlist: {}", e))?;
    let playlist_id = tx.last_insert_rowid();

    let mut get_track_stmt = tx.prepare("SELECT id FROM tracks WHERE file_path = ?1").map_err(|e| e.to_string())?;
    let mut insert_track_stmt = tx.prepare("INSERT INTO tracks (title, artist, album_id, track_number, file_path) VALUES (?1, ?2, NULL, ?3, ?4)").map_err(|e| e.to_string())?;
    let mut insert_pt_stmt = tx.prepare("INSERT INTO playlist_tracks (playlist_id, track_id, position) VALUES (?1, ?2, ?3)").map_err(|e| e.to_string())?;

    for (idx, track) in tracks.iter().enumerate() {
        let position = (idx + 1) as i64;
        let track_id = match &track.source {
            crate::queue::TrackSourceInfo::Local { track_id, file_path, .. } => {
                if *track_id > 0 {
                    *track_id
                } else {
                    get_track_stmt.query_row([file_path], |row| row.get(0)).unwrap_or_else(|_| {
                        let _ = insert_track_stmt.execute(
                            rusqlite::params![&track.title, &track.artist, track.track_number, file_path],
                        );
                        tx.last_insert_rowid()
                    })
                }
            }
            crate::queue::TrackSourceInfo::Remote { provider_id, remote_track_id, .. } => {
                let uri = format!("remote://{}/{}", provider_id, remote_track_id);
                get_track_stmt.query_row([&uri], |row| row.get(0)).unwrap_or_else(|_| {
                    let _ = insert_track_stmt.execute(
                        rusqlite::params![&track.title, &track.artist, track.track_number, &uri],
                    );
                    tx.last_insert_rowid()
                })
            }
        };

        if track_id > 0 {
            let _ = insert_pt_stmt.execute(
                rusqlite::params![&playlist_id, &track_id, &position],
            );
        }
    }

    drop(get_track_stmt);
    drop(insert_track_stmt);
    drop(insert_pt_stmt);

    tx.commit().map_err(|e| e.to_string())?;
    Ok(playlist_id)
}

pub fn create_playlist(conn: &Connection, name: &str) -> Result<i64, String> {
    conn.execute("INSERT INTO playlists (name) VALUES (?1)", [&name]).map_err(|e| e.to_string())?;
    Ok(conn.last_insert_rowid())
}

pub fn add_to_playlist(conn: &Connection, playlist_id: i64, track_id: i64) -> Result<(), String> {
    let mut stmt = conn.prepare("SELECT COALESCE(MAX(position), 0) FROM playlist_tracks WHERE playlist_id = ?1").map_err(|e| e.to_string())?;
    let max_pos: i64 = stmt.query_row([&playlist_id], |row| row.get(0)).unwrap_or(0);
    
    conn.execute("INSERT INTO playlist_tracks (playlist_id, track_id, position) VALUES (?1, ?2, ?3)", [&playlist_id, &track_id, &(max_pos + 1)]).map_err(|e| e.to_string())?;
    Ok(())
}

pub fn get_playlist_tracks(conn: &Connection, playlist_id: i64, limit: u32, offset: u32) -> Result<Vec<LocalTrack>, String> {
    let mut tracks = Vec::new();
    let mut stmt = conn.prepare("SELECT t.id, t.title, t.artist, t.album_id, t.genre, t.track_number, t.file_path FROM tracks t JOIN playlist_tracks pt ON t.id = pt.track_id WHERE pt.playlist_id = ?1 ORDER BY pt.position LIMIT ?2 OFFSET ?3").map_err(|e| e.to_string())?;
    let track_iter = stmt.query_map([&playlist_id, &(limit as i64), &(offset as i64)], |row| {
        Ok(LocalTrack {
            id: row.get(0)?,
            title: row.get(1)?,
            artist: row.get(2)?,
            album_id: row.get(3)?,
            genre: row.get(4)?,
            track_number: row.get(5)?,
            file_path: row.get(6)?,
        })
    }).map_err(|e| e.to_string())?;

    for t in track_iter.flatten() {
        tracks.push(t);
    }
    Ok(tracks)
}

pub fn remove_from_playlist(conn: &mut Connection, playlist_id: i64, track_id: i64) -> Result<(), String> {
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    
    let position: Option<i64> = tx.query_row(
        "SELECT position FROM playlist_tracks WHERE playlist_id = ?1 AND track_id = ?2",
        [&playlist_id, &track_id],
        |row| row.get(0)
    ).ok();

    if let Some(pos) = position {
        tx.execute(
            "DELETE FROM playlist_tracks WHERE playlist_id = ?1 AND track_id = ?2",
            [&playlist_id, &track_id]
        ).map_err(|e| e.to_string())?;

        tx.execute(
            "UPDATE playlist_tracks SET position = position - 1 WHERE playlist_id = ?1 AND position > ?2",
            [&playlist_id, &pos]
        ).map_err(|e| e.to_string())?;
    }
    
    tx.commit().map_err(|e| e.to_string())?;
    Ok(())
}

pub fn delete_playlist(conn: &Connection, playlist_id: i64) -> Result<(), String> {
    conn.execute("DELETE FROM playlists WHERE id = ?1", [&playlist_id]).map_err(|e| e.to_string())?;
    Ok(())
}

pub fn rename_playlist(conn: &Connection, playlist_id: i64, new_name: &str) -> Result<(), String> {
    conn.execute("UPDATE playlists SET name = ?1 WHERE id = ?2", (new_name, &playlist_id)).map_err(|e| e.to_string())?;
    Ok(())
}

pub fn reorder_playlist_track(conn: &mut Connection, playlist_id: i64, from_pos: i64, to_pos: i64) -> Result<(), String> {
    if from_pos == to_pos {
        return Ok(());
    }

    let tx = conn.transaction().map_err(|e| e.to_string())?;

    tx.execute(
        "UPDATE playlist_tracks SET position = -1 WHERE playlist_id = ?1 AND position = ?2",
        [&playlist_id, &from_pos]
    ).map_err(|e| e.to_string())?;

    if from_pos < to_pos {
        tx.execute(
            "UPDATE playlist_tracks SET position = position - 1 WHERE playlist_id = ?1 AND position > ?2 AND position <= ?3",
            [&playlist_id, &from_pos, &to_pos]
        ).map_err(|e| e.to_string())?;
    } else {
        tx.execute(
            "UPDATE playlist_tracks SET position = position + 1 WHERE playlist_id = ?1 AND position >= ?2 AND position < ?3",
            [&playlist_id, &to_pos, &from_pos]
        ).map_err(|e| e.to_string())?;
    }

    tx.execute(
        "UPDATE playlist_tracks SET position = ?1 WHERE playlist_id = ?2 AND position = -1",
        [&to_pos, &playlist_id]
    ).map_err(|e| e.to_string())?;

    tx.commit().map_err(|e| e.to_string())?;
    Ok(())
}

pub fn clear_local_library(conn: &Connection) -> Result<(), String> {
    conn.execute("DELETE FROM tracks", []).map_err(|e| e.to_string())?;
    conn.execute("DELETE FROM albums", []).map_err(|e| e.to_string())?;
    conn.execute("DELETE FROM playlists", []).map_err(|e| e.to_string())?;
    conn.execute("DELETE FROM playlist_tracks", []).map_err(|e| e.to_string())?;
    Ok(())
}

pub fn get_setting(conn: &Connection, key: &str) -> Result<Option<String>, String> {
    let mut stmt = conn.prepare("SELECT value FROM settings WHERE key = ?1").map_err(|e| e.to_string())?;
    let mut rows = stmt.query([key]).map_err(|e| e.to_string())?;
    if let Ok(Some(row)) = rows.next() {
        let value: String = row.get(0).map_err(|e| e.to_string())?;
        return Ok(Some(value));
    }
    Ok(None)
}

pub fn get_all_settings(conn: &Connection) -> Result<std::collections::HashMap<String, String>, String> {
    let mut stmt = conn.prepare("SELECT key, value FROM settings").map_err(|e| e.to_string())?;
    let rows = stmt.query_map([], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
    }).map_err(|e| e.to_string())?;

    let mut map = std::collections::HashMap::new();
    for (k, v) in rows.flatten() {
        map.insert(k, v);
    }
    Ok(map)
}

pub fn set_setting(conn: &Connection, key: &str, value: &str) -> Result<(), String> {
    conn.execute(
        "INSERT INTO settings (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = ?2",
        (key, value),
    ).map_err(|e| e.to_string())?;
    Ok(())
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DataCategory {
    LocalLibrary,
    LikedSongs,
    #[serde(alias = "playlists_and_likes")]
    Playlists,
    PlaybackHistory,
    ArtistMetadata,
    ArtworkCache,
    RecommendationAndFeedCache,
    Extensions,
    Settings,
    Queue,
}

fn delete_if_table_exists(tx: &rusqlite::Transaction<'_>, sql: &str) -> Result<(), String> {
    match tx.execute(sql, []) {
        Ok(_) => Ok(()),
        Err(rusqlite::Error::SqliteFailure(_, Some(ref msg))) if msg.contains("no such table") => {
            Ok(())
        }
        Err(e) => Err(e.to_string()),
    }
}

pub fn purge_data(conn: &Connection, categories: &[DataCategory]) -> Result<(), String> {
    let tx = conn.unchecked_transaction().map_err(|e| e.to_string())?;

    for category in categories {
        match category {
            DataCategory::LocalLibrary => {
                delete_if_table_exists(&tx, "DELETE FROM tracks")?;
                delete_if_table_exists(&tx, "DELETE FROM albums")?;
                delete_if_table_exists(&tx, "UPDATE song_telemetry SET local_track_id = NULL")?;
            }
            DataCategory::LikedSongs => {
                delete_if_table_exists(&tx, "UPDATE song_telemetry SET liked = 0")?;
                delete_if_table_exists(
                    &tx,
                    "DELETE FROM song_telemetry WHERE liked = 0 AND play_count = 0",
                )?;
            }
            DataCategory::Playlists => {
                delete_if_table_exists(&tx, "DELETE FROM playlist_tracks")?;
                delete_if_table_exists(&tx, "DELETE FROM playlists")?;
                delete_if_table_exists(&tx, "DELETE FROM saved_albums")?;
                delete_if_table_exists(&tx, "DELETE FROM saved_playlists")?;
            }
            DataCategory::PlaybackHistory => {
                delete_if_table_exists(&tx, "DELETE FROM playback_events")?;
                delete_if_table_exists(&tx, "UPDATE song_telemetry SET play_count = 0")?;
                delete_if_table_exists(&tx, "DELETE FROM song_telemetry WHERE liked = 0")?;
            }
            DataCategory::ArtistMetadata => {
                delete_if_table_exists(&tx, "DELETE FROM artist_metadata")?;
            }
            DataCategory::ArtworkCache => {
                // Filesystem & in-memory texture cleanup handled in lyria_core::purge_data + UI layer
            }
            DataCategory::RecommendationAndFeedCache => {
                delete_if_table_exists(&tx, "DELETE FROM recommendation_cache")?;
                delete_if_table_exists(&tx, "DELETE FROM feed_cache")?;
                delete_if_table_exists(&tx, "DELETE FROM lyrics_cache")?;
            }
            DataCategory::Extensions => {
                delete_if_table_exists(&tx, "DELETE FROM provider_storage")?;
                delete_if_table_exists(&tx, "DELETE FROM extension_metrics")?;
                delete_if_table_exists(&tx, "DELETE FROM providers")?;
            }
            DataCategory::Settings => {
                delete_if_table_exists(&tx, "DELETE FROM settings")?;
                delete_if_table_exists(&tx, "DELETE FROM feature_flags")?;
            }
            DataCategory::Queue => {
                delete_if_table_exists(&tx, "DELETE FROM queue_state")?;
                delete_if_table_exists(&tx, "DELETE FROM queued_tracks")?;
                delete_if_table_exists(&tx, "DELETE FROM shuffle_order")?;
                delete_if_table_exists(&tx, "DELETE FROM queue_history")?;
                delete_if_table_exists(&tx, "DELETE FROM queue_snapshots")?;
            }
        }
    }

    tx.commit().map_err(|e| e.to_string())?;
    Ok(())
}

pub fn factory_reset(conn: &Connection) -> Result<(), String> {
    purge_data(conn, &[
        DataCategory::LocalLibrary,
        DataCategory::LikedSongs,
        DataCategory::Playlists,
        DataCategory::PlaybackHistory,
        DataCategory::ArtistMetadata,
        DataCategory::ArtworkCache,
        DataCategory::RecommendationAndFeedCache,
        DataCategory::Extensions,
        DataCategory::Settings,
        DataCategory::Queue,
    ])
}

pub fn insert_tracks(conn: &mut Connection, tracks: Vec<TrackData>) -> Result<usize, String> {
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    let mut added = 0;
    
    // Pre-prepare inside the transaction to avoid compiling on every loop
    let mut album_select = tx.prepare("SELECT id FROM albums WHERE title = ?1 AND artist = ?2").map_err(|e| e.to_string())?;
    let mut album_insert = tx.prepare("INSERT OR IGNORE INTO albums (title, artist) VALUES (?1, ?2)").map_err(|e| e.to_string())?;
    let mut album_update_cover = tx.prepare("UPDATE albums SET cover_art_path = COALESCE(cover_art_path, ?1) WHERE id = ?2").map_err(|e| e.to_string())?;
    let mut track_insert = tx.prepare("INSERT OR IGNORE INTO tracks (title, artist, album_id, genre, track_number, file_path) VALUES (?1, ?2, ?3, ?4, ?5, ?6)").map_err(|e| e.to_string())?;
    let mut album_cache: std::collections::HashMap<(String, String), Option<i64>> = std::collections::HashMap::new();

    for track in tracks {
        let is_unknown_album = match &track.album {
            Some(a) => a.trim().is_empty() || a.trim().eq_ignore_ascii_case("Unknown Album"),
            None => true,
        };
        let (album_title, album_artist) = if is_unknown_album {
            ("Unknown Album".to_string(), "Various Artists".to_string())
        } else {
            (
                track.album.as_deref().unwrap_or("Unknown Album").trim().to_string(),
                track.artist.clone().unwrap_or_else(|| "Unknown Artist".to_string()),
            )
        };
        let cache_key = (album_title.clone(), album_artist.clone());

        let album_id = if let Some(&id) = album_cache.get(&cache_key) {
            id
        } else {
            let _ = album_insert.execute(rusqlite::params![&album_title, &album_artist]);
            let id: Option<i64> = album_select.query_row(rusqlite::params![&album_title, &album_artist], |row| row.get(0)).ok();
            album_cache.insert(cache_key, id);
            id
        };

        if let (Some(id), Some(ref cover_path)) = (album_id, &track.cover_art_path) {
            if !cover_path.trim().is_empty() {
                let _ = album_update_cover.execute(rusqlite::params![cover_path, id]);
            }
        }

        if let Ok(count) = track_insert.execute(rusqlite::params![&track.title, &track.artist, &album_id, &track.genre, &track.track_number, &track.file_path]) {
            if count > 0 {
                added += 1;
            }
        }
    }
    
    drop(album_select);
    drop(album_insert);
    drop(album_update_cover);
    drop(track_insert);
    tx.commit().map_err(|e| e.to_string())?;
    Ok(added)
}

pub fn load_audio_cache(conn: &Connection, path: &str) -> Result<(), String> {
    let _ = conn.execute(
        "INSERT OR IGNORE INTO tracks (title, file_path) VALUES (?1, ?2)",
        ("Unknown Title", path),
    );
    Ok(())
}

pub fn remove_track_by_path(conn: &Connection, path: &str) -> Result<(), String> {
    let album_id: Option<i64> = conn
        .query_row("SELECT album_id FROM tracks WHERE file_path = ?1", [path], |r| r.get(0))
        .ok()
        .flatten();

    conn.execute("DELETE FROM tracks WHERE file_path = ?1", [path])
        .map_err(|e| e.to_string())?;

    // Remove orphaned album if this was its last track.
    if let Some(album_id) = album_id {
        let remaining: i64 = conn
            .query_row("SELECT COUNT(*) FROM tracks WHERE album_id = ?1", [album_id], |r| r.get(0))
            .unwrap_or(0);
        if remaining == 0 {
            let _ = conn.execute("DELETE FROM albums WHERE id = ?1", [album_id]);
        }
    }

    Ok(())
}

pub fn search_library(conn: &Connection, query: &str, limit: u32) -> Result<Vec<LocalTrack>, String> {
    let mut tracks = Vec::new();
    let like_query = format!("%{}%", query);
    
    let mut stmt = conn.prepare(
        "SELECT t.id, t.title, t.artist, t.album_id, t.genre, t.track_number, t.file_path 
         FROM tracks t 
         LEFT JOIN albums a ON t.album_id = a.id
         WHERE t.title LIKE ?1 OR t.artist LIKE ?1 OR a.title LIKE ?1
         ORDER BY t.title 
         LIMIT ?2"
    ).map_err(|e| e.to_string())?;

    let track_iter = stmt.query_map(rusqlite::params![&like_query, &limit], |row| {
        Ok(LocalTrack {
            id: row.get(0)?,
            title: row.get(1)?,
            artist: row.get(2)?,
            album_id: row.get(3)?,
            genre: row.get(4)?,
            track_number: row.get(5)?,
            file_path: row.get(6)?,
        })
    }).map_err(|e| e.to_string())?;

    for t in track_iter.flatten() {
        tracks.push(t);
    }
    Ok(tracks)
}

pub fn sync_providers(conn: &Connection, providers: Vec<crate::ProviderInfo>) -> Result<(), String> {
    if providers.is_empty() {
        let _ = conn.execute("DELETE FROM providers", []);
        return Ok(());
    }

    // Prune ghost extensions no longer on disk
    let active_ids: Vec<String> = providers.iter().map(|p| p.id.clone()).collect();
    let placeholders = (1..=active_ids.len()).map(|i| format!("?{}", i)).collect::<Vec<_>>().join(", ");
    let delete_query = format!("DELETE FROM providers WHERE id NOT IN ({})", placeholders);
    let params: Vec<&dyn rusqlite::ToSql> = active_ids.iter().map(|id| id as &dyn rusqlite::ToSql).collect();
    let _ = conn.execute(&delete_query, rusqlite::params_from_iter(params));

    for p in providers {
        conn.execute(
            "INSERT INTO providers (id, name, author, version, file_path, status, error_message, checksum, capabilities, homepage, settings_schema, priority, icon, description)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)
             ON CONFLICT(id) DO UPDATE SET
                name=excluded.name,
                author=excluded.author,
                version=excluded.version,
                file_path=excluded.file_path,
                error_message=excluded.error_message,
                checksum=excluded.checksum,
                capabilities=excluded.capabilities,
                homepage=excluded.homepage,
                settings_schema=excluded.settings_schema,
                priority=excluded.priority,
                icon=excluded.icon,
                description=excluded.description,
                updated_at=CURRENT_TIMESTAMP",
            rusqlite::params![
                p.id, p.name, p.author, p.version, p.file_path,
                p.status, p.error_message, p.checksum,
                p.capabilities.map(|c| serde_json::to_string(&c).unwrap_or_default()),
                p.homepage, p.settings_schema, p.priority, p.icon,
                p.description
            ],
        ).map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub fn delete_provider(conn: &Connection, provider_id: &str) -> Result<Option<String>, String> {
    let file_path: Option<String> = conn.query_row(
        "SELECT file_path FROM providers WHERE id = ?1",
        [provider_id],
        |row| row.get(0),
    ).ok();

    conn.execute("DELETE FROM providers WHERE id = ?1", [provider_id]).map_err(|e| e.to_string())?;
    let _ = conn.execute("DELETE FROM extension_metrics WHERE provider_id = ?1", [provider_id]);
    let _ = conn.execute("DELETE FROM lyrics_cache WHERE provider_id = ?1", [provider_id]);

    Ok(file_path)
}

pub fn get_providers(conn: &Connection) -> Result<Vec<crate::ProviderInfo>, String> {
    let mut stmt = conn.prepare("SELECT id, name, author, version, file_path, status, error_message, checksum, capabilities, homepage, settings_schema, priority, icon, settings, description FROM providers").map_err(|e| e.to_string())?;
    let mut rows = stmt.query([]).map_err(|e| e.to_string())?;

    let mut providers = Vec::new();
    while let Ok(Some(row)) = rows.next() {
        let id: String = row.get(0).unwrap_or_default();
        let capabilities_str: Option<String> = row.get(8).unwrap_or(None);
        let capabilities: Option<Vec<String>> = capabilities_str.and_then(|s| serde_json::from_str(&s).ok());
        
        providers.push(crate::ProviderInfo {
            id,
            name: row.get(1).unwrap_or_default(),
            author: row.get(2).unwrap_or_default(),
            version: row.get(3).unwrap_or_default(),
            file_path: row.get(4).unwrap_or_default(),
            status: row.get(5).unwrap_or_else(|_| "enabled".to_string()),
            error_message: row.get(6).unwrap_or(None),
            checksum: row.get(7).unwrap_or(None),
            capabilities,
            homepage: row.get(9).unwrap_or(None),
            settings_schema: row.get(10).unwrap_or(None),
            priority: row.get(11).unwrap_or(0),
            icon: row.get(12).unwrap_or(None),
            settings: row.get(13).unwrap_or(None),
            description: row.get(14).unwrap_or(None),
        });
    }

    Ok(providers)
}

pub fn toggle_provider(conn: &Connection, provider_id: &str, enabled: bool) -> Result<(), String> {
    let status = if enabled { "enabled" } else { "disabled" };
    conn.execute(
        "UPDATE providers SET status = ?1 WHERE id = ?2",
        rusqlite::params![status, provider_id],
    ).map_err(|e| e.to_string())?;
    Ok(())
}

pub fn save_provider_settings(conn: &Connection, provider_id: &str, settings_json: &str) -> Result<(), String> {
    conn.execute(
        "UPDATE providers SET settings = ?1 WHERE id = ?2",
        rusqlite::params![settings_json, provider_id],
    ).map_err(|e| e.to_string())?;
    Ok(())
}

pub fn get_provider_storage(conn: &Connection, provider_id: &str, key: &str) -> Result<Option<String>, String> {
    let mut stmt = conn.prepare("SELECT value FROM provider_storage WHERE provider_id = ?1 AND key = ?2").map_err(|e| e.to_string())?;
    let mut rows = stmt.query(rusqlite::params![provider_id, key]).map_err(|e| e.to_string())?;
    if let Ok(Some(row)) = rows.next() {
        let value: String = row.get(0).map_err(|e| e.to_string())?;
        Ok(Some(value))
    } else {
        Ok(None)
    }
}

pub fn set_provider_storage(conn: &Connection, provider_id: &str, key: &str, value: &str) -> Result<(), String> {
    conn.execute(
        "INSERT INTO provider_storage (provider_id, key, value) VALUES (?1, ?2, ?3)
         ON CONFLICT(provider_id, key) DO UPDATE SET value=excluded.value",
        rusqlite::params![provider_id, key, value],
    ).map_err(|e| e.to_string())?;
    Ok(())
}


use crate::db::canonical::make_canonical_key;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CanonicalSong {
    pub id: i64,
    pub canonical_key: String,
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub cover_art_url: Option<String>,
    pub play_count: i64,
    pub last_played_at: Option<String>,
    pub liked: bool,
    pub local_track_id: Option<i64>,
    pub local_file_path: Option<String>,
    pub last_provider_id: String,
    pub last_source_id: String,
    pub duration_ms: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct HeavyRotationArtistItem {
    pub artist: String,
    pub total_plays: i64,
    pub total_duration_ms: i64,
    pub avatar_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct HeavyRotationAlbumItem {
    pub album_title: String,
    pub artist: String,
    pub cover_art_url: Option<String>,
    pub total_plays: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct HeavyRotationShelf {
    pub artists: Vec<HeavyRotationArtistItem>,
    pub albums: Vec<HeavyRotationAlbumItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct IncompleteSessionItem {
    pub session_id: String,
    pub session_type: String, // "album" | "playlist" | "queue"
    pub title: String,
    pub subtitle: String,
    pub cover_art_url: Option<String>,
    pub current_track_index: usize,
    pub total_tracks: usize,
    pub progress_percent: f32,
    pub last_source_id: Option<String>,
    pub provider_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ColdStartSeedItem {
    pub artist: String,
    pub track_title: String,
    pub album_title: Option<String>,
    pub cover_art_url: Option<String>,
    pub file_path: Option<String>,
    pub track_id: i64,
}


#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ExtensionMetric {
    pub provider_id: String,
    pub total_plays: i64,
    pub total_duration_ms: i64,
    pub total_resolutions: i64,
    pub failed_resolutions: i64,
    pub last_used_at: String,
}

#[allow(clippy::too_many_arguments)]
pub fn record_playback_event(
    conn: &Connection,
    title: &str,
    artist: &str,
    album: Option<&str>,
    genre: Option<&str>,
    cover_art_url: Option<&str>,
    provider_id: &str,
    source_id: &str,
    duration_ms: Option<u64>,
) -> SqlResult<()> {
    let canonical_key = make_canonical_key(title, artist);

    // 1. Check if a local file exists matching title and artist or source_id
    let local_match: Option<(i64, Option<String>, Option<String>)> = if provider_id == "local" {
        source_id.parse::<i64>().ok().and_then(|t_id| {
            conn.query_row(
                "SELECT t.id, a.cover_art_path, t.genre FROM tracks t LEFT JOIN albums a ON t.album_id = a.id WHERE t.id = ?1 LIMIT 1",
                [t_id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?))
            ).ok()
        })
    } else {
        None
    }.or_else(|| {
        conn.query_row(
            "SELECT t.id, a.cover_art_path, t.genre FROM tracks t LEFT JOIN albums a ON t.album_id = a.id WHERE LOWER(TRIM(t.title)) = LOWER(TRIM(?1)) AND (LOWER(TRIM(t.artist)) = LOWER(TRIM(?2)) OR t.artist IS NULL) LIMIT 1",
            [title, artist],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?))
        ).ok()
    });

    let local_track_id = local_match.as_ref().map(|m| m.0);
    let resolved_cover = cover_art_url.map(|s| s.to_string()).or_else(|| local_match.as_ref().and_then(|m| m.1.clone()));
    let resolved_genre = genre.map(|s| s.to_string()).or_else(|| local_match.as_ref().and_then(|m| m.2.clone()));

    // 2. Upsert into song_telemetry
    conn.execute(
        "INSERT INTO song_telemetry (
            canonical_key, title, artist, album, genre, cover_art_url, play_count, last_played_at, liked, local_track_id, last_provider_id, last_source_id, duration_ms
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, 1, CURRENT_TIMESTAMP, 0, ?7, ?8, ?9, ?10)
        ON CONFLICT(canonical_key) DO UPDATE SET
            play_count = play_count + 1,
            last_played_at = CURRENT_TIMESTAMP,
            title = CASE WHEN length(?2) > 0 THEN ?2 ELSE title END,
            artist = CASE WHEN length(?3) > 0 THEN ?3 ELSE artist END,
            album = COALESCE(?4, album),
            genre = COALESCE(?5, genre),
            cover_art_url = COALESCE(?6, cover_art_url),
            local_track_id = COALESCE(?7, local_track_id),
            last_provider_id = ?8,
            last_source_id = ?9,
            duration_ms = COALESCE(?10, duration_ms)",
        rusqlite::params![
            canonical_key,
            title,
            artist,
            album,
            resolved_genre,
            resolved_cover,
            local_track_id,
            provider_id,
            source_id,
            duration_ms.map(|d| d as i64)
        ],
    )?;

    // 3. Append to playback_events
    conn.execute(
        "INSERT INTO playback_events (canonical_key, provider_id, source_id, duration_ms) VALUES (?1, ?2, ?3, ?4)",
        rusqlite::params![canonical_key, provider_id, source_id, duration_ms.map(|d| d as i64)],
    )?;

    // 4. Update extension_metrics
    conn.execute(
        "INSERT INTO extension_metrics (provider_id, total_plays, total_duration_ms, total_resolutions, failed_resolutions, last_used_at)
         VALUES (?1, 1, ?2, 0, 0, CURRENT_TIMESTAMP)
         ON CONFLICT(provider_id) DO UPDATE SET
            total_plays = total_plays + 1,
            total_duration_ms = total_duration_ms + ?2,
            last_used_at = CURRENT_TIMESTAMP",
        rusqlite::params![provider_id, duration_ms.unwrap_or(0) as i64],
    )?;

    Ok(())
}

pub fn record_resolution_result(conn: &Connection, provider_id: &str, success: bool) -> SqlResult<()> {
    let failed_inc = if success { 0 } else { 1 };
    conn.execute(
        "INSERT INTO extension_metrics (provider_id, total_plays, total_duration_ms, total_resolutions, failed_resolutions, last_used_at)
         VALUES (?1, 0, 0, 1, ?2, CURRENT_TIMESTAMP)
         ON CONFLICT(provider_id) DO UPDATE SET
            total_resolutions = total_resolutions + 1,
            failed_resolutions = failed_resolutions + ?2,
            last_used_at = CURRENT_TIMESTAMP",
        rusqlite::params![provider_id, failed_inc],
    )?;
    Ok(())
}

pub fn get_canonical_quick_picks(conn: &Connection, mood: Option<&str>, limit: usize) -> SqlResult<Vec<CanonicalSong>> {
    let mood_sql = mood_affinity_clause(mood);
    let query_str = format!(
        "SELECT st.id, st.canonical_key, st.title, st.artist, st.album, st.cover_art_url, st.play_count, st.last_played_at, st.liked, st.local_track_id, t.file_path, st.last_provider_id, st.last_source_id, st.duration_ms
         FROM song_telemetry st
         LEFT JOIN tracks t ON (st.local_track_id = t.id OR (st.local_track_id IS NULL AND LOWER(TRIM(st.title)) = LOWER(TRIM(t.title)) AND (LOWER(TRIM(COALESCE(st.artist, ''))) = LOWER(TRIM(COALESCE(t.artist, ''))) OR t.artist IS NULL)))
         WHERE 1=1 {}
         ORDER BY ((st.play_count * 2.0) + (st.liked * 5.0) - (COALESCE(julianday('now') - julianday(st.last_played_at), 0.0) * 0.2)) DESC, st.last_played_at DESC
         LIMIT ?1",
        mood_sql
    );
    let mut stmt = conn.prepare(&query_str)?;

    let rows = stmt.query_map([(limit * 4) as i64], map_canonical_row)?;
    let mut raw = Vec::new();
    for r in rows {
        raw.push(r?);
    }

    // Artist diversity capping: maximum 2 tracks per artist in Quick Picks
    let mut results = Vec::new();
    let mut deferred = Vec::new();
    let mut artist_counts: std::collections::HashMap<String, usize> = std::collections::HashMap::new();

    for song in raw {
        let artist_norm = song.artist.trim().to_lowercase();
        let count = artist_counts.entry(artist_norm).or_insert(0);
        if *count < 2 {
            *count += 1;
            results.push(song);
        } else {
            deferred.push(song);
        }
        if results.len() >= limit {
            break;
        }
    }

    // Backfill from deferred telemetry if below limit
    for song in deferred {
        if results.len() >= limit {
            break;
        }
        results.push(song);
    }

    // Deterministic fallback: If telemetry tracks < limit, fill remaining slots from local library tracks
    if results.len() < limit {
        let needed = limit - results.len();
        if let Ok(mut lib_stmt) = conn.prepare(
            "SELECT t.id, t.title, t.artist, a.title as album_title, a.cover_art_path, t.file_path, st.duration_ms
             FROM tracks t
             LEFT JOIN albums a ON t.album_id = a.id
             LEFT JOIN song_telemetry st ON st.local_track_id = t.id
             WHERE t.title IS NOT NULL AND t.title != ''
             ORDER BY RANDOM()
             LIMIT ?1"
        ) {
            if let Ok(lib_rows) = lib_stmt.query_map([(needed * 4) as i64], |row| {
                let id: i64 = row.get(0)?;
                let title: String = row.get(1)?;
                let artist_opt: Option<String> = row.get(2)?;
                let album: Option<String> = row.get(3)?;
                let art: Option<String> = row.get(4)?;
                let path: Option<String> = row.get(5)?;
                let duration: Option<i64> = row.get(6)?;
                Ok((id, title, artist_opt, album, art, path, duration))
            }) {
                for lib_res in lib_rows.flatten() {
                    let (id, title, artist_opt, album, art, path, duration) = lib_res;
                    let artist = artist_opt.unwrap_or_else(|| "Unknown Artist".to_string());
                    let key = format!("{}::{}", artist.trim().to_lowercase(), title.trim().to_lowercase());

                    if !results.iter().any(|r| r.canonical_key == key) {
                        results.push(CanonicalSong {
                            id: 0,
                            canonical_key: key,
                            title,
                            artist,
                            album,
                            cover_art_url: art,
                            play_count: 0,
                            last_played_at: None,
                            liked: false,
                            local_track_id: Some(id),
                            local_file_path: path,
                            last_provider_id: "local".to_string(),
                            last_source_id: id.to_string(),
                            duration_ms: duration.map(|d| d as u64),
                        });
                    }

                    if results.len() >= limit {
                        break;
                    }
                }
            }
        }
    }

    Ok(results)
}

pub fn get_canonical_keep_listening(conn: &Connection, mood: Option<&str>, limit: usize) -> SqlResult<Vec<CanonicalSong>> {
    let mood_sql = mood_affinity_clause(mood);
    let query_str = format!(
        "SELECT st.id, st.canonical_key, st.title, st.artist, st.album, st.cover_art_url, st.play_count, st.last_played_at, st.liked, st.local_track_id, t.file_path, st.last_provider_id, st.last_source_id, st.duration_ms
         FROM song_telemetry st
         LEFT JOIN tracks t ON (st.local_track_id = t.id OR (st.local_track_id IS NULL AND LOWER(TRIM(st.title)) = LOWER(TRIM(t.title)) AND (LOWER(TRIM(COALESCE(st.artist, ''))) = LOWER(TRIM(COALESCE(t.artist, ''))) OR t.artist IS NULL)))
         WHERE st.last_played_at >= datetime('now', '-14 days') {}
         ORDER BY st.last_played_at DESC
         LIMIT ?1",
        mood_sql
    );
    let mut stmt = conn.prepare(&query_str)?;

    let rows = stmt.query_map([limit as i64], map_canonical_row)?;
    let mut results = Vec::new();
    for r in rows {
        results.push(r?);
    }
    Ok(results)
}

pub fn get_canonical_forgotten_favorites(conn: &Connection, mood: Option<&str>, limit: usize) -> SqlResult<Vec<CanonicalSong>> {
    let mood_sql = mood_affinity_clause(mood);
    let query_str = format!(
        "SELECT st.id, st.canonical_key, st.title, st.artist, st.album, st.cover_art_url, st.play_count, st.last_played_at, st.liked, st.local_track_id, t.file_path, st.last_provider_id, st.last_source_id, st.duration_ms
         FROM song_telemetry st
         LEFT JOIN tracks t ON (st.local_track_id = t.id OR (st.local_track_id IS NULL AND LOWER(TRIM(st.title)) = LOWER(TRIM(t.title)) AND (LOWER(TRIM(COALESCE(st.artist, ''))) = LOWER(TRIM(COALESCE(t.artist, ''))) OR t.artist IS NULL)))
         WHERE (st.play_count >= 2 OR st.liked = 1)
           AND (st.last_played_at IS NULL OR st.last_played_at <= datetime('now', '-30 days')) {}
         ORDER BY ((st.play_count * 2.0) + (st.liked * 5.0)) DESC
         LIMIT ?1",
        mood_sql
    );
    let mut stmt = conn.prepare(&query_str)?;

    let rows = stmt.query_map([limit as i64], map_canonical_row)?;
    let mut results = Vec::new();
    for r in rows {
        results.push(r?);
    }
    Ok(results)
}

pub fn get_canonical_liked_songs(conn: &Connection, limit: usize) -> SqlResult<Vec<CanonicalSong>> {
    let mut stmt = conn.prepare(
        "SELECT st.id, st.canonical_key, st.title, st.artist, st.album, st.cover_art_url, st.play_count, st.last_played_at, st.liked, st.local_track_id, t.file_path, st.last_provider_id, st.last_source_id, st.duration_ms
         FROM song_telemetry st
         LEFT JOIN tracks t ON (st.local_track_id = t.id OR (st.local_track_id IS NULL AND LOWER(TRIM(st.title)) = LOWER(TRIM(t.title)) AND (LOWER(TRIM(COALESCE(st.artist, ''))) = LOWER(TRIM(COALESCE(t.artist, ''))) OR t.artist IS NULL)))
         WHERE st.liked = 1
         ORDER BY st.last_played_at DESC
         LIMIT ?1"
    )?;

    let rows = stmt.query_map([limit as i64], map_canonical_row)?;
    let mut results = Vec::new();
    for r in rows {
        results.push(r?);
    }
    Ok(results)
}

pub fn get_canonical_discover_seeds(conn: &Connection, mood: Option<&str>, limit: usize) -> SqlResult<Vec<CanonicalSong>> {
    let mood_sql = mood_affinity_clause(mood);
    let query_str = format!(
        "SELECT st.id, st.canonical_key, st.title, st.artist, st.album, st.cover_art_url, st.play_count, st.last_played_at, st.liked, st.local_track_id, t.file_path, st.last_provider_id, st.last_source_id, st.duration_ms
         FROM song_telemetry st
         LEFT JOIN tracks t ON (st.local_track_id = t.id OR (st.local_track_id IS NULL AND LOWER(TRIM(st.title)) = LOWER(TRIM(t.title)) AND (LOWER(TRIM(COALESCE(st.artist, ''))) = LOWER(TRIM(COALESCE(t.artist, ''))) OR t.artist IS NULL)))
         WHERE (st.liked = 1 OR st.play_count >= 1) {}
         ORDER BY (
             (st.liked * 4.0) +
             (MIN(st.play_count, 3) * 0.5) +
             CASE
                 WHEN st.last_played_at >= datetime('now', '-1 day') THEN 12.0
                 WHEN st.last_played_at >= datetime('now', '-3 days') THEN 8.0
                 WHEN st.last_played_at >= datetime('now', '-7 days') THEN 4.0
                 WHEN st.last_played_at >= datetime('now', '-14 days') THEN 2.0
                 WHEN st.last_played_at >= datetime('now', '-30 days') THEN 0.5
                 ELSE 0.0
             END
         ) DESC, RANDOM()
         LIMIT ?1",
        mood_sql
    );
    let mut stmt = conn.prepare(&query_str)?;

    let rows = stmt.query_map([limit as i64], map_canonical_row)?;
    let mut results = Vec::new();
    for r in rows {
        results.push(r?);
    }

    // Cold-start fallback: if telemetry yields fewer than limit seeds, sample distinct local tracks
    if results.len() < limit {
        let needed = limit - results.len();
        if let Ok(mut fb_stmt) = conn.prepare(
            "SELECT t.id, t.title, t.artist, a.title as album, a.cover_art_path, t.file_path
             FROM tracks t
             LEFT JOIN albums a ON t.album_id = a.id
             WHERE t.title != '' AND t.artist != ''
             GROUP BY t.artist
             ORDER BY RANDOM()
             LIMIT ?1"
        ) {
            let fb_rows = fb_stmt.query_map([needed as i64], |row| {
                let track_id: i64 = row.get(0)?;
                let title: String = row.get(1)?;
                let artist: String = row.get(2)?;
                let album: Option<String> = row.get(3)?;
                let cover_art_path: Option<String> = row.get(4)?;
                let file_path: Option<String> = row.get(5)?;
                let canonical_key = make_canonical_key(&title, &artist);

                Ok(CanonicalSong {
                    id: 0,
                    canonical_key,
                    title,
                    artist,
                    album,
                    cover_art_url: cover_art_path,
                    play_count: 0,
                    last_played_at: None,
                    liked: false,
                    local_track_id: Some(track_id),
                    local_file_path: file_path,
                    last_provider_id: "local".to_string(),
                    last_source_id: track_id.to_string(),
                    duration_ms: None,
                })
            });

            if let Ok(mapped) = fb_rows {
                for r in mapped.flatten() {
                    if !results.iter().any(|existing| existing.canonical_key == r.canonical_key) {
                        results.push(r);
                    }
                }
            }
        }
    }

    Ok(results)
}

#[allow(clippy::too_many_arguments)]
pub fn toggle_canonical_like(
    conn: &Connection,
    canonical_key: &str,
    title: Option<&str>,
    artist: Option<&str>,
    album: Option<&str>,
    cover_art_url: Option<&str>,
    provider_id: Option<&str>,
    source_id: Option<&str>,
    local_track_id: Option<i64>,
    duration_ms: Option<u64>,
) -> SqlResult<bool> {
    let exists: bool = conn.query_row(
        "SELECT 1 FROM song_telemetry WHERE canonical_key = ?1",
        [canonical_key],
        |_| Ok(true),
    ).unwrap_or(false);

    if exists {
        conn.execute(
            "UPDATE song_telemetry SET liked = CASE WHEN liked = 1 THEN 0 ELSE 1 END WHERE canonical_key = ?1",
            [canonical_key],
        )?;
    } else {
        let parts: Vec<&str> = canonical_key.split("::").collect();
        let fallback_artist = if parts.len() > 1 { parts[0] } else { "Unknown Artist" };
        let fallback_title = if parts.len() > 1 { parts[1] } else { canonical_key };

        let actual_title = title.unwrap_or(fallback_title);
        let actual_artist = artist.unwrap_or(fallback_artist);
        let actual_provider = provider_id.unwrap_or("local");
        let actual_source = source_id.unwrap_or(canonical_key);

        conn.execute(
            "INSERT INTO song_telemetry (
                canonical_key, title, artist, album, cover_art_url,
                play_count, liked, local_track_id, last_provider_id,
                last_source_id, duration_ms, last_played_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, 0, 1, ?6, ?7, ?8, ?9, CURRENT_TIMESTAMP)",
            rusqlite::params![
                canonical_key,
                actual_title,
                actual_artist,
                album,
                cover_art_url,
                local_track_id,
                actual_provider,
                actual_source,
                duration_ms.map(|d| d as i64),
            ],
        )?;
    }

    let liked: i64 = conn.query_row(
        "SELECT liked FROM song_telemetry WHERE canonical_key = ?1",
        [canonical_key],
        |row| row.get(0),
    ).unwrap_or(0);

    Ok(liked == 1)
}

pub fn get_extension_metrics(conn: &Connection) -> SqlResult<Vec<ExtensionMetric>> {
    let mut stmt = conn.prepare(
        "SELECT provider_id, total_plays, total_duration_ms, total_resolutions, failed_resolutions, last_used_at FROM extension_metrics ORDER BY total_plays DESC"
    )?;

    let rows = stmt.query_map([], |row| {
        Ok(ExtensionMetric {
            provider_id: row.get(0)?,
            total_plays: row.get(1)?,
            total_duration_ms: row.get(2)?,
            total_resolutions: row.get(3)?,
            failed_resolutions: row.get(4)?,
            last_used_at: row.get(5)?,
        })
    })?;

    let mut results = Vec::new();
    for r in rows {
        results.push(r?);
    }
    Ok(results)
}

fn map_canonical_row(row: &rusqlite::Row) -> rusqlite::Result<CanonicalSong> {
    let duration_i64: Option<i64> = row.get(13)?;
    let liked_i64: i64 = row.get(8)?;
    Ok(CanonicalSong {
        id: row.get(0)?,
        canonical_key: row.get(1)?,
        title: row.get(2)?,
        artist: row.get(3)?,
        album: row.get(4)?,
        cover_art_url: row.get(5)?,
        play_count: row.get(6)?,
        last_played_at: row.get(7)?,
        liked: liked_i64 == 1,
        local_track_id: row.get(9)?,
        local_file_path: row.get(10)?,
        last_provider_id: row.get(11)?,
        last_source_id: row.get(12)?,
        duration_ms: duration_i64.map(|d| d as u64),
    })
}



pub fn get_genre_distribution_7d(conn: &Connection, limit: usize) -> SqlResult<Vec<(String, i64)>> {
    use std::collections::HashMap;
    let mut genre_map: HashMap<String, i64> = HashMap::new();

    if let Ok(mut pe_stmt) = conn.prepare(
        "SELECT st.genre, pe.duration_ms
         FROM playback_events pe
         JOIN song_telemetry st ON pe.canonical_key = st.canonical_key
         WHERE pe.played_at >= datetime('now', '-7 days') AND st.genre IS NOT NULL AND st.genre != ''"
    ) {
        if let Ok(rows) = pe_stmt.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, Option<i64>>(1)?.unwrap_or(0),
            ))
        }) {
            for r in rows.flatten() {
                let (raw_genre, dur) = r;
                let split_genres = raw_genre.split([',', ';']).map(|s| s.trim()).filter(|s| !s.is_empty());
                for genre in split_genres {
                    let key = genre.to_lowercase();
                    let entry = genre_map.entry(key.clone()).or_insert(0);
                    *entry += dur.max(1); // fallback to 1 if no duration so it counts
                }
            }
        }
    }

    if genre_map.is_empty() {
        if let Ok(mut st_stmt) = conn.prepare(
            "SELECT genre, duration_ms, play_count
             FROM song_telemetry
             WHERE genre IS NOT NULL AND genre != ''"
        ) {
            if let Ok(rows) = st_stmt.query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, Option<i64>>(1)?.unwrap_or(0),
                    row.get::<_, i64>(2)?,
                ))
            }) {
                for r in rows.flatten() {
                    let (raw_genre, dur, count) = r;
                    let split_genres = raw_genre.split([',', ';']).map(|s| s.trim()).filter(|s| !s.is_empty());
                    for genre in split_genres {
                        let key = genre.to_lowercase();
                        let entry = genre_map.entry(key.clone()).or_insert(0);
                        *entry += dur.max(1) * count;
                    }
                }
            }
        }
    }

    let mut genres: Vec<(String, i64)> = genre_map.into_iter().collect();
    genres.sort_by_key(|b| std::cmp::Reverse(b.1));
    genres.truncate(limit);

    Ok(genres)
}

pub fn get_heavy_rotation_7d(conn: &Connection, limit: usize) -> SqlResult<HeavyRotationShelf> {
    use std::collections::HashMap;

    // 1. Top Artists in last 7 days (with fallback to all-time telemetry)
    let mut artist_map: HashMap<String, (i64, i64, Option<String>)> = HashMap::new();
    let mut artist_display_name: HashMap<String, String> = HashMap::new();

    if let Ok(mut pe_stmt) = conn.prepare(
        "SELECT st.artist, pe.duration_ms, st.cover_art_url
         FROM playback_events pe
         JOIN song_telemetry st ON pe.canonical_key = st.canonical_key
         WHERE pe.played_at >= datetime('now', '-7 days') AND st.artist != ''"
    ) {
        if let Ok(rows) = pe_stmt.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, Option<i64>>(1)?.unwrap_or(0),
                row.get::<_, Option<String>>(2)?,
            ))
        }) {
            for r in rows.flatten() {
                let (raw_artist, dur, cover) = r;
                let split_names = crate::db::canonical::split_artist_names(&raw_artist);
                for name in split_names {
                    let key = name.to_lowercase();
                    artist_display_name.entry(key.clone()).or_insert(name);
                    let entry = artist_map.entry(key).or_insert((0, 0, None));
                    entry.0 += 1;
                    entry.1 += dur;
                    if entry.2.is_none() && cover.is_some() {
                        entry.2 = cover.clone();
                    }
                }
            }
        }
    }

    if artist_map.len() < limit {
        if let Ok(mut st_stmt) = conn.prepare(
            "SELECT artist, play_count, duration_ms, cover_art_url
             FROM song_telemetry
             WHERE artist != ''"
        ) {
            if let Ok(rows) = st_stmt.query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, Option<i64>>(2)?.unwrap_or(0),
                    row.get::<_, Option<String>>(3)?,
                ))
            }) {
                for r in rows.flatten() {
                    let (raw_artist, pc, dur, cover) = r;
                    let split_names = crate::db::canonical::split_artist_names(&raw_artist);
                    for name in split_names {
                        let key = name.to_lowercase();
                        if !artist_map.contains_key(&key) {
                            artist_display_name.entry(key.clone()).or_insert(name);
                            let entry = artist_map.entry(key).or_insert((0, 0, None));
                            entry.0 += pc;
                            entry.1 += dur * pc;
                            if entry.2.is_none() && cover.is_some() {
                                entry.2 = cover.clone();
                            }
                        }
                    }
                }
            }
        }
    }

    let mut artists: Vec<HeavyRotationArtistItem> = artist_map.into_iter().map(|(key, (plays, dur, art))| {
        let display = artist_display_name.remove(&key).unwrap_or(key);
        HeavyRotationArtistItem {
            artist: display,
            total_plays: plays,
            total_duration_ms: dur,
            avatar_url: art,
        }
    }).collect();

    artists.sort_by(|a, b| b.total_plays.cmp(&a.total_plays).then_with(|| b.total_duration_ms.cmp(&a.total_duration_ms)));
    artists.truncate(limit);

    // Hydrate official artist portraits and canonical names from cached artist_metadata
    for item in &mut artists {
        let key = item.artist.trim().to_lowercase();
        if let Ok(mut stmt) = conn.prepare_cached(
            "SELECT name, avatar_url FROM artist_metadata WHERE LOWER(id) = ?1 OR LOWER(name) = ?1 LIMIT 1"
        ) {
            if let Ok(mut rows) = stmt.query(rusqlite::params![key]) {
                if let Ok(Some(row)) = rows.next() {
                    let canon_name: Option<String> = row.get(0).ok();
                    let canon_art: Option<String> = row.get(1).ok();
                    if let Some(name) = canon_name {
                        if !name.trim().is_empty() {
                            item.artist = name;
                        }
                    }
                    if let Some(art) = canon_art {
                        if !art.trim().is_empty() {
                            item.avatar_url = Some(art);
                        }
                    }
                }
            }
        }
    }

    // Deduplicate and aggregate artists that mapped to the same canonical name
    let mut deduped_artists: HashMap<String, HeavyRotationArtistItem> = HashMap::new();
    for item in artists {
        let key = item.artist.trim().to_lowercase();
        let entry = deduped_artists.entry(key).or_insert_with(|| HeavyRotationArtistItem {
            artist: item.artist.clone(),
            total_plays: 0,
            total_duration_ms: 0,
            avatar_url: item.avatar_url.clone(),
        });
        entry.total_plays += item.total_plays;
        entry.total_duration_ms += item.total_duration_ms;
        if entry.avatar_url.is_none() && item.avatar_url.is_some() {
            entry.avatar_url = item.avatar_url;
        }
    }
    let mut artists: Vec<HeavyRotationArtistItem> = deduped_artists.into_values().collect();
    artists.sort_by(|a, b| b.total_plays.cmp(&a.total_plays).then_with(|| b.total_duration_ms.cmp(&a.total_duration_ms)));
    artists.truncate(limit);

    // 2. Top Albums in last 7 days (with fallback to all-time telemetry)
    let mut album_map: HashMap<(String, String), (i64, Option<String>)> = HashMap::new();
    let mut album_display: HashMap<(String, String), (String, String)> = HashMap::new();

    if let Ok(mut albums_stmt) = conn.prepare(
        "SELECT st.album, st.artist, MAX(st.cover_art_url) as art_url, COUNT(pe.id) as play_cnt
         FROM playback_events pe
         JOIN song_telemetry st ON pe.canonical_key = st.canonical_key
         WHERE pe.played_at >= datetime('now', '-7 days') AND st.album IS NOT NULL AND st.album != ''
         GROUP BY st.album, st.artist
         ORDER BY play_cnt DESC"
    ) {
        if let Ok(rows) = albums_stmt.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, Option<String>>(2)?,
                row.get::<_, i64>(3)?,
            ))
        }) {
            for r in rows.flatten() {
                let (raw_album, raw_artist, cover, pc) = r;
                if let Some(clean_alb) = crate::db::canonical::clean_album_title_for_display(&raw_album) {
                    let primary_art = crate::db::canonical::split_artist_names(&raw_artist)
                        .into_iter()
                        .next()
                        .unwrap_or_else(|| raw_artist.clone());
                    let clean_art = crate::db::canonical::clean_artist_for_display(&primary_art);
                    let key = (clean_alb.to_lowercase(), clean_art.to_lowercase());
                    album_display.entry(key.clone()).or_insert((clean_alb, clean_art));
                    let entry = album_map.entry(key).or_insert((0, None));
                    entry.0 += pc;
                    if entry.1.is_none() && cover.is_some() {
                        entry.1 = cover;
                    }
                }
            }
        }
    }

    if album_map.len() < limit {
        if let Ok(mut fb_alb_stmt) = conn.prepare(
            "SELECT album, artist, MAX(cover_art_url), SUM(play_count) as total_pc
             FROM song_telemetry
             WHERE album IS NOT NULL AND album != ''
             GROUP BY album, artist
             ORDER BY total_pc DESC"
        ) {
            if let Ok(fb_rows) = fb_alb_stmt.query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, Option<String>>(2)?,
                    row.get::<_, i64>(3)?,
                ))
            }) {
                for r in fb_rows.flatten() {
                    let (raw_album, raw_artist, cover, pc) = r;
                    if let Some(clean_alb) = crate::db::canonical::clean_album_title_for_display(&raw_album) {
                        let primary_art = crate::db::canonical::split_artist_names(&raw_artist)
                            .into_iter()
                            .next()
                            .unwrap_or_else(|| raw_artist.clone());
                        let clean_art = crate::db::canonical::clean_artist_for_display(&primary_art);
                        let key = (clean_alb.to_lowercase(), clean_art.to_lowercase());
                        album_display.entry(key.clone()).or_insert((clean_alb, clean_art));
                        let entry = album_map.entry(key).or_insert((0, None));
                        entry.0 += pc;
                        if entry.1.is_none() && cover.is_some() {
                            entry.1 = cover;
                        }
                    }
                }
            }
        }
    }

    let mut albums: Vec<HeavyRotationAlbumItem> = album_map.into_iter().map(|(key, (plays, cover))| {
        let (display_alb, display_art) = album_display.remove(&key).unwrap_or(key);
        HeavyRotationAlbumItem {
            album_title: display_alb,
            artist: display_art,
            cover_art_url: cover,
            total_plays: plays,
        }
    }).collect();

    albums.sort_by_key(|b| std::cmp::Reverse(b.total_plays));
    albums.truncate(limit);

    Ok(HeavyRotationShelf {
        artists,
        albums,
    })
}

pub fn get_incomplete_playback_sessions(conn: &Connection, limit: usize) -> SqlResult<Vec<IncompleteSessionItem>> {
    let mut sessions = Vec::new();

    // A. Check most recent queue_state where total_tracks > 1 and current_position < total_tracks - 1
    if let Ok(mut q_stmt) = conn.prepare(
        "SELECT qs.id, qs.current_position, COUNT(qt.id) as total_tracks
         FROM queue_state qs
         JOIN queued_tracks qt ON qs.id = qt.queue_state_id
         GROUP BY qs.id
         HAVING total_tracks > 1
         ORDER BY qs.id DESC
         LIMIT ?1"
    ) {
        if let Ok(q_rows) = q_stmt.query_map([limit as i64], |row| {
            let q_id: i64 = row.get(0)?;
            let curr_pos: i32 = row.get(1)?;
            let total: i32 = row.get(2)?;
            Ok((q_id, curr_pos, total))
        }) {
            for q_res in q_rows.flatten() {
                let (q_id, curr_pos, total) = q_res;
                if total <= 1 {
                    continue;
                }
                let curr_idx = (curr_pos as usize).min(total as usize - 1);
                let progress = ((curr_idx + 1) as f32 / total as f32).min(1.0);

                if let Ok(mut track_stmt) = conn.prepare(
                    "SELECT cached_title, cached_artist, cover_art_url, provider_id, remote_track_id, track_id
                     FROM queued_tracks
                     WHERE queue_state_id = ?1 AND position = ?2
                     LIMIT 1"
                ) {
                    if let Ok(track_info) = track_stmt.query_row(
                        rusqlite::params![q_id, curr_pos],
                        |row| {
                            let title: Option<String> = row.get(0)?;
                            let artist: Option<String> = row.get(1)?;
                            let art: Option<String> = row.get(2)?;
                            let provider: Option<String> = row.get(3)?;
                            let remote_id: Option<String> = row.get(4)?;
                            let local_id: i64 = row.get(5)?;
                            Ok((title, artist, art, provider, remote_id, local_id))
                        }
                    ) {
                        let (title, artist, art, provider, remote_id, local_id) = track_info;
                        let item_title = title.unwrap_or_else(|| "Queue Session".to_string());
                        let item_subtitle = artist.unwrap_or_else(|| format!("Track {} of {}", curr_idx + 1, total));
                        let provider_id = provider.unwrap_or_else(|| if local_id > 0 { "local".to_string() } else { "queue".to_string() });
                        let last_source = remote_id.or_else(|| if local_id > 0 { Some(local_id.to_string()) } else { None });

                        sessions.push(IncompleteSessionItem {
                            session_id: format!("queue-{}", q_id),
                            session_type: "queue".to_string(),
                            title: item_title,
                            subtitle: item_subtitle,
                            cover_art_url: art,
                            current_track_index: curr_idx,
                            total_tracks: total as usize,
                            progress_percent: progress,
                            last_source_id: last_source,
                            provider_id,
                        });
                    }
                }
            }
        }
    }

    // B. Check partially played albums from local tracks
    if sessions.len() < limit {
        let needed = limit - sessions.len();
        if let Ok(mut alb_stmt) = conn.prepare(
            "SELECT a.id, a.title, a.artist, a.cover_art_path, COUNT(DISTINCT t.id) as total_tracks, COUNT(DISTINCT pe.canonical_key) as played_tracks
             FROM albums a
             JOIN tracks t ON a.id = t.album_id
             LEFT JOIN song_telemetry st ON t.id = st.local_track_id
             LEFT JOIN playback_events pe ON st.canonical_key = pe.canonical_key
             GROUP BY a.id
             HAVING total_tracks > 1 AND played_tracks > 0 AND played_tracks < total_tracks
             ORDER BY MAX(pe.played_at) DESC
             LIMIT ?1"
        ) {
            if let Ok(alb_rows) = alb_stmt.query_map([needed as i64], |row| {
                let id: i64 = row.get(0)?;
                let title: String = row.get(1)?;
                let artist: Option<String> = row.get(2)?;
                let art: Option<String> = row.get(3)?;
                let total: i64 = row.get(4)?;
                let played: i64 = row.get(5)?;
                Ok((id, title, artist, art, total, played))
            }) {
                for alb_res in alb_rows.flatten() {
                    let (id, title, artist, art, total, played) = alb_res;
                    let progress = (played as f32 / total as f32).min(1.0);
                    sessions.push(IncompleteSessionItem {
                        session_id: format!("album-{}", id),
                        session_type: "album".to_string(),
                        title,
                        subtitle: artist.unwrap_or_else(|| "Local Album".to_string()),
                        cover_art_url: art,
                        current_track_index: played as usize,
                        total_tracks: total as usize,
                        progress_percent: progress,
                        last_source_id: Some(id.to_string()),
                        provider_id: "local".to_string(),
                    });
                }
            }
        }
    }

    Ok(sessions)
}

pub fn get_cold_start_local_artists(conn: &Connection, limit: usize) -> SqlResult<Vec<ColdStartSeedItem>> {
    let mut stmt = conn.prepare(
        "SELECT t.id, t.title, t.artist, a.title as album_title, a.cover_art_path, t.file_path
         FROM tracks t
         LEFT JOIN albums a ON t.album_id = a.id
         WHERE t.artist IS NOT NULL AND t.artist != ''
         GROUP BY t.artist
         ORDER BY RANDOM()
         LIMIT ?1"
    )?;

    let rows = stmt.query_map([limit as i64], |row| {
        Ok(ColdStartSeedItem {
            track_id: row.get(0)?,
            track_title: row.get(1)?,
            artist: row.get(2)?,
            album_title: row.get(3)?,
            cover_art_url: row.get(4)?,
            file_path: row.get(5)?,
        })
    })?;

    let mut seeds = Vec::new();
    for r in rows.flatten() {
        seeds.push(r);
    }
    Ok(seeds)
}

pub fn set_dedup_override(
    conn: &Connection,
    key_a: &str,
    key_b: &str,
    should_merge: bool,
) -> Result<(), String> {
    let (k1, k2) = crate::db::canonical::canonical_override_key(key_a, key_b);
    conn.execute(
        "INSERT INTO dedup_overrides (canonical_key_a, canonical_key_b, should_merge)
         VALUES (?1, ?2, ?3)
         ON CONFLICT(canonical_key_a, canonical_key_b) DO UPDATE SET should_merge = excluded.should_merge",
        rusqlite::params![k1, k2, if should_merge { 1 } else { 0 }],
    )
    .map_err(|e| e.to_string())
    .map(|_| ())
}

pub fn save_recommendation_cache(
    conn: &Connection,
    seed_canonical_key: &str,
    provider_id: &str,
    shelf_type: &str,
    payload_json: &str,
    ttl_seconds: u64,
) -> Result<(), String> {
    conn.execute(
        "INSERT INTO recommendation_cache (seed_canonical_key, provider_id, shelf_type, payload_json, ttl_seconds, fetched_at)
         VALUES (?1, ?2, ?3, ?4, ?5, CURRENT_TIMESTAMP)
         ON CONFLICT(seed_canonical_key, provider_id, shelf_type) DO UPDATE SET
            payload_json = excluded.payload_json,
            ttl_seconds = excluded.ttl_seconds,
            fetched_at = CURRENT_TIMESTAMP",
        rusqlite::params![seed_canonical_key, provider_id, shelf_type, payload_json, ttl_seconds as i64],
    )
    .map_err(|e| e.to_string())
    .map(|_| ())
}

pub fn record_provider_success(conn: &Connection, provider_id: &str) -> Result<(), String> {
    conn.execute(
        "INSERT INTO extension_metrics (provider_id, consecutive_failures, backoff_until)
         VALUES (?1, 0, NULL)
         ON CONFLICT(provider_id) DO UPDATE SET consecutive_failures = 0, backoff_until = NULL",
        rusqlite::params![provider_id],
    )
    .map_err(|e| e.to_string())
    .map(|_| ())
}

pub fn record_provider_failure(
    conn: &Connection,
    provider_id: &str,
    cooldown_sec: i64,
) -> Result<(), String> {
    conn.execute(
        "INSERT INTO extension_metrics (provider_id, consecutive_failures, backoff_until)
         VALUES (?1, 1, datetime('now', '+' || ?2 || ' seconds'))
         ON CONFLICT(provider_id) DO UPDATE SET
            consecutive_failures = consecutive_failures + 1,
            backoff_until = CASE WHEN consecutive_failures >= 2 THEN datetime('now', '+' || ?2 || ' seconds') ELSE backoff_until END",
        rusqlite::params![provider_id, cooldown_sec],
    )
    .map_err(|e| e.to_string())
    .map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_canonical_telemetry_and_extension_metrics() {
        let conn = Connection::open_in_memory().unwrap();
        init_db_in_memory(&conn).unwrap();

        // 1. Record play from YouTube
        record_playback_event(
            &conn,
            "Never Gonna Give You Up (Official Music Video)",
            "Rick Astley - Topic",
            Some("Whenever You Need Somebody"),
            None,
            Some("https://img.youtube.com/art.jpg"),
            "youtube-wasm",
            "dQw4w9WgXcQ",
            Some(213000),
        ).unwrap();

        // 2. Record play of same song from Local/other provider
        record_playback_event(
            &conn,
            "Never Gonna Give You Up [Official Audio]",
            "Rick Astley",
            Some("Whenever You Need Somebody"),
            None,
            None,
            "local",
            "/music/rick.mp3",
            Some(213000),
        ).unwrap();

        // 3. Verify deduplicated Quick Picks
        let qp = get_canonical_quick_picks(&conn, None, 10).unwrap();
        assert_eq!(qp.len(), 1);
        assert_eq!(qp[0].canonical_key, "rick astley::never gonna give you up");
        assert_eq!(qp[0].play_count, 2);

        // 4. Verify Extension Metrics
        let metrics = get_extension_metrics(&conn).unwrap();
        assert_eq!(metrics.len(), 2);
        let yt_m = metrics.iter().find(|m| m.provider_id == "youtube-wasm").unwrap();
        assert_eq!(yt_m.total_plays, 1);
        assert_eq!(yt_m.total_duration_ms, 213000);

        // 5. Test Like Toggle
        let is_liked = toggle_canonical_like(&conn, "rick astley::never gonna give you up", None, None, None, None, None, None, None, None).unwrap();
        assert!(is_liked);
    }

    #[test]
    fn test_purge_data_granular_categories() {
        let conn = Connection::open_in_memory().unwrap();
        init_db_in_memory(&conn).unwrap();

        conn.execute("INSERT INTO albums (id, title, artist) VALUES (1, 'Album 1', 'Artist 1')", []).unwrap();
        conn.execute("INSERT INTO tracks (id, title, artist, album_id, file_path) VALUES (1, 'Track 1', 'Artist 1', 1, '/t1.mp3')", []).unwrap();
        conn.execute("INSERT INTO settings (key, value) VALUES ('volume', '0.8')", []).unwrap();
        conn.execute("INSERT INTO playback_events (canonical_key, provider_id, source_id, duration_ms, played_at) VALUES ('art::song', 'local', 't1', 200, datetime('now'))", []).unwrap();
        conn.execute(
            "INSERT INTO song_telemetry (canonical_key, title, artist, play_count, liked, local_track_id, last_provider_id, last_source_id)
             VALUES ('art::liked', 'Liked Song', 'Artist 1', 5, 1, 1, 'local', '/t1.mp3')",
            [],
        ).unwrap();
        conn.execute(
            "INSERT INTO song_telemetry (canonical_key, title, artist, play_count, liked, last_provider_id, last_source_id)
             VALUES ('art::played', 'Played Only', 'Artist 2', 3, 0, 'local', '/t2.mp3')",
            [],
        ).unwrap();
        conn.execute(
            "INSERT INTO artist_metadata (id, name, avatar_url, provider_id) VALUES ('a1', 'Artist 1', 'https://img/a1.jpg', 'yt')",
            [],
        ).unwrap();
        conn.execute(
            "INSERT INTO playlists (id, name) VALUES (1, 'My Mix')",
            [],
        ).unwrap();
        conn.execute(
            "INSERT INTO recommendation_cache (canonical_seed, cache_payload, expires_at) VALUES ('s1', '{}', datetime('now', '+1 day'))",
            [],
        ).unwrap();
        conn.execute(
            "INSERT INTO feed_cache (provider_id, module_id, payload_json, expires_at, cached_at) VALUES ('yt', 'charts_top', '{}', 86400, 1)",
            [],
        ).unwrap();

        // 1. Purge only settings
        purge_data(&conn, &[DataCategory::Settings]).unwrap();
        let settings_count: i64 = conn.query_row("SELECT COUNT(*) FROM settings", [], |r| r.get(0)).unwrap();
        assert_eq!(settings_count, 0);
        assert_eq!(conn.query_row::<i64, _, _>("SELECT COUNT(*) FROM tracks", [], |r| r.get(0)).unwrap(), 1);

        // 2. Purge RecommendationAndFeedCache only (must preserve history, likes, and artists)
        purge_data(&conn, &[DataCategory::RecommendationAndFeedCache]).unwrap();
        assert_eq!(conn.query_row::<i64, _, _>("SELECT COUNT(*) FROM recommendation_cache", [], |r| r.get(0)).unwrap(), 0);
        assert_eq!(conn.query_row::<i64, _, _>("SELECT COUNT(*) FROM feed_cache", [], |r| r.get(0)).unwrap(), 0);
        assert_eq!(conn.query_row::<i64, _, _>("SELECT COUNT(*) FROM playback_events", [], |r| r.get(0)).unwrap(), 1);
        assert_eq!(conn.query_row::<i64, _, _>("SELECT COUNT(*) FROM song_telemetry WHERE liked = 1", [], |r| r.get(0)).unwrap(), 1);
        assert_eq!(conn.query_row::<i64, _, _>("SELECT COUNT(*) FROM artist_metadata", [], |r| r.get(0)).unwrap(), 1);

        // 3. Purge PlaybackHistory (must clear events & unliked rows, reset play_count, and PRESERVE liked songs!)
        purge_data(&conn, &[DataCategory::PlaybackHistory]).unwrap();
        assert_eq!(conn.query_row::<i64, _, _>("SELECT COUNT(*) FROM playback_events", [], |r| r.get(0)).unwrap(), 0);
        assert_eq!(conn.query_row::<i64, _, _>("SELECT COUNT(*) FROM song_telemetry WHERE liked = 0", [], |r| r.get(0)).unwrap(), 0);
        assert_eq!(conn.query_row::<i64, _, _>("SELECT COUNT(*) FROM song_telemetry WHERE liked = 1", [], |r| r.get(0)).unwrap(), 1);
        assert_eq!(conn.query_row::<i64, _, _>("SELECT play_count FROM song_telemetry WHERE liked = 1", [], |r| r.get(0)).unwrap(), 0);
        assert_eq!(conn.query_row::<i64, _, _>("SELECT COUNT(*) FROM artist_metadata", [], |r| r.get(0)).unwrap(), 1);

        // 4. Purge ArtistMetadata (must preserve liked songs & playlists)
        purge_data(&conn, &[DataCategory::ArtistMetadata]).unwrap();
        assert_eq!(conn.query_row::<i64, _, _>("SELECT COUNT(*) FROM artist_metadata", [], |r| r.get(0)).unwrap(), 0);
        assert_eq!(conn.query_row::<i64, _, _>("SELECT COUNT(*) FROM song_telemetry WHERE liked = 1", [], |r| r.get(0)).unwrap(), 1);
        assert_eq!(conn.query_row::<i64, _, _>("SELECT COUNT(*) FROM playlists", [], |r| r.get(0)).unwrap(), 1);

        // 5. Purge Playlists (must preserve liked songs)
        purge_data(&conn, &[DataCategory::Playlists]).unwrap();
        assert_eq!(conn.query_row::<i64, _, _>("SELECT COUNT(*) FROM playlists", [], |r| r.get(0)).unwrap(), 0);
        assert_eq!(conn.query_row::<i64, _, _>("SELECT COUNT(*) FROM song_telemetry WHERE liked = 1", [], |r| r.get(0)).unwrap(), 1);

        // 6. Purge LocalLibrary (must null local_track_id while preserving liked songs)
        purge_data(&conn, &[DataCategory::LocalLibrary]).unwrap();
        assert_eq!(conn.query_row::<i64, _, _>("SELECT COUNT(*) FROM tracks", [], |r| r.get(0)).unwrap(), 0);
        assert_eq!(conn.query_row::<i64, _, _>("SELECT COUNT(*) FROM song_telemetry WHERE liked = 1", [], |r| r.get(0)).unwrap(), 1);

        // 7. Purge LikedSongs (clears liked = 0 and removes rows with play_count == 0)
        purge_data(&conn, &[DataCategory::LikedSongs]).unwrap();
        assert_eq!(conn.query_row::<i64, _, _>("SELECT COUNT(*) FROM song_telemetry", [], |r| r.get(0)).unwrap(), 0);

        // 8. Factory reset clears everything cleanly
        conn.execute("INSERT INTO playback_events (canonical_key, provider_id, source_id, duration_ms, played_at) VALUES ('art::song', 'local', 't1', 200, datetime('now'))", []).unwrap();
        factory_reset(&conn).unwrap();
        assert_eq!(conn.query_row::<i64, _, _>("SELECT COUNT(*) FROM playback_events", [], |r| r.get(0)).unwrap(), 0);
    }

    #[test]
    fn test_phase1_heavy_rotation_and_cold_start() {
        let conn = Connection::open_in_memory().unwrap();
        init_db_in_memory(&conn).unwrap();

        // 1. Insert local tracks for cold start testing
        conn.execute("INSERT INTO albums (id, title, artist, cover_art_path) VALUES (1, 'In Rainbows', 'Radiohead', '/art/in_rainbows.jpg')", []).unwrap();
        conn.execute("INSERT INTO tracks (id, title, artist, album_id, track_number, file_path) VALUES (1, '15 Step', 'Radiohead', 1, 1, '/music/15step.flac')", []).unwrap();
        conn.execute("INSERT INTO tracks (id, title, artist, album_id, track_number, file_path) VALUES (2, 'Bodysnatchers', 'Radiohead', 1, 2, '/music/bodysnatchers.flac')", []).unwrap();

        let cold_seeds = get_cold_start_local_artists(&conn, 5).unwrap();
        assert_eq!(cold_seeds.len(), 1);
        assert_eq!(cold_seeds[0].artist, "Radiohead");

        // 2. Record plays across 2 artists
        record_playback_event(&conn, "15 Step", "Radiohead", Some("In Rainbows"), None, Some("/art/in_rainbows.jpg"), "local", "1", Some(237000)).unwrap();
        record_playback_event(&conn, "Bodysnatchers", "Radiohead", Some("In Rainbows"), None, Some("/art/in_rainbows.jpg"), "local", "2", Some(242000)).unwrap();
        record_playback_event(&conn, "Around the World", "Daft Punk", Some("Homework"), None, Some("/art/homework.jpg"), "youtube-wasm", "yt-1", Some(429000)).unwrap();

        // 3. Test 7-Day Heavy Rotation
        let hr = get_heavy_rotation_7d(&conn, 5).unwrap();
        assert_eq!(hr.artists.len(), 2);
        assert_eq!(hr.artists[0].artist, "Radiohead");
        assert_eq!(hr.artists[0].total_plays, 2);
        assert_eq!(hr.albums.len(), 2);
        assert_eq!(hr.albums[0].album_title, "In Rainbows");

        // 4. Test Quick Picks scoring with Likes
        toggle_canonical_like(&conn, "daft punk::around the world", None, None, None, None, None, None, None, None).unwrap();
        let qp = get_canonical_quick_picks(&conn, None, 5).unwrap();
        // Daft Punk has 1 play + 1 like -> Score = 1*2 + 1*5 = 7.0
        // Radiohead tracks have 1 play each, not liked -> Score = 1*2 = 2.0
        assert_eq!(qp[0].canonical_key, "daft punk::around the world");

        // 5. Test Forgotten Favorites qualification
        // Neither song is >= 30 days old yet
        let ff = get_canonical_forgotten_favorites(&conn, None, 5).unwrap();
        assert_eq!(ff.len(), 0);

        // Manually age one track to 35 days ago
        conn.execute("UPDATE song_telemetry SET last_played_at = datetime('now', '-35 days') WHERE canonical_key = 'daft punk::around the world'", []).unwrap();
        let ff_aged = get_canonical_forgotten_favorites(&conn, None, 5).unwrap();
        assert_eq!(ff_aged.len(), 1);
        assert_eq!(ff_aged[0].canonical_key, "daft punk::around the world");
    }

    #[test]
    fn test_map_canonical_row_local_and_remote_liked_songs() {
        let conn = Connection::open_in_memory().unwrap();
        init_db_in_memory(&conn).unwrap();

        conn.execute(
            "INSERT INTO tracks (id, title, artist, file_path) VALUES (7, 'Local Song', 'Local Artist', '/music/local_song.flac')",
            [],
        )
        .unwrap();

        toggle_canonical_like(
            &conn,
            "local artist::local song",
            Some("Local Song"),
            Some("Local Artist"),
            Some("Local Album"),
            None,
            Some("local"),
            Some("/music/local_song.flac"),
            Some(7),
            Some(195_000),
        )
        .unwrap();

        toggle_canonical_like(
            &conn,
            "remote artist::remote song",
            Some("Remote Song"),
            Some("Remote Artist"),
            Some("Remote Album"),
            Some("https://img.example/cover.jpg"),
            Some("youtube-wasm"),
            Some("dQw4w9WgXcQ"),
            None,
            Some(212_000),
        )
        .unwrap();

        let liked = get_canonical_liked_songs(&conn, 50).unwrap();
        assert_eq!(liked.len(), 2);

        let local = liked
            .iter()
            .find(|s| s.canonical_key == "local artist::local song")
            .expect("local liked song present");
        assert_eq!(local.local_file_path.as_deref(), Some("/music/local_song.flac"));
        assert_eq!(local.last_provider_id, "local");
        assert_eq!(local.local_track_id, Some(7));

        let remote = liked
            .iter()
            .find(|s| s.canonical_key == "remote artist::remote song")
            .expect("remote liked song present");
        assert_eq!(remote.local_file_path, None);
        assert_eq!(remote.last_provider_id, "youtube-wasm");
        assert_eq!(remote.last_source_id, "dQw4w9WgXcQ");

        let quick_picks = get_canonical_quick_picks(&conn, None, 10).unwrap();
        let qp_local = quick_picks
            .iter()
            .find(|s| s.canonical_key == "local artist::local song")
            .unwrap();
        assert_eq!(qp_local.local_file_path.as_deref(), Some("/music/local_song.flac"));
    }

    fn init_db_in_memory(conn: &Connection) -> rusqlite::Result<()> {
        conn.execute(
            "CREATE TABLE IF NOT EXISTS tracks (
                id INTEGER PRIMARY KEY,
                title TEXT NOT NULL,
                artist TEXT,
                album_id INTEGER,
                track_number INTEGER,
                file_path TEXT UNIQUE NOT NULL
            )",
            [],
        )?;
        conn.execute(
            "CREATE TABLE IF NOT EXISTS albums (
                id INTEGER PRIMARY KEY,
                title TEXT NOT NULL,
                artist TEXT,
                cover_art_path TEXT
            )",
            [],
        )?;
        conn.execute(
            "CREATE TABLE IF NOT EXISTS song_telemetry (
                id INTEGER PRIMARY KEY,
                canonical_key TEXT NOT NULL UNIQUE,
                title TEXT NOT NULL,
                artist TEXT NOT NULL,
                album TEXT,
                genre TEXT,
                cover_art_url TEXT,
                play_count INTEGER NOT NULL DEFAULT 1,
                last_played_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
                liked INTEGER NOT NULL DEFAULT 0,
                local_track_id INTEGER,
                last_provider_id TEXT NOT NULL DEFAULT 'local',
                last_source_id TEXT NOT NULL,
                duration_ms INTEGER
            )",
            [],
        )?;
        conn.execute(
            "CREATE TABLE IF NOT EXISTS playback_events (
                id INTEGER PRIMARY KEY,
                canonical_key TEXT NOT NULL,
                provider_id TEXT NOT NULL,
                source_id TEXT NOT NULL,
                played_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
                duration_ms INTEGER
            )",
            [],
        )?;
        conn.execute(
            "CREATE TABLE IF NOT EXISTS extension_metrics (
                provider_id TEXT PRIMARY KEY,
                total_plays INTEGER NOT NULL DEFAULT 0,
                total_duration_ms INTEGER NOT NULL DEFAULT 0,
                total_resolutions INTEGER NOT NULL DEFAULT 0,
                failed_resolutions INTEGER NOT NULL DEFAULT 0,
                last_used_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP
            )",
            [],
        )?;
        conn.execute(
            "CREATE TABLE IF NOT EXISTS artist_metadata (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                avatar_url TEXT,
                bio TEXT,
                provider_id TEXT NOT NULL DEFAULT 'youtube-wasm',
                updated_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP
            )",
            [],
        )?;
        conn.execute(
            "CREATE TABLE IF NOT EXISTS settings (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            )",
            [],
        )?;
        conn.execute(
            "CREATE TABLE IF NOT EXISTS playlists (
                id INTEGER PRIMARY KEY,
                name TEXT NOT NULL,
                created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP
            )",
            [],
        )?;
        conn.execute(
            "CREATE TABLE IF NOT EXISTS playlist_tracks (
                id INTEGER PRIMARY KEY,
                playlist_id INTEGER NOT NULL,
                track_id INTEGER NOT NULL,
                position INTEGER NOT NULL
            )",
            [],
        )?;
        conn.execute(
            "CREATE TABLE IF NOT EXISTS saved_albums (
                id TEXT PRIMARY KEY,
                title TEXT NOT NULL,
                artist TEXT,
                cover_art_url TEXT,
                provider_id TEXT NOT NULL,
                saved_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP
            )",
            [],
        )?;
        conn.execute(
            "CREATE TABLE IF NOT EXISTS saved_playlists (
                id TEXT PRIMARY KEY,
                title TEXT NOT NULL,
                author TEXT,
                cover_art_url TEXT,
                provider_id TEXT NOT NULL,
                saved_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP
            )",
            [],
        )?;
        conn.execute(
            "CREATE TABLE IF NOT EXISTS provider_storage (
                provider_id TEXT NOT NULL,
                key TEXT NOT NULL,
                value TEXT NOT NULL,
                PRIMARY KEY (provider_id, key)
            )",
            [],
        )?;
        conn.execute(
            "CREATE TABLE IF NOT EXISTS feature_flags (
                flag_key TEXT PRIMARY KEY,
                enabled INTEGER NOT NULL
            )",
            [],
        )?;
        conn.execute(
            "CREATE TABLE IF NOT EXISTS recommendation_cache (
                id INTEGER PRIMARY KEY,
                canonical_seed TEXT NOT NULL,
                cache_payload TEXT NOT NULL,
                expires_at TIMESTAMP NOT NULL
            )",
            [],
        )?;
        conn.execute(
            "CREATE TABLE IF NOT EXISTS feed_cache (
                id INTEGER PRIMARY KEY,
                provider_id TEXT NOT NULL,
                module_id TEXT NOT NULL,
                payload_json TEXT NOT NULL,
                expires_at INTEGER NOT NULL,
                cached_at INTEGER NOT NULL
            )",
            [],
        )?;
        conn.execute(
            "CREATE TABLE IF NOT EXISTS queue_state (
                id INTEGER PRIMARY KEY,
                current_position INTEGER NOT NULL DEFAULT 0,
                repeat_mode TEXT NOT NULL DEFAULT 'off',
                queue_mode TEXT NOT NULL DEFAULT 'normal'
            )",
            [],
        )?;
        conn.execute(
            "CREATE TABLE IF NOT EXISTS queued_tracks (
                id INTEGER PRIMARY KEY,
                queue_state_id INTEGER NOT NULL,
                position INTEGER NOT NULL,
                instance_id TEXT NOT NULL,
                title TEXT NOT NULL,
                artist TEXT,
                album TEXT,
                cover_art_url TEXT,
                duration_ms INTEGER,
                isrc TEXT,
                source_type TEXT NOT NULL,
                track_id INTEGER,
                file_path TEXT,
                album_id INTEGER,
                provider_id TEXT,
                remote_track_id TEXT,
                stream_url TEXT,
                quality_hint TEXT,
                FOREIGN KEY (queue_state_id) REFERENCES queue_state(id) ON DELETE CASCADE
            )",
            [],
        )?;
        conn.execute(
            "CREATE TABLE IF NOT EXISTS shuffle_order (
                queue_state_id INTEGER NOT NULL,
                shuffled_index INTEGER NOT NULL,
                original_index INTEGER NOT NULL,
                PRIMARY KEY (queue_state_id, shuffled_index),
                FOREIGN KEY (queue_state_id) REFERENCES queue_state(id) ON DELETE CASCADE
            )",
            [],
        )?;
        conn.execute(
            "CREATE TABLE IF NOT EXISTS queue_history (
                id INTEGER PRIMARY KEY,
                canonical_key TEXT NOT NULL,
                played_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP
            )",
            [],
        )?;
        conn.execute(
            "CREATE TABLE IF NOT EXISTS queue_snapshots (
                id INTEGER PRIMARY KEY,
                snapshot_name TEXT NOT NULL,
                created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
                payload_json TEXT NOT NULL
            )",
            [],
        )?;
        Ok(())
    }
}

pub fn get_feed_cache(conn: &rusqlite::Connection, provider_id: &str, module_id: &str) -> Result<Option<String>, rusqlite::Error> {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64;
    
    let mut stmt = conn.prepare(
        "SELECT payload_json FROM feed_cache 
         WHERE provider_id = ?1 AND module_id = ?2 
           AND (?3 - fetched_at) < ttl_seconds"
    )?;
    
    let mut rows = stmt.query(rusqlite::params![provider_id, module_id, now])?;
    if let Some(row) = rows.next()? {
        let payload: String = row.get(0)?;
        Ok(Some(payload))
    } else {
        Ok(None)
    }
}

pub fn set_feed_cache(
    conn: &rusqlite::Connection,
    provider_id: &str,
    module_id: &str,
    payload_json: &str,
    ttl_seconds: i64,
) -> Result<(), rusqlite::Error> {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64;
    
    conn.execute(
        "INSERT INTO feed_cache (provider_id, module_id, payload_json, fetched_at, ttl_seconds)
         VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT(provider_id, module_id) DO UPDATE SET
            payload_json = excluded.payload_json,
            fetched_at = excluded.fetched_at,
            ttl_seconds = excluded.ttl_seconds",
        rusqlite::params![provider_id, module_id, payload_json, now, ttl_seconds],
    )?;

    let _ = conn.execute(
        "DELETE FROM feed_cache WHERE (?1 - fetched_at) >= ttl_seconds",
        rusqlite::params![now],
    );

    Ok(())
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SavedAlbum {
    pub id: String,
    pub title: String,
    pub artist: Option<String>,
    pub cover_art_url: Option<String>,
    pub provider_id: String,
    pub created_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SavedPlaylist {
    pub id: String,
    pub title: String,
    pub author: Option<String>,
    pub cover_art_url: Option<String>,
    pub provider_id: String,
    pub created_at: Option<String>,
}

pub fn toggle_saved_album(
    conn: &rusqlite::Connection,
    id: &str,
    title: &str,
    artist: Option<&str>,
    cover_art_url: Option<&str>,
    provider_id: &str,
) -> Result<bool, rusqlite::Error> {
    let mut stmt = conn.prepare("SELECT id FROM saved_albums WHERE id = ?1")?;
    let exists = stmt.exists(rusqlite::params![id])?;

    if exists {
        conn.execute("DELETE FROM saved_albums WHERE id = ?1", rusqlite::params![id])?;
        Ok(false)
    } else {
        conn.execute(
            "INSERT INTO saved_albums (id, title, artist, cover_art_url, provider_id) VALUES (?1, ?2, ?3, ?4, ?5)",
            rusqlite::params![id, title, artist, cover_art_url, provider_id],
        )?;
        Ok(true)
    }
}

pub fn get_saved_albums(conn: &rusqlite::Connection) -> Result<Vec<SavedAlbum>, rusqlite::Error> {
    let mut stmt = conn.prepare(
        "SELECT id, title, artist, cover_art_url, provider_id, created_at FROM saved_albums ORDER BY created_at DESC"
    )?;
    let rows = stmt.query_map([], |row| {
        Ok(SavedAlbum {
            id: row.get(0)?,
            title: row.get(1)?,
            artist: row.get(2)?,
            cover_art_url: row.get(3)?,
            provider_id: row.get(4)?,
            created_at: row.get(5)?,
        })
    })?;

    let mut list = Vec::new();
    for r in rows {
        list.push(r?);
    }
    Ok(list)
}

pub fn toggle_saved_playlist(
    conn: &rusqlite::Connection,
    id: &str,
    title: &str,
    author: Option<&str>,
    cover_art_url: Option<&str>,
    provider_id: &str,
) -> Result<bool, rusqlite::Error> {
    let mut stmt = conn.prepare("SELECT id FROM saved_playlists WHERE id = ?1")?;
    let exists = stmt.exists(rusqlite::params![id])?;

    if exists {
        conn.execute("DELETE FROM saved_playlists WHERE id = ?1", rusqlite::params![id])?;
        Ok(false)
    } else {
        conn.execute(
            "INSERT INTO saved_playlists (id, title, author, cover_art_url, provider_id) VALUES (?1, ?2, ?3, ?4, ?5)",
            rusqlite::params![id, title, author, cover_art_url, provider_id],
        )?;
        Ok(true)
    }
}

pub fn get_saved_playlists(conn: &rusqlite::Connection) -> Result<Vec<SavedPlaylist>, rusqlite::Error> {
    let mut stmt = conn.prepare(
        "SELECT id, title, author, cover_art_url, provider_id, created_at FROM saved_playlists ORDER BY created_at DESC"
    )?;
    let rows = stmt.query_map([], |row| {
        Ok(SavedPlaylist {
            id: row.get(0)?,
            title: row.get(1)?,
            author: row.get(2)?,
            cover_art_url: row.get(3)?,
            provider_id: row.get(4)?,
            created_at: row.get(5)?,
        })
    })?;

    let mut list = Vec::new();
    for r in rows {
        list.push(r?);
    }
    Ok(list)
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ArtistMetadata {
    pub id: String,
    pub name: String,
    pub avatar_url: Option<String>,
    pub bio: Option<String>,
    pub provider_id: String,
    pub updated_at: Option<String>,
}

pub fn upsert_artist_metadata(
    conn: &rusqlite::Connection,
    id: &str,
    name: &str,
    avatar_url: Option<&str>,
    bio: Option<&str>,
    provider_id: &str,
) -> Result<(), rusqlite::Error> {
    conn.execute(
        "INSERT INTO artist_metadata (id, name, avatar_url, bio, provider_id, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, CURRENT_TIMESTAMP)
         ON CONFLICT(id) DO UPDATE SET
            name = excluded.name,
            avatar_url = COALESCE(excluded.avatar_url, artist_metadata.avatar_url),
            bio = COALESCE(excluded.bio, artist_metadata.bio),
            provider_id = excluded.provider_id,
            updated_at = CURRENT_TIMESTAMP",
        rusqlite::params![id, name, avatar_url, bio, provider_id],
    )?;
    Ok(())
}

pub fn get_artist_metadata(
    conn: &rusqlite::Connection,
    query: &str,
) -> Result<Option<ArtistMetadata>, rusqlite::Error> {
    let lower_q = query.trim().to_lowercase();
    let mut stmt = conn.prepare(
        "SELECT id, name, avatar_url, bio, provider_id, updated_at
         FROM artist_metadata
         WHERE LOWER(id) = ?1 OR LOWER(name) = ?1
         LIMIT 1"
    )?;
    let mut rows = stmt.query(rusqlite::params![lower_q])?;
    if let Some(row) = rows.next()? {
        Ok(Some(ArtistMetadata {
            id: row.get(0)?,
            name: row.get(1)?,
            avatar_url: row.get(2)?,
            bio: row.get(3)?,
            provider_id: row.get(4)?,
            updated_at: row.get(5)?,
        }))
    } else {
        Ok(None)
    }
}

pub fn set_feature_flag(
    conn: &rusqlite::Connection,
    key: &str,
    enabled: bool,
) -> Result<(), rusqlite::Error> {
    conn.execute(
        "INSERT INTO feature_flags (key, enabled, updated_at)
         VALUES (?1, ?2, CURRENT_TIMESTAMP)
         ON CONFLICT(key) DO UPDATE SET
            enabled = excluded.enabled,
            updated_at = CURRENT_TIMESTAMP",
        rusqlite::params![key, enabled as i64],
    )?;
    Ok(())
}

pub fn reset_feature_flags(conn: &rusqlite::Connection) -> Result<(), rusqlite::Error> {
    conn.execute("DELETE FROM feature_flags", [])?;
    Ok(())
}


pub fn get_markov_autoplay_candidate(
    conn: &rusqlite::Connection,
    seed_artist: Option<&str>,
    seed_album_id: Option<i64>,
    seed_track_id: Option<i64>,
    seed_file_path: Option<&str>,
    seed_duration_ms: Option<u64>,
) -> Result<Option<LocalTrack>, rusqlite::Error> {
    use rand::Rng;

    let mut stmt = conn.prepare(
        "SELECT 
            t.id, 
            t.title, 
            t.artist, 
            t.album_id, 
            t.genre,
            t.track_number, 
            t.file_path,
            a.title as album_title,
            COALESCE(st.play_count, 0) as play_count,
            st.last_played_at,
            COALESCE(st.liked, 0) as liked,
            COALESCE(st.duration_ms, 0) as duration_ms,
            CASE 
                WHEN st.last_played_at IS NOT NULL AND st.last_played_at >= datetime('now', '-120 minutes') THEN 1 
                ELSE 0 
            END as recently_played_120m,
            CASE 
                WHEN st.last_played_at IS NOT NULL THEN (julianday('now') - julianday(st.last_played_at)) * 24.0
                ELSE 999.0
            END as hours_since_played
        FROM tracks t
        LEFT JOIN albums a ON t.album_id = a.id
        LEFT JOIN song_telemetry st ON (st.local_track_id = t.id OR st.canonical_key = (LOWER(TRIM(COALESCE(t.artist, ''))) || '::' || LOWER(TRIM(t.title))))"
    )?;

    struct InternalMarkovCandidate {
        track: LocalTrack,
        #[allow(dead_code)]
        album_title: Option<String>,
        play_count: i64,
        liked: bool,
        duration_ms: u64,
        recently_played_120m: bool,
        hours_since_played: f64,
    }

    let rows = stmt.query_map([], |row| {
        Ok(InternalMarkovCandidate {
            track: LocalTrack {
                id: row.get(0)?,
                title: row.get(1)?,
                artist: row.get(2)?,
                album_id: row.get(3)?,
                genre: row.get(4)?,
                track_number: row.get(5)?,
                file_path: row.get(6)?,
            },
            album_title: row.get(7)?,
            play_count: row.get(8)?,
            liked: row.get::<_, i64>(10)? == 1,
            duration_ms: row.get::<_, i64>(11)? as u64,
            recently_played_120m: row.get::<_, i64>(12)? == 1,
            hours_since_played: row.get::<_, f64>(13)?,
        })
    })?;

    let mut pool: Vec<InternalMarkovCandidate> = Vec::new();
    for r in rows {
        let cand = r?;
        if let Some(s_id) = seed_track_id {
            if cand.track.id == s_id {
                continue;
            }
        }
        if let Some(s_fp) = seed_file_path {
            if cand.track.file_path == s_fp {
                continue;
            }
        }
        pool.push(cand);
    }

    if pool.is_empty() {
        return Ok(None);
    }

    let filtered_pool: Vec<InternalMarkovCandidate> = pool
        .iter()
        .filter(|c| !c.recently_played_120m)
        .map(|c| InternalMarkovCandidate {
            track: c.track.clone(),
            album_title: c.album_title.clone(),
            play_count: c.play_count,
            liked: c.liked,
            duration_ms: c.duration_ms,
            recently_played_120m: c.recently_played_120m,
            hours_since_played: c.hours_since_played,
        })
        .collect();

    let candidate_pool = if filtered_pool.len() >= 3 {
        filtered_pool
    } else {
        pool
    };

    let s_artist_lower = seed_artist.map(|a| a.trim().to_lowercase()).unwrap_or_default();
    let mut rng = rand::thread_rng();

    let mut scored: Vec<(LocalTrack, f64)> = candidate_pool
        .into_iter()
        .map(|c| {
            let mut score: f64 = 0.0;

            // 1. Artist Affinity (weight 40)
            if let Some(cand_artist) = &c.track.artist {
                let cand_artist_lower = cand_artist.trim().to_lowercase();
                if !s_artist_lower.is_empty() && cand_artist_lower == s_artist_lower {
                    score += 40.0;
                } else if !s_artist_lower.is_empty() && (cand_artist_lower.contains(&s_artist_lower) || s_artist_lower.contains(&cand_artist_lower)) {
                    score += 20.0;
                }
            }

            // 2. Album Affinity (weight 20)
            if seed_album_id.is_some() && seed_album_id == c.track.album_id {
                score += 20.0;
            }

            // 3. Genre / Lexical Affinity (weight 15)
            if let Some(cand_artist) = &c.track.artist {
                if !s_artist_lower.is_empty() {
                    let first_s = s_artist_lower.split_whitespace().next().unwrap_or("");
                    let first_c = cand_artist.trim().to_lowercase();
                    if !first_s.is_empty() && first_c.contains(first_s) {
                        score += 15.0;
                    }
                }
            }

            // 4. Duration Affinity (weight 10)
            if let Some(s_dur) = seed_duration_ms {
                if s_dur > 0 && c.duration_ms > 0 {
                    let diff = (s_dur as f64 - c.duration_ms as f64).abs();
                    let ratio = (1.0 - (diff / 180000.0)).clamp(0.0, 1.0);
                    score += 10.0 * ratio;
                } else {
                    score += 5.0;
                }
            } else {
                score += 5.0;
            }

            // 5. Liked Bonus (+15)
            if c.liked {
                score += 15.0;
            }

            // 6. Play Count Bonus (+ up to 15)
            let play_count_bonus = ((c.play_count as f64 + 1.0).ln() * 3.75).min(15.0);
            score += play_count_bonus;

            // 7. Recency Penalty (subtraction up to 20 if played in last 24h)
            if c.hours_since_played < 24.0 {
                let recency_penalty = 20.0 * (1.0 - (c.hours_since_played / 24.0));
                score -= recency_penalty;
            }

            // 8. Exploration Jitter / Noise (0.0..5.0)
            let noise: f64 = rng.gen_range(0.0..5.0);
            score += noise;

            let final_score = score.max(0.1);
            (c.track, final_score)
        })
        .collect();

    scored.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    scored.truncate(15);

    if scored.is_empty() {
        return Ok(None);
    }

    let max_score = scored[0].1;
    let temp = 0.7 * 20.0;
    let weights: Vec<f64> = scored
        .iter()
        .map(|(_, s)| ((s - max_score) / temp).exp())
        .collect();

    let total_weight: f64 = weights.iter().sum();
    if total_weight <= 0.0 {
        return Ok(Some(scored[0].0.clone()));
    }

    let mut sample_target = rng.gen_range(0.0..total_weight);
    for (i, w) in weights.iter().enumerate() {
        if sample_target <= *w {
            return Ok(Some(scored[i].0.clone()));
        }
        sample_target -= *w;
    }

    Ok(Some(scored.last().unwrap().0.clone()))
}

// ── Downloads & Offline Subsystem Queries (Phase 2) ──────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DownloadRecord {
    pub id: String,
    pub entity_type: String, // "track", "album", "playlist"
    pub entity_id: Option<String>,
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub total_items: u32,
    pub completed_items: u32,
    pub status: String,
    pub created_at: Option<String>,
    pub updated_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DownloadItemRecord {
    pub id: String,
    pub download_id: String,
    pub track_title: String,
    pub artist: String,
    pub album: Option<String>,
    pub track_number: Option<u32>,
    pub provider_id: Option<String>,
    pub download_url: Option<String>,
    pub dest_file_path: Option<String>,
    pub temp_file_path: Option<String>,
    pub total_bytes: u64,
    pub downloaded_bytes: u64,
    pub status: String,
    pub error_message: Option<String>,
    pub retry_count: u32,
    pub created_at: Option<String>,
    pub updated_at: Option<String>,
    pub native_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DownloadJobSummary {
    pub download: DownloadRecord,
    pub items: Vec<DownloadItemRecord>,
}

pub fn enqueue_download_job(
    conn: &mut Connection,
    download: &DownloadRecord,
    items: &[DownloadItemRecord],
) -> Result<(), String> {
    let tx = conn.transaction().map_err(|e| e.to_string())?;

    tx.execute(
        "INSERT INTO downloads (id, entity_type, entity_id, title, artist, album, total_items, completed_items, status)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        rusqlite::params![
            &download.id,
            &download.entity_type,
            &download.entity_id,
            &download.title,
            &download.artist,
            &download.album,
            download.total_items,
            download.completed_items,
            &download.status,
        ],
    ).map_err(|e| e.to_string())?;

    for item in items {
        tx.execute(
            "INSERT INTO download_items (
                id, download_id, track_title, artist, album, track_number,
                provider_id, download_url, dest_file_path, temp_file_path,
                total_bytes, downloaded_bytes, status, error_message, retry_count, native_id
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)",
            rusqlite::params![
                &item.id,
                &item.download_id,
                &item.track_title,
                &item.artist,
                &item.album,
                item.track_number,
                &item.provider_id,
                &item.download_url,
                &item.dest_file_path,
                &item.temp_file_path,
                item.total_bytes as i64,
                item.downloaded_bytes as i64,
                &item.status,
                &item.error_message,
                item.retry_count,
                &item.native_id,
            ],
        ).map_err(|e| e.to_string())?;
    }

    tx.commit().map_err(|e| e.to_string())?;
    Ok(())
}

pub fn update_download_item_progress(
    conn: &Connection,
    item_id: &str,
    downloaded_bytes: u64,
    total_bytes: u64,
) -> Result<(), String> {
    conn.execute(
        "UPDATE download_items
         SET downloaded_bytes = ?1,
             total_bytes = CASE WHEN ?2 > 0 THEN ?2 ELSE total_bytes END,
             updated_at = CURRENT_TIMESTAMP
         WHERE id = ?3",
        rusqlite::params![downloaded_bytes as i64, total_bytes as i64, item_id],
    ).map_err(|e| e.to_string())?;
    Ok(())
}

pub fn set_download_item_status(
    conn: &Connection,
    item_id: &str,
    status: &str,
    error_message: Option<&str>,
) -> Result<(), String> {
    conn.execute(
        "UPDATE download_items
         SET status = ?1, error_message = ?2, updated_at = CURRENT_TIMESTAMP
         WHERE id = ?3",
        rusqlite::params![status, error_message, item_id],
    ).map_err(|e| e.to_string())?;
    Ok(())
}

pub fn complete_download_item(
    conn: &mut Connection,
    item_id: &str,
    local_path: &str,
    track_data: &TrackData,
) -> Result<i64, String> {
    let tx = conn.transaction().map_err(|e| e.to_string())?;

    tx.execute(
        "UPDATE download_items
         SET status = 'completed', dest_file_path = ?1, error_message = NULL, updated_at = CURRENT_TIMESTAMP
         WHERE id = ?2",
        rusqlite::params![local_path, item_id],
    ).map_err(|e| e.to_string())?;

    let parent_id: Option<String> = tx.query_row(
        "SELECT download_id FROM download_items WHERE id = ?1",
        [item_id],
        |row| row.get(0),
    ).ok();

    if let Some(ref pid) = parent_id {
        tx.execute(
            "UPDATE downloads
             SET completed_items = (SELECT COUNT(*) FROM download_items WHERE download_id = ?1 AND status = 'completed'),
                 status = CASE
                     WHEN (SELECT COUNT(*) FROM download_items WHERE download_id = ?1 AND status = 'completed') >= total_items THEN 'completed'
                     ELSE 'downloading'
                 END,
                 updated_at = CURRENT_TIMESTAMP
             WHERE id = ?1",
            [pid],
        ).map_err(|e| e.to_string())?;
    }

    let (album_title, album_artist) = match track_data.album.as_deref() {
        Some(a) if !a.trim().is_empty() && !a.trim().eq_ignore_ascii_case("Unknown Album") => {
            (a.trim(), track_data.artist.as_deref().unwrap_or("Unknown Artist"))
        }
        _ => ("Unknown Album", "Various Artists"),
    };

    tx.execute(
        "INSERT OR IGNORE INTO albums (title, artist) VALUES (?1, ?2)",
        rusqlite::params![album_title, album_artist],
    ).map_err(|e| e.to_string())?;

    let album_id: Option<i64> = tx.query_row(
        "SELECT id FROM albums WHERE title = ?1 AND artist = ?2",
        rusqlite::params![album_title, album_artist],
        |row| row.get(0),
    ).ok();

    tx.execute(
        "INSERT OR REPLACE INTO tracks (title, artist, album_id, track_number, file_path)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        rusqlite::params![
            &track_data.title,
            &track_data.artist,
            album_id,
            &track_data.track_number,
            &track_data.file_path
        ],
    ).map_err(|e| e.to_string())?;

    let track_id: i64 = tx.query_row(
        "SELECT id FROM tracks WHERE file_path = ?1",
        [&track_data.file_path],
        |row| row.get(0),
    ).map_err(|e| e.to_string())?;

    tx.commit().map_err(|e| e.to_string())?;
    Ok(track_id)
}

pub fn set_download_job_status(
    conn: &Connection,
    download_id: &str,
    status: &str,
) -> Result<(), String> {
    conn.execute(
        "UPDATE downloads SET status = ?1, updated_at = CURRENT_TIMESTAMP WHERE id = ?2",
        rusqlite::params![status, download_id],
    ).map_err(|e| e.to_string())?;

    if status == "cancelled" || status == "paused" {
        conn.execute(
            "UPDATE download_items
             SET status = ?1, updated_at = CURRENT_TIMESTAMP
             WHERE download_id = ?2 AND status NOT IN ('completed')",
            rusqlite::params![status, download_id],
        ).map_err(|e| e.to_string())?;
    } else if status == "queued" {
        conn.execute(
            "UPDATE download_items
             SET status = 'queued',
                 error_message = NULL,
                 retry_count = CASE WHEN status = 'failed' THEN retry_count + 1 ELSE retry_count END,
                 updated_at = CURRENT_TIMESTAMP
             WHERE download_id = ?1 AND status NOT IN ('completed')",
            rusqlite::params![download_id],
        ).map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub fn get_download_queue(conn: &Connection) -> Result<Vec<DownloadJobSummary>, String> {
    let mut stmt = conn.prepare(
        "SELECT id, entity_type, entity_id, title, artist, album, total_items, completed_items, status,
                strftime('%Y-%m-%dT%H:%M:%fZ', created_at), strftime('%Y-%m-%dT%H:%M:%fZ', updated_at)
         FROM downloads
         ORDER BY created_at DESC LIMIT 100",
    ).map_err(|e| e.to_string())?;

    let downloads: Vec<DownloadRecord> = stmt.query_map([], |row| {
        Ok(DownloadRecord {
            id: row.get(0)?,
            entity_type: row.get(1)?,
            entity_id: row.get(2)?,
            title: row.get(3)?,
            artist: row.get(4)?,
            album: row.get(5)?,
            total_items: row.get(6)?,
            completed_items: row.get(7)?,
            status: row.get(8)?,
            created_at: row.get(9)?,
            updated_at: row.get(10)?,
        })
    }).map_err(|e| e.to_string())?.flatten().collect();

    let mut item_stmt = conn.prepare(
        "SELECT id, download_id, track_title, artist, album, track_number, provider_id, download_url,
                dest_file_path, temp_file_path, total_bytes, downloaded_bytes, status, error_message,
                retry_count, strftime('%Y-%m-%dT%H:%M:%fZ', created_at), strftime('%Y-%m-%dT%H:%M:%fZ', updated_at),
                native_id
         FROM download_items
         WHERE download_id = ?1
         ORDER BY track_number ASC, id ASC",
    ).map_err(|e| e.to_string())?;

    let mut summaries = Vec::new();
    for d in downloads {
        let items: Vec<DownloadItemRecord> = item_stmt.query_map([&d.id], |row| {
            let total_b: i64 = row.get(10)?;
            let dl_b: i64 = row.get(11)?;
            Ok(DownloadItemRecord {
                id: row.get(0)?,
                download_id: row.get(1)?,
                track_title: row.get(2)?,
                artist: row.get(3)?,
                album: row.get(4)?,
                track_number: row.get(5)?,
                provider_id: row.get(6)?,
                download_url: row.get(7)?,
                dest_file_path: row.get(8)?,
                temp_file_path: row.get(9)?,
                total_bytes: total_b.max(0) as u64,
                downloaded_bytes: dl_b.max(0) as u64,
                status: row.get(12)?,
                error_message: row.get(13)?,
                retry_count: row.get(14)?,
                created_at: row.get(15)?,
                updated_at: row.get(16)?,
                native_id: row.get(17).ok().flatten(),
            })
        }).map_err(|e| e.to_string())?.flatten().collect();

        summaries.push(DownloadJobSummary {
            download: d,
            items,
        });
    }

    Ok(summaries)
}

pub fn get_active_download_items(conn: &Connection) -> Result<Vec<DownloadItemRecord>, String> {
    let mut stmt = conn.prepare(
        "SELECT id, download_id, track_title, artist, album, track_number, provider_id, download_url,
                dest_file_path, temp_file_path, total_bytes, downloaded_bytes, status, error_message,
                retry_count, strftime('%Y-%m-%dT%H:%M:%fZ', created_at), strftime('%Y-%m-%dT%H:%M:%fZ', updated_at),
                native_id
         FROM download_items
         WHERE status IN ('queued', 'downloading', 'resolving', 'processing')
         ORDER BY created_at ASC",
    ).map_err(|e| e.to_string())?;

    let items = stmt.query_map([], |row| {
        let total_b: i64 = row.get(10)?;
        let dl_b: i64 = row.get(11)?;
        Ok(DownloadItemRecord {
            id: row.get(0)?,
            download_id: row.get(1)?,
            track_title: row.get(2)?,
            artist: row.get(3)?,
            album: row.get(4)?,
            track_number: row.get(5)?,
            provider_id: row.get(6)?,
            download_url: row.get(7)?,
            dest_file_path: row.get(8)?,
            temp_file_path: row.get(9)?,
            total_bytes: total_b.max(0) as u64,
            downloaded_bytes: dl_b.max(0) as u64,
            status: row.get(12)?,
            error_message: row.get(13)?,
            retry_count: row.get(14)?,
            created_at: row.get(15)?,
            updated_at: row.get(16)?,
            native_id: row.get(17).ok().flatten(),
        })
    }).map_err(|e| e.to_string())?.flatten().collect();

    Ok(items)
}

pub fn delete_download_job(conn: &Connection, download_id: &str) -> Result<(), String> {
    conn.execute("DELETE FROM downloads WHERE id = ?1", [download_id])
        .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn retry_download_item(
    conn: &Connection,
    item_id: &str,
) -> Result<String, String> {
    let download_id: String = conn.query_row(
        "SELECT download_id FROM download_items WHERE id = ?1",
        [item_id],
        |row| row.get(0),
    ).map_err(|e| format!("Download item not found: {}", e))?;

    conn.execute(
        "UPDATE download_items
         SET status = 'queued',
             error_message = NULL,
             retry_count = retry_count + 1,
             updated_at = CURRENT_TIMESTAMP
         WHERE id = ?1",
        rusqlite::params![item_id],
    ).map_err(|e| e.to_string())?;

    conn.execute(
        "UPDATE downloads
         SET status = 'queued',
             updated_at = CURRENT_TIMESTAMP
         WHERE id = ?1 AND status != 'downloading'",
        rusqlite::params![download_id],
    ).map_err(|e| e.to_string())?;

    Ok(download_id)
}

pub fn dismiss_download_item(
    conn: &Connection,
    item_id: &str,
) -> Result<(), String> {
    let download_id: Option<String> = conn.query_row(
        "SELECT download_id FROM download_items WHERE id = ?1",
        [item_id],
        |row| row.get(0),
    ).ok();

    conn.execute("DELETE FROM download_items WHERE id = ?1", [item_id])
        .map_err(|e| e.to_string())?;

    if let Some(ref did) = download_id {
        let remaining: i64 = conn.query_row(
            "SELECT COUNT(*) FROM download_items WHERE download_id = ?1",
            [did],
            |row| row.get(0),
        ).unwrap_or(0);

        if remaining == 0 {
            let _ = conn.execute("DELETE FROM downloads WHERE id = ?1", [did]);
        } else {
            let completed: i64 = conn.query_row(
                "SELECT COUNT(*) FROM download_items WHERE download_id = ?1 AND status = 'completed'",
                [did],
                |row| row.get(0),
            ).unwrap_or(0);

            let new_status = if completed >= remaining { "completed" } else { "downloading" };
            let _ = conn.execute(
                "UPDATE downloads
                 SET total_items = ?1,
                     completed_items = ?2,
                     status = ?3,
                     updated_at = CURRENT_TIMESTAMP
                 WHERE id = ?4",
                rusqlite::params![remaining, completed, new_status, did],
            );
        }
    }

    Ok(())
}

pub fn retry_all_failed_downloads(conn: &Connection) -> Result<Vec<String>, String> {
    let mut stmt = conn.prepare(
        "SELECT DISTINCT download_id FROM download_items WHERE status = 'failed'"
    ).map_err(|e| e.to_string())?;

    let download_ids: Vec<String> = stmt.query_map([], |row| row.get(0))
        .map_err(|e| e.to_string())?
        .filter_map(|r| r.ok())
        .collect();

    conn.execute(
        "UPDATE download_items
         SET status = 'queued',
             error_message = NULL,
             retry_count = retry_count + 1,
             updated_at = CURRENT_TIMESTAMP
         WHERE status = 'failed'",
        [],
    ).map_err(|e| e.to_string())?;

    for did in &download_ids {
        let _ = conn.execute(
            "UPDATE downloads SET status = 'queued', updated_at = CURRENT_TIMESTAMP WHERE id = ?1",
            [did],
        );
    }

    Ok(download_ids)
}

pub fn clear_completed_downloads(conn: &Connection) -> Result<(), String> {
    conn.execute("DELETE FROM download_items WHERE status = 'completed'", [])
        .map_err(|e| e.to_string())?;
    conn.execute("DELETE FROM downloads WHERE status = 'completed'", [])
        .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn get_downloaded_tracks(conn: &Connection) -> Result<Vec<LocalTrack>, String> {
    let mut tracks = Vec::new();
    let mut stmt = conn.prepare(
        "SELECT t.id, t.title, t.artist, t.album_id, t.genre, t.track_number, t.file_path
         FROM tracks t
         LEFT JOIN download_items di ON di.dest_file_path = t.file_path
         WHERE di.status = 'completed' OR t.file_path LIKE '%/Lyria/%' OR t.file_path LIKE '%\\Lyria\\%'
         GROUP BY t.id
         ORDER BY COALESCE(di.updated_at, t.id) DESC"
    ).map_err(|e| e.to_string())?;

    let track_iter = stmt.query_map([], |row| {
        Ok(LocalTrack {
            id: row.get(0)?,
            title: row.get(1)?,
            artist: row.get(2)?,
            album_id: row.get(3)?,
            genre: row.get(4)?,
            track_number: row.get(5)?,
            file_path: row.get(6)?,
        })
    }).map_err(|e| e.to_string())?;

    for t in track_iter.flatten() {
        tracks.push(t);
    }
    Ok(tracks)
}

pub fn get_cached_lyrics(
    conn: &Connection,
    canonical_key: &str,
    provider_id: Option<&str>,
) -> Result<Option<crate::lyrics::LyricsResult>, String> {
    if let Some(pid) = provider_id {
        let mut stmt = conn.prepare_cached(
            "SELECT lyrics_json FROM lyrics_cache WHERE canonical_key = ?1 AND provider_id = ?2 LIMIT 1",
        ).map_err(|e| e.to_string())?;
        let mut rows = stmt.query(rusqlite::params![canonical_key, pid]).map_err(|e| e.to_string())?;
        if let Some(row) = rows.next().map_err(|e| e.to_string())? {
            let json_str: String = row.get(0).map_err(|e| e.to_string())?;
            if let Ok(lyrics) = serde_json::from_str(&json_str) {
                return Ok(Some(lyrics));
            }
        }
        Ok(None)
    } else {
        let mut stmt = conn.prepare_cached(
            "SELECT lyrics_json FROM lyrics_cache WHERE canonical_key = ?1 ORDER BY is_manual DESC, updated_at DESC LIMIT 1",
        ).map_err(|e| e.to_string())?;
        let mut rows = stmt.query(rusqlite::params![canonical_key]).map_err(|e| e.to_string())?;
        if let Some(row) = rows.next().map_err(|e| e.to_string())? {
            let json_str: String = row.get(0).map_err(|e| e.to_string())?;
            if let Ok(lyrics) = serde_json::from_str(&json_str) {
                return Ok(Some(lyrics));
            }
        }
        Ok(None)
    }
}

pub fn save_cached_lyrics(
    conn: &Connection,
    canonical_key: &str,
    lyrics: &crate::lyrics::LyricsResult,
    is_manual: bool,
) -> Result<(), String> {
    let lyrics_json = serde_json::to_string(lyrics).map_err(|e| e.to_string())?;
    let format_str = match lyrics.format {
        crate::lyrics::LyricsFormat::Synced => "synced",
        crate::lyrics::LyricsFormat::Plain => "plain",
    };
    let instrumental_int = if lyrics.instrumental { 1 } else { 0 };
    let is_manual_int = if is_manual { 1 } else { 0 };

    conn.execute(
        "INSERT INTO lyrics_cache (canonical_key, provider_id, format, lyrics_json, instrumental, is_manual, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, CURRENT_TIMESTAMP)
         ON CONFLICT(canonical_key, provider_id) DO UPDATE SET
            format = excluded.format,
            lyrics_json = excluded.lyrics_json,
            instrumental = excluded.instrumental,
            is_manual = excluded.is_manual,
            updated_at = CURRENT_TIMESTAMP",
        rusqlite::params![canonical_key, lyrics.provider_id, format_str, lyrics_json, instrumental_int, is_manual_int],
    ).map_err(|e| e.to_string())?;

    Ok(())
}

pub fn clear_lyrics_cache(
    conn: &Connection,
    canonical_key: Option<&str>,
) -> Result<(), String> {
    if let Some(key) = canonical_key {
        conn.execute("DELETE FROM lyrics_cache WHERE canonical_key = ?1", rusqlite::params![key])
            .map_err(|e| e.to_string())?;
    } else {
        conn.execute("DELETE FROM lyrics_cache", [])
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}
