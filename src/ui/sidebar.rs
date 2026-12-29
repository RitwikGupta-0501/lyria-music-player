use egui::{pos2, vec2, Align2, Color32, CornerRadius, Rect, Sense, Stroke, Ui, ViewportCommand};

use crate::ui::motion;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum SidebarMotionStyle {
    #[default]
    Liquid,
    Detent,
    SpotlightBreathe,
}

impl SidebarMotionStyle {
    pub const ALL: [SidebarMotionStyle; 3] = [
        Self::Liquid,
        Self::Detent,
        Self::SpotlightBreathe,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Self::Liquid => "liquid",
            Self::Detent => "detent",
            Self::SpotlightBreathe => "spotlight_breathe",
        }
    }

    pub fn from_key(key: &str) -> Self {
        match key.trim() {
            "detent" => Self::Detent,
            "spotlight_breathe" => Self::SpotlightBreathe,
            _ => Self::Liquid,
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Liquid => "Liquid",
            Self::Detent => "Detent",
            Self::SpotlightBreathe => "Spotlight",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Liquid => "Stretching droplet capsule",
            Self::Detent => "Recessed matte slot",
            Self::SpotlightBreathe => "Ambient glow + breathe",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ActiveTab {
    Home,
    Explore,
    #[default]
    Library,
    Downloads,
    Extensions,
    Settings,
    #[allow(dead_code)]
    Queue,
}

impl ActiveTab {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Home => "Home",
            Self::Explore => "Explore",
            Self::Library => "Library",
            Self::Downloads => "Downloads",
            Self::Extensions => "Extensions",
            Self::Settings => "Settings",
            Self::Queue => "Queue",
        }
    }
}

#[derive(Clone, Copy)]
pub struct SidebarIcons {
    pub list_bold: &'static str,
    pub house_regular: &'static str,
    pub house_fill: &'static str,
    pub compass_regular: &'static str,
    pub compass_fill: &'static str,
    pub disc_regular: &'static str,
    pub disc_fill: &'static str,
    pub download_regular: &'static str,
    pub download_bold: &'static str,
    pub puzzle_regular: &'static str,
    pub puzzle_fill: &'static str,
    pub gear_regular: &'static str,
    pub gear_fill: &'static str,
}

impl Default for SidebarIcons {
    fn default() -> Self {
        Self {
            list_bold: egui_phosphor::regular::LIST,
            house_regular: egui_phosphor::regular::HOUSE,
            house_fill: egui_phosphor::regular::HOUSE,
            compass_regular: egui_phosphor::regular::COMPASS,
            compass_fill: egui_phosphor::regular::COMPASS,
            disc_regular: egui_phosphor::regular::DISC,
            disc_fill: egui_phosphor::regular::DISC,
            download_regular: egui_phosphor::regular::DOWNLOAD_SIMPLE,
            download_bold: egui_phosphor::regular::DOWNLOAD_SIMPLE,
            puzzle_regular: egui_phosphor::regular::PUZZLE_PIECE,
            puzzle_fill: egui_phosphor::regular::PUZZLE_PIECE,
            gear_regular: egui_phosphor::regular::GEAR,
            gear_fill: egui_phosphor::regular::GEAR,
        }
    }
}

impl SidebarIcons {
    pub fn new(_ctx: &egui::Context) -> Self {
        Self::default()
    }
}

