use egui::Context;

#[derive(Clone, Copy)]
pub struct DownloadsIcons {
    pub folder_open: &'static str,
    pub trash: &'static str,
    pub play_fill: &'static str,
    pub pause_fill: &'static str,
    pub x_bold: &'static str,
    pub arrows_clockwise: &'static str,
    pub check_circle_fill: &'static str,
    pub music_notes: &'static str,
    pub tray: &'static str,
    pub ghost: &'static str,
}

impl Default for DownloadsIcons {
    fn default() -> Self {
        Self {
            folder_open: egui_phosphor::regular::FOLDER_OPEN,
            trash: egui_phosphor::regular::TRASH,
            play_fill: egui_phosphor::regular::PLAY,
            pause_fill: egui_phosphor::regular::PAUSE,
            x_bold: egui_phosphor::regular::X,
            arrows_clockwise: egui_phosphor::regular::ARROW_CLOCKWISE,
            check_circle_fill: egui_phosphor::regular::CHECK_CIRCLE,
            music_notes: egui_phosphor::regular::MUSIC_NOTES,
            tray: egui_phosphor::regular::TRAY,
            ghost: egui_phosphor::regular::GHOST,
        }
    }
}

impl DownloadsIcons {
    pub fn new(_ctx: &Context) -> Self {
        Self::default()
    }
}
