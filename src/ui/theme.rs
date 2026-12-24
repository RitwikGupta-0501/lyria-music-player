// Design tokens — not all are referenced yet; allow dead_code for the full file.
#![allow(dead_code)]

use std::sync::atomic::{AtomicU8, Ordering};
use egui::{Color32, Stroke, Style, Visuals};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(u8)]
pub enum ThemeId {
    #[default]
    ObsidianBrass = 0,
    MidnightSlate = 1,
    PaperLight = 2,
    ForestNoir = 3,
}

impl ThemeId {
    pub const ALL: [ThemeId; 4] = [
        ThemeId::ObsidianBrass,
        ThemeId::MidnightSlate,
        ThemeId::PaperLight,
        ThemeId::ForestNoir,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Self::ObsidianBrass => "obsidian_brass",
            Self::MidnightSlate => "midnight_slate",
            Self::PaperLight => "paper_light",
            Self::ForestNoir => "forest_noir",
        }
    }

    pub fn from_key(key: &str) -> Self {
        match key.trim() {
            "midnight_slate" => Self::MidnightSlate,
            "paper_light" => Self::PaperLight,
            "forest_noir" => Self::ForestNoir,
            _ => Self::ObsidianBrass,
        }
    }

    fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::MidnightSlate,
            2 => Self::PaperLight,
            3 => Self::ForestNoir,
            _ => Self::ObsidianBrass,
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::ObsidianBrass => "Obsidian Brass",
            Self::MidnightSlate => "Midnight Slate",
            Self::PaperLight => "Paper Light",
            Self::ForestNoir => "Forest Noir",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::ObsidianBrass => "High-contrast obsidian theme with warm brass accents inspired by analog studio consoles.",
            Self::MidnightSlate => "Cool deep blue-gray canvas paired with crisp slate borders and electric sky accents.",
            Self::PaperLight => "Warm archival paper canvas with dark charcoal ink and burnished copper accents.",
            Self::ForestNoir => "Deep charcoal-pine listening room accented with calm sage and emerald highlights.",
        }
    }

    pub fn is_dark(self) -> bool {
        self.palette().is_dark
    }

    pub fn palette(self) -> &'static ThemePalette {
        match self {
            Self::ObsidianBrass => &OBSIDIAN_BRASS,
            Self::MidnightSlate => &MIDNIGHT_SLATE,
            Self::PaperLight => &PAPER_LIGHT,
            Self::ForestNoir => &FOREST_NOIR,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThemePalette {
    pub is_dark: bool,

    // 1. Surface hierarchy
    pub void: Color32,
    pub base: Color32,
    pub surface: Color32,
    pub raised: Color32,
    pub overlay: Color32,
    pub bg_app: Color32,
    pub surface_elevated: Color32,
    pub surface_hover: Color32,
    pub surface_active: Color32,

    // 2. Borders
    pub border: Color32,
    pub border_medium: Color32,
    pub border_strong: Color32,
    pub border_subtle: Color32,
    pub rail_groove: Color32,

    // 3. Typography
    pub text_1: Color32,
    pub text_2: Color32,
    pub text_3: Color32,

    // 4. Primary accent
    pub primary: Color32,
    pub primary_dark: Color32,
    pub primary_glow: Color32,
    pub accent_on_primary: Color32,

    // 5. Semantic status
    pub success: Color32,
    pub warning: Color32,
    pub error: Color32,
    pub playing_coral: Color32,

    // 6. Player bar chrome
    pub player_pill_idle: Color32,
    pub player_pill_playing: Color32,
    pub player_pill_paused: Color32,
    pub player_rim: Color32,
    pub play_btn_playing_top: Color32,
    pub play_btn_playing_bottom: Color32,
    pub play_btn_paused_top: Color32,
    pub play_btn_paused_bottom: Color32,
    pub play_btn_idle_top: Color32,
    pub play_btn_idle_bottom: Color32,
    pub seek_playing: Color32,
    pub seek_paused: Color32,
}

impl ThemePalette {
    #[inline]
    pub fn primary_tint(self, alpha: u8) -> Color32 {
        Color32::from_rgba_unmultiplied(self.primary.r(), self.primary.g(), self.primary.b(), alpha)
    }
}

const fn rgba_unmul(r: u8, g: u8, b: u8, a: u8) -> Color32 {
    let pr = ((r as u16 * a as u16 + 127) / 255) as u8;
    let pg = ((g as u16 * a as u16 + 127) / 255) as u8;
    let pb = ((b as u16 * a as u16 + 127) / 255) as u8;
    Color32::from_rgba_premultiplied(pr, pg, pb, a)
}

pub const OBSIDIAN_BRASS: ThemePalette = ThemePalette {
    is_dark: true,
    void: Color32::from_rgb(5, 5, 7),
    base: Color32::from_rgb(10, 10, 12),
    surface: Color32::from_rgb(16, 16, 20),
    raised: Color32::from_rgb(21, 21, 26),
    overlay: Color32::from_rgb(26, 26, 33),
    bg_app: Color32::from_rgb(14, 14, 17),
    surface_elevated: Color32::from_rgb(20, 20, 24),
    surface_hover: Color32::from_rgb(28, 28, 34),
    surface_active: Color32::from_rgb(36, 36, 44),
    border: Color32::from_rgba_premultiplied(15, 15, 15, 15),
    border_medium: Color32::from_rgba_premultiplied(25, 25, 25, 25),
    border_strong: Color32::from_rgba_premultiplied(41, 41, 41, 41),
    border_subtle: Color32::from_rgb(32, 32, 38),
    rail_groove: Color32::from_rgb(30, 30, 36),
    text_1: Color32::from_rgb(234, 232, 227),
    text_2: Color32::from_rgb(157, 155, 167),
    text_3: Color32::from_rgb(110, 108, 122),
    primary: Color32::from_rgb(226, 169, 115),
    primary_dark: Color32::from_rgb(181, 142, 98),
    primary_glow: Color32::from_rgb(245, 203, 153),
    accent_on_primary: Color32::from_rgb(18, 19, 22),
    success: Color32::from_rgb(34, 197, 94),
    warning: Color32::from_rgb(245, 158, 11),
    error: Color32::from_rgb(239, 68, 68),
    playing_coral: Color32::from_rgb(242, 114, 94),
    player_pill_idle: rgba_unmul(16, 16, 20, 240),
    player_pill_playing: rgba_unmul(18, 17, 21, 246),
    player_pill_paused: rgba_unmul(18, 17, 21, 242),
    player_rim: rgba_unmul(245, 195, 140, 50),
    play_btn_playing_top: Color32::from_rgb(245, 203, 153),
    play_btn_playing_bottom: Color32::from_rgb(181, 142, 98),
    play_btn_paused_top: Color32::from_rgb(168, 130, 88),
    play_btn_paused_bottom: Color32::from_rgb(110, 82, 50),
    play_btn_idle_top: Color32::from_rgb(74, 60, 43),
    play_btn_idle_bottom: Color32::from_rgb(50, 40, 28),
    seek_playing: Color32::from_rgb(245, 203, 153),
    seek_paused: Color32::from_rgb(168, 130, 88),
};

pub const MIDNIGHT_SLATE: ThemePalette = ThemePalette {
    is_dark: true,
    void: Color32::from_rgb(7, 10, 14),
    base: Color32::from_rgb(10, 14, 20),
    surface: Color32::from_rgb(16, 22, 30),
    raised: Color32::from_rgb(22, 29, 40),
    overlay: Color32::from_rgb(28, 36, 49),
    bg_app: Color32::from_rgb(13, 17, 23),
    surface_elevated: Color32::from_rgb(20, 26, 35),
    surface_hover: Color32::from_rgb(29, 37, 50),
    surface_active: Color32::from_rgb(38, 49, 66),
    border: Color32::from_rgba_premultiplied(15, 18, 22, 20),
    border_medium: Color32::from_rgba_premultiplied(24, 30, 38, 30),
    border_strong: Color32::from_rgba_premultiplied(36, 46, 58, 46),
    border_subtle: Color32::from_rgb(37, 48, 65),
    rail_groove: Color32::from_rgb(28, 37, 50),
    text_1: Color32::from_rgb(230, 237, 243),
    text_2: Color32::from_rgb(139, 155, 176),
    text_3: Color32::from_rgb(96, 112, 135),
    primary: Color32::from_rgb(108, 182, 255),
    primary_dark: Color32::from_rgb(67, 133, 199),
    primary_glow: Color32::from_rgb(157, 208, 255),
    accent_on_primary: Color32::from_rgb(13, 17, 23),
    success: Color32::from_rgb(56, 211, 159),
    warning: Color32::from_rgb(245, 177, 66),
    error: Color32::from_rgb(248, 113, 113),
    playing_coral: Color32::from_rgb(108, 182, 255),
    player_pill_idle: rgba_unmul(16, 22, 30, 240),
    player_pill_playing: rgba_unmul(18, 25, 35, 246),
    player_pill_paused: rgba_unmul(17, 23, 32, 242),
    player_rim: rgba_unmul(108, 182, 255, 50),
    play_btn_playing_top: Color32::from_rgb(157, 208, 255),
    play_btn_playing_bottom: Color32::from_rgb(67, 133, 199),
    play_btn_paused_top: Color32::from_rgb(82, 132, 184),
    play_btn_paused_bottom: Color32::from_rgb(47, 81, 118),
    play_btn_idle_top: Color32::from_rgb(42, 60, 82),
    play_btn_idle_bottom: Color32::from_rgb(28, 41, 56),
    seek_playing: Color32::from_rgb(157, 208, 255),
    seek_paused: Color32::from_rgb(82, 132, 184),
};

pub const PAPER_LIGHT: ThemePalette = ThemePalette {
    is_dark: false,
    void: Color32::from_rgb(235, 230, 220),
    base: Color32::from_rgb(242, 238, 231),
    surface: Color32::from_rgb(250, 248, 244),
    raised: Color32::from_rgb(255, 255, 255),
    overlay: Color32::from_rgb(255, 254, 252),
    bg_app: Color32::from_rgb(245, 242, 236),
    surface_elevated: Color32::from_rgb(255, 255, 255),
    surface_hover: Color32::from_rgb(235, 230, 220),
    surface_active: Color32::from_rgb(223, 216, 204),
    border: rgba_unmul(30, 28, 26, 18),
    border_medium: rgba_unmul(30, 28, 26, 30),
    border_strong: rgba_unmul(30, 28, 26, 48),
    border_subtle: Color32::from_rgb(214, 206, 192),
    rail_groove: Color32::from_rgb(224, 217, 205),
    text_1: Color32::from_rgb(30, 28, 26),
    text_2: Color32::from_rgb(87, 82, 74),
    text_3: Color32::from_rgb(135, 127, 115),
    primary: Color32::from_rgb(184, 107, 53),
    primary_dark: Color32::from_rgb(143, 79, 36),
    primary_glow: Color32::from_rgb(217, 144, 91),
    accent_on_primary: Color32::from_rgb(255, 255, 255),
    success: Color32::from_rgb(22, 163, 74),
    warning: Color32::from_rgb(217, 119, 6),
    error: Color32::from_rgb(220, 38, 38),
    playing_coral: Color32::from_rgb(210, 90, 62),
    player_pill_idle: rgba_unmul(250, 248, 244, 245),
    player_pill_playing: rgba_unmul(255, 255, 255, 250),
    player_pill_paused: rgba_unmul(250, 248, 244, 246),
    player_rim: rgba_unmul(184, 107, 53, 55),
    play_btn_playing_top: Color32::from_rgb(217, 144, 91),
    play_btn_playing_bottom: Color32::from_rgb(143, 79, 36),
    play_btn_paused_top: Color32::from_rgb(184, 120, 72),
    play_btn_paused_bottom: Color32::from_rgb(130, 76, 40),
    play_btn_idle_top: Color32::from_rgb(196, 186, 172),
    play_btn_idle_bottom: Color32::from_rgb(168, 158, 144),
    seek_playing: Color32::from_rgb(184, 107, 53),
    seek_paused: Color32::from_rgb(156, 120, 92),
};

pub const FOREST_NOIR: ThemePalette = ThemePalette {
    is_dark: true,
    void: Color32::from_rgb(6, 10, 8),
    base: Color32::from_rgb(10, 14, 12),
    surface: Color32::from_rgb(15, 22, 19),
    raised: Color32::from_rgb(21, 29, 25),
    overlay: Color32::from_rgb(27, 37, 32),
    bg_app: Color32::from_rgb(13, 18, 16),
    surface_elevated: Color32::from_rgb(19, 26, 23),
    surface_hover: Color32::from_rgb(27, 36, 32),
    surface_active: Color32::from_rgb(35, 48, 42),
    border: Color32::from_rgba_premultiplied(14, 19, 16, 20),
    border_medium: Color32::from_rgba_premultiplied(24, 32, 28, 30),
    border_strong: Color32::from_rgba_premultiplied(36, 48, 42, 46),
    border_subtle: Color32::from_rgb(34, 46, 40),
    rail_groove: Color32::from_rgb(28, 38, 33),
    text_1: Color32::from_rgb(230, 236, 232),
    text_2: Color32::from_rgb(147, 163, 154),
    text_3: Color32::from_rgb(101, 117, 108),
    primary: Color32::from_rgb(111, 191, 139),
    primary_dark: Color32::from_rgb(74, 143, 99),
    primary_glow: Color32::from_rgb(152, 219, 176),
    accent_on_primary: Color32::from_rgb(13, 18, 16),
    success: Color32::from_rgb(74, 222, 128),
    warning: Color32::from_rgb(245, 180, 75),
    error: Color32::from_rgb(239, 98, 98),
    playing_coral: Color32::from_rgb(111, 191, 139),
    player_pill_idle: rgba_unmul(15, 22, 19, 240),
    player_pill_playing: rgba_unmul(17, 25, 21, 246),
    player_pill_paused: rgba_unmul(16, 23, 20, 242),
    player_rim: rgba_unmul(111, 191, 139, 50),
    play_btn_playing_top: Color32::from_rgb(152, 219, 176),
    play_btn_playing_bottom: Color32::from_rgb(74, 143, 99),
    play_btn_paused_top: Color32::from_rgb(88, 142, 108),
    play_btn_paused_bottom: Color32::from_rgb(52, 86, 65),
    play_btn_idle_top: Color32::from_rgb(44, 62, 52),
    play_btn_idle_bottom: Color32::from_rgb(30, 42, 35),
    seek_playing: Color32::from_rgb(152, 219, 176),
    seek_paused: Color32::from_rgb(88, 142, 108),
};

static ACTIVE_THEME: AtomicU8 = AtomicU8::new(ThemeId::ObsidianBrass as u8);

#[inline]
pub fn active_theme_id() -> ThemeId {
    ThemeId::from_u8(ACTIVE_THEME.load(Ordering::Relaxed))
}

#[inline]
pub fn palette() -> &'static ThemePalette {
    active_theme_id().palette()
}