pub fn render_sidebar(
    ui: &mut Ui,
    icons: &SidebarIcons,
    active_tab: &mut ActiveTab,
    is_expanded: &mut bool,
    expand_anim: f32,
    active_dl_count: usize,
    motion_style: SidebarMotionStyle,
) {
    let ctx = ui.ctx().clone();

    // 1. Top Section Padding: 20px top, 12px left/right
    ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
    ui.add_space(20.0);

    // 2. Header: Toggle Button (40x40) + "Lyria" Wordmark
    let panel_avail_w = ui.available_width();
    let rail_margin_x = 12.0_f32;
    let nav_width = (panel_avail_w - rail_margin_x * 2.0).max(40.0);
    // Exact horizontal center of the collapsed highlight capsule (accounts for Panel stroke)
    let collapsed_center_offset_x = (nav_width.min(56.0)) * 0.5;
    let icon_offset_x = rail_margin_x + collapsed_center_offset_x;

    ui.horizontal(|ui| {
        // Center the 40px toggle button on the exact same vertical axis as all nav highlights/icons
        ui.add_space((icon_offset_x - 20.0).max(0.0));

        // Toggle button: 40x40 rounded flat button (zero glassmorphism)
        let btn_size = vec2(40.0, 40.0);
        let (btn_rect, btn_resp) = ui.allocate_exact_size(btn_size, Sense::click());

        if ui.is_rect_visible(btn_rect) {
            paint_toggle_button(ui.painter(), btn_rect, btn_resp.hovered());

            // Icon: Phosphor List (weight: bold, size: 20)
            let p = crate::ui::theme::palette();
            let icon_color = if btn_resp.hovered() {
                p.text_1
            } else {
                p.text_2
            };
            draw_raw_icon(ui.painter(), icons.list_bold, btn_rect.center(), 20.0, icon_color, false, 0.0);
        }

        let btn_resp = btn_resp.on_hover_text(if *is_expanded { "Collapse sidebar" } else { "Expand sidebar" });
        if btn_resp.clicked() {
            *is_expanded = !*is_expanded;
        }

        // Draggable window region next to toggle button in header
        let remaining_header_w = ui.available_width().max(10.0);
        let (header_drag_rect, header_drag_resp) = ui.allocate_exact_size(vec2(remaining_header_w, 40.0), Sense::click_and_drag());
        if header_drag_resp.drag_started() {
            ctx.send_viewport_cmd(ViewportCommand::StartDrag);
        }

        // Wordmark: Inter Tight, 18.5px, weight 600, color #f4f4f5 - pure fade in/out
        if expand_anim > 0.02 {
            let p = crate::ui::theme::palette();
            let wordmark_alpha = (expand_anim * 255.0) as u8;
            let wordmark_color = Color32::from_rgba_unmultiplied(p.text_1.r(), p.text_1.g(), p.text_1.b(), wordmark_alpha);
            let wordmark_pos = pos2(btn_rect.max.x + 12.0, header_drag_rect.center().y);

            ui.painter().text(
                wordmark_pos,
                Align2::LEFT_CENTER,
                "Lyria",
                egui::FontId::proportional(18.5),
                wordmark_color,
            );
        }
    });

    // 3. Gap between header and navigation core: 32px (2rem)
    ui.add_space(32.0);

    // 4. Navigation Core (5 items: Home, Explore, Library, Downloads, Extensions)
    let primary_tabs = [
        ActiveTab::Home,
        ActiveTab::Explore,
        ActiveTab::Library,
        ActiveTab::Downloads,
        ActiveTab::Extensions,
    ];

    let active_idx = match *active_tab {
        ActiveTab::Home => Some(0),
        ActiveTab::Explore => Some(1),
        ActiveTab::Library => Some(2),
        ActiveTab::Downloads => Some(3),
        ActiveTab::Extensions => Some(4),
        _ => None,
    };

    // Track active tab changes to trigger tactile icon kicks & snap hidden indicators cleanly.
    // Note: store explicit `Option<usize>` and read back `Option<Option<usize>>` so `get_temp`
    // matches the exact stored TypeId instead of always returning `None`!
    let prev_tab_id = ui.scope_id().with("sidebar_prev_active_idx");
    let stored_prev: Option<Option<usize>> = ctx.data(|d| d.get_temp(prev_tab_id));
    let tab_changed = stored_prev != Some(active_idx);
    // Only snap when actually returning from Settings (`Some(None)`) to a primary tab (`Some(idx)`)
    let came_from_settings = stored_prev == Some(None) && active_idx.is_some();
    if tab_changed {
        ctx.data_mut(|d| d.insert_temp(prev_tab_id, active_idx));
        if let Some(new_idx) = active_idx {
            let kick_id = ui.scope_id().with(("nav_icon_scale", new_idx));
            match motion_style {
                SidebarMotionStyle::Liquid => motion::kick_spring(&ctx, kick_id, 0.80, 4.2),
                SidebarMotionStyle::Detent => motion::kick_spring(&ctx, kick_id, 0.90, 1.4),
                SidebarMotionStyle::SpotlightBreathe => motion::kick_spring(&ctx, kick_id, 0.92, 4.6),
            }
        }
    }

    let (nav_origin_rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 0.0), Sense::hover());
    let nav_origin = pos2(nav_origin_rect.min.x + rail_margin_x, nav_origin_rect.min.y);
    let item_h = 48.0_f32;
    let stride = 54.0_f32;
    let has_active_pill = active_idx.is_some();

    let anim_pill_opacity = motion::spring_bool(
        &ctx,
        ui.scope_id().with("liquid_pill_opacity"),
        has_active_pill,
        motion::DEFAULT_EFFECTS,
    )
    .clamp(0.0, 1.0);

    // Paint background indicator for Liquid or SpotlightBreathe behind nav items
    match motion_style {
        SidebarMotionStyle::Liquid => {
            let top_id = ui.scope_id().with("liquid_cap_top");
            let bot_id = ui.scope_id().with("liquid_cap_bot");
            let prev_top_id = ui.scope_id().with("liquid_prev_top");
            let dir_id = ui.scope_id().with("liquid_moving_down");

            let prev_top = ctx
                .data(|d| d.get_temp::<f32>(prev_top_id))
                .unwrap_or_else(|| active_idx.map(|idx| idx as f32 * stride).unwrap_or(0.0));
            // Keep target parked at last primary slot while on Settings so it never drifts to Home
            let target_top = active_idx.map(|idx| idx as f32 * stride).unwrap_or(prev_top);
            let target_bot = target_top + item_h;

            if came_from_settings {
                // Returning from Settings: snap silently to destination and let opacity fade in
                motion::kick_spring(&ctx, top_id, target_top, 0.0);
                motion::kick_spring(&ctx, bot_id, target_bot, 0.0);
                ctx.data_mut(|d| {
                    d.insert_temp(prev_top_id, target_top);
                    d.insert_temp(dir_id, true);
                });
            } else if (target_top - prev_top).abs() > 0.1 {
                // Only update travel direction when target actually changes (never overwrite every frame!)
                let moving_down = target_top > prev_top;
                ctx.data_mut(|d| {
                    d.insert_temp(prev_top_id, target_top);
                    d.insert_temp(dir_id, moving_down);
                });
            }

            let moving_down = ctx.data(|d| d.get_temp::<bool>(dir_id)).unwrap_or(true);
            let cap_top = motion::spring_f32(
                &ctx,
                top_id,
                target_top,
                if moving_down { motion::CAPSULE_TRAIL } else { motion::CAPSULE_LEAD },
            );
            let cap_bot = motion::spring_f32(
                &ctx,
                bot_id,
                target_bot,
                if moving_down { motion::CAPSULE_LEAD } else { motion::CAPSULE_TRAIL },
            );

            if anim_pill_opacity > 0.01 {
                let top_y = cap_top.min(cap_bot);
                let h = (cap_bot - cap_top).abs().max(item_h * 0.85);
                let stretch_ratio = (h / item_h).min(2.2);
                let raw_scale_x = 1.0 / (stretch_ratio * 0.92).max(1.0).sqrt();
                // Keep wide expanded pills gently squished so text stays clear
                let scale_x = egui::lerp(raw_scale_x..=1.0, (expand_anim * 0.65).clamp(0.0, 0.65));
                let pill_w = nav_width * scale_x;
                let pill_x = nav_origin.x + (nav_width - pill_w) * 0.5;
                let pill_rect = Rect::from_min_size(pos2(pill_x, nav_origin.y + top_y), vec2(pill_w, h));
                paint_liquid_capsule(ui.painter(), pill_rect, 12.0, anim_pill_opacity);
            }
        }
        SidebarMotionStyle::SpotlightBreathe => {
            let beam_id = ui.scope_id().with("spotlight_beam_y");
            let prev_beam_id = ui.scope_id().with("spotlight_prev_y");
            let prev_center = ctx
                .data(|d| d.get_temp::<f32>(prev_beam_id))
                .unwrap_or_else(|| active_idx.map(|idx| idx as f32 * stride + item_h * 0.5).unwrap_or(item_h * 0.5));
            let target_center = active_idx
                .map(|idx| idx as f32 * stride + item_h * 0.5)
                .unwrap_or(prev_center);

            if came_from_settings {
                motion::kick_spring(&ctx, beam_id, target_center, 0.0);
            }
            ctx.data_mut(|d| d.insert_temp(prev_beam_id, target_center));

            let beam_y = motion::spring_f32(&ctx, beam_id, target_center, motion::BEAM_SPRING);
            if anim_pill_opacity > 0.01 {
                let beam_center = pos2(nav_origin.x + nav_width * 0.5, nav_origin.y + beam_y);
                let clip_rect = Rect::from_min_size(
                    pos2(nav_origin.x - 12.0, nav_origin.y - 20.0),
                    vec2(nav_width + 24.0, stride * primary_tabs.len() as f32 + 36.0),
                );
                paint_spotlight_beam(&ui.painter_at(clip_rect), beam_center, nav_width + 24.0, anim_pill_opacity);
            }
        }
        SidebarMotionStyle::Detent => {
            // Rendered per-item inside render_nav_button for crisp recessed layering
        }
    }

    // Render the 5 Primary Nav Items
    for (idx, tab) in primary_tabs.iter().enumerate() {
        let is_active = active_idx == Some(idx);
        let item_rect = Rect::from_min_size(
            nav_origin + vec2(0.0, idx as f32 * stride),
            vec2(nav_width, item_h),
        );
        render_nav_button(
            ui,
            icons,
            *tab,
            idx,
            active_idx,
            item_rect,
            is_active,
            expand_anim,
            motion_style,
            if *tab == ActiveTab::Downloads && active_dl_count > 0 { Some(active_dl_count) } else { None },
            active_tab,
        );
    }

    // 5. Bottom Section: Settings Utilities (pinned to bottom with 20px padding)
    let footer_height = 85.0; // 1px border + 16px top-pad + 48px item + 20px bottom-pad
    let available_h = ui.available_height();
    if available_h > footer_height {
        ui.add_space(available_h - footer_height);
    }

    // Top border separator
    let p = crate::ui::theme::palette();
    let sep_rect = Rect::from_min_size(pos2(nav_origin.x, ui.cursor().min.y), vec2(nav_width, 1.0));
    ui.painter().rect_filled(sep_rect, 0.0, p.border_subtle);
    ui.add_space(16.0); // 1rem padding-top

    // Settings item button (matches active motion style)
    let settings_is_active = *active_tab == ActiveTab::Settings;
    let settings_rect = Rect::from_min_size(
        pos2(nav_origin.x, ui.cursor().min.y),
        vec2(nav_width, 48.0),
    );
    let settings_anim = motion::spring_bool(
        &ctx,
        ui.scope_id().with("settings_active_anim"),
        settings_is_active,
        motion::DEFAULT_EFFECTS,
    )
    .clamp(0.0, 1.0);

    if settings_anim > 0.01 {
        match motion_style {
            SidebarMotionStyle::Liquid => {
                paint_liquid_capsule(ui.painter(), settings_rect, 12.0, settings_anim);
            }
            SidebarMotionStyle::Detent => {
                paint_detent_well(ui.painter(), settings_rect, 10.0, settings_anim);
            }
            SidebarMotionStyle::SpotlightBreathe => {
                paint_spotlight_beam(ui.painter(), settings_rect.center(), nav_width + 12.0, settings_anim);
            }
        }
    }

    render_settings_button(
        ui,
        icons,
        settings_rect,
        settings_is_active,
        expand_anim,
        active_tab,
    );
    ui.add_space(20.0);
}

