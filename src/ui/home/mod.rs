pub mod cold_start;
pub mod header;
pub mod icons;
pub mod quick_picks;
pub mod radio_dock;
pub mod shelves;
pub mod spotlight;
pub mod state;

pub use icons::HomeIcons;
#[allow(unused_imports)]
pub use state::{HeavyRotationTab, HomeViewState};

use egui::{vec2, Ui};

use lyria_core::AppState;
use crate::ui::explore::image_cache::RemoteImageCache;
use crate::ui::sidebar::ActiveTab;

pub fn render_home_view(
    ui: &mut Ui,
    state: &AppState,
    home_state: &mut HomeViewState,
    icons: &HomeIcons,
    image_cache: &mut RemoteImageCache,
    active_tab: &mut ActiveTab,
) {
    // 1. Process asynchronous recommendation updates
    home_state.poll(ui.ctx());

    // 2. Master View Layout
    ui.vertical(|ui| {
        // Sticky/Top Header with window background matching
        header::render_home_header(ui, state, home_state, icons);

        // Scrollable Body
        egui::ScrollArea::vertical()
            .id_salt("home_main_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.add_space(20.0);

                egui::Frame::NONE
                    .inner_margin(egui::Margin {
                        left: 36,
                        right: 36,
                        top: 0,
                        bottom: 0,
                    })
                    .show(ui, |ui| {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing = vec2(0.0, 40.0);

                            // Check cold-start condition
                            if home_state.phase1_loaded && !home_state.has_telemetry {
                                cold_start::render_cold_start(
                                    ui,
                                    state,
                                    home_state,
                                    icons,
                                    image_cache,
                                    active_tab,
                                );
                            } else {
                                // ═══════════════════════════════════════════════════
                                // ACTIVE 3-ZONE ALGORITHMIC COCKPIT
                                // ═══════════════════════════════════════════════════

                                // ZONE 1: Quick Picks + Radio Tuner Dock
                                let avail_w = ui.available_width();
                                if avail_w < 900.0 {
                                    // Stacked vertically on narrow screens
                                    ui.vertical(|ui| {
                                        ui.spacing_mut().item_spacing = vec2(0.0, 36.0);
                                        quick_picks::render_quick_picks(
                                            ui,
                                            state,
                                            home_state,
                                            icons,
                                            image_cache,
                                        );
                                        radio_dock::render_radio_dock(ui, state, home_state, icons);
                                    });
                                } else {
                                    // Side-by-side cockpit bento
                                    let spacing = 28.0_f32;
                                    let left_w = ((avail_w - spacing) * 0.64).max(400.0);
                                    let right_w = (avail_w - spacing - left_w).max(240.0);

                                    ui.horizontal_top(|ui| {
                                        ui.allocate_ui(vec2(left_w, 0.0), |ui| {
                                            quick_picks::render_quick_picks(
                                                ui,
                                                state,
                                                home_state,
                                                icons,
                                                image_cache,
                                            );
                                        });

                                        ui.add_space(spacing);

                                        ui.allocate_ui(vec2(right_w, 0.0), |ui| {
                                            radio_dock::render_radio_dock(ui, state, home_state, icons);
                                        });
                                    });
                                }

                                // ZONE 2: Spotlight Stage
                                spotlight::render_spotlight_stage(
                                    ui,
                                    state,
                                    home_state,
                                    icons,
                                    image_cache,
                                );

                                // ZONE 3: Deep Shelves (Daily Discover, Heavy Rotation, Forgotten Favorites, Jump Back In)
                                shelves::render_deep_shelves(
                                    ui,
                                    state,
                                    home_state,
                                    icons,
                                    image_cache,
                                );
                            }

                            // Clearance padding for floating player bar
                            ui.add_space(120.0);
                        });
                    });
            });
    });
}

