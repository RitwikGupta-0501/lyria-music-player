#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod ui;
mod app;

use app::LyriaApp;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let tokio_runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;

    let _tokio_guard = tokio_runtime.enter();

    let (state, event_receivers) = lyria_core::init_app_state(tokio_runtime.handle().clone())
        .map_err(|e| format!("Failed to initialize Lyria core: {e}"))?;

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Lyria")
        .with_inner_size([1024.0, 720.0])
        .with_min_inner_size([800.0, 560.0])
        .with_decorations(false)
        .with_transparent(false);

    // Load application icon from embedded assets
    let icon_bytes = include_bytes!("../assets/icons/icon.png");
    if let Ok(img) = image::load_from_memory(icon_bytes) {
        let rgba = img.to_rgba8();
        let (width, height) = rgba.dimensions();
        viewport = viewport.with_icon(egui::IconData {
            rgba: rgba.into_raw(),
            width,
            height,
        });
    }

    let mut pending_init = Some((state, event_receivers));

    let wgpu_options = eframe::NativeOptions {
        viewport: viewport.clone(),
        renderer: eframe::Renderer::Wgpu,
        ..Default::default()
    };

    let wgpu_result = eframe::run_native(
        "Lyria",
        wgpu_options,
        Box::new(|cc| {
            let (state, event_receivers) = pending_init
                .take()
                .ok_or("Lyria state was already consumed")?;
            Ok(Box::new(LyriaApp::new(cc, state, event_receivers)))
        }),
    );

    if let Err(wgpu_err) = wgpu_result {
        if let Some((state, event_receivers)) = pending_init.take() {
            tracing::warn!(
                error = %wgpu_err,
                "wgpu renderer initialization failed; falling back to glow"
            );
            let glow_options = eframe::NativeOptions {
                viewport,
                renderer: eframe::Renderer::Glow,
                ..Default::default()
            };
            eframe::run_native(
                "Lyria",
                glow_options,
                Box::new(|cc| Ok(Box::new(LyriaApp::new(cc, state, event_receivers)))),
            )?;
        } else {
            return Err(wgpu_err.into());
        }
    }

    Ok(())
}
