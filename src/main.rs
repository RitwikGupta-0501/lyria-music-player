#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod ui;
mod app;

use app::LyriaApp;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let tokio_runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;

    let _tokio_guard = tokio_runtime.enter();

    let state = lyria_core::init_app_state(tokio_runtime.handle().clone())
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

    let native_options = eframe::NativeOptions {
        viewport,
        multisampling: 4,
        ..Default::default()
    };

    eframe::run_native(
        "Lyria",
        native_options,
        Box::new(|cc| Ok(Box::new(LyriaApp::new(cc, state)))),
    )?;

    Ok(())
}
