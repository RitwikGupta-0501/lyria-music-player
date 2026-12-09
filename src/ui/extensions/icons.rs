use egui::Context;

pub struct ExtensionsIcons {
    pub puzzle_regular: &'static str,
    pub puzzle_fill: &'static str,
    pub check_circle: &'static str,
    pub x_circle: &'static str,
    pub upload_simple: &'static str,
    pub folder_open: &'static str,
    pub file_archive: &'static str,
    pub folder_plus: &'static str,
    pub magnifying_glass: &'static str,
    pub play_circle: &'static str,
    pub arrows_clockwise: &'static str,
    pub caret_down: &'static str,
    pub map_pin: &'static str,
    pub shield_check: &'static str,
    pub sliders_horizontal: &'static str,
    pub trash: &'static str,
    pub apple_logo: &'static str,
    pub soundcloud_logo: &'static str,
    pub spotify_logo: &'static str,
}

impl ExtensionsIcons {
    pub fn new(_ctx: &Context) -> Self {
        Self {
            puzzle_regular: egui_phosphor::regular::PUZZLE_PIECE,
            puzzle_fill: egui_phosphor::regular::PUZZLE_PIECE,
            check_circle: egui_phosphor::regular::CHECK_CIRCLE,
            x_circle: egui_phosphor::regular::X_CIRCLE,
            upload_simple: egui_phosphor::regular::UPLOAD_SIMPLE,
            folder_open: egui_phosphor::regular::FOLDER_OPEN,
            file_archive: egui_phosphor::regular::FILE_ARCHIVE,
            folder_plus: egui_phosphor::regular::FOLDER_PLUS,
            magnifying_glass: egui_phosphor::regular::MAGNIFYING_GLASS,
            play_circle: egui_phosphor::regular::PLAY_CIRCLE,
            arrows_clockwise: egui_phosphor::regular::ARROW_CLOCKWISE,
            caret_down: egui_phosphor::regular::CARET_DOWN,
            map_pin: egui_phosphor::regular::MAP_PIN,
            shield_check: egui_phosphor::regular::SHIELD_CHECK,
            sliders_horizontal: egui_phosphor::regular::SLIDERS_HORIZONTAL,
            trash: egui_phosphor::regular::TRASH,
            apple_logo: egui_phosphor::regular::APPLE_LOGO,
            soundcloud_logo: egui_phosphor::regular::SOUNDCLOUD_LOGO,
            spotify_logo: egui_phosphor::regular::SPOTIFY_LOGO,
        }
    }

    pub fn get_provider_icon(&self, icon_name: Option<&str>) -> &'static str {
        match icon_name {
            Some("AppleLogo") => self.apple_logo,
            Some("SoundcloudLogo") => self.soundcloud_logo,
            Some("SpotifyLogo") => self.spotify_logo,
            _ => self.puzzle_regular,
        }
    }
}