// ── 1. Surface Hierarchy (Obsidian Canvas) ──
// Stepped mineral depths from deepest foundation to foreground floating decks.
pub const ECHO_VOID: Color32 = Color32::from_rgb(5, 5, 7);          // #050507 (foundation void / window perimeter)
pub const ECHO_BASE: Color32 = Color32::from_rgb(10, 10, 12);        // #0a0a0c (primary canvas / listening room)
pub const ECHO_SURFACE: Color32 = Color32::from_rgb(16, 16, 20);     // #101014 (neutral container / resting cards)
pub const ECHO_RAISED: Color32 = Color32::from_rgb(21, 21, 26);      // #15151a (elevated element / card hover)
pub const ECHO_OVERLAY: Color32 = Color32::from_rgb(26, 26, 33);     // #1a1a21 (foreground deck / modals / menus)

// Practical UI surface aliases
pub const BG_APP: Color32 = Color32::from_rgb(14, 14, 17);
pub const SURFACE_ELEVATED: Color32 = Color32::from_rgb(20, 20, 24);
pub const SURFACE_HOVER: Color32 = Color32::from_rgb(28, 28, 34);
pub const SURFACE_ACTIVE: Color32 = Color32::from_rgb(36, 36, 44);

// ── 2. Whisper Borders & Specular Edges ──
pub const ECHO_BORDER: Color32 = Color32::from_rgba_premultiplied(15, 15, 15, 15);        // 6% white seam
pub const ECHO_BORDER_MEDIUM: Color32 = Color32::from_rgba_premultiplied(25, 25, 25, 25); // 10% white seam
pub const ECHO_BORDER_STRONG: Color32 = Color32::from_rgba_premultiplied(41, 41, 41, 41); // 16% white highlight
pub const BORDER_SUBTLE: Color32 = Color32::from_rgb(32, 32, 38);
#[allow(dead_code)]
pub const RAIL_GROOVE: Color32 = Color32::from_rgb(30, 30, 36);

