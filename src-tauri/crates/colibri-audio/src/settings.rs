//! Preferences of this computer, not of a project.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

const MAX_RECENT: usize = 6;
const MAX_LATENCY_MS: i32 = 500;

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
    pub snap: bool,
    /// Folders of the last projects, the newest first.
    pub recent: Vec<PathBuf>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            input_device: None,
            latency_ms: 0,
            count_in: false,
            monitoring: false,
            snap: true,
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
