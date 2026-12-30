//! Preferences of this computer, not of a project.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::model::edit::{MAX_VOLUME_DB, MIN_VOLUME_DB};

const MAX_RECENT: usize = 6;
const MAX_LATENCY_MS: i32 = 500;
const MIN_PANEL_HEIGHT: u32 = 200;
const MIN_SIDE_PANEL_WIDTH: u32 = 340;
const MIN_WINDOW_WIDTH: u32 = 480;
const MIN_WINDOW_HEIGHT: u32 = 320;
/// Beyond this it is a mistake in the file, whatever the screen is.
const MAX_PANEL_SIZE: u32 = 8_000;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// Identifier of the microphone, or `None` to use the system's default.
    pub input_device: Option<String>,
    /// Extra correction for recordings. Positive values move them earlier.
    pub latency_ms: i32,
    pub count_in: bool,
    /// Listening to the microphone while it is open. Off, to avoid feedback.
    pub monitoring: bool,
    pub metronome: bool,
    pub metronome_db: f32,
    pub snap: bool,
    pub snap_to: SnapStep,
    pub timeline_unit: TimelineUnit,
    pub theme: Theme,
    pub language: Language,
    pub note_names: NoteNames,
    pub track_size: TrackSize,
    /// Height of the place below the tracks, in pixels.
    pub panel_height: u32,
    /// Width of the place at the right of the tracks, in pixels.
    pub side_panel_width: u32,
    pub editor_place: PanelPlace,
    pub mixer_place: PanelPlace,
    pub editor_window: PanelWindow,
    pub mixer_window: PanelWindow,
    /// Whether the assistant can be used. Off, nothing leaves this computer.
    pub assistant: bool,
    pub assistant_provider: Provider,
    /// The model chosen for each provider. Without one, the usual one.
    pub assistant_models: BTreeMap<Provider, String>,
    /// Folders of the last projects, the newest first.
    pub recent: Vec<PathBuf>,
}

/// Some preferences by name, with the same names and values as the file.
pub type Changes = Map<String, Value>;

/// Musical value that clips stick to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SnapStep {
    Bar,
    Quarter,
    Eighth,
    Sixteenth,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TimelineUnit {
    Bars,
    Seconds,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Theme {
    /// Whatever the computer uses, even if it changes later.
    System,
    Light,
    Dark,
}

/// Only the interface has words, so only the interface needs to know which.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Language {
    /// The one of the computer, if Colibrí speaks it.
    #[serde(rename = "system")]
    System,
    #[serde(rename = "es")]
    Spanish,
    #[serde(rename = "en")]
    English,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum NoteNames {
    /// The usual ones in the chosen language.
    Language,
    /// Do, re, mi.
    Solfege,
    /// C, D, E.
    Letters,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TrackSize {
    Compact,
    Normal,
    Large,
}

/// Who answers when the assistant is asked. Their keys are not here: the system
/// keeps them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Provider {
    Xiaomi,
    Anthropic,
    OpenAi,
    Gemini,
}

impl Provider {
    pub const ALL: [Self; 4] = [Self::Xiaomi, Self::Anthropic, Self::OpenAi, Self::Gemini];
}

/// Where a panel is, next to the tracks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PanelPlace {
    Bottom,
    Right,
}

/// The window that a panel can have. Its place is not here: some systems do not
/// let an application choose it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PanelWindow {
    /// Whether the panel is there instead of next to the tracks.
    pub detached: bool,
    pub width: u32,
    pub height: u32,
}

impl PanelWindow {
    const USUAL: Self = Self {
        detached: false,
        width: 1100,
        height: 620,
    };

    fn cleaned(self) -> Self {
        Self {
            width: self.width.clamp(MIN_WINDOW_WIDTH, MAX_PANEL_SIZE),
            height: self.height.clamp(MIN_WINDOW_HEIGHT, MAX_PANEL_SIZE),
            ..self
        }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            input_device: None,
            latency_ms: 0,
            count_in: false,
            monitoring: false,
            metronome: false,
            metronome_db: 0.0,
            snap: true,
            snap_to: SnapStep::Quarter,
            timeline_unit: TimelineUnit::Bars,
            theme: Theme::Dark,
            language: Language::System,
            note_names: NoteNames::Language,
            track_size: TrackSize::Normal,
            panel_height: 380,
            side_panel_width: 440,
            editor_place: PanelPlace::Bottom,
            mixer_place: PanelPlace::Right,
            editor_window: PanelWindow::USUAL,
            mixer_window: PanelWindow::USUAL,
            assistant: false,
            assistant_provider: Provider::Xiaomi,
            assistant_models: BTreeMap::new(),
            recent: Vec::new(),
        }
    }
}