// ── 3. Typographic Hierarchy (Chalk on Slate) ──
// Warm, unbleached chalk and graphite tones ensuring high legibility without harsh glare.
pub const ECHO_TEXT_1: Color32 = Color32::from_rgb(234, 232, 227);   // #eae8e3 (primary chalk: titles, headers)
pub const ECHO_TEXT_2: Color32 = Color32::from_rgb(157, 155, 167);   // #9d9ba7 (secondary graphite: artists, bylines)
pub const ECHO_TEXT_3: Color32 = Color32::from_rgb(110, 108, 122);   // #6e6c7a (muted mineral: timestamps, metadata)

pub const TEXT_PRIMARY: Color32 = ECHO_TEXT_1;
pub const TEXT_MUTED: Color32 = ECHO_TEXT_2;
#[allow(dead_code)]
pub const TEXT_FAINT: Color32 = ECHO_TEXT_3;

// ── 4. Metallic Accents (Acoustic Brass & Burnished Copper) ──
pub const ECHO_PRIMARY: Color32 = Color32::from_rgb(226, 169, 115);      // #e2a973 (--echo-primary: Patina Brass)
pub const ECHO_PRIMARY_DARK: Color32 = Color32::from_rgb(181, 142, 98);  // #b58e62 (--echo-primary-dark: Burnished Copper)
pub const ECHO_PRIMARY_GLOW: Color32 = Color32::from_rgb(245, 203, 153);  // #f5cb99 (--liquid-accent-glow: Luminous Brass)

