use egui::{vec2, ScrollArea, Ui};
use serde::Deserialize;

use lyria_core::{AppState, ProviderInfo};

use crate::ui::components::{primary_button, toggle_switch, EmptyState};
use super::icons::ExtensionsIcons;
use super::state::ExtensionsViewState;

#[derive(Debug, Clone, Deserialize)]
pub struct SchemaOption {
    pub label: String,
    pub value: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SchemaField {
    pub key: String,
    pub label: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(rename = "type")]
    pub field_type: String, // "boolean" | "select" | "secret" | "number" | "text"
    #[serde(default)]
    pub required: bool,
    #[serde(default)]
    pub default_value: Option<String>,
    #[serde(default)]
    pub options: Option<Vec<SchemaOption>>,
}

pub fn render_configure_tab(
    ui: &mut Ui,
    state: &AppState,
    ext_state: &mut ExtensionsViewState,
    icons: &ExtensionsIcons,
    provider: &ProviderInfo,
) {
    let schema_fields: Vec<SchemaField> = provider
        .settings_schema
        .as_deref()
        .and_then(|s| serde_json::from_str::<Vec<SchemaField>>(s).ok())
        .unwrap_or_default();

    if schema_fields.is_empty() {
        EmptyState::render_large(
            ui,
            Some(icons.sliders_horizontal),
            "No Configuration Needed",
            "This extension is plug-and-play and doesn't require any custom settings.",
        );
        return;
    }

    ScrollArea::vertical()
        .id_salt("extension_configure_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 18.0);

            for field in &schema_fields {
                ui.vertical(|ui| {
                    // Field Label Row
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(&field.label)
                                .size(14.0)
                                .strong()
                                .color(crate::ui::theme::palette().text_1),
                        );
                        if field.required {
                            ui.label(
                                egui::RichText::new("*")
                                    .size(14.0)
                                    .strong()
                                    .color(crate::ui::theme::palette().error),
                            );
                        }
                    });

                    // Field Description
                    if let Some(ref desc) = field.description {
                        ui.add_space(2.0);
                        ui.label(
                            egui::RichText::new(desc)
                                .size(12.5)
                                .color(crate::ui::theme::palette().text_2),
                        );
                    }

                    ui.add_space(6.0);

                    // Field Editor Widget
                    match field.field_type.as_str() {
                        "boolean" => {
                            let mut val = ext_state
                                .draft_settings
                                .get(&field.key)
                                .and_then(|v| v.as_bool())
                                .unwrap_or(false);

                            if toggle_switch(ui, &mut val).changed() {
                                ext_state.draft_settings.insert(field.key.clone(), serde_json::Value::Bool(val));
                            }
                        }
                        "select" => {
                            let current_val = ext_state
                                .draft_settings
                                .get(&field.key)
                                .and_then(|v| v.as_str())
                                .unwrap_or_else(|| field.default_value.as_deref().unwrap_or(""))
                                .to_string();

                            let mut selected_val = current_val.clone();
                            let options = field.options.as_deref().unwrap_or(&[]);
                            let selected_label = options
                                .iter()
                                .find(|o| o.value == selected_val)
                                .map(|o| o.label.as_str())
                                .unwrap_or(&selected_val);

                            egui::ComboBox::from_id_salt(format!("combo_{}", field.key))
                                .selected_text(selected_label)
                                .width(ui.available_width().min(320.0))
                                .show_ui(ui, |ui| {
                                    for opt in options {
                                        if ui.selectable_value(&mut selected_val, opt.value.clone(), &opt.label).clicked() {
                                            ext_state.draft_settings.insert(field.key.clone(), serde_json::Value::String(selected_val.clone()));
                                        }
                                    }
                                });
                        }
                        "secret" => {
                            let mut current_val = ext_state
                                .draft_settings
                                .get(&field.key)
                                .and_then(|v| v.as_str())
                                .unwrap_or("")
                                .to_string();

                            let edit_resp = ui.add(
                                egui::TextEdit::singleline(&mut current_val)
                                    .password(true)
                                    .hint_text(field.default_value.as_deref().unwrap_or(""))
                                    .desired_width(ui.available_width().min(400.0)),
                            );
                            if edit_resp.changed() {
                                ext_state.draft_settings.insert(field.key.clone(), serde_json::Value::String(current_val));
                            }
                        }
                        "number" => {
                            let mut current_val = ext_state
                                .draft_settings
                                .get(&field.key)
                                .and_then(|v| v.as_f64())
                                .unwrap_or(0.0);

                            let drag_resp = ui.add(
                                egui::DragValue::new(&mut current_val)
                                    .speed(1.0),
                            );
                            if drag_resp.changed() {
                                ext_state.draft_settings.insert(field.key.clone(), serde_json::json!(current_val));
                            }
                        }
                        _ => {
                            // Default text field
                            let mut current_val = ext_state
                                .draft_settings
                                .get(&field.key)
                                .and_then(|v| v.as_str())
                                .unwrap_or("")
                                .to_string();

                            let edit_resp = ui.add(
                                egui::TextEdit::singleline(&mut current_val)
                                    .hint_text(field.default_value.as_deref().unwrap_or(""))
                                    .desired_width(ui.available_width().min(400.0)),
                            );
                            if edit_resp.changed() {
                                ext_state.draft_settings.insert(field.key.clone(), serde_json::Value::String(current_val));
                            }
                        }
                    }
                });
            }

            ui.add_space(16.0);

            // Save Settings Button
            ui.horizontal(|ui| {
                let save_resp = primary_button(
                    ui,
                    None,
                    if ext_state.is_saving_settings { "Saving..." } else { "Save Settings" },
                    ext_state.is_saving_settings,
                    ext_state.is_saving_settings,
                );
                if save_resp.clicked() {
                    ext_state.save_settings(state);
                }
            });

            ui.add_space(20.0);
        });
}