#[allow(clippy::too_many_arguments)]
fn render_nav_button(
    ui: &mut Ui,
    icons: &SidebarIcons,
    tab: ActiveTab,
    idx: usize,
    active_idx: Option<usize>,
    rect: Rect,
    is_active: bool,
    expand_anim: f32,
    motion_style: SidebarMotionStyle,
    badge: Option<usize>,
    active_tab: &mut ActiveTab,
) {
    let resp = ui.allocate_rect(rect, Sense::click());
    let is_hovered = resp.hovered();

    if ui.is_rect_visible(rect) {
        let p = crate::ui::theme::palette();
        let ctx = ui.ctx();

        // Detent well background rendered per-item (critically damped so opacity never snaps/bounces)
        let well_t = if motion_style == SidebarMotionStyle::Detent {
            motion::spring_bool(ctx, ui.scope_id().with(("detent_well", idx)), is_active, motion::DEFAULT_EFFECTS)
                .clamp(0.0, 1.0)
        } else {
            0.0
        };
        if well_t > 0.01 {
            paint_detent_well(ui.painter(), rect, 10.0, well_t);
        }

        // Smooth hover sheen (critically damped) so clicking doesn't blink hover off instantaneously
        let hover_t = motion::spring_bool(
            ctx,
            ui.scope_id().with(("nav_hover", idx)),
            is_hovered && !is_active,
            motion::FAST_EFFECTS,
        )
        .clamp(0.0, 1.0);
        if hover_t > 0.01 {
            ui.painter().rect_filled(rect, 10.0, p.surface_hover.gamma_multiply(hover_t));
            ui.painter().rect_stroke(
                rect,
                10.0,
                Stroke::new(1.0_f32, p.border_subtle.gamma_multiply(hover_t)),
                egui::StrokeKind::Inside,
            );
        }

        // Icon spring scale & offset per motion style
        let target_scale = match motion_style {
            SidebarMotionStyle::Liquid => if is_active { 1.04 } else { 1.0 },
            SidebarMotionStyle::Detent => if is_active { 0.94 } else { 1.0 },
            SidebarMotionStyle::SpotlightBreathe => if is_active { 1.24 } else { 0.88 },
        };
        let icon_scale = motion::spring_f32(
            ctx,
            ui.scope_id().with(("nav_icon_scale", idx)),
            target_scale,
            motion::FAST_SPATIAL,
        )
        .max(0.6);

        let y_offset = match motion_style {
            SidebarMotionStyle::Detent => well_t * 0.8,
            SidebarMotionStyle::SpotlightBreathe => {
                let target_y = if let Some(act) = active_idx {
                    let diff = idx as isize - act as isize;
                    if diff == 0 {
                        0.0
                    } else if diff.abs() == 1 {
                        diff.signum() as f32 * 3.5
                    } else {
                        diff.signum() as f32 * 1.5
                    }
                } else {
                    0.0
                };
                motion::spring_f32(
                    ctx,
                    ui.scope_id().with(("nav_breathe_y", idx)),
                    target_y,
                    motion::BREATHE_SPRING,
                )
            }
            SidebarMotionStyle::Liquid => 0.0,
        };

        // Exact horizontal center matching collapsed highlight capsule (zero offset from border strokes)
        let icon_x_off = if expand_anim < 0.02 { rect.width() * 0.5 } else { (rect.width().min(56.0)) * 0.5 };
        let icon_center = pos2(rect.min.x + icon_x_off, rect.center().y + y_offset);

        let (icon_color, text_color) = if is_active {
            (p.primary_glow, p.text_1)
        } else if is_hovered {
            (p.text_1, p.text_1)
        } else {
            (p.text_2, p.text_2)
        };

        // Pick Glyph: fill when active, regular when inactive
        let (glyph, is_fill) = match tab {
            ActiveTab::Home => if is_active { (icons.house_fill, true) } else { (icons.house_regular, false) },
            ActiveTab::Explore => if is_active { (icons.compass_fill, true) } else { (icons.compass_regular, false) },
            ActiveTab::Library => if is_active { (icons.disc_fill, true) } else { (icons.disc_regular, false) },
            ActiveTab::Downloads => if is_active { (icons.download_bold, true) } else { (icons.download_regular, false) },
            ActiveTab::Extensions => if is_active { (icons.puzzle_fill, true) } else { (icons.puzzle_regular, false) },
            _ => (icons.house_regular, false),
        };

        draw_raw_icon(ui.painter(), glyph, icon_center, 21.0 * icon_scale, icon_color, is_fill, 0.0);

        // Download Count Badges
        if let Some(count) = badge {
            if expand_anim < 0.5 {
                // Collapsed badge dot at top-right of icon
                let badge_pos = icon_center + vec2(8.0, -8.0);
                ui.painter().circle_filled(badge_pos, 7.5, p.primary);
                ui.painter().text(
                    badge_pos,
                    Align2::CENTER_CENTER,
                    count.to_string(),
                    egui::FontId::proportional(9.0),
                    p.accent_on_primary,
                );
            } else {
                // Expanded badge pill at right flank
                let pill_alpha = (expand_anim * 255.0) as u8;
                let pill_bg = p.primary_tint((38.0 * expand_anim) as u8);
                let pill_text_col = Color32::from_rgba_unmultiplied(p.primary.r(), p.primary.g(), p.primary.b(), pill_alpha);
                let badge_center = pos2(rect.max.x - 20.0, rect.center().y);
                let badge_rect = Rect::from_center_size(badge_center, vec2(22.0, 16.0));
                ui.painter().rect_filled(badge_rect, 9999.0, pill_bg);
                ui.painter().text(
                    badge_center,
                    Align2::CENTER_CENTER,
                    count.to_string(),
                    egui::FontId::proportional(10.0),
                    pill_text_col,
                );
            }
        }

        // Expanded Label text: pure fade in/out at fixed position (no horizontal jumping)
        if expand_anim > 0.02 {
            let label_alpha = (expand_anim * 255.0) as u8;
            let label_col = Color32::from_rgba_unmultiplied(text_color.r(), text_color.g(), text_color.b(), label_alpha);
            let label_pos = pos2(rect.min.x + 56.0, rect.center().y);

            ui.painter().text(
                label_pos,
                Align2::LEFT_CENTER,
                tab.label(),
                egui::FontId::proportional(14.0),
                label_col,
            );
        }
    }

    let resp = if expand_anim < 0.5 {
        resp.on_hover_text(tab.label())
    } else {
        resp
    };

    if resp.clicked() && *active_tab != tab {
        *active_tab = tab;
        ui.ctx().request_repaint();
    }
}

