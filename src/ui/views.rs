use egui::{vec2, RichText, Stroke, Ui};
use lyria_core::AppState;
use super::theme::{
    ACCENT_AMBER, BORDER_SUBTLE, SURFACE_ELEVATED, TEXT_MUTED, TEXT_PRIMARY,
};

pub fn render_home_view(ui: &mut Ui, state: &AppState, track_count: usize) {
    ui.vertical(|ui| {
        ui.add_space(16.0);
        ui.horizontal(|ui| {
            ui.add_space(20.0);
            ui.vertical(|ui| {
                ui.label(
                    RichText::new("Home")
                        .size(22.0)
                        .strong()
                        .color(TEXT_PRIMARY),
                );
                ui.label(
                    RichText::new("Algorithmic Radio & Discovery")
                        .size(12.0)
                        .color(TEXT_MUTED),
                );
            });
        });

        ui.add_space(20.0);

        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.add_space(20.0);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing = vec2(0.0, 16.0);

                    // Card 1: Seed Track & Markov Random Walk
                    section_card(ui, "Algorithmic Radio Engine", |ui| {
                        let is_playing = state.shared_audio.is_playing.load(std::sync::atomic::Ordering::Relaxed);
                        let queue_status = if let Ok(q) = state.queue.lock() {
                            format!("Queue length: {} tracks | Autoplay: ON", q.length())
                        } else {
                            "Queue offline".to_string()
                        };

                        info_row(ui, "Core Loop", "Seed Track -> Extism WASM Providers -> Markov Random Walk");
                        info_row(ui, "Engine Status", if is_playing { "Active Playback" } else { "Idle" });
                        info_row(ui, "Queue State", &queue_status);
                        info_row(ui, "Library Cache", &format!("{track_count} local tracks indexed"));
                    });

                    // Card 2: Quick Jump Back In
                    section_card(ui, "Now Playing Seed", |ui| {
                        let cur_track = state.queue.lock().ok().and_then(|q| q.current_track().cloned());
                        if let Some(track) = cur_track {
                            info_row(ui, "Title", &track.title);
                            info_row(ui, "Artist", track.artist.as_deref().unwrap_or("Unknown Artist"));
                        } else {
                            ui.label(
                                RichText::new("No seed track active. Select a track from Library to start the algorithmic walk.")
                                    .size(12.0)
                                    .color(TEXT_MUTED),
                            );
                        }
                    });
                });
                ui.add_space(20.0);
            });
        });
    });
}

pub fn render_explore_view(ui: &mut Ui, _state: &AppState) {
    ui.vertical(|ui| {
        ui.add_space(16.0);
        ui.horizontal(|ui| {
            ui.add_space(20.0);
            ui.vertical(|ui| {
                ui.label(
                    RichText::new("Explore")
                        .size(22.0)
                        .strong()
                        .color(TEXT_PRIMARY),
                );
                ui.label(
                    RichText::new("Discover tracks across local libraries and sandboxed providers")
                        .size(12.0)
                        .color(TEXT_MUTED),
                );
            });
        });

        ui.add_space(20.0);

        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.add_space(20.0);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing = vec2(0.0, 16.0);

                    section_card(ui, "Discovery Pipelines", |ui| {
                        info_row(ui, "Providers", "Extism WASM provider network");
                        info_row(ui, "Attestation", "Out-of-process WebKit sandbox helper IPC");
                        info_row(ui, "Fallback", "Local Markov model with continuous Gaussian duration scoring");
                    });
                });
                ui.add_space(20.0);
            });
        });
    });
}

pub fn render_downloads_view(ui: &mut Ui, state: &AppState) {
    ui.vertical(|ui| {
        ui.add_space(16.0);
        ui.horizontal(|ui| {
            ui.add_space(20.0);
            ui.vertical(|ui| {
                ui.label(
                    RichText::new("Downloads")
                        .size(22.0)
                        .strong()
                        .color(TEXT_PRIMARY),
                );
                ui.label(
                    RichText::new("Offline storage and background acquisition manager")
                        .size(12.0)
                        .color(TEXT_MUTED),
                );
            });
        });

        ui.add_space(20.0);

        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.add_space(20.0);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing = vec2(0.0, 16.0);

                    section_card(ui, "Storage & Queue Health", |ui| {
                        let active_count = state.download_manager.active_downloads_count();
                        let dir_str = lyria_core::download::storage::get_default_downloads_dir()
                            .map(|p| p.to_string_lossy().to_string())
                            .unwrap_or_else(|_| "Unavailable".to_string());

                        info_row(ui, "Active Downloads", &format!("{active_count} in-flight"));
                        info_row(ui, "Storage Path", &dir_str);
                        info_row(ui, "Codecs", "FLAC, MP3, OPUS, WAV, AAC, ALAC");
                    });
                });
                ui.add_space(20.0);
            });
        });
    });
}

