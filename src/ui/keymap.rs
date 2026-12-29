use std::collections::HashMap;

use egui::{Context, Event, Key, Modifiers};
use serde::{Deserialize, Serialize};

/// Global keyboard shortcut action identifiers.
///
/// Serialized as camelCase to remain compatible with the Tauri `custom_keymap`
/// JSON schema stored in SQLite settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum KeyAction {
    RefreshRecommendations,
    PlayPause,
    PrevTrack,
    NextTrack,
    SeekBack,
    SeekForward,
    VolumeUp,
    VolumeDown,
    ToggleShuffle,
    CycleRepeat,
    Search,
    Escape,
}

impl KeyAction {
    pub const ALL: &'static [KeyAction] = &[
        KeyAction::RefreshRecommendations,
        KeyAction::Search,
        KeyAction::Escape,
        KeyAction::PlayPause,
        KeyAction::PrevTrack,
        KeyAction::NextTrack,
        KeyAction::SeekBack,
        KeyAction::SeekForward,
        KeyAction::VolumeUp,
        KeyAction::VolumeDown,
        KeyAction::ToggleShuffle,
        KeyAction::CycleRepeat,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyCategory {
    Discovery,
    Navigation,
    Playback,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyBinding {
    /// Key string matching Tauri conventions (`" "`, `"ArrowLeft"`, `"r"`, `"Escape"`, ...).
    pub key: String,
    #[serde(default)]
    pub ctrl: bool,
    #[serde(default)]
    pub shift: bool,
    #[serde(default)]
    pub alt: bool,
}

impl KeyBinding {
    pub fn new(key: &str, ctrl: bool, shift: bool, alt: bool) -> Self {
        Self {
            key: key.to_string(),
            ctrl,
            shift,
            alt,
        }
    }

    pub fn format_parts(&self) -> Vec<String> {
        let mut parts = Vec::with_capacity(4);
        if self.ctrl {
            parts.push("Ctrl".to_string());
        }
        if self.alt {
            parts.push("Alt".to_string());
        }
        if self.shift {
            parts.push("Shift".to_string());
        }
        parts.push(format_key_label(&self.key));
        parts
    }

    pub fn matches_egui(&self, key: Key, modifiers: Modifiers) -> bool {
        let Some(expected_key) = str_to_egui_key(&self.key) else {
            return false;
        };
        if key != expected_key {
            return false;
        }
        let has_ctrl = modifiers.command || modifiers.ctrl;
        self.ctrl == has_ctrl && self.shift == modifiers.shift && self.alt == modifiers.alt
    }
}

pub struct KeymapEntry {
    pub action: KeyAction,
    pub label: &'static str,
    pub description: &'static str,
    pub category: KeyCategory,
    pub binding: KeyBinding,
}

/// Runtime shortcut registry backed by SQLite `custom_keymap`.
#[derive(Debug, Clone)]
pub struct Keymap {
    bindings: HashMap<KeyAction, KeyBinding>,
}

impl Default for Keymap {
    fn default() -> Self {
        Self::defaults()
    }
}

impl Keymap {
    pub fn defaults() -> Self {
        let mut bindings = HashMap::new();
        bindings.insert(
            KeyAction::RefreshRecommendations,
            KeyBinding::new("r", false, false, false),
        );
        bindings.insert(KeyAction::PlayPause, KeyBinding::new(" ", false, false, false));
        bindings.insert(
            KeyAction::PrevTrack,
            KeyBinding::new("ArrowLeft", true, false, false),
        );
        bindings.insert(
            KeyAction::NextTrack,
            KeyBinding::new("ArrowRight", true, false, false),
        );
        bindings.insert(
            KeyAction::SeekBack,
            KeyBinding::new("ArrowLeft", false, false, false),
        );
        bindings.insert(
            KeyAction::SeekForward,
            KeyBinding::new("ArrowRight", false, false, false),
        );
        bindings.insert(
            KeyAction::VolumeUp,
            KeyBinding::new("ArrowUp", true, false, false),
        );
        bindings.insert(
            KeyAction::VolumeDown,
            KeyBinding::new("ArrowDown", true, false, false),
        );
        bindings.insert(
            KeyAction::ToggleShuffle,
            KeyBinding::new("s", true, false, false),
        );
        bindings.insert(
            KeyAction::CycleRepeat,
            KeyBinding::new("r", true, false, false),
        );
        bindings.insert(KeyAction::Search, KeyBinding::new("k", true, false, false));
        bindings.insert(
            KeyAction::Escape,
            KeyBinding::new("Escape", false, false, false),
        );
        Self { bindings }
    }

    /// Loads `custom_keymap` JSON overrides on top of factory defaults.
    /// Malformed or empty JSON gracefully falls back to defaults.
    pub fn from_json(raw: &str) -> Self {
        let mut map = Self::defaults();
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return map;
        }
        if let Ok(overrides) = serde_json::from_str::<HashMap<KeyAction, KeyBinding>>(trimmed) {
            for (action, binding) in overrides {
                if str_to_egui_key(&binding.key).is_some() {
                    map.bindings.insert(action, binding);
                }
            }
        }
        map
    }

    pub fn to_json(&self) -> Result<String, String> {
        serde_json::to_string(&self.bindings).map_err(|e| format!("Failed to serialize keymap: {e}"))
    }

    pub fn binding(&self, action: KeyAction) -> KeyBinding {
        self.bindings
            .get(&action)
            .cloned()
            .unwrap_or_else(|| Self::defaults().bindings[&action].clone())
    }

    /// Updates `action`'s binding. Returns a conflicting `KeyAction` if another
    /// action already uses the exact same combo.
    pub fn set_binding(&mut self, action: KeyAction, binding: KeyBinding) -> Option<KeyAction> {
        let conflict = self
            .bindings
            .iter()
            .find(|(other, existing)| **other != action && **existing == binding)
            .map(|(other, _)| *other);
        self.bindings.insert(action, binding);
        conflict
    }

    pub fn entries(&self) -> Vec<KeymapEntry> {
        KeyAction::ALL
            .iter()
            .copied()
            .map(|action| {
                let (label, description, category) = action_metadata(action);
                KeymapEntry {
                    action,
                    label,
                    description,
                    category,
                    binding: self.binding(action),
                }
            })
            .collect()
    }

    /// Checks current frame `egui` key press events and returns the first matching
    /// global shortcut action.
    ///
    /// When `text_input_focused` is `true`, plain-key shortcuts are suppressed so
    /// typing never triggers playback or navigation; `Escape` and Ctrl/Cmd-modified
    /// shortcuts remain active.
    pub fn match_events(&self, events: &[Event], text_input_focused: bool) -> Option<KeyAction> {
        for event in events {
            let Event::Key {
                key,
                pressed: true,
                repeat: false,
                modifiers,
                ..
            } = event
            else {
                continue;
            };

            for &action in KeyAction::ALL {
                let Some(binding) = self.bindings.get(&action) else {
                    continue;
                };
                if text_input_focused && action != KeyAction::Escape && !binding.ctrl && !binding.alt
                {
                    continue;
                }
                if binding.matches_egui(*key, *modifiers) {
                    return Some(action);
                }
            }
        }
        None
    }

    pub fn poll_action(&self, ctx: &Context) -> Option<KeyAction> {
        let text_input_focused = ctx.egui_wants_keyboard_input();
        ctx.input(|i| self.match_events(&i.events, text_input_focused))
    }

    /// Captures the next non-modifier key press for click-to-rebind.
    /// Returns `CaptureResult::Cancelled` on bare `Escape`.
    pub fn poll_capture(ctx: &Context) -> CaptureResult {
        ctx.input(|i| {
            for event in &i.events {
                let Event::Key {
                    key,
                    pressed: true,
                    repeat: false,
                    modifiers,
                    ..
                } = event
                else {
                    continue;
                };
                if *key == Key::Escape && !modifiers.command && !modifiers.ctrl && !modifiers.alt && !modifiers.shift {
                    return CaptureResult::Cancelled;
                }
                if let Some(key_str) = egui_key_to_str(*key) {
                    return CaptureResult::Captured(KeyBinding {
                        key: key_str.to_string(),
                        ctrl: modifiers.command || modifiers.ctrl,
                        shift: modifiers.shift,
                        alt: modifiers.alt,
                    });
                }
            }
            CaptureResult::Pending
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CaptureResult {
    Pending,
    Cancelled,
    Captured(KeyBinding),
}

pub fn action_metadata(action: KeyAction) -> (&'static str, &'static str, KeyCategory) {
    match action {
        KeyAction::RefreshRecommendations => (
            "Refresh Recommendations",
            "Reload recommendation feeds, radios, and algorithmic shelves",
            KeyCategory::Discovery,
        ),
        KeyAction::Search => (
            "Command Palette",
            "Open the app command palette (reserved)",
            KeyCategory::Navigation,
        ),
        KeyAction::Escape => (
            "Close / Back",
            "Close active drawer, modal dialogs, or full-screen view",
            KeyCategory::Navigation,
        ),
        KeyAction::PlayPause => (
            "Play / Pause",
            "Toggle playback state for the active track",
            KeyCategory::Playback,
        ),
        KeyAction::PrevTrack => (
            "Previous Track",
            "Skip to previous track in queue",
            KeyCategory::Playback,
        ),
        KeyAction::NextTrack => (
            "Next Track",
            "Skip to next track in queue",
            KeyCategory::Playback,
        ),
        KeyAction::SeekBack => (
            "Seek Back 5s",
            "Rewind current playback by 5 seconds",
            KeyCategory::Playback,
        ),
        KeyAction::SeekForward => (
            "Seek Forward 5s",
            "Fast-forward current playback by 5 seconds",
            KeyCategory::Playback,
        ),
        KeyAction::VolumeUp => (
            "Volume Up",
            "Increase master output volume by 5%",
            KeyCategory::Playback,
        ),
        KeyAction::VolumeDown => (
            "Volume Down",
            "Decrease master output volume by 5%",
            KeyCategory::Playback,
        ),
        KeyAction::ToggleShuffle => (
            "Toggle Shuffle",
            "Toggle shuffle order on current playback queue",
            KeyCategory::Playback,
        ),
        KeyAction::CycleRepeat => (
            "Cycle Repeat",
            "Cycle repeat modes (Off, All, One)",
            KeyCategory::Playback,
        ),
    }
}

pub fn format_key_label(key: &str) -> String {
    match key {
        " " => "Space".to_string(),
        "ArrowLeft" => "Left".to_string(),
        "ArrowRight" => "Right".to_string(),
        "ArrowUp" => "Up".to_string(),
        "ArrowDown" => "Down".to_string(),
        "Escape" => "Esc".to_string(),
        other if other.len() == 1 => other.to_uppercase(),
        other => other.to_string(),
    }
}

fn str_to_egui_key(s: &str) -> Option<Key> {
    match s {
        " " => Some(Key::Space),
        "ArrowLeft" => Some(Key::ArrowLeft),
        "ArrowRight" => Some(Key::ArrowRight),
        "ArrowUp" => Some(Key::ArrowUp),
        "ArrowDown" => Some(Key::ArrowDown),
        "Escape" => Some(Key::Escape),
        "Enter" => Some(Key::Enter),
        "Tab" => Some(Key::Tab),
        "Backspace" => Some(Key::Backspace),
        "Delete" => Some(Key::Delete),
        "Home" => Some(Key::Home),
        "End" => Some(Key::End),
        "PageUp" => Some(Key::PageUp),
        "PageDown" => Some(Key::PageDown),
        k if k.len() == 1 => match k.chars().next()?.to_ascii_lowercase() {
            'a' => Some(Key::A),
            'b' => Some(Key::B),
            'c' => Some(Key::C),
            'd' => Some(Key::D),
            'e' => Some(Key::E),
            'f' => Some(Key::F),
            'g' => Some(Key::G),
            'h' => Some(Key::H),
            'i' => Some(Key::I),
            'j' => Some(Key::J),
            'k' => Some(Key::K),
            'l' => Some(Key::L),
            'm' => Some(Key::M),
            'n' => Some(Key::N),
            'o' => Some(Key::O),
            'p' => Some(Key::P),
            'q' => Some(Key::Q),
            'r' => Some(Key::R),
            's' => Some(Key::S),
            't' => Some(Key::T),
            'u' => Some(Key::U),
            'v' => Some(Key::V),
            'w' => Some(Key::W),
            'x' => Some(Key::X),
            'y' => Some(Key::Y),
            'z' => Some(Key::Z),
            '0' => Some(Key::Num0),
            '1' => Some(Key::Num1),
            '2' => Some(Key::Num2),
            '3' => Some(Key::Num3),
            '4' => Some(Key::Num4),
            '5' => Some(Key::Num5),
            '6' => Some(Key::Num6),
            '7' => Some(Key::Num7),
            '8' => Some(Key::Num8),
            '9' => Some(Key::Num9),
            _ => None,
        },
        "F1" => Some(Key::F1),
        "F2" => Some(Key::F2),
        "F3" => Some(Key::F3),
        "F4" => Some(Key::F4),
        "F5" => Some(Key::F5),
        "F6" => Some(Key::F6),
        "F7" => Some(Key::F7),
        "F8" => Some(Key::F8),
        "F9" => Some(Key::F9),
        "F10" => Some(Key::F10),
        "F11" => Some(Key::F11),
        "F12" => Some(Key::F12),
        _ => None,
    }
}

fn egui_key_to_str(key: Key) -> Option<&'static str> {
    match key {
        Key::Space => Some(" "),
        Key::ArrowLeft => Some("ArrowLeft"),
        Key::ArrowRight => Some("ArrowRight"),
        Key::ArrowUp => Some("ArrowUp"),
        Key::ArrowDown => Some("ArrowDown"),
        Key::Escape => Some("Escape"),
        Key::Enter => Some("Enter"),
        Key::Tab => Some("Tab"),
        Key::Backspace => Some("Backspace"),
        Key::Delete => Some("Delete"),
        Key::Home => Some("Home"),
        Key::End => Some("End"),
        Key::PageUp => Some("PageUp"),
        Key::PageDown => Some("PageDown"),
        Key::A => Some("a"),
        Key::B => Some("b"),
        Key::C => Some("c"),
        Key::D => Some("d"),
        Key::E => Some("e"),
        Key::F => Some("f"),
        Key::G => Some("g"),
        Key::H => Some("h"),
        Key::I => Some("i"),
        Key::J => Some("j"),
        Key::K => Some("k"),
        Key::L => Some("l"),
        Key::M => Some("m"),
        Key::N => Some("n"),
        Key::O => Some("o"),
        Key::P => Some("p"),
        Key::Q => Some("q"),
        Key::R => Some("r"),
        Key::S => Some("s"),
        Key::T => Some("t"),
        Key::U => Some("u"),
        Key::V => Some("v"),
        Key::W => Some("w"),
        Key::X => Some("x"),
        Key::Y => Some("y"),
        Key::Z => Some("z"),
        Key::Num0 => Some("0"),
        Key::Num1 => Some("1"),
        Key::Num2 => Some("2"),
        Key::Num3 => Some("3"),
        Key::Num4 => Some("4"),
        Key::Num5 => Some("5"),
        Key::Num6 => Some("6"),
        Key::Num7 => Some("7"),
        Key::Num8 => Some("8"),
        Key::Num9 => Some("9"),
        Key::F1 => Some("F1"),
        Key::F2 => Some("F2"),
        Key::F3 => Some("F3"),
        Key::F4 => Some("F4"),
        Key::F5 => Some("F5"),
        Key::F6 => Some("F6"),
        Key::F7 => Some("F7"),
        Key::F8 => Some("F8"),
        Key::F9 => Some("F9"),
        Key::F10 => Some("F10"),
        Key::F11 => Some("F11"),
        Key::F12 => Some("F12"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key_event(key: Key, ctrl: bool, shift: bool, alt: bool) -> Event {
        Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers {
                alt,
                ctrl,
                shift,
                mac_cmd: false,
                command: ctrl,
            },
        }
    }

    #[test]
    fn test_defaults_contain_all_actions_and_format() {
        let km = Keymap::defaults();
        assert_eq!(km.entries().len(), 12);
        assert_eq!(km.binding(KeyAction::PlayPause).format_parts(), vec!["Space"]);
        assert_eq!(
            km.binding(KeyAction::PrevTrack).format_parts(),
            vec!["Ctrl", "Left"]
        );
        assert_eq!(km.binding(KeyAction::Escape).format_parts(), vec!["Esc"]);
    }

    #[test]
    fn test_from_json_overrides_and_invalid_fallback() {
        let km = Keymap::from_json(r#"{"playPause":{"key":"p","ctrl":true}}"#);
        assert_eq!(
            km.binding(KeyAction::PlayPause),
            KeyBinding::new("p", true, false, false)
        );
        // Unspecified actions keep defaults
        assert_eq!(
            km.binding(KeyAction::NextTrack),
            KeyBinding::new("ArrowRight", true, false, false)
        );

        let fallback = Keymap::from_json("{not valid json");
        assert_eq!(
            fallback.binding(KeyAction::PlayPause),
            KeyBinding::new(" ", false, false, false)
        );
    }

    #[test]
    fn test_exact_modifier_matching_prevents_collisions() {
        let km = Keymap::defaults();
        assert_eq!(
            km.match_events(&[key_event(Key::R, true, false, false)], false),
            Some(KeyAction::CycleRepeat)
        );
        assert_eq!(
            km.match_events(&[key_event(Key::R, false, false, false)], false),
            Some(KeyAction::RefreshRecommendations)
        );
        assert_eq!(
            km.match_events(&[key_event(Key::ArrowLeft, true, false, false)], false),
            Some(KeyAction::PrevTrack)
        );
        assert_eq!(
            km.match_events(&[key_event(Key::ArrowLeft, false, false, false)], false),
            Some(KeyAction::SeekBack)
        );
    }

    #[test]
    fn test_text_input_focus_suppresses_plain_keys_only() {
        let km = Keymap::defaults();
        assert_eq!(
            km.match_events(&[key_event(Key::Space, false, false, false)], true),
            None
        );
        assert_eq!(
            km.match_events(&[key_event(Key::R, false, false, false)], true),
            None
        );
        assert_eq!(
            km.match_events(&[key_event(Key::K, true, false, false)], true),
            Some(KeyAction::Search)
        );
        assert_eq!(
            km.match_events(&[key_event(Key::Escape, false, false, false)], true),
            Some(KeyAction::Escape)
        );
    }

    #[test]
    fn test_set_binding_detects_conflict() {
        let mut km = Keymap::defaults();
        let conflict = km.set_binding(
            KeyAction::PlayPause,
            KeyBinding::new("r", false, false, false),
        );
        assert_eq!(conflict, Some(KeyAction::RefreshRecommendations));
    }
}
