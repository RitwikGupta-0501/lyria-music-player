use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::Instant;

use egui::{
    vec2, Align, Align2, Color32, Context, CornerRadius, FontId, Layout, RichText, Sense, Stroke,
    TextureHandle, Ui,
};
use lyria_core::{AppState, ProviderInfo};
use tokio::sync::oneshot;

use crate::ui::components::toggle_switch;
use crate::ui::launch_animation::{paint_mini_preview, LaunchAnimationPreset};
use crate::ui::sidebar::ActiveTab;
use crate::ui::theme::{self, ThemeId};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OnboardingStep {
    #[default]
    Welcome = 0,
    Extensions = 1,
    Folders = 2,
    Theme = 3,
    LaunchAnimation = 4,
}

impl OnboardingStep {
    pub const COUNT: usize = 5;

    pub fn next(self) -> Self {
        match self {
            Self::Welcome => Self::Extensions,
            Self::Extensions => Self::Folders,
            Self::Folders => Self::Theme,
            Self::Theme => Self::LaunchAnimation,
            Self::LaunchAnimation => Self::LaunchAnimation,
        }
    }

    pub fn prev(self) -> Self {
        match self {
            Self::Welcome => Self::Welcome,
            Self::Extensions => Self::Welcome,
            Self::Folders => Self::Extensions,
            Self::Theme => Self::Folders,
            Self::LaunchAnimation => Self::Theme,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StartMode {
    Local,
    Streaming,
    #[default]
    Both,
}

impl StartMode {
    pub fn default_start_tab_key(self) -> &'static str {
        match self {
            Self::Local => "library",
            Self::Streaming | Self::Both => "home",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Local => "Local Music",
            Self::Streaming => "Streaming",
            Self::Both => "Both",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FolderTarget {
    Music,
    Cache,
}

#[derive(Debug, Clone)]
pub struct OnboardingCompletion {
    pub settings_to_save: Vec<(String, String)>,
    pub start_tab: ActiveTab,
    pub music_folder: Option<String>,
    pub cache_dir: Option<String>,
    pub toggled_providers: Vec<(String, bool)>,
    pub skipped: bool,
    pub is_rerun: bool,
}

pub struct OnboardingState {
    pub step: OnboardingStep,
    pub start_mode: StartMode,
    pub is_rerun: bool,
    pub started_at: Instant,

    // Step 1: Extensions
    pub providers: Vec<ProviderInfo>,
    pub selected_provider_ids: HashSet<String>,
    pub providers_loaded: bool,
    pending_providers_rx: Option<oneshot::Receiver<Result<Vec<ProviderInfo>, String>>>,
    pending_import_rx: Option<oneshot::Receiver<Result<ProviderInfo, String>>>,
    pub import_message: Option<(String, bool)>,

    // Step 2: Folders
    pub music_folder: Option<String>,
    pub cache_dir: Option<String>,
    pub cache_dir_error: Option<String>,
    pending_folder_rx: Option<oneshot::Receiver<(FolderTarget, Option<PathBuf>)>>,

    // Step 3: Appearance
    pub selected_theme: ThemeId,
    pub selected_animation: LaunchAnimationPreset,
}

impl OnboardingState {
    pub fn new(
        state: &AppState,
        settings_cache: &HashMap<String, String>,
        is_rerun: bool,
    ) -> Self {
        let selected_theme = ThemeId::from_key(
            settings_cache
                .get(lyria_core::SETTING_APP_THEME)
                .map(String::as_str)
                .unwrap_or(&state.startup_config.app_theme),
        );
        let selected_animation = LaunchAnimationPreset::from_key(
            settings_cache
                .get(lyria_core::SETTING_LAUNCH_ANIMATION)
                .map(String::as_str)
                .unwrap_or(&state.startup_config.launch_animation),
        );
        let start_mode = match settings_cache
            .get(lyria_core::SETTING_DEFAULT_START_TAB)
            .map(String::as_str)
            .unwrap_or(&state.startup_config.default_start_tab)
        {
            "library" => StartMode::Local,
            _ => StartMode::Both,
        };
        let music_folder = settings_cache
            .get(lyria_core::SETTING_MUSIC_FOLDER)
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        let cache_dir = settings_cache
            .get(lyria_core::SETTING_CACHE_DIR)
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .map(str::to_string);

        let (tx, rx) = oneshot::channel();
        let state_clone = state.clone();
        state.tokio_handle.spawn(async move {
            let res = lyria_core::get_providers(&state_clone).await;
            let _ = tx.send(res);
        });

        Self {
            step: OnboardingStep::Welcome,
            start_mode,
            is_rerun,
            started_at: Instant::now(),
            providers: Vec::new(),
            selected_provider_ids: HashSet::new(),
            providers_loaded: false,
            pending_providers_rx: Some(rx),
            pending_import_rx: None,
            import_message: None,
            music_folder,
            cache_dir,
            cache_dir_error: None,
            pending_folder_rx: None,
            selected_theme,
            selected_animation,
        }
    }

    pub fn validate_cache_dir_input(&mut self) -> bool {
        if let Some(ref raw) = self.cache_dir {
            let trimmed = raw.trim();
            if !trimmed.is_empty() {
                if let Err(err) = lyria_core::validate_writable_dir(std::path::Path::new(trimmed)) {
                    self.cache_dir_error = Some(err);
                    return false;
                }
            }
        }
        self.cache_dir_error = None;
        true
    }

    pub fn build_completion(&self, skipped: bool) -> OnboardingCompletion {
        if skipped {
            let settings_to_save = if self.is_rerun {
                Vec::new()
            } else {
                vec![(
                    lyria_core::SETTING_ONBOARDING_COMPLETED.to_string(),
                    "true".to_string(),
                )]
            };
            return OnboardingCompletion {
                settings_to_save,
                start_tab: ActiveTab::Library,
                music_folder: None,
                cache_dir: None,
                toggled_providers: Vec::new(),
                skipped: true,
                is_rerun: self.is_rerun,
            };
        }

        let start_tab_key = self.start_mode.default_start_tab_key();
        let start_tab = if start_tab_key == "library" {
            ActiveTab::Library
        } else {
            ActiveTab::Home
        };

        let mut settings_to_save = vec![
            (
                lyria_core::SETTING_ONBOARDING_COMPLETED.to_string(),
                "true".to_string(),
            ),
            (
                lyria_core::SETTING_APP_THEME.to_string(),
                self.selected_theme.key().to_string(),
            ),
            (
                lyria_core::SETTING_LAUNCH_ANIMATION.to_string(),
                self.selected_animation.key().to_string(),
            ),
            (
                lyria_core::SETTING_DEFAULT_START_TAB.to_string(),
                start_tab_key.to_string(),
            ),
        ];

        if let Some(ref folder) = self.music_folder {
            settings_to_save.push((
                lyria_core::SETTING_MUSIC_FOLDER.to_string(),
                folder.clone(),
            ));
        }
        let cache_dir_value = self.cache_dir.clone().unwrap_or_default();
        settings_to_save.push((
            lyria_core::SETTING_CACHE_DIR.to_string(),
            cache_dir_value,
        ));

        let toggled_providers = self
            .providers
            .iter()
            .map(|p| (p.id.clone(), self.selected_provider_ids.contains(&p.id)))
            .collect();

        OnboardingCompletion {
            settings_to_save,
            start_tab,
            music_folder: self.music_folder.clone().filter(|s| !s.trim().is_empty()),
            cache_dir: self.cache_dir.clone().filter(|s| !s.trim().is_empty()),
            toggled_providers,
            skipped: false,
            is_rerun: self.is_rerun,
        }
    }

    pub fn poll(&mut self, ctx: &Context) {
        if let Some(mut rx) = self.pending_providers_rx.take() {
            match rx.try_recv() {
                Ok(Ok(list)) => {
                    self.selected_provider_ids.clear();
                    for p in &list {
                        let should_select = if self.is_rerun {
                            p.status == "enabled"
                        } else {
                            self.start_mode != StartMode::Local && p.status == "enabled"
                        };
                        if should_select {
                            self.selected_provider_ids.insert(p.id.clone());
                        }
                    }
                    self.providers = list;
                    self.providers_loaded = true;
                    ctx.request_repaint();
                }
                Ok(Err(_)) => {
                    self.providers_loaded = true;
                    ctx.request_repaint();
                }
                Err(oneshot::error::TryRecvError::Empty) => {
                    self.pending_providers_rx = Some(rx);
                }
                Err(oneshot::error::TryRecvError::Closed) => {
                    self.providers_loaded = true;
                }
            }
        }

        if let Some(mut rx) = self.pending_import_rx.take() {
            match rx.try_recv() {
                Ok(Ok(provider)) => {
                    self.import_message = Some((format!("Imported {}", provider.name), false));
                    self.selected_provider_ids.insert(provider.id.clone());
                    if let Some(existing) = self.providers.iter_mut().find(|p| p.id == provider.id) {
                        *existing = provider;
                    } else {
                        self.providers.push(provider);
                    }
                    ctx.request_repaint();
                }
                Ok(Err(e)) => {
                    if !e.is_empty() {
                        self.import_message = Some((e, true));
                    }
                    ctx.request_repaint();
                }
                Err(oneshot::error::TryRecvError::Empty) => {
                    self.pending_import_rx = Some(rx);
                }
                Err(oneshot::error::TryRecvError::Closed) => {}
            }
        }

        if let Some(mut rx) = self.pending_folder_rx.take() {
            match rx.try_recv() {
                Ok((target, Some(path))) => {
                    let path_str = path.to_string_lossy().to_string();
                    match target {
                        FolderTarget::Music => {
                            self.music_folder = Some(path_str);
                        }
                        FolderTarget::Cache => {
                            match lyria_core::validate_writable_dir(&path) {
                                Ok(()) => {
                                    self.cache_dir = Some(path_str);
                                    self.cache_dir_error = None;
                                }
                                Err(e) => {
                                    self.cache_dir_error = Some(e);
                                }
                            }
                        }
                    }
                    ctx.request_repaint();
                }
                Ok((_, None)) => {}
                Err(oneshot::error::TryRecvError::Empty) => {
                    self.pending_folder_rx = Some(rx);
                }
                Err(oneshot::error::TryRecvError::Closed) => {}
            }
        }
    }

    fn pick_folder(&mut self, state: &AppState, target: FolderTarget, title: &'static str) {
        let (tx, rx) = oneshot::channel();
        self.pending_folder_rx = Some(rx);
        state.tokio_handle.spawn(async move {
            let picked = tokio::task::spawn_blocking(move || {
                rfd::FileDialog::new().set_title(title).pick_folder()
            })
            .await
            .ok()
            .flatten();
            let _ = tx.send((target, picked));
        });
    }

    fn pick_and_import_extension(&mut self, state: &AppState) {
        let (tx, rx) = oneshot::channel();
        self.pending_import_rx = Some(rx);
        let state_clone = state.clone();
        state.tokio_handle.spawn(async move {
            let picked = tokio::task::spawn_blocking(|| {
                rfd::FileDialog::new()
                    .set_title("Import Extension (.wasm or .zip)")
                    .add_filter("Lyria Extension", &["wasm", "zip"])
                    .pick_file()
            })
            .await
            .ok()
            .flatten();

            if let Some(file) = picked {
                let path = file.to_string_lossy().to_string();
                let res = lyria_core::import_extension(&state_clone, path).await;
                let _ = tx.send(res);
            } else {
                let _ = tx.send(Err(String::new()));
            }
        });
    }

    pub fn render(
        &mut self,
        ui: &mut Ui,
        state: &AppState,
        icon: Option<&TextureHandle>,
    ) -> Option<OnboardingCompletion> {
        let ctx = ui.ctx().clone();
        self.poll(&ctx);

        let p = theme::palette();
        let mut completion: Option<OnboardingCompletion> = None;

        // Full-area canvas background
        let avail = ui.available_size();
        ui.allocate_ui_with_layout(avail, Layout::top_down(Align::Center), |ui| {
            let card_w = (avail.x - 48.0).clamp(480.0, 680.0);
            ui.add_space(((avail.y - 520.0) * 0.42).max(20.0));

            egui::Frame::NONE
                .fill(p.surface_elevated)
                .stroke(Stroke::new(1.0, p.border_subtle))
                .corner_radius(CornerRadius::same(14))
                .inner_margin(egui::Margin::symmetric(32, 28))
                .show(ui, |ui| {
                    ui.set_width(card_w - 64.0);

                    // Step Body
                    egui::ScrollArea::vertical()
                        .max_height((avail.y - 170.0).max(280.0))
                        .auto_shrink([false, true])
                        .show(ui, |ui| match self.step {
                            OnboardingStep::Welcome => {
                                self.render_step_welcome(ui, icon);
                            }
                            OnboardingStep::Extensions => {
                                self.render_step_extensions(ui, state);
                            }
                            OnboardingStep::Folders => {
                                self.render_step_folders(ui, state);
                            }
                            OnboardingStep::Theme => {
                                self.render_step_theme(ui);
                            }
                            OnboardingStep::LaunchAnimation => {
                                self.render_step_launch_animation(ui);
                            }
                        });

                    ui.add_space(20.0);
                    let sep_rect = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover()).0;
                    ui.painter().rect_filled(sep_rect, CornerRadius::ZERO, p.border_subtle);
                    ui.add_space(16.0);

                    // Footer navigation
                    ui.horizontal(|ui| {
                        if self.step != OnboardingStep::Welcome {
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new(format!(
                                            "{}  Back",
                                            egui_phosphor::regular::ARROW_LEFT
                                        ))
                                        .size(13.0)
                                        .color(p.text_1),
                                    )
                                    .fill(p.surface_hover)
                                    .stroke(Stroke::new(1.0, p.border_subtle))
                                    .corner_radius(CornerRadius::same(8))
                                    .min_size(vec2(88.0, 34.0)),
                                )
                                .clicked()
                            {
                                self.step = self.step.prev();
                            }
                            ui.add_space(8.0);
                        }

                        let skip_label = if self.is_rerun { "Cancel" } else { "Skip setup" };
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(skip_label).size(12.5).color(p.text_2),
                                )
                                .frame(false),
                            )
                            .clicked()
                        {
                            completion = Some(self.build_completion(true));
                        }

                        // Step dots + primary CTA
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let is_last = self.step == OnboardingStep::LaunchAnimation;
                            let cta_label = if is_last {
                                "Start Listening".to_string()
                            } else {
                                format!("Continue  {}", egui_phosphor::regular::ARROW_RIGHT)
                            };
                            let cta_clicked = ui
                                .add(
                                    egui::Button::new(
                                        RichText::new(cta_label)
                                            .size(13.0)
                                            .strong()
                                            .color(p.accent_on_primary),
                                    )
                                    .fill(p.primary)
                                    .corner_radius(CornerRadius::same(8))
                                    .min_size(vec2(128.0, 34.0)),
                                )
                                .clicked();

                            if cta_clicked {
                                if is_last {
                                    if self.validate_cache_dir_input() {
                                        completion = Some(self.build_completion(false));
                                    }
                                } else {
                                    self.step = self.step.next();
                                }
                            }

                            ui.add_space(18.0);
                            for idx in (0..OnboardingStep::COUNT).rev() {
                                let active = idx == self.step as usize;
                                let (dot_rect, _) = ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover());
                                ui.painter().circle_filled(
                                    dot_rect.center(),
                                    if active { 4.2 } else { 3.0 },
                                    if active { p.primary } else { p.border_strong },
                                );
                            }
                        });
                    });
                });
        });

        // Keep animation mini-previews smooth on Launch Animation step
        if self.step == OnboardingStep::LaunchAnimation {
            ctx.request_repaint();
        }

        completion
    }

    fn render_step_welcome(&mut self, ui: &mut Ui, icon: Option<&TextureHandle>) {
        let p = theme::palette();

        ui.horizontal(|ui| {
            let (icon_rect, _) = ui.allocate_exact_size(vec2(48.0, 48.0), Sense::hover());
            if let Some(tex) = icon {
                ui.painter().image(
                    tex.id(),
                    icon_rect,
                    egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                    Color32::WHITE,
                );
            } else {
                ui.painter().circle_filled(icon_rect.center(), 22.0, p.primary);
                ui.painter().text(
                    icon_rect.center(),
                    Align2::CENTER_CENTER,
                    "L",
                    FontId::proportional(22.0),
                    p.accent_on_primary,
                );
            }
            ui.add_space(12.0);
            ui.vertical(|ui| {
                ui.label(
                    RichText::new("Welcome to Lyria")
                        .size(24.0)
                        .strong()
                        .color(p.text_1),
                );
                ui.label(
                    RichText::new("A clean, modern, lightweight desktop music player.")
                        .size(13.0)
                        .color(p.text_2),
                );
            });
        });

        ui.add_space(28.0);
        ui.label(
            RichText::new("How do you plan to listen?")
                .size(13.5)
                .strong()
                .color(p.text_1),
        );
        ui.label(
            RichText::new("This sets your default starting tab and initial recommendations.")
                .size(12.0)
                .color(p.text_2),
        );
        ui.add_space(12.0);

        ui.horizontal(|ui| {
            for mode in [StartMode::Local, StartMode::Streaming, StartMode::Both] {
                let selected = self.start_mode == mode;
                let resp = ui.add(
                    egui::Button::new(
                        RichText::new(mode.label())
                            .size(13.0)
                            .strong()
                            .color(if selected { p.accent_on_primary } else { p.text_1 }),
                    )
                    .fill(if selected { p.primary } else { p.surface_hover })
                    .stroke(Stroke::new(
                        1.0,
                        if selected { p.primary } else { p.border_subtle },
                    ))
                    .corner_radius(CornerRadius::same(16))
                    .min_size(vec2(110.0, 34.0)),
                );
                if resp.clicked() {
                    self.start_mode = mode;
                }
            }
        });
    }

    fn render_step_extensions(&mut self, ui: &mut Ui, state: &AppState) {
        let p = theme::palette();

        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    RichText::new("Extensions")
                        .size(20.0)
                        .strong()
                        .color(p.text_1),
                );
                ui.label(
                    RichText::new("Choose which sandboxed extensions to enable.")
                        .size(12.5)
                        .color(p.text_2),
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new("Import .wasm / .zip...").size(12.0).color(p.text_1),
                        )
                        .fill(p.surface_hover)
                        .stroke(Stroke::new(1.0, p.border_subtle))
                        .corner_radius(CornerRadius::same(6)),
                    )
                    .clicked()
                {
                    self.pick_and_import_extension(state);
                }
            });
        });
        ui.add_space(12.0);

        if let Some((ref msg, is_err)) = self.import_message {
            ui.label(
                RichText::new(msg)
                    .size(11.5)
                    .color(if is_err { p.error } else { p.success }),
            );
            ui.add_space(6.0);
        }

        if !self.providers_loaded {
            ui.label(RichText::new("Loading available extensions...").size(12.0).color(p.text_3));
        } else if self.providers.is_empty() {
            egui::Frame::NONE
                .fill(p.surface)
                .stroke(Stroke::new(1.0, p.border_subtle))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(14)
                .show(ui, |ui| {
                    ui.label(
                        RichText::new("No bundled extensions found. You can import extensions anytime from the Extensions tab.")
                            .size(12.0)
                            .color(p.text_2),
                    );
                });
        } else {
            let mut toggled_ids: Vec<(String, bool)> = Vec::new();
            for provider in &self.providers {
                let mut enabled = self.selected_provider_ids.contains(&provider.id);
                egui::Frame::NONE
                    .fill(p.surface)
                    .stroke(Stroke::new(1.0, p.border_subtle))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(12)
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label(
                                    RichText::new(&provider.name)
                                        .size(13.5)
                                        .strong()
                                        .color(p.text_1),
                                );
                                let desc = provider
                                    .description
                                    .as_deref()
                                    .unwrap_or("Sandboxed Lyria extension");
                                ui.label(RichText::new(desc).size(11.5).color(p.text_2));
                            });
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if toggle_switch(ui, &mut enabled).changed() {
                                    toggled_ids.push((provider.id.clone(), enabled));
                                }
                            });
                        });
                    });
                ui.add_space(6.0);
            }
            for (id, enabled) in toggled_ids {
                if enabled {
                    self.selected_provider_ids.insert(id);
                } else {
                    self.selected_provider_ids.remove(&id);
                }
            }
        }
    }

    fn render_step_folders(&mut self, ui: &mut Ui, state: &AppState) {
        let p = theme::palette();

        ui.label(
            RichText::new("Choose Your Folders")
                .size(20.0)
                .strong()
                .color(p.text_1),
        );
        ui.label(
            RichText::new("Both fields are optional—you can change them anytime later.")
                .size(12.5)
                .color(p.text_2),
        );
        ui.add_space(18.0);

        // Music folder
        let music_display = self
            .music_folder
            .as_deref()
            .unwrap_or("Not selected (skip for now)");
        let mut music_browse = false;
        let mut music_reset = false;
        render_folder_card(
            ui,
            "Music Folder",
            "Lyria will scan this folder in the background after setup.",
            music_display,
            self.music_folder.is_some(),
            None,
            &mut music_browse,
            &mut music_reset,
        );
        if music_browse {
            self.pick_folder(state, FolderTarget::Music, "Select Music Folder");
        }
        if music_reset {
            self.music_folder = None;
        }

        ui.add_space(12.0);

        // Cache directory
        let default_cache = lyria_core::default_cache_dir()
            .map(|d| d.to_string_lossy().to_string())
            .unwrap_or_else(|_| "System default".to_string());
        let cache_display = self
            .cache_dir
            .as_deref()
            .unwrap_or(&default_cache);
        let mut cache_browse = false;
        let mut cache_reset = false;
        render_folder_card(
            ui,
            "Cache Directory",
            "Where extracted cover artwork and temporary caches are stored.",
            cache_display,
            self.cache_dir.is_some(),
            self.cache_dir_error.as_deref(),
            &mut cache_browse,
            &mut cache_reset,
        );
        if cache_browse {
            self.pick_folder(state, FolderTarget::Cache, "Select Cache Directory");
        }
        if cache_reset {
            self.cache_dir = None;
            self.cache_dir_error = None;
        }
    }

    fn render_step_theme(&mut self, ui: &mut Ui) {
        let p = theme::palette();

        ui.label(
            RichText::new("Choose a Theme")
                .size(20.0)
                .strong()
                .color(p.text_1),
        );
        ui.label(
            RichText::new("Themes apply immediately so you can preview them live.")
                .size(12.5)
                .color(p.text_2),
        );
        ui.add_space(18.0);

        let card_w = ((ui.available_width() - 12.0) * 0.5).max(180.0);
        egui::Grid::new("onboarding_theme_grid")
            .num_columns(2)
            .spacing(vec2(12.0, 12.0))
            .show(ui, |ui| {
                for (idx, theme_id) in ThemeId::ALL.iter().copied().enumerate() {
                    let tp = theme_id.palette();
                    let selected = self.selected_theme == theme_id;
                    let resp = egui::Frame::NONE
                        .fill(tp.surface_elevated)
                        .stroke(Stroke::new(
                            if selected { 1.6 } else { 1.0 },
                            if selected { tp.primary } else { tp.border_subtle },
                        ))
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(14)
                        .show(ui, |ui| {
                            ui.set_width(card_w - 28.0);
                            ui.vertical(|ui| {
                                ui.horizontal(|ui| {
                                    let label = if theme_id == ThemeId::PaperLight {
                                        format!("{} (Beta)", theme_id.display_name())
                                    } else {
                                        theme_id.display_name().to_string()
                                    };
                                    ui.label(
                                        RichText::new(label)
                                            .size(13.5)
                                            .strong()
                                            .color(tp.text_1),
                                    );
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        for c in [tp.primary, tp.surface_active, tp.bg_app] {
                                            let (r, _) = ui.allocate_exact_size(vec2(12.0, 12.0), Sense::hover());
                                            ui.painter().circle_filled(r.center(), 5.5, c);
                                        }
                                    });
                                });
                                ui.add_space(6.0);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(theme_id.description())
                                            .size(11.5)
                                            .color(tp.text_2),
                                    )
                                    .wrap(),
                                );
                            });
                        })
                        .response
                        .interact(Sense::click());
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if resp.clicked() {
                        self.selected_theme = theme_id;
                        theme::apply_theme(ui.ctx(), theme_id);
                    }
                    if idx % 2 == 1 {
                        ui.end_row();
                    }
                }
            });
    }

    fn render_step_launch_animation(&mut self, ui: &mut Ui) {
        let p = theme::palette();
        let t = self.started_at.elapsed().as_secs_f32();

        ui.label(
            RichText::new("Launch Animation")
                .size(20.0)
                .strong()
                .color(p.text_1),
        );
        ui.label(
            RichText::new("Pick the animation shown when Lyria opens on future launches.")
                .size(12.5)
                .color(p.text_2),
        );
        ui.add_space(18.0);

        let anim_w = ((ui.available_width() - 36.0) * 0.25).max(100.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            for preset in LaunchAnimationPreset::ALL {
                let selected = self.selected_animation == preset;
                let resp = egui::Frame::NONE
                    .fill(p.surface)
                    .stroke(Stroke::new(
                        if selected { 1.6 } else { 1.0 },
                        if selected { p.primary } else { p.border_subtle },
                    ))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(10)
                    .show(ui, |ui| {
                        ui.set_width(anim_w - 20.0);
                        ui.vertical_centered(|ui| {
                            let (prev_rect, _) =
                                ui.allocate_exact_size(vec2(anim_w - 24.0, 68.0), Sense::hover());
                            paint_mini_preview(ui.painter(), prev_rect, preset, t, p);
                            ui.add_space(8.0);
                            ui.label(
                                RichText::new(preset.display_name())
                                    .size(13.0)
                                    .strong()
                                    .color(if selected { p.primary } else { p.text_1 }),
                            );
                        });
                    })
                    .response
                    .interact(Sense::click());
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if resp.clicked() {
                    self.selected_animation = preset;
                }
            }
        });
    }
}

