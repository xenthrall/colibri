//! The project model. Editing is non-destructive: a clip only points at a
//! region of a source file, and the file itself is never modified.
//!
//! Every position and length is a whole number of samples (frames, when the
//! source has several channels) at the project's sample rate.

use serde::{Deserialize, Serialize};

pub type ClipId = u64;
pub type TrackId = u64;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    pub name: String,
    pub sample_rate: u32,
    pub tracks: Vec<Track>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Track {
    pub id: TrackId,
    pub name: String,
    pub color: TrackColor,
    pub volume_db: f32,
    /// -1.0 is fully left, 0.0 is the center and 1.0 is fully right.
    pub pan: f32,
    pub muted: bool,
    pub soloed: bool,
    pub armed: bool,
    pub clips: Vec<Clip>,
}

/// Colors are stored by name; the interface decides the exact shade.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TrackColor {
    Gold,
    Sky,
    Leaf,
    Teal,
    Tangerine,
    Lime,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Clip {
    pub id: ClipId,
    /// File name of the source inside the project's `audio/` folder.
    pub source: String,
    /// Where the clip starts on the timeline.
    pub timeline_start: u64,
    /// First sample of the source that is heard.
    pub source_start: u64,
    pub length: u64,
    pub fade_in: u64,
    pub fade_out: u64,
}

impl Clip {
    /// First timeline position after the clip.
    pub fn timeline_end(&self) -> u64 {
        self.timeline_start + self.length
    }

    /// First source position after the region used by the clip.
    pub fn source_end(&self) -> u64 {
        self.source_start + self.length
    }
}

impl Project {
    /// Position where the last clip ends, or 0 in an empty project.
    pub fn length(&self) -> u64 {
        self.tracks
            .iter()
            .flat_map(|track| &track.clips)
            .map(Clip::timeline_end)
            .max()
            .unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo;

    #[test]
    fn length_is_the_end_of_the_last_clip() {
        let mut project = demo::project();
        let expected = project.tracks[0].clips[0].timeline_start + 90_000_000;
        project.tracks[0].clips[0].length = 90_000_000;

        assert_eq!(project.length(), expected);
    }

    #[test]
    fn empty_project_has_no_length() {
        let project = Project {
            name: "Vacío".into(),
            sample_rate: 44_100,
            tracks: Vec::new(),
        };

        assert_eq!(project.length(), 0);
    }

    #[test]
    fn json_round_trip_keeps_the_project_identical() {
        let project = demo::project();

        let json = serde_json::to_string(&project).unwrap();
        let restored: Project = serde_json::from_str(&json).unwrap();

        assert_eq!(restored, project);
        assert!(json.contains("\"timelineStart\""));
    }
}