fn render_settings_button(
    ui: &mut Ui,
    icons: &SidebarIcons,
    rect: Rect,
    is_active: bool,
    expand_anim: f32,
    active_tab: &mut ActiveTab,
) {
    let resp = ui.allocate_rect(rect, Sense::click());
    let is_hovered = resp.hovered();

    if ui.is_rect_visible(rect) {
        let p = crate::ui::theme::palette();
        if is_hovered && !is_active {
            ui.painter().rect_filled(rect, 8.0, p.surface_hover);
            ui.painter().rect_stroke(rect, 8.0, Stroke::new(1.0_f32, p.border_subtle), egui::StrokeKind::Inside);
        }

        // Exact horizontal center matching collapsed highlight capsule (zero offset from border strokes)
        let icon_x_off = if expand_anim < 0.02 { rect.width() * 0.5 } else { (rect.width().min(56.0)) * 0.5 };
        let icon_center = pos2(rect.min.x + icon_x_off, rect.center().y);

        let (icon_color, text_color) = if is_active {
            (p.primary_glow, p.text_1)
        } else if is_hovered {
            (p.text_1, p.text_1)
        } else {
            (p.text_2, p.text_2)
        };

        // Smooth 90deg gear rotation on hover (critically damped — zero bounce/overshoot)
        let rot_target = if is_hovered { std::f32::consts::FRAC_PI_2 } else { 0.0 };
        let rot_angle = crate::ui::motion::spring_f32(
            ui.ctx(),
            ui.scope_id().with("gear_rot"),
            rot_target,
            crate::ui::motion::SpringSpec::new(1.0, 500.0),
        );

        let glyph = if is_active { icons.gear_fill } else { icons.gear_regular };
        draw_raw_icon(ui.painter(), glyph, icon_center, 21.0, icon_color, is_active, rot_angle);

        // Settings label: pure fade in/out at fixed position (no horizontal jumping)
        if expand_anim > 0.02 {
            let label_alpha = (expand_anim * 255.0) as u8;
            let label_col = Color32::from_rgba_unmultiplied(text_color.r(), text_color.g(), text_color.b(), label_alpha);
            let label_pos = pos2(rect.min.x + 56.0, rect.center().y);

            ui.painter().text(
                label_pos,
                Align2::LEFT_CENTER,
                "Settings",
                egui::FontId::proportional(14.0),
                label_col,
            );
        }
    }

    let resp = if expand_anim < 0.5 {
        resp.on_hover_text("Settings")
    } else {
        resp
    };

    if resp.clicked() && *active_tab != ActiveTab::Settings {
        *active_tab = ActiveTab::Settings;
        ui.ctx().request_repaint();
    }
}

