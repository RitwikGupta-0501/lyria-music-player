use egui::{pos2, vec2, Align, CornerRadius, Layout, Rect, RichText, Stroke, Ui};

pub const PAGE_HEADER_PAD_TOP: i8 = 28;
pub const PAGE_HEADER_PAD_X: i8 = 36;
pub const PAGE_HEADER_PAD_BOTTOM: i8 = 18;
pub const PAGE_HEADER_TITLE_SIZE: f32 = 32.0;
pub const PAGE_HEADER_SUBTITLE_SIZE: f32 = 13.5;
pub const PAGE_HEADER_SECONDARY_GAP: f32 = 18.0;

pub struct PageHeader<'a> {
    title: &'a str,
    subtitle: Option<&'a str>,
    show_divider: bool,
}

impl<'a> PageHeader<'a> {
    pub fn new(title: &'a str) -> Self {
        Self {
            title,
            subtitle: None,
            show_divider: true,
        }
    }

    pub fn subtitle(mut self, subtitle: &'a str) -> Self {
        self.subtitle = Some(subtitle);
        self
    }

    #[allow(dead_code)]
    pub fn divider(mut self, show: bool) -> Self {
        self.show_divider = show;
        self
    }

    /// Standard header with title, optional plain subtitle, and right-aligned actions.
    pub fn show(self, ui: &mut Ui, actions: impl FnOnce(&mut Ui)) -> Rect {
        self.render_inner(ui, actions, false, |_| {})
    }

    /// Standard header with a secondary row below (tabs, filter pills, or search bar).
    pub fn show_with_secondary(
        self,
        ui: &mut Ui,
        actions: impl FnOnce(&mut Ui),
        secondary: impl FnOnce(&mut Ui),
    ) -> Rect {
        self.render_inner(ui, actions, true, secondary)
    }

    fn render_inner(
        self,
        ui: &mut Ui,
        actions: impl FnOnce(&mut Ui),
        has_secondary: bool,
        secondary: impl FnOnce(&mut Ui),
    ) -> Rect {
        let p = crate::ui::theme::palette();
        let window_bg = ui.visuals().panel_fill;

        let frame_resp = egui::Frame::NONE
            .fill(window_bg)
            .corner_radius(CornerRadius::ZERO)
            .inner_margin(egui::Margin {
                left: PAGE_HEADER_PAD_X,
                right: PAGE_HEADER_PAD_X,
                top: PAGE_HEADER_PAD_TOP,
                bottom: PAGE_HEADER_PAD_BOTTOM,
            })
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing = vec2(0.0, 4.0);
                            ui.label(
                                RichText::new(self.title)
                                    .size(PAGE_HEADER_TITLE_SIZE)
                                    .strong()
                                    .color(p.text_1),
                            );
                            if let Some(sub) = self.subtitle {
                                ui.label(
                                    RichText::new(sub)
                                        .size(PAGE_HEADER_SUBTITLE_SIZE)
                                        .color(p.text_2),
                                );
                            }
                        });

                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.spacing_mut().item_spacing = vec2(10.0, 0.0);
                            actions(ui);
                        });
                    });

                    if has_secondary {
                        ui.add_space(PAGE_HEADER_SECONDARY_GAP);
                        secondary(ui);
                    }
                });
            });

        let rect = frame_resp.response.rect;
        if self.show_divider {
            ui.painter().line_segment(
                [pos2(rect.left(), rect.bottom()), pos2(rect.right(), rect.bottom())],
                Stroke::new(1.0_f32, p.border_subtle),
            );
        }
        rect
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_header_tokens_are_consistent() {
        assert_eq!(PAGE_HEADER_PAD_TOP, 28);
        assert_eq!(PAGE_HEADER_PAD_X, 36);
        assert_eq!(PAGE_HEADER_PAD_BOTTOM, 18);
        assert_eq!(PAGE_HEADER_TITLE_SIZE, 32.0);
        assert_eq!(PAGE_HEADER_SUBTITLE_SIZE, 13.5);
        assert_eq!(PAGE_HEADER_SECONDARY_GAP, 18.0);
    }
}
