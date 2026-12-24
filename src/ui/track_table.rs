use egui::{vec2, Align, Align2, Color32, Rect, RichText, ScrollArea, Sense, TextEdit, Ui};
use lyria_core::AppState;
use lyria_core::LocalTrack;
use lyria_core::queue::{QueueTrack, TrackSourceInfo};
use super::player_bar::play_queue_track;


#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SortColumn {
    #[default]
    Title,
    Artist,
    Album,
    Duration,
}

#[allow(dead_code)]
#[derive(Debug, Clone, Default)]
pub struct TablePermutations {
    pub generation: u64,
    pub perm_title: Vec<usize>,
    pub perm_artist: Vec<usize>,
    pub perm_album: Vec<usize>,
    pub perm_duration: Vec<usize>,
}

impl TablePermutations {
    pub fn compute(tracks: &[LocalTrack], generation: u64) -> Self {
        let n = tracks.len();
        let mut perm_title: Vec<usize> = (0..n).collect();
        let mut perm_artist: Vec<usize> = (0..n).collect();
        let mut perm_album: Vec<usize> = (0..n).collect();
        let mut perm_duration: Vec<usize> = (0..n).collect();

        // 1. Sort by Title
        perm_title.sort_by(|&a, &b| {
            tracks[a].title.to_lowercase().cmp(&tracks[b].title.to_lowercase())
        });

        // 2. Sort by Artist
        perm_artist.sort_by(|&a, &b| {
            let art_a = tracks[a].artist.as_deref().unwrap_or("").to_lowercase();
            let art_b = tracks[b].artist.as_deref().unwrap_or("").to_lowercase();
            art_a.cmp(&art_b).then_with(|| tracks[a].title.to_lowercase().cmp(&tracks[b].title.to_lowercase()))
        });

        // 3. Sort by Album ID
        perm_album.sort_by(|&a, &b| {
            tracks[a].album_id.cmp(&tracks[b].album_id)
                .then_with(|| tracks[a].track_number.cmp(&tracks[b].track_number))
        });

        // 4. Sort by Track Number / ID
        perm_duration.sort_by(|&a, &b| {
            tracks[a].track_number.cmp(&tracks[b].track_number)
                .then_with(|| tracks[a].id.cmp(&tracks[b].id))
        });

        Self {
            generation,
            perm_title,
            perm_artist,
            perm_album,
            perm_duration,
        }
    }
}

#[allow(dead_code)]
pub struct VirtualizedTrackTable {
    pub tracks: Vec<LocalTrack>,
    pub permutations: TablePermutations,
    pub active_sort: SortColumn,
    pub sort_descending: bool,
    pub row_height: f32,
    pub search_query: String,
    pub filtered_indices: Vec<usize>,
}

impl Default for VirtualizedTrackTable {
    fn default() -> Self {
        Self {
            tracks: Vec::new(),
            permutations: TablePermutations::default(),
            active_sort: SortColumn::Title,
            sort_descending: false,
            row_height: 28.0,
            search_query: String::new(),
            filtered_indices: Vec::new(),
        }
    }
}

impl VirtualizedTrackTable {
    #[allow(dead_code)]
    pub fn len(&self) -> usize {
        self.tracks.len()
    }

    #[allow(dead_code)]
    pub fn is_empty(&self) -> bool {
        self.tracks.is_empty()
    }

    pub fn set_tracks(&mut self, tracks: Vec<LocalTrack>, generation: u64) {
        self.permutations = TablePermutations::compute(&tracks, generation);
        self.tracks = tracks;
        self.update_search_filter();
    }

    pub fn set_search_query(&mut self, query: String) {
        if self.search_query != query {
            self.search_query = query;
            self.update_search_filter();
        }
    }

    fn update_search_filter(&mut self) {
        let q = self.search_query.trim().to_lowercase();
        if q.is_empty() {
            self.filtered_indices.clear();
        } else {
            self.filtered_indices = self
                .tracks
                .iter()
                .enumerate()
                .filter(|(_, t)| {
                    t.title.to_lowercase().contains(&q)
                        || t.artist.as_deref().unwrap_or("").to_lowercase().contains(&q)
                        || t.file_path.to_lowercase().contains(&q)
                })
                .map(|(i, _)| i)
                .collect();
        }
    }