fn paint_liquid_capsule(painter: &egui::Painter, rect: Rect, rounding: f32, opacity: f32) {
    if opacity <= 0.01 {
        return;
    }
    let p = crate::ui::theme::palette();
    let fill_color = p.primary_tint((48.0 * opacity) as u8);
    painter.rect_filled(rect, CornerRadius::same(rounding.round() as u8), fill_color);
}

fn paint_detent_well(painter: &egui::Painter, rect: Rect, rounding: f32, opacity: f32) {
    if opacity <= 0.01 {
        return;
    }
    let p = crate::ui::theme::palette();
    let inner = rect.shrink(2.0);
    let r = CornerRadius::same(rounding.round() as u8);

    // On dark themes, the sidebar base is already near-black, so use a subtly elevated
    // matte charcoal slot with a crisp light bevel rather than stacking dark-on-dark strokes.
    // On PaperLight, use a gentle warm recessed fill with a soft outer border.
    let (fill, outer_stroke, inner_shadow) = if p.is_dark {
        (
            Color32::from_rgba_unmultiplied(255, 255, 255, (14.0 * opacity) as u8),
            Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, (28.0 * opacity) as u8)),
            Color32::from_rgba_unmultiplied(0, 0, 0, (68.0 * opacity) as u8),
        )
    } else {
        (
            Color32::from_rgba_unmultiplied(24, 22, 18, (26.0 * opacity) as u8),
            Stroke::new(1.0, Color32::from_rgba_unmultiplied(0, 0, 0, (34.0 * opacity) as u8)),
            Color32::from_rgba_unmultiplied(0, 0, 0, (14.0 * opacity) as u8),
        )
    };

    painter.rect_filled(inner, r, fill);
    painter.rect_stroke(
        inner.shrink(1.0),
        CornerRadius::same((rounding - 1.0).max(2.0).round() as u8),
        Stroke::new(1.5, inner_shadow),
        egui::StrokeKind::Inside,
    );
    painter.rect_stroke(inner, r, outer_stroke, egui::StrokeKind::Inside);
}