impl Settings {
    /// Preferences are never worth an error: what cannot be read keeps its
    /// default value, and the rest is not lost.
    pub fn load(path: &Path) -> Self {
        let file = std::fs::read(path).ok();
        let values = file.and_then(|bytes| serde_json::from_slice(&bytes).ok());
        Self::default().with(values.unwrap_or_default())
    }

    /// Changes only what `values` contains. A value that makes no sense is
    /// ignored.
    pub fn with(mut self, values: Changes) -> Self {
        for (name, value) in values {
            if let Ok(Value::Object(mut all)) = serde_json::to_value(&self) {
                all.insert(name, value);
                if let Ok(changed) = serde_json::from_value(Value::Object(all)) {
                    self = changed;
                }
            }
        }
        self.cleaned()
    }

    fn cleaned(mut self) -> Self {
        self.latency_ms = self.latency_ms.clamp(-MAX_LATENCY_MS, MAX_LATENCY_MS);
        // The interface also keeps them inside the window.
        self.panel_height = self.panel_height.clamp(MIN_PANEL_HEIGHT, MAX_PANEL_SIZE);
        self.side_panel_width = (self.side_panel_width).clamp(MIN_SIDE_PANEL_WIDTH, MAX_PANEL_SIZE);
        self.editor_window = self.editor_window.cleaned();
        self.mixer_window = self.mixer_window.cleaned();
        self.metronome_db = self.metronome_db.clamp(MIN_VOLUME_DB, MAX_VOLUME_DB);
        self
    }

    pub fn remember_project(&mut self, folder: &Path) {
        self.recent.retain(|recent| recent != folder);
        self.recent.insert(0, folder.to_path_buf());
        self.recent.truncate(MAX_RECENT);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recent_projects_are_unique_and_limited() {
        let mut settings = Settings::default();
        for index in 0..10 {
            settings.remember_project(Path::new(&format!("/p{index}")));
        }
        settings.remember_project(Path::new("/p8"));

        assert_eq!(settings.recent.len(), MAX_RECENT);
        assert_eq!(settings.recent[0], Path::new("/p8"));
        assert_eq!(settings.recent[1], Path::new("/p9"));
    }

    #[test]
    fn a_missing_or_damaged_file_gives_the_defaults() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("settings.json");
        assert_eq!(Settings::load(&path), Settings::default());

        std::fs::write(&path, "{ roto").unwrap();
        assert_eq!(Settings::load(&path), Settings::default());
    }

    #[test]
    fn a_strange_value_does_not_lose_the_others() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("settings.json");
        let file = r#"{ "theme": "purple", "latencyMs": 30, "snapTo": "bar", "new": 1 }"#;
        std::fs::write(&path, file).unwrap();

        let expected = Settings {
            latency_ms: 30,
            snap_to: SnapStep::Bar,
            ..Settings::default()
        };
        assert_eq!(Settings::load(&path), expected);
    }

    #[test]
    fn panels_are_moved_and_keep_a_reasonable_size() {
        let change =
            serde_json::from_str(r#"{ "editorPlace": "right", "sidePanelWidth": 3 }"#).unwrap();
        let expected = Settings {
            editor_place: PanelPlace::Right,
            side_panel_width: MIN_SIDE_PANEL_WIDTH,
            ..Settings::default()
        };
        assert_eq!(Settings::default().with(change), expected);
    }

    #[test]
    fn the_window_of_a_panel_is_remembered() {
        let change = r#"{ "mixerWindow": { "detached": true, "width": 1, "height": 700 } }"#;
        let expected = Settings {
            mixer_window: PanelWindow {
                detached: true,
                width: MIN_WINDOW_WIDTH,
                height: 700,
            },
            ..Settings::default()
        };
        let changes = serde_json::from_str(change).unwrap();
        assert_eq!(Settings::default().with(changes), expected);
    }

    #[test]
    fn a_change_keeps_everything_else() {
        let settings = Settings {
            metronome_db: -7.3,
            count_in: true,
            ..Settings::default()
        };
        let change = serde_json::from_str(r#"{ "latencyMs": 9000 }"#).unwrap();
        let expected = Settings {
            latency_ms: MAX_LATENCY_MS,
            ..settings.clone()
        };
        assert_eq!(settings.with(change), expected);
    }
}
