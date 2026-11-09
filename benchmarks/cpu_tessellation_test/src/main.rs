use egui::{Context, RawInput, ViewportId, Color32, pos2, vec2, Rect, Stroke, epaint::ClippedShape};
use std::time::Instant;

fn main() {
    let ctx = Context::default();
    let raw_input = RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1024.0, 768.0))),
        ..Default::default()
    };

    println!("=========================================================");
    println!("  EMPIRICAL EGUI CPU TESSELLATION & VERTEX REBUILD BENCH");
    println!("=========================================================");

    // Benchmark 1: Minimal Player Bar (Seekbar + text + play button)
    let iterations = 10_000;
    let mut current_time = 45.2;
    let duration = 210.0;

    let t0 = Instant::now();
    let mut total_vertices = 0;
    let mut total_indices = 0;
    let mut total_primitives = 0;

    for i in 0..iterations {
        current_time = (current_time + 0.016) % duration;
        let _ = ctx.begin_frame(raw_input.clone());

        egui::TopBottomPanel::bottom("player_bar").show(&ctx, |ui| {
            ui.horizontal(|ui| {
                if ui.button("⏸ Pause").clicked() {}
                ui.label(format!("{:02}:{:02} / {:02}:{:02}", 
                    (current_time / 60.0) as u32, (current_time % 60.0) as u32,
                    (duration / 60.0) as u32, (duration % 60.0) as u32));
                
                // Seekbar
                let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width() - 100.0, 12.0), egui::Sense::click_and_drag());
                let progress = (current_time / duration) as f32;
                ui.painter().rect_filled(rect, 2.0, Color32::from_gray(60));
                let mut filled = rect;
                filled.set_width(rect.width() * progress);
                ui.painter().rect_filled(filled, 2.0, Color32::from_rgb(30, 215, 96));
                ui.painter().circle_filled(pos2(filled.right(), rect.center().y), 6.0, Color32::WHITE);

                ui.label("Vol: 85%");
            });
        });

        let full_output = ctx.end_frame();
        let clipped_shapes = ctx.tessellate(full_output.shapes, 1.0);
        if i == 0 {
            for prim in &clipped_shapes {
                match &prim.primitive {
                    egui::epaint::Primitive::Mesh(mesh) => {
                        total_vertices += mesh.vertices.len();
                        total_indices += mesh.indices.len();
                    }
                    _ => {}
                }
            }
            total_primitives = clipped_shapes.len();
        }
    }
    let elapsed_player_bar = t0.elapsed();
    let per_frame_player_bar = elapsed_player_bar.as_micros() as f64 / iterations as f64;
    println!("\n[Scenario 1: Standard Player Bar (Seekbar + Controls)]");
    println!("  Per-frame CPU time (Layout + Tessellation): {:.2} µs ({:.3} ms)", per_frame_player_bar, per_frame_player_bar / 1000.0);
    println!("  Geometry per frame: {} primitives, {} vertices, {} indices", total_primitives, total_vertices, total_indices);
    println!("  At 60 FPS continuous redraw: {:.2}% of 1 CPU core", (per_frame_player_bar * 60.0) / 10_000.0);
    println!("  At 4 Hz reactive redraw:     {:.4}% of 1 CPU core", (per_frame_player_bar * 4.0) / 10_000.0);

    // Benchmark 2: Active 60 FPS Real-time FFT Visualizer (512 frequency bins)
    // The report specifically claims: "Streaming 60 FPS 512-bin FFT... egui proceduralizes vertex geometry directly into GPU VRAM in < 0.1ms"
    let t1 = Instant::now();
    let mut fft_vertices = 0;
    let mut fft_indices = 0;
    let mut fft_primitives = 0;

    for i in 0..iterations {
        let _ = ctx.begin_frame(raw_input.clone());

        egui::CentralPanel::default().show(&ctx, |ui| {
            ui.heading("Now Playing: Gustav Mahler - Symphony No. 5 in C-sharp Minor");
            ui.label("Trauermarsch (In gemessenem Schritt. Streng. Wie ein Kondukt)");

            // 512 FFT frequency bins
            let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 160.0), egui::Sense::hover());
            let bar_w = rect.width() / 512.0;
            for bin in 0..512 {
                let bin_f = bin as f32;
                let height = ((bin_f * 0.05 + (i as f32 * 0.1)).sin().abs() * 140.0) + 10.0;
                let bar_rect = Rect::from_min_size(
                    pos2(rect.left() + (bin as f32 * bar_w), rect.bottom() - height),
                    vec2(bar_w - 0.5, height)
                );
                ui.painter().rect_filled(bar_rect, 1.0, Color32::from_rgb(
                    ((bin * 2) % 255) as u8,
                    150,
                    220
                ));
            }
        });

        let full_output = ctx.end_frame();
        let clipped_shapes = ctx.tessellate(full_output.shapes, 1.0);
        if i == 0 {
            for prim in &clipped_shapes {
                match &prim.primitive {
                    egui::epaint::Primitive::Mesh(mesh) => {
                        fft_vertices += mesh.vertices.len();
                        fft_indices += mesh.indices.len();
                    }
                    _ => {}
                }
            }
            fft_primitives = clipped_shapes.len();
        }
    }
    let elapsed_fft = t1.elapsed();
    let per_frame_fft = elapsed_fft.as_micros() as f64 / iterations as f64;
    println!("\n[Scenario 2: 512-Bin Real-Time Audio FFT Visualizer]");
    println!("  Per-frame CPU time (Layout + 512-bar Tessellation): {:.2} µs ({:.3} ms)", per_frame_fft, per_frame_fft / 1000.0);
    println!("  Geometry per frame: {} primitives, {} vertices, {} indices", fft_primitives, fft_vertices, fft_indices);
    println!("  Data per frame uploaded to GPU: {:.2} KB vertices + indices", (fft_vertices * 32 + fft_indices * 4) as f64 / 1024.0);
    println!("  Data throughput to GPU per second at 60 FPS: {:.2} MB/s continuous streaming", 
        ((fft_vertices * 32 + fft_indices * 4) as f64 * 60.0) / (1024.0 * 1024.0));
    println!("  CPU Tessellation cost alone at 60 FPS: {:.2}% of 1 CPU core", (per_frame_fft * 60.0) / 10_000.0);
    println!("  (Note: Does NOT include GPU driver glBufferData transfer, EGL context lock, or vsync wait!)");

    // Benchmark 3: Full UI Frame: Sidebar (5 items) + Virtual Table (30 visible tracks) + Player Bar
    let t2 = Instant::now();
    let mut full_vertices = 0;
    let mut full_indices = 0;

    for i in 0..iterations {
        let _ = ctx.begin_frame(raw_input.clone());

        egui::SidePanel::left("nav_sidebar").resizable(false).default_width(180.0).show(&ctx, |ui| {
            ui.heading("LYRIA");
            ui.separator();
            ui.button("🎵 Library");
            ui.button("📻 Radio");
            ui.button("📑 Playlists");
            ui.button("⚙ Settings");
            ui.button("🔍 Diagnostics");
        });

        egui::TopBottomPanel::bottom("player_bar").show(&ctx, |ui| {
            ui.horizontal(|ui| {
                ui.button("⏮");
                ui.button("▶");
                ui.button("⏭");
                ui.label("02:15 / 04:30");
                let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width() - 150.0, 10.0), egui::Sense::click_and_drag());
                ui.painter().rect_filled(rect, 2.0, Color32::GRAY);
                ui.label("Track Name - Artist");
            });
        });

        egui::CentralPanel::default().show(&ctx, |ui| {
            egui::ScrollArea::vertical().show_rows(ui, 24.0, 1000, |ui, row_range| {
                for r in row_range {
                    ui.horizontal(|ui| {
                        ui.label(format!("{:03}", r));
                        ui.label(format!("Title of Song Number #{:04}", r));
                        ui.label("Famous Artist Name");
                        ui.label("Album Title Vol. 1");
                        ui.label("03:45");
                    });
                }
            });
        });

        let full_output = ctx.end_frame();
        let clipped_shapes = ctx.tessellate(full_output.shapes, 1.0);
        if i == 0 {
            for prim in &clipped_shapes {
                match &prim.primitive {
                    egui::epaint::Primitive::Mesh(mesh) => {
                        full_vertices += mesh.vertices.len();
                        full_indices += mesh.indices.len();
                    }
                    _ => {}
                }
            }
        }
    }
    let elapsed_full = t2.elapsed();
    let per_frame_full = elapsed_full.as_micros() as f64 / iterations as f64;
    println!("\n[Scenario 3: Complete Player UI (Sidebar + 30-Row Virtual Table + Player Bar)]");
    println!("  Per-frame CPU time (Layout + Table Tessellation): {:.2} µs ({:.3} ms)", per_frame_full, per_frame_full / 1000.0);
    println!("  Geometry per frame: {} vertices, {} indices", full_vertices, full_indices);
    println!("  At 60 FPS continuous redraw (e.g. animated seekbar / scrolling): {:.2}% of 1 CPU core", 
        (per_frame_full * 60.0) / 10_000.0);
    println!("  At 4 Hz reactive redraw: {:.4}% of 1 CPU core", (per_frame_full * 4.0) / 10_000.0);
}