fn paint_spotlight_beam(painter: &egui::Painter, center: egui::Pos2, width: f32, opacity: f32) {
    if opacity <= 0.01 {
        return;
    }
    let p = crate::ui::theme::palette();
    // Focused, smooth GPU-interpolated elliptical radial gradient mesh (zero banding, tight spread)
    let rx = (width * 0.44).max(20.0);
    let ry = 42.0_f32;
    let segments: usize = 32;

    let center_alpha = ((if p.is_dark { 64.0 } else { 46.0 }) * opacity).round() as u8;
    let center_col = p.primary_tint(center_alpha);
    let mid_alpha = ((if p.is_dark { 22.0 } else { 15.0 }) * opacity).round() as u8;
    let mid_col = p.primary_tint(mid_alpha);

    let mut mesh = egui::epaint::Mesh::default();
    mesh.vertices.reserve(1 + segments * 2);
    mesh.indices.reserve(segments * 9);

    // Vertex 0: bright center
    mesh.vertices.push(egui::epaint::Vertex {
        pos: center,
        uv: egui::epaint::WHITE_UV,
        color: center_col,
    });

    // Ring 1 (inner 45% falloff) + Ring 2 (outer 100% transparent)
    for i in 0..segments {
        let angle = (i as f32 / segments as f32) * std::f32::consts::TAU;
        let (sin_a, cos_a) = angle.sin_cos();
        mesh.vertices.push(egui::epaint::Vertex {
            pos: pos2(center.x + cos_a * rx * 0.45, center.y + sin_a * ry * 0.45),
            uv: egui::epaint::WHITE_UV,
            color: mid_col,
        });
        mesh.vertices.push(egui::epaint::Vertex {
            pos: pos2(center.x + cos_a * rx, center.y + sin_a * ry),
            uv: egui::epaint::WHITE_UV,
            color: Color32::TRANSPARENT,
        });
    }

    for i in 0..segments {
        let next = (i + 1) % segments;
        let r1_a = (1 + i * 2) as u32;
        let r2_a = r1_a + 1;
        let r1_b = (1 + next * 2) as u32;
        let r2_b = r1_b + 1;
        // Inner fan
        mesh.indices.extend_from_slice(&[0, r1_a, r1_b]);
        // Outer feather quad
        mesh.indices.extend_from_slice(&[r1_a, r2_a, r1_b, r1_b, r2_a, r2_b]);
    }

    painter.add(egui::epaint::Shape::Mesh(mesh.into()));
}