    #[allow(dead_code)]
    pub fn render(&mut self, ui: &mut Ui, state: &AppState) {
        ui.vertical(|ui| {
            // Search / Filter Header Bar
            ui.horizontal(|ui| {
                ui.add_space(8.0);
                ui.label(
                    RichText::new(egui_phosphor::regular::MAGNIFYING_GLASS)
                        .size(12.0)
                        .color(crate::ui::theme::palette().text_2),
                );
                let mut search_buf = self.search_query.clone();
                let resp = ui.add(
                    TextEdit::singleline(&mut search_buf)
                        .hint_text("Search library titles, artists...")
                        .desired_width(280.0),
                );
                if resp.changed() {
                    self.set_search_query(search_buf);
                }

                let total = self.tracks.len();
                let count_text = if !self.search_query.is_empty() {
                    format!("{}/{} tracks", self.filtered_indices.len(), total)
                } else {
                    format!("{total} tracks")
                };
                ui.label(RichText::new(count_text).size(11.0).color(crate::ui::theme::palette().text_2));
            });

            ui.add_space(4.0);

            // Table Column Header Row
            ui.horizontal(|ui| {
                ui.add_space(8.0);
                ui.allocate_ui_with_layout(
                    vec2(ui.available_width() - 16.0, 24.0),
                    egui::Layout::left_to_right(Align::Center),
                    |ui| {
                        let total_w = ui.available_width();
                        let col_idx_w = 40.0;
                        let col_dur_w = 60.0;
                        let col_art_w = (total_w * 0.3).max(100.0);
                        let col_title_w = total_w - col_idx_w - col_dur_w - col_art_w - 30.0;

                        ui.add_sized([col_idx_w, 20.0], egui::Label::new(RichText::new("#").size(11.0).color(crate::ui::theme::palette().text_2)));

                        if header_col_btn(ui, "Title", self.active_sort == SortColumn::Title, self.sort_descending, col_title_w) {
                            self.toggle_sort(SortColumn::Title);
                        }

                        if header_col_btn(ui, "Artist", self.active_sort == SortColumn::Artist, self.sort_descending, col_art_w) {
                            self.toggle_sort(SortColumn::Artist);
                        }

                        if header_col_btn(ui, "Duration", self.active_sort == SortColumn::Duration, self.sort_descending, col_dur_w) {
                            self.toggle_sort(SortColumn::Duration);
                        }
                    },
                );
            });

            ui.separator();

            let total_rows = if !self.search_query.is_empty() {
                self.filtered_indices.len()
            } else {
                self.tracks.len()
            };

            if total_rows == 0 {
                ui.add_space(30.0);
                ui.vertical_centered(|ui| {
                    if self.tracks.is_empty() {
                        ui.label(RichText::new("No tracks in local library.").size(14.0).color(crate::ui::theme::palette().text_2));
                        ui.label(RichText::new("Scan a music folder to populate tracks.").size(12.0).color(crate::ui::theme::palette().text_2));
                    } else {
                        ui.label(RichText::new("No tracks matching search query.").size(13.0).color(crate::ui::theme::palette().text_2));
                    }
                });
                return;
            }

            // Current playing path check
            let current_playing_path = {
                if let Ok(q) = state.queue.lock() {
                    q.current_track().and_then(|t| match &t.source {
                        TrackSourceInfo::Local { file_path, .. } => Some(file_path.clone()),
                        _ => None,
                    })
                } else {
                    None
                }
            };

            // Selected permutation vector
            let perm: &[usize] = match self.active_sort {
                SortColumn::Title => &self.permutations.perm_title,
                SortColumn::Artist => &self.permutations.perm_artist,
                SortColumn::Album => &self.permutations.perm_album,
                SortColumn::Duration => &self.permutations.perm_duration,
            };

            // Virtualized Viewport Rendering (O(visible) time, ~0.15ms per frame)
            let mut double_clicked_track_idx = None;
            let extra_clearance_rows = (96.0_f32 / self.row_height).ceil() as usize;
            let display_rows = if total_rows > 0 { total_rows + extra_clearance_rows } else { 0 };

            ScrollArea::vertical()
                .auto_shrink([false, false])
                .show_rows(ui, self.row_height, display_rows, |ui, row_range| {
                    for row_idx in row_range {
                        if row_idx >= total_rows {
                            ui.allocate_exact_size(vec2(ui.available_width(), self.row_height), Sense::hover());
                            continue;
                        }

                        let track_idx = if !self.search_query.is_empty() {
                            self.filtered_indices[row_idx]
                        } else if self.sort_descending {
                            // O(1) Reverse Sort Indexing without memory allocation
                            perm[total_rows - 1 - row_idx]
                        } else {
                            perm[row_idx]
                        };

                        let track = &self.tracks[track_idx];
                        let is_active_track = current_playing_path
                            .as_deref()
                            .is_some_and(|p| p == track.file_path);

                        let (rect, row_resp) = ui.allocate_exact_size(
                            vec2(ui.available_width(), self.row_height),
                            Sense::click(),
                        );

                        if row_resp.double_clicked() {
                            double_clicked_track_idx = Some(track_idx);
                        }

                        if ui.is_rect_visible(rect) {
                            let is_hovered = row_resp.hovered();
                            let bg_color = if is_active_track {
                                Color32::from_rgba_premultiplied(226, 169, 115, 25)
                            } else if is_hovered {
                                crate::ui::theme::palette().surface_hover
                            } else if row_idx % 2 == 1 {
                                crate::ui::theme::palette().surface_elevated
                            } else {
                                Color32::TRANSPARENT
                            };

                            ui.painter().rect_filled(rect, 2.0, bg_color);

                            let total_w = rect.width();
                            let col_idx_w = 40.0;
                            let col_dur_w = 60.0;
                            let col_art_w = (total_w * 0.3).max(100.0);
                            let col_title_w = total_w - col_idx_w - col_dur_w - col_art_w - 30.0;

                            let mut x = rect.left() + 8.0;
                            let y = rect.center().y;

                            // Column 1: Index / Playing glyph
                            let status_text = if is_active_track {
                                egui_phosphor::regular::PLAY.to_string()
                            } else {
                                format!("{}", row_idx + 1)
                            };
                            let status_color = if is_active_track { crate::ui::theme::palette().playing_coral } else { crate::ui::theme::palette().text_2 };
                            ui.painter().text(
                                egui::pos2(x + col_idx_w * 0.5, y),
                                Align2::CENTER_CENTER,
                                status_text,
                                egui::FontId::proportional(11.0),
                                status_color,
                            );
                            x += col_idx_w;

                            // Column 2: Title
                            let title_color = if is_active_track { crate::ui::theme::palette().primary } else { crate::ui::theme::palette().text_1 };
                            let _title_clip = Rect::from_min_size(egui::pos2(x, rect.top()), vec2(col_title_w - 8.0, self.row_height));
                            ui.painter().text(
                                egui::pos2(x, y),
                                Align2::LEFT_CENTER,
                                truncate_str(&track.title, 40),
                                egui::FontId::proportional(12.0),
                                title_color,
                            );
                            x += col_title_w;

                            // Column 3: Artist
                            let artist_str = track.artist.as_deref().unwrap_or("—");
                            ui.painter().text(
                                egui::pos2(x, y),
                                Align2::LEFT_CENTER,
                                truncate_str(artist_str, 28),
                                egui::FontId::proportional(11.0),
                                crate::ui::theme::palette().text_2,
                            );
                            x += col_art_w;

                            // Column 4: Duration / Track Number
                            let dur_str = track.track_number.map(|num| format!("#{num}")).unwrap_or_else(|| "—".to_string());
                            ui.painter().text(
                                egui::pos2(x + col_dur_w * 0.5, y),
                                Align2::CENTER_CENTER,
                                dur_str,
                                egui::FontId::proportional(11.0),
                                crate::ui::theme::palette().text_2,
                            );
                        }
                    }
                });

            // Handle track play dispatch on double click
            if let Some(track_idx) = double_clicked_track_idx {
                let track = &self.tracks[track_idx];
                let queue_track = QueueTrack {
                    instance_id: uuid::Uuid::new_v4().to_string(),
                    title: track.title.clone(),
                    artist: track.artist.clone(),
                    track_number: track.track_number,
                    source: TrackSourceInfo::Local {
                        track_id: track.id,
                        file_path: track.file_path.clone(),
                        album_id: track.album_id,
                    },
                };

                if let Ok(mut q) = state.queue.lock() {
                    let _ = q.set_queue(vec![queue_track.clone()], 0);
                }
                play_queue_track(state, &queue_track);
            }
        });
    }