pub const ACCENT_AMBER: Color32 = ECHO_PRIMARY;
pub const ACCENT_AMBER_MUTED: Color32 = ECHO_PRIMARY_DARK;
pub const ACCENT_AMBER_GLOW: Color32 = ECHO_PRIMARY_GLOW;

// Calibrated accent alpha tints matching SvelteKit ProvidersView
pub const ACCENT_AMBER_TINT_05: Color32 = Color32::from_rgba_premultiplied(12,  9,  6, 13); // rgba(226,169,115, 0.05)
pub const ACCENT_AMBER_TINT_08: Color32 = Color32::from_rgba_premultiplied(18, 13,  9, 20); // rgba(226,169,115, 0.08)
pub const ACCENT_AMBER_TINT_10: Color32 = Color32::from_rgba_premultiplied(23, 17, 12, 26); // rgba(226,169,115, 0.10)
pub const ACCENT_AMBER_TINT_15: Color32 = Color32::from_rgba_premultiplied(34, 25, 17, 38); // rgba(226,169,115, 0.15)

// ── 5. Semantic Status & Destructive Tokens ──
pub const STATUS_SUCCESS: Color32 = Color32::from_rgb(34, 197, 94);  // #22c55e (emerald success)
pub const STATUS_WARNING: Color32 = Color32::from_rgb(245, 158, 11); // #f59e0b (amber warning)
pub const STATUS_ERROR: Color32 = Color32::from_rgb(239, 68, 68);    // #ef4444 (crimson error)
pub const DANGER_NORMAL: Color32 = Color32::from_rgb(255, 82, 82);   // #ff5252 (destructive button normal)
pub const DANGER_HOVER: Color32 = Color32::from_rgb(255, 107, 107);  // #ff6b6b (destructive button hover)
pub const PLAYING_CORAL: Color32 = Color32::from_rgb(242, 114, 94);  // Playing indicator coral

