use egui::{pos2, vec2, Align2, Color32, Rect, Sense, Stroke, Ui, ViewportCommand};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ActiveTab {
    Home,
    Explore,
    #[default]
    Library,
    Downloads,
    Extensions,
    Settings,
    Queue,
    #[allow(dead_code)]
    Diagnostics,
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
            Self::Diagnostics => "Diagnostics",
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
) {
    let ctx = ui.ctx().clone();

    // 1. Top Section Padding: 20px top, 12px left/right
    ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
    ui.add_space(20.0);

    // 2. Header: Toggle Button (40x40) + "Lyria" Wordmark
    ui.horizontal(|ui| {
        // Fixed 20px margin: centers the 40px button at x = 40px (exact same vertical line as all nav icons)
        ui.add_space(20.0);

        // Toggle button: 40x40 rounded flat button (zero glassmorphism)
        let btn_size = vec2(40.0, 40.0);
        let (btn_rect, btn_resp) = ui.allocate_exact_size(btn_size, Sense::click());

        if ui.is_rect_visible(btn_rect) {
            paint_toggle_button(ui.painter(), btn_rect, btn_resp.hovered());

            // Icon: Phosphor List (weight: bold, size: 20)
            let icon_color = if btn_resp.hovered() {
                Color32::WHITE
            } else {
                Color32::from_rgb(228, 228, 231) // #e4e4e7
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
            let wordmark_alpha = (expand_anim * 255.0) as u8;
            let wordmark_color = Color32::from_rgba_unmultiplied(244, 244, 245, wordmark_alpha);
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

    // Calculate animated pill position (54px stride = 48px height + 6px gap)
    let target_pill_top = active_idx.map(|idx| idx as f32 * 54.0).unwrap_or(0.0);
    let anim_pill_top = ctx.animate_value_with_time(ui.scope_id().with("liquid_pill_top"), target_pill_top, 0.16);
    let has_active_pill = active_idx.is_some();
    let anim_pill_opacity = ctx.animate_bool_with_time(ui.scope_id().with("liquid_pill_opacity"), has_active_pill, 0.12);

    let nav_width = ui.available_width() - 24.0; // 12px margins left & right
    let (nav_origin_rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 0.0), Sense::hover());
    let nav_origin = pos2(nav_origin_rect.min.x + 12.0, nav_origin_rect.min.y);

    // Paint Continuous Capsule behind items
    if anim_pill_opacity > 0.01 {
        let pill_rect = Rect::from_min_size(
            nav_origin + vec2(0.0, anim_pill_top),
            vec2(nav_width, 48.0),
        );
        paint_nav_pill(ui.painter(), pill_rect, 8.0, anim_pill_opacity);
    }

    // Render the 5 Primary Nav Items
    for (idx, tab) in primary_tabs.iter().enumerate() {
        let is_active = active_idx == Some(idx);
        let item_rect = Rect::from_min_size(
            nav_origin + vec2(0.0, idx as f32 * 54.0),
            vec2(nav_width, 48.0),
        );
        render_nav_button(
            ui,
            icons,
            *tab,
            item_rect,
            is_active,
            expand_anim,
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

    // Top border separator: 1px solid rgba(255, 255, 255, 0.08)
    let sep_rect = Rect::from_min_size(pos2(nav_origin.x, ui.cursor().min.y), vec2(nav_width, 1.0));
    ui.painter().rect_filled(sep_rect, 0.0, Color32::from_rgba_unmultiplied(255, 255, 255, 20));
    ui.add_space(16.0); // 1rem padding-top

    // Settings item button
    let settings_is_active = *active_tab == ActiveTab::Settings;
    let settings_rect = Rect::from_min_size(
        pos2(nav_origin.x, ui.cursor().min.y),
        vec2(nav_width, 48.0),
    );

    if settings_is_active {
        paint_nav_pill(ui.painter(), settings_rect, 8.0, 1.0);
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
    rect: Rect,
    is_active: bool,
    expand_anim: f32,
    badge: Option<usize>,
    active_tab: &mut ActiveTab,
) {
    let resp = ui.allocate_rect(rect, Sense::click());
    let is_hovered = resp.hovered();

    if ui.is_rect_visible(rect) {
        // Hover Ambient Sheen (Inactive Items): rgba(255, 255, 255, 0.04) fill + 0.05 border
        if is_hovered && !is_active {
            ui.painter().rect_filled(rect, 8.0, Color32::from_rgba_unmultiplied(255, 255, 255, 10));
            ui.painter().rect_stroke(rect, 8.0, Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 13)), egui::StrokeKind::Inside);
        }

        // Icon position & styling: fixed horizontal position at x = 40px (rect.min.x + 28px)
        let icon_center = pos2(rect.min.x + 28.0, rect.center().y);

        let (icon_color, text_color) = if is_active {
            (Color32::from_rgb(245, 203, 153), Color32::from_rgb(252, 233, 210)) // #f5cb99, #fce9d2
        } else if is_hovered {
            (Color32::from_rgb(244, 244, 245), Color32::from_rgb(244, 244, 245)) // #f4f4f5
        } else {
            (Color32::from_rgb(161, 161, 170), Color32::from_rgb(161, 161, 170)) // #a1a1aa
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

        draw_raw_icon(ui.painter(), glyph, icon_center, 21.0, icon_color, is_fill, 0.0);

        // Download Count Badges
        if let Some(count) = badge {
            if expand_anim < 0.5 {
                // Collapsed badge dot at top-right of icon
                let badge_pos = icon_center + vec2(8.0, -8.0);
                ui.painter().circle_filled(badge_pos, 7.5, Color32::from_rgb(255, 210, 133)); // #ffd285
                ui.painter().text(
                    badge_pos,
                    Align2::CENTER_CENTER,
                    count.to_string(),
                    egui::FontId::proportional(9.0),
                    Color32::from_rgb(18, 18, 18),
                );
            } else {
                // Expanded badge pill at right flank: background rgba(255, 210, 133, 0.15), color #ffd285
                let pill_alpha = (expand_anim * 255.0) as u8;
                let pill_bg = Color32::from_rgba_unmultiplied(255, 210, 133, (38.0 * expand_anim) as u8);
                let pill_text_col = Color32::from_rgba_unmultiplied(255, 210, 133, pill_alpha);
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

    if resp.clicked() {
        *active_tab = tab;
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
        if is_hovered && !is_active {
            ui.painter().rect_filled(rect, 8.0, Color32::from_rgba_unmultiplied(255, 255, 255, 10));
            ui.painter().rect_stroke(rect, 8.0, Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 13)), egui::StrokeKind::Inside);
        }

        // Fixed horizontal position at x = 40px (rect.min.x + 28px)
        let icon_center = pos2(rect.min.x + 28.0, rect.center().y);

        let (icon_color, text_color) = if is_active {
            (Color32::from_rgb(245, 203, 153), Color32::from_rgb(252, 233, 210))
        } else if is_hovered {
            (Color32::from_rgb(244, 244, 245), Color32::from_rgb(244, 244, 245))
        } else {
            (Color32::from_rgb(161, 161, 170), Color32::from_rgb(161, 161, 170))
        };

        // Smooth 90deg gear rotation on hover: transition 0.5s cubic-bezier(0.16, 1, 0.3, 1)
        let rot_target = if is_hovered { std::f32::consts::FRAC_PI_2 } else { 0.0 };
        let rot_angle = ui.ctx().animate_value_with_time(ui.scope_id().with("gear_rot"), rot_target, 0.5);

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

    if resp.clicked() {
        *active_tab = ActiveTab::Settings;
    }
}

fn paint_nav_pill(painter: &egui::Painter, rect: Rect, rounding: f32, opacity: f32) {
    if opacity <= 0.01 {
        return;
    }

    // Flat Amber Fill: rgba(226, 169, 115, 0.12)
    let fill_color = Color32::from_rgba_unmultiplied(226, 169, 115, (30.0 * opacity) as u8);
    painter.rect_filled(rect, rounding, fill_color);

    // Flat Amber Border Stroke: 1px rgba(226, 169, 115, 0.25)
    let border_color = Color32::from_rgba_unmultiplied(226, 169, 115, (64.0 * opacity) as u8);
    painter.rect_stroke(rect, rounding, Stroke::new(1.0_f32, border_color), egui::StrokeKind::Inside);
}

fn paint_toggle_button(painter: &egui::Painter, rect: Rect, is_hovered: bool) {
    let rounding = 8.0;
    let (bg, border_col) = if is_hovered {
        (
            Color32::from_rgba_unmultiplied(255, 255, 255, 25),
            Color32::from_rgba_unmultiplied(255, 255, 255, 45),
        )
    } else {
        (
            Color32::from_rgba_unmultiplied(255, 255, 255, 10),
            Color32::from_rgba_unmultiplied(255, 255, 255, 20),
        )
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

    if rot_angle.abs() > 0.001 {
        let galley = painter.layout_no_wrap(glyph.to_string(), font_id, tint);
        let top_left = center - galley.size() * 0.5;
        let text_shape = egui::epaint::TextShape::new(top_left, galley, tint)
            .with_angle_and_anchor(rot_angle, Align2::CENTER_CENTER);
        painter.add(text_shape);
    } else {
        painter.text(
            center,
            Align2::CENTER_CENTER,
            glyph,
            font_id,
            tint,
        );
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
        assert_eq!(ActiveTab::Diagnostics.label(), "Diagnostics");
    }

    #[test]
    fn test_active_tab_default() {
        assert_eq!(ActiveTab::default(), ActiveTab::Library);
    }
}