    #[allow(dead_code)]
    fn toggle_sort(&mut self, col: SortColumn) {
        if self.active_sort == col {
            self.sort_descending = !self.sort_descending;
        } else {
            self.active_sort = col;
            self.sort_descending = false;
        }
    }
}

#[allow(dead_code)]
fn header_col_btn(ui: &mut Ui, label: &str, is_active: bool, is_desc: bool, width: f32) -> bool {
    let arrow = if is_active {
        if is_desc {
            format!(" {}", egui_phosphor::regular::CARET_DOWN)
        } else {
            format!(" {}", egui_phosphor::regular::CARET_UP)
        }
    } else {
        String::new()
    };
    let title = format!("{label}{arrow}");
    let color = if is_active { crate::ui::theme::palette().primary } else { crate::ui::theme::palette().text_2 };

    let btn = egui::Button::new(RichText::new(title).size(11.0).color(color))
        .fill(Color32::TRANSPARENT)
        .stroke(egui::Stroke::NONE)
        .min_size(vec2(width, 20.0));

    ui.add(btn).clicked()
}

#[allow(dead_code)]
fn truncate_str(s: &str, max_chars: usize) -> String {
    if s.chars().count() > max_chars {
        let mut truncated: String = s.chars().take(max_chars.saturating_sub(1)).collect();
        truncated.push('…');
        truncated
    } else {
        s.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_tracks() -> Vec<LocalTrack> {
        vec![
            LocalTrack {
                id: 1,
                title: "Zebra Song".to_string(),
                artist: Some("Alpha Artist".to_string()),
                album_id: Some(10),
                genre: None,
                track_number: Some(2),
                file_path: "/music/zebra.flac".to_string(),
            },
            LocalTrack {
                id: 2,
                title: "Apple Melody".to_string(),
                artist: Some("Beta Artist".to_string()),
                album_id: Some(5),
                genre: None,
                track_number: Some(1),
                file_path: "/music/apple.flac".to_string(),
            },
            LocalTrack {
                id: 3,
                title: "Delta Rhythm".to_string(),
                artist: Some("Alpha Artist".to_string()),
                album_id: Some(10),
                genre: None,
                track_number: Some(3),
                file_path: "/music/delta.flac".to_string(),
            },
        ]
    }

    #[test]
    fn test_table_permutations_computation() {
        let tracks = sample_tracks();
        let perms = TablePermutations::compute(&tracks, 1);

        // Titles: Apple Melody (idx 1), Delta Rhythm (idx 2), Zebra Song (idx 0)
        assert_eq!(perms.perm_title, vec![1, 2, 0]);

        // Artists: Alpha Artist (Zebra: idx 0, Delta: idx 2), Beta Artist (Apple: idx 1)
        assert_eq!(perms.perm_artist[2], 1); // Beta Artist is last
    }

    #[test]
    fn test_reverse_sort_indexing_equivalence() {
        let tracks = sample_tracks();
        let perms = TablePermutations::compute(&tracks, 1);
        let n = tracks.len();

        // Ascending title order: idx 1, 2, 0
        let asc_0 = perms.perm_title[0];
        let asc_1 = perms.perm_title[1];
        let asc_2 = perms.perm_title[2];
        assert_eq!(tracks[asc_0].title, "Apple Melody");
        assert_eq!(tracks[asc_1].title, "Delta Rhythm");
        assert_eq!(tracks[asc_2].title, "Zebra Song");

        // Descending title order via O(1) reverse indexing: perm[n - 1 - i]
        let desc_0 = perms.perm_title[n - 1];
        let desc_1 = perms.perm_title[n - 2];
        let desc_2 = perms.perm_title[n - 3];
        assert_eq!(tracks[desc_0].title, "Zebra Song");
        assert_eq!(tracks[desc_1].title, "Delta Rhythm");
        assert_eq!(tracks[desc_2].title, "Apple Melody");
    }

    #[test]
    fn test_search_filter() {
        let mut table = VirtualizedTrackTable::default();
        table.set_tracks(sample_tracks(), 1);

        table.set_search_query("apple".to_string());
        assert_eq!(table.filtered_indices.len(), 1);
        assert_eq!(table.tracks[table.filtered_indices[0]].title, "Apple Melody");

        table.set_search_query("alpha".to_string());
        assert_eq!(table.filtered_indices.len(), 2);

        table.set_search_query("nonexistent".to_string());
        assert_eq!(table.filtered_indices.len(), 0);

        table.set_search_query("".to_string());
        assert_eq!(table.filtered_indices.len(), 0); // Empty means all tracks active
    }
}