// ── Player Bar Theming Tokens ──
#[inline]
pub fn player_pill_bg_idle() -> Color32 {
    Color32::from_rgba_unmultiplied(16, 16, 20, 240)
}
#[inline]
pub fn player_pill_bg_playing() -> Color32 {
    Color32::from_rgba_unmultiplied(18, 17, 21, 246)
}
#[inline]
pub fn player_pill_bg_paused() -> Color32 {
    Color32::from_rgba_unmultiplied(18, 17, 21, 242)
}
#[inline]
pub fn player_amber_rim() -> Color32 {
    Color32::from_rgba_unmultiplied(245, 195, 140, 50)
}
pub const PLAYER_PLAY_BTN_PLAYING_TOP: Color32 = Color32::from_rgb(245, 203, 153);
pub const PLAYER_PLAY_BTN_PLAYING_BOTTOM: Color32 = Color32::from_rgb(181, 142, 98);
pub const PLAYER_PLAY_BTN_PAUSED_TOP: Color32 = Color32::from_rgb(168, 130, 88);
pub const PLAYER_PLAY_BTN_PAUSED_BOTTOM: Color32 = Color32::from_rgb(110, 82, 50);
pub const PLAYER_PLAY_BTN_IDLE_TOP: Color32 = Color32::from_rgb(74, 60, 43);
pub const PLAYER_PLAY_BTN_IDLE_BOTTOM: Color32 = Color32::from_rgb(50, 40, 28);
pub const PLAYER_SEEK_PLAYING: Color32 = Color32::from_rgb(245, 203, 153);
pub const PLAYER_SEEK_PAUSED: Color32 = Color32::from_rgb(168, 130, 88);