fn paint_toggle_button(painter: &egui::Painter, rect: Rect, is_hovered: bool) {
    let p = crate::ui::theme::palette();
    let rounding = 8.0;
    let (bg, border_col) = if is_hovered {
        (p.surface_active, p.border_strong)
    } else {
        (p.surface_hover, p.border_subtle)
    };

    painter.rect_filled(rect, rounding, bg);
    painter.rect_stroke(rect, rounding, Stroke::new(1.0_f32, border_col), egui::StrokeKind::Inside);
}

fn draw_raw_icon(
    painter: &egui::Painter,
    glyph: &str,
    center: egui::Pos2,
    size: f32,
    tint: Color32,
    is_active: bool,
    rot_angle: f32,
) {
    let font_id = if is_active {
        egui::FontId::new(size, egui::FontFamily::Name("phosphor-fill".into()))
    } else {
        egui::FontId::proportional(size)
    };

    // Rotate glyph mesh vertices directly around the ink center in one unified path so
    // `epaint::tessellate_text`'s `round_to_pixels` never snaps `pos` differently at 0° vs 90°
    // and there is zero branch-switch jump when the spring settles.
    let galley = painter.layout_no_wrap(glyph.to_string(), font_id, tint);
    let ink_center = if galley.mesh_bounds.is_finite() {
        galley.mesh_bounds.center().to_vec2()
    } else {
        galley.size() * 0.5
    };
    let font_tex_size = painter.ctx().fonts_mut(|f| f.font_image_size());
    let uv_norm = vec2(1.0 / font_tex_size[0] as f32, 1.0 / font_tex_size[1] as f32);
    let rotator = egui::emath::Rot2::from_angle(rot_angle);

    let mut mesh = egui::epaint::Mesh::with_texture(egui::TextureId::default());
    for row in &galley.rows {
        if row.visuals.mesh.is_empty() {
            continue;
        }
        let base = mesh.vertices.len() as u32;
        let row_pos = row.pos.to_vec2();
        mesh.indices
            .extend(row.visuals.mesh.indices.iter().map(|i| base + *i));
        for v in &row.visuals.mesh.vertices {
            let local = (row_pos + v.pos.to_vec2()) - ink_center;
            let color = if v.color == Color32::PLACEHOLDER {
                tint
            } else {
                v.color
            };
            mesh.vertices.push(egui::epaint::Vertex {
                pos: center + rotator * local,
                uv: (v.uv.to_vec2() * uv_norm).to_pos2(),
                color,
            });
        }
    }
    if !mesh.is_empty() {
        painter.add(egui::epaint::Shape::Mesh(mesh.into()));
    }
}

