//! Preferences of this computer, not of a project.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::model::edit::{MAX_VOLUME_DB, MIN_VOLUME_DB};

const MAX_RECENT: usize = 6;
const MAX_LATENCY_MS: i32 = 500;
const MIN_PANEL_HEIGHT: u32 = 200;
const MAX_PANEL_HEIGHT: u32 = 2_000;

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
    pub track_size: TrackSize,
    /// Height of the lower panel, in pixels.
    pub panel_height: u32,
    /// Folders of the last projects, the newest first.
    pub recent: Vec<PathBuf>,
}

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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TrackSize {
    Compact,
    Normal,
    Large,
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
            track_size: TrackSize::Normal,
            panel_height: 380,
            recent: Vec::new(),
        }
    }
}

impl Settings {
    /// Preferences are never worth an error: if they cannot be read, the
    /// default ones are used.
    pub fn load(path: &Path) -> Self {
        std::fs::read(path)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Self>(&bytes).ok())
            .unwrap_or_default()
            .cleaned()
    }

    pub fn cleaned(mut self) -> Self {
        self.latency_ms = self.latency_ms.clamp(-MAX_LATENCY_MS, MAX_LATENCY_MS);
        // The interface also keeps it inside the window.
        self.panel_height = self.panel_height.clamp(MIN_PANEL_HEIGHT, MAX_PANEL_HEIGHT);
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
}