pub const FONT_PHOSPHOR_FILL: &str = "phosphor-fill";
pub const FONT_PHOSPHOR_BOLD: &str = "phosphor-bold";

pub fn init_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "inter_tight".to_owned(),
        egui::FontData::from_static(include_bytes!("../../assets/fonts/InterTight-Regular.ttf")).into(),
    );
    fonts
        .families
        .entry(egui::FontFamily::Proportional)
        .or_default()
        .insert(0, "inter_tight".to_owned());

    egui_phosphor::add_to_fonts(&mut fonts, egui_phosphor::Variant::Regular);
    egui_phosphor::add_font_bytes_as_family(
        &mut fonts,
        FONT_PHOSPHOR_FILL,
        egui_phosphor::Variant::Fill.font_bytes(),
    );
    egui_phosphor::add_font_bytes_as_family(
        &mut fonts,
        FONT_PHOSPHOR_BOLD,
        egui_phosphor::Variant::Bold.font_bytes(),
    );

    ctx.set_fonts(fonts);
}

pub fn apply_theme(ctx: &egui::Context, id: ThemeId) {
    ACTIVE_THEME.store(id as u8, Ordering::Relaxed);
    let p = id.palette();

    let mut style = Style::default();

    let mut visuals = if p.is_dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };
    visuals.panel_fill = p.bg_app;
    visuals.window_fill = p.surface_elevated;
    visuals.window_stroke = Stroke::new(1.0_f32, p.border_subtle);
    visuals.window_corner_radius = egui::CornerRadius::same(6);

    visuals.widgets.noninteractive.bg_fill = p.surface_elevated;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.border_subtle);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.text_1);
    visuals.widgets.noninteractive.corner_radius = egui::CornerRadius::same(4);

    visuals.widgets.inactive.bg_fill = p.surface_elevated;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, p.border_subtle);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, p.text_2);
    visuals.widgets.inactive.corner_radius = egui::CornerRadius::same(4);

    visuals.widgets.hovered.bg_fill = p.surface_hover;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, p.primary_dark);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, p.text_1);
    visuals.widgets.hovered.corner_radius = egui::CornerRadius::same(4);

    visuals.widgets.active.bg_fill = p.surface_active;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, p.primary);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, p.text_1);
    visuals.widgets.active.corner_radius = egui::CornerRadius::same(4);

    visuals.widgets.open.bg_fill = p.surface_active;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0_f32, p.primary);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0_f32, p.text_1);
    visuals.widgets.open.corner_radius = egui::CornerRadius::same(4);

    visuals.selection.bg_fill = p.primary_tint(60);
    visuals.selection.stroke = Stroke::new(1.0_f32, p.primary);

    style.visuals = visuals;
    style.spacing.item_spacing = egui::vec2(6.0, 6.0);
    style.spacing.button_padding = egui::vec2(8.0, 4.0);
    style.spacing.window_margin = egui::Margin::same(0);

    let style = std::sync::Arc::new(style);
    ctx.set_style_of(egui::Theme::Dark, style.clone());
    ctx.set_style_of(egui::Theme::Light, style);
    ctx.set_theme(if p.is_dark {
        egui::Theme::Dark
    } else {
        egui::Theme::Light
    });
    ctx.request_repaint();
}