fn rounded_rect_points(rect: egui::Rect, radius: f32, segs_per_corner: usize) -> Vec<egui::Pos2> {
    let r = radius.min(rect.width() * 0.5).min(rect.height() * 0.5).max(0.0);
    let mut pts = Vec::with_capacity((segs_per_corner + 1) * 4);
    let corners = [
        (egui::pos2(rect.right() - r, rect.top() + r), -std::f32::consts::FRAC_PI_2),
        (egui::pos2(rect.right() - r, rect.bottom() - r), 0.0),
        (egui::pos2(rect.left() + r, rect.bottom() - r), std::f32::consts::FRAC_PI_2),
        (egui::pos2(rect.left() + r, rect.top() + r), std::f32::consts::PI),
    ];
    for (center, start_angle) in corners {
        for i in 0..=segs_per_corner {
            let t = i as f32 / segs_per_corner as f32;
            let angle = start_angle + t * std::f32::consts::FRAC_PI_2;
            pts.push(egui::pos2(
                center.x + r * angle.cos(),
                center.y + r * angle.sin(),
            ));
        }
    }
    pts
}

pub(crate) fn paint_rounded_texture(
    painter: &egui::Painter,
    rect: egui::Rect,
    tex_id: egui::TextureId,
    radius: f32,
    tint: egui::Color32,
) {
    let pts = rounded_rect_points(rect, radius, 8);
    let w = rect.width().max(1.0);
    let h = rect.height().max(1.0);
    let uv_of = |p: egui::Pos2| egui::pos2((p.x - rect.left()) / w, (p.y - rect.top()) / h);

    let mut mesh = egui::Mesh::with_texture(tex_id);
    let center = rect.center();
    mesh.vertices.push(egui::epaint::Vertex {
        pos: center,
        uv: uv_of(center),
        color: tint,
    });
    for p in &pts {
        mesh.vertices.push(egui::epaint::Vertex {
            pos: *p,
            uv: uv_of(*p),
            color: tint,
        });
    }
    let count = pts.len() as u32;
    for i in 0..count {
        mesh.add_triangle(0, 1 + i, 1 + (i + 1) % count);
    }
    painter.add(egui::Shape::mesh(mesh));
}

pub(crate) fn paint_rounded_gradient(
    painter: &egui::Painter,
    rect: egui::Rect,
    start_c: egui::Color32,
    end_c: egui::Color32,
    radius: f32,
) {
    let pts = rounded_rect_points(rect, radius, 10);
    let h = rect.height().max(1.0);
    let lerp = |a: u8, b: u8, t: f32| {
        ((a as f32) + (b as f32 - a as f32) * t).round().clamp(0.0, 255.0) as u8
    };
    let color_at = |y: f32| {
        let t = ((y - rect.top()) / h).clamp(0.0, 1.0);
        egui::Color32::from_rgba_unmultiplied(
            lerp(start_c.r(), end_c.r(), t),
            lerp(start_c.g(), end_c.g(), t),
            lerp(start_c.b(), end_c.b(), t),
            lerp(start_c.a(), end_c.a(), t),
        )
    };

    let mut mesh = egui::Mesh::default();
    let center = rect.center();
    mesh.colored_vertex(center, color_at(center.y));
    for p in &pts {
        mesh.colored_vertex(*p, color_at(p.y));
    }
    let count = pts.len() as u32;
    for i in 0..count {
        mesh.add_triangle(0, 1 + i, 1 + (i + 1) % count);
    }
    painter.add(egui::Shape::mesh(mesh));
}

pub(crate) fn paint_circle_texture(
    painter: &egui::Painter,
    center: egui::Pos2,
    radius: f32,
    tex_id: egui::TextureId,
    tint: egui::Color32,
) {
    let segs = 48usize;
    let mut mesh = egui::Mesh::with_texture(tex_id);
    mesh.vertices.push(egui::epaint::Vertex {
        pos: center,
        uv: egui::pos2(0.5, 0.5),
        color: tint,
    });
    for i in 0..segs {
        let angle = (i as f32 / segs as f32) * std::f32::consts::TAU;
        let dx = angle.cos();
        let dy = angle.sin();
        mesh.vertices.push(egui::epaint::Vertex {
            pos: egui::pos2(center.x + radius * dx, center.y + radius * dy),
            uv: egui::pos2(0.5 + 0.5 * dx, 0.5 + 0.5 * dy),
            color: tint,
        });
    }
    for i in 0..segs {
        mesh.add_triangle(0, 1 + i as u32, 1 + ((i + 1) % segs) as u32);
    }
    painter.add(egui::Shape::mesh(mesh));
}