#[allow(clippy::too_many_arguments)]
fn render_folder_card(
    ui: &mut Ui,
    title: &str,
    description: &str,
    path_display: &str,
    has_value: bool,
    error: Option<&str>,
    browse_clicked: &mut bool,
    reset_clicked: &mut bool,
) {
    let p = theme::palette();
    egui::Frame::NONE
        .fill(p.surface)
        .stroke(Stroke::new(1.0, p.border_subtle))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(14)
        .show(ui, |ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new(title).size(13.5).strong().color(p.text_1));
                ui.label(RichText::new(description).size(11.5).color(p.text_2));
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(path_display)
                            .size(11.5)
                            .color(if has_value { p.text_1 } else { p.text_3 }),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add(
                                egui::Button::new(RichText::new("Browse...").size(12.0).color(p.text_1))
                                    .fill(p.surface_hover)
                                    .stroke(Stroke::new(1.0, p.border_subtle))
                                    .corner_radius(CornerRadius::same(6)),
                            )
                            .clicked()
                        {
                            *browse_clicked = true;
                        }
                        if has_value
                            && ui
                                .add(
                                    egui::Button::new(RichText::new("Reset").size(12.0).color(p.text_2))
                                        .frame(false),
                                )
                                .clicked()
                        {
                            *reset_clicked = true;
                        }
                    });
                });
                if let Some(err) = error {
                    ui.add_space(4.0);
                    ui.label(RichText::new(err).size(11.0).color(p.error));
                }
            });
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_state() -> OnboardingState {
        OnboardingState {
            step: OnboardingStep::Welcome,
            start_mode: StartMode::Both,
            is_rerun: false,
            started_at: Instant::now(),
            providers: vec![ProviderInfo {
                id: "yt".to_string(),
                name: "YouTube".to_string(),
                author: "Lyria".to_string(),
                version: "1.0.0".to_string(),
                file_path: String::new(),
                status: "enabled".to_string(),
                error_message: None,
                checksum: None,
                capabilities: None,
                homepage: None,
                settings_schema: None,
                priority: 0,
                icon: None,
                settings: None,
                description: None,
            }],
            selected_provider_ids: HashSet::from(["yt".to_string()]),
            providers_loaded: true,
            pending_providers_rx: None,
            pending_import_rx: None,
            import_message: None,
            music_folder: None,
            cache_dir: None,
            cache_dir_error: None,
            pending_folder_rx: None,
            selected_theme: ThemeId::MidnightSlate,
            selected_animation: LaunchAnimationPreset::Waveform,
        }
    }

    #[test]
    fn test_step_navigation_clamps() {
        let mut s = test_state();
        assert_eq!(s.step.prev(), OnboardingStep::Welcome);
        s.step = s.step.next();
        assert_eq!(s.step, OnboardingStep::Extensions);
        s.step = s.step.next();
        assert_eq!(s.step, OnboardingStep::Folders);
        s.step = s.step.next();
        assert_eq!(s.step, OnboardingStep::Theme);
        s.step = s.step.next();
        assert_eq!(s.step, OnboardingStep::LaunchAnimation);
        assert_eq!(s.step.next(), OnboardingStep::LaunchAnimation);
    }

    #[test]
    fn test_start_mode_tab_mapping() {
        assert_eq!(StartMode::Local.default_start_tab_key(), "library");
        assert_eq!(StartMode::Streaming.default_start_tab_key(), "home");
        assert_eq!(StartMode::Both.default_start_tab_key(), "home");
    }

    #[test]
    fn test_skip_on_rerun_is_noop() {
        let mut s = test_state();
        s.is_rerun = true;
        let done = s.build_completion(true);
        assert!(done.skipped);
        assert!(done.settings_to_save.is_empty());
        assert!(done.toggled_providers.is_empty());
    }

    #[test]
    fn test_invalid_cache_dir_blocks_validation() {
        let mut s = test_state();
        s.cache_dir = Some("relative/invalid".to_string());
        assert!(!s.validate_cache_dir_input());
        assert!(s.cache_dir_error.is_some());
    }
}