#[cfg(test)]
mod tests {
    use super::*;

    static THEME_TEST_MUTEX: std::sync::Mutex<()> = std::sync::Mutex::new(());

    fn relative_luminance(c: Color32) -> f32 {
        fn channel(v: u8) -> f32 {
            let s = v as f32 / 255.0;
            if s <= 0.03928 {
                s / 12.92
            } else {
                ((s + 0.055) / 1.055).powf(2.4)
            }
        }
        0.2126 * channel(c.r()) + 0.7152 * channel(c.g()) + 0.0722 * channel(c.b())
    }

    #[test]
    fn test_font_registration_and_fallback_order() {
        let _guard = THEME_TEST_MUTEX.lock().unwrap();
        let ctx = egui::Context::default();
        init_fonts(&ctx);
        apply_theme(&ctx, ThemeId::ObsidianBrass);
        let mut output = ctx.run_ui(Default::default(), |_| {});
        output.textures_delta.clear();

        let fonts = ctx.fonts(|f| f.definitions().clone());

        // Verify proportional fallback list:
        // Index 0 MUST be "inter_tight"
        // Index 1 MUST be "phosphor"
        let proportional = fonts
            .families
            .get(&egui::FontFamily::Proportional)
            .expect("Proportional font family must exist");
        assert!(
            proportional.len() >= 2,
            "Proportional family must have at least 2 entries, found {}",
            proportional.len()
        );
        assert_eq!(
            proportional[0], "inter_tight",
            "Index 0 must be inter_tight for primary Latin typography"
        );
        assert_eq!(
            proportional[1], "phosphor",
            "Index 1 must be phosphor for vector icon glyph fallback"
        );

        // Verify custom font families exist
        assert!(
            fonts
                .families
                .contains_key(&egui::FontFamily::Name(FONT_PHOSPHOR_FILL.into())),
            "phosphor-fill custom family must be registered"
        );
        assert!(
            fonts
                .families
                .contains_key(&egui::FontFamily::Name(FONT_PHOSPHOR_BOLD.into())),
            "phosphor-bold custom family must be registered"
        );

        // Verify font data contains the registered fonts
        assert!(fonts.font_data.contains_key("inter_tight"));
        assert!(fonts.font_data.contains_key("phosphor"));
        assert!(fonts.font_data.contains_key(FONT_PHOSPHOR_FILL));
        assert!(fonts.font_data.contains_key(FONT_PHOSPHOR_BOLD));
    }

    #[test]
    fn test_theme_id_round_trip_and_fallback() {
        for id in ThemeId::ALL {
            assert_eq!(ThemeId::from_key(id.key()), id);
        }
        assert_eq!(ThemeId::from_key("unknown_theme"), ThemeId::ObsidianBrass);
        assert_eq!(ThemeId::from_key(""), ThemeId::ObsidianBrass);
    }

    #[test]
    fn test_apply_theme_switches_active_and_dark_mode() {
        let _guard = THEME_TEST_MUTEX.lock().unwrap();
        let ctx = egui::Context::default();
        for id in ThemeId::ALL {
            apply_theme(&ctx, id);
            assert_eq!(active_theme_id(), id);
            let dark_mode = ctx.style_of(ctx.theme()).visuals.dark_mode;
            assert_eq!(dark_mode, id.is_dark(), "Mismatch for {:?}", id);
        }
        apply_theme(&ctx, ThemeId::ObsidianBrass);
    }

    #[test]
    fn test_theme_palettes_have_legible_contrast() {
        for id in ThemeId::ALL {
            let p = id.palette();
            let l1 = relative_luminance(p.text_1);
            let l2 = relative_luminance(p.bg_app);
            let ratio = (l1.max(l2) + 0.05) / (l1.min(l2) + 0.05);
            assert!(
                ratio >= 7.0,
                "Theme {:?} text_1/bg_app contrast ratio {:.2} is below WCAG AAA (7.0)",
                id,
                ratio
            );
        }
    }
}