/// Renders a compact animated mini-preview of a sidebar motion preset for Settings.
pub fn paint_motion_mini_preview(
    painter: &egui::Painter,
    rect: Rect,
    style: SidebarMotionStyle,
    t: f32,
    palette: &crate::ui::theme::ThemePalette,
) {
    painter.rect_filled(rect, CornerRadius::same(6), palette.bg_app);
    painter.rect_stroke(
        rect,
        CornerRadius::same(6),
        Stroke::new(1.0, palette.border_subtle),
        egui::StrokeKind::Inside,
    );

    // 3 miniature nav icon dots arranged horizontally inside a compact rail strip
    let c = rect.center();
    let step_x = 22.0_f32;
    let xs = [c.x - step_x, c.x, c.x + step_x];
    // Ping-pong between slot 0 and slot 2
    let phase = (t * 0.75) % 2.0;
    let active_f = if phase < 1.0 { phase } else { 2.0 - phase };
    let eased = active_f * active_f * (3.0 - 2.0 * active_f);
    let active_idx = if eased < 0.35 {
        0
    } else if eased > 0.65 {
        2
    } else {
        1
    };

    match style {
        SidebarMotionStyle::Liquid => {
            // Stretching capsule moving horizontally between slots
            let stretch = (eased * std::f32::consts::PI).sin().abs();
            let px = egui::lerp(xs[0]..=xs[2], eased);
            let pw = 18.0 + stretch * 14.0;
            let ph = 18.0 - stretch * 3.5;
            let pill = Rect::from_center_size(pos2(px, c.y), vec2(pw, ph));
            painter.rect_filled(pill, CornerRadius::same(6), palette.primary_tint(62));
        }
        SidebarMotionStyle::Detent => {
            let slot = Rect::from_center_size(pos2(xs[active_idx], c.y), vec2(20.0, 20.0));
            let fill = if palette.is_dark {
                Color32::from_rgba_unmultiplied(255, 255, 255, 16)
            } else {
                Color32::from_rgba_unmultiplied(24, 22, 18, 28)
            };
            painter.rect_filled(slot, CornerRadius::same(5), fill);
            painter.rect_stroke(
                slot,
                CornerRadius::same(5),
                Stroke::new(1.0, palette.border_strong),
                egui::StrokeKind::Inside,
            );
        }
        SidebarMotionStyle::SpotlightBreathe => {
            let px = egui::lerp(xs[0]..=xs[2], eased);
            let glow_c = pos2(px, c.y);
            for (r, a) in [(18.0_f32, 18u8), (12.0, 32), (7.0, 48)] {
                painter.circle_filled(glow_c, r, palette.primary_tint(a));
            }
        }
    }

    for (i, &x) in xs.iter().enumerate() {
        let is_act = i == active_idx;
        let dot_r = match style {
            SidebarMotionStyle::SpotlightBreathe => if is_act { 4.2 } else { 2.6 },
            SidebarMotionStyle::Detent => if is_act { 3.0 } else { 3.2 },
            SidebarMotionStyle::Liquid => if is_act { 3.6 } else { 3.0 },
        };
        let x_off = if style == SidebarMotionStyle::SpotlightBreathe && i != active_idx {
            (i as isize - active_idx as isize).signum() as f32 * 2.0
        } else {
            0.0
        };
        let col = if is_act { palette.primary } else { palette.text_3 };
        painter.circle_filled(pos2(x + x_off, c.y), dot_r, col);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_active_tab_labels() {
        assert_eq!(ActiveTab::Home.label(), "Home");
        assert_eq!(ActiveTab::Explore.label(), "Explore");
        assert_eq!(ActiveTab::Library.label(), "Library");
        assert_eq!(ActiveTab::Downloads.label(), "Downloads");
        assert_eq!(ActiveTab::Extensions.label(), "Extensions");
        assert_eq!(ActiveTab::Settings.label(), "Settings");
        assert_eq!(ActiveTab::Queue.label(), "Queue");
    }

    #[test]
    fn test_active_tab_default() {
        assert_eq!(ActiveTab::default(), ActiveTab::Library);
    }

    #[test]
    fn test_sidebar_motion_style_round_trip_and_default() {
        assert_eq!(SidebarMotionStyle::default(), SidebarMotionStyle::Liquid);
        for style in SidebarMotionStyle::ALL {
            assert_eq!(SidebarMotionStyle::from_key(style.key()), style);
        }
        assert_eq!(SidebarMotionStyle::from_key("unknown"), SidebarMotionStyle::Liquid);
        assert_eq!(SidebarMotionStyle::from_key(""), SidebarMotionStyle::Liquid);
    }
}
