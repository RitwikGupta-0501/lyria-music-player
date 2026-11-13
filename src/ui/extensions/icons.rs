use egui::{ColorImage, Context, TextureHandle, TextureOptions};

pub struct ExtensionsIcons {
    pub puzzle_regular: TextureHandle,
    pub puzzle_fill: TextureHandle,
    pub check_circle: TextureHandle,
    pub x_circle: TextureHandle,
    pub upload_simple: TextureHandle,
    pub folder_open: TextureHandle,
    pub file_archive: TextureHandle,
    pub folder_plus: TextureHandle,
    pub magnifying_glass: TextureHandle,
    pub play_circle: TextureHandle,
    pub arrows_clockwise: TextureHandle,
    pub caret_down: TextureHandle,
    pub map_pin: TextureHandle,
    pub shield_check: TextureHandle,
    pub sliders_horizontal: TextureHandle,
    pub trash: TextureHandle,
    pub apple_logo: TextureHandle,
    pub soundcloud_logo: TextureHandle,
    pub spotify_logo: TextureHandle,
}

impl ExtensionsIcons {
    pub fn new(ctx: &Context) -> Self {
        Self {
            puzzle_regular: load_tex(ctx, "ext_puzzle_reg", include_bytes!("../../../assets/icons/sidebar/puzzlepiece_regular.png")),
            puzzle_fill: load_tex(ctx, "ext_puzzle_fill", include_bytes!("../../../assets/icons/sidebar/puzzlepiece_fill.png")),
            check_circle: load_tex(ctx, "ext_check_circle", include_bytes!("../../../assets/icons/player/check_circle_fill.png")),
            x_circle: load_tex(ctx, "ext_x_circle", include_bytes!("../../../assets/icons/extensions/x_circle.png")),
            upload_simple: load_tex(ctx, "ext_upload_simple", include_bytes!("../../../assets/icons/extensions/upload_simple.png")),
            folder_open: load_tex(ctx, "ext_folder_open", include_bytes!("../../../assets/icons/extensions/folder_open.png")),
            file_archive: load_tex(ctx, "ext_file_archive", include_bytes!("../../../assets/icons/extensions/file_archive.png")),
            folder_plus: load_tex(ctx, "ext_folder_plus", include_bytes!("../../../assets/icons/extensions/folder_plus.png")),
            magnifying_glass: load_tex(ctx, "ext_search", include_bytes!("../../../assets/icons/explore/magnifying_glass_bold.png")),
            play_circle: load_tex(ctx, "ext_play_circle", include_bytes!("../../../assets/icons/player/play_fill.png")),
            arrows_clockwise: load_tex(ctx, "ext_sync", include_bytes!("../../../assets/icons/explore/arrow_clockwise_bold.png")),
            caret_down: load_tex(ctx, "ext_caret_down", include_bytes!("../../../assets/icons/explore/caret_down_bold.png")),
            map_pin: load_tex(ctx, "ext_map_pin", include_bytes!("../../../assets/icons/explore/map_pin_bold.png")),
            shield_check: load_tex(ctx, "ext_shield_check", include_bytes!("../../../assets/icons/extensions/shield_check.png")),
            sliders_horizontal: load_tex(ctx, "ext_sliders_horiz", include_bytes!("../../../assets/icons/extensions/sliders_horizontal.png")),
            trash: load_tex(ctx, "ext_trash", include_bytes!("../../../assets/icons/extensions/trash.png")),
            apple_logo: load_tex(ctx, "ext_apple_logo", include_bytes!("../../../assets/icons/extensions/apple_logo.png")),
            soundcloud_logo: load_tex(ctx, "ext_soundcloud_logo", include_bytes!("../../../assets/icons/extensions/soundcloud_logo.png")),
            spotify_logo: load_tex(ctx, "ext_spotify_logo", include_bytes!("../../../assets/icons/extensions/spotify_logo.png")),
        }
    }

    pub fn get_provider_icon(&self, icon_name: Option<&str>) -> &TextureHandle {
        match icon_name {
            Some("AppleLogo") => &self.apple_logo,
            Some("SoundcloudLogo") => &self.soundcloud_logo,
            Some("SpotifyLogo") => &self.spotify_logo,
            _ => &self.puzzle_regular,
        }
    }
}

fn load_tex(ctx: &Context, name: &str, bytes: &[u8]) -> TextureHandle {
    let img = image::load_from_memory(bytes).expect("Valid embedded PNG icon").to_rgba8();
    let (w, h) = img.dimensions();
    let pixels = img.into_raw();
    let color_img = ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &pixels);
    ctx.load_texture(name, color_img, TextureOptions::LINEAR)
}
