use egui::Context;

pub struct HomeIcons {
    pub lightning_fill: &'static str,
    pub broadcast: &'static str,
    pub waves: &'static str,
    pub clock_counter_clockwise: &'static str,
    pub user: &'static str,
    pub compass: &'static str,
    pub flame: &'static str,
    pub folder_open: &'static str,
    pub arrow_clockwise: &'static str,
    pub caret_left: &'static str,
    pub caret_right: &'static str,
    pub play_fill: &'static str,
    #[allow(dead_code)]
    pub pause_fill: &'static str,
    pub heart_fill: &'static str,
    pub heart_regular: &'static str,
    pub disc: &'static str,
}

impl HomeIcons {
    pub fn new(_ctx: &Context) -> Self {
        Self {
            lightning_fill: egui_phosphor::regular::LIGHTNING,
            broadcast: egui_phosphor::regular::BROADCAST,
            waves: egui_phosphor::regular::WAVES,
            clock_counter_clockwise: egui_phosphor::regular::CLOCK_COUNTER_CLOCKWISE,
            user: egui_phosphor::regular::USER,
            compass: egui_phosphor::regular::COMPASS,
            flame: egui_phosphor::regular::FLAME,
            folder_open: egui_phosphor::regular::FOLDER_OPEN,
            arrow_clockwise: egui_phosphor::regular::ARROW_CLOCKWISE,
            caret_left: egui_phosphor::regular::CARET_LEFT,
            caret_right: egui_phosphor::regular::CARET_RIGHT,
            play_fill: egui_phosphor::regular::PLAY,
            pause_fill: egui_phosphor::regular::PAUSE,
            heart_fill: egui_phosphor::regular::HEART,
            heart_regular: egui_phosphor::regular::HEART,
            disc: egui_phosphor::regular::DISC,
        }
    }
}