pub fn render_extensions_view(ui: &mut Ui, _state: &AppState) {
    ui.vertical(|ui| {
        ui.add_space(16.0);
        ui.horizontal(|ui| {
            ui.add_space(20.0);
            ui.vertical(|ui| {
                ui.label(
                    RichText::new("Extensions")
                        .size(22.0)
                        .strong()
                        .color(TEXT_PRIMARY),
                );
                ui.label(
                    RichText::new("Sandboxed WASM plugins and provider runtime")
                        .size(12.0)
                        .color(TEXT_MUTED),
                );
            });
        });

        ui.add_space(20.0);

        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.add_space(20.0);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing = vec2(0.0, 16.0);

                    section_card(ui, "Extism WASM Sandbox", |ui| {
                        info_row(ui, "Runtime Engine", "Extism 1.0 Embedded");
                        info_row(ui, "Sandbox Policy", "Strict memory limits + execution bounding");
                        info_row(ui, "Network Access", "Async reqwest host capabilities");
                        info_row(ui, "Attestation Helper", "Out-of-process WebKit sandbox (lyria-sandbox-helper)");
                    });
                });
                ui.add_space(20.0);
            });
        });
    });
}

pub fn render_settings_view(ui: &mut Ui, _state: &AppState) {
    ui.vertical(|ui| {
        ui.add_space(16.0);
        ui.horizontal(|ui| {
            ui.add_space(20.0);
            ui.vertical(|ui| {
                ui.label(
                    RichText::new("Settings")
                        .size(22.0)
                        .strong()
                        .color(TEXT_PRIMARY),
                );
                ui.label(
                    RichText::new("Audio hardware, telemetry, and system configuration")
                        .size(12.0)
                        .color(TEXT_MUTED),
                );
            });
        });

        ui.add_space(20.0);

        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.add_space(20.0);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing = vec2(0.0, 16.0);

                    section_card(ui, "Audio Subsystem", |ui| {
                        info_row(ui, "Sink Driver", "Rodio (dedicated non-blocking OS thread)");
                        info_row(ui, "Decoders", "Symphonia (lock-free mpsc message passing)");
                        info_row(ui, "OS Media Controls", "Souvlaki MPRIS/SMTC integration");
                    });

                    section_card(ui, "Database & Storage", |ui| {
                        info_row(ui, "Engine", "Embedded SQLite with WAL Mode");
                        info_row(ui, "Concurrency", "Dedicated writer actor channel (state.db_tx)");
                    });

                    section_card(ui, "Interface & Aesthetics", |ui| {
                        info_row(ui, "UI Framework", "Pure-Rust egui 0.29 + eframe");
                        info_row(ui, "Design System", "Studio Dark liquid glass aesthetic");
                    });
                });
                ui.add_space(20.0);
            });
        });
    });
}

fn section_card<R>(ui: &mut Ui, title: &str, add_contents: impl FnOnce(&mut Ui) -> R) -> R {
    let card_w = ui.available_width().min(760.0);
    let rounding = 8.0;

    let response = ui.allocate_ui(vec2(card_w, 0.0), |ui| {
        egui::Frame::none()
            .fill(SURFACE_ELEVATED)
            .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
            .rounding(rounding)
            .inner_margin(16.0)
            .show(ui, |ui| {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(title)
                            .size(14.0)
                            .strong()
                            .color(ACCENT_AMBER),
                    );
                    ui.add_space(10.0);
                    add_contents(ui)
                })
                .inner
            })
            .inner
    });

    response.inner
}

fn info_row(ui: &mut Ui, label: &str, value: &str) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).size(12.0).color(TEXT_MUTED));
        ui.add_space(12.0);
        ui.label(RichText::new(value).size(12.0).color(TEXT_PRIMARY));
    });
}
