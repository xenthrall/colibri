//! The project model. Editing is non-destructive: a clip only points at a
//! region of a source file, and the file itself is never modified.
//!
//! Every position and length is a whole number of samples (frames, when the
//! source has several channels) at the project's sample rate.

use serde::{Deserialize, Serialize};

use crate::{Error, Result};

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
    pub clips: Vec<Clip>,
}

/// Colors are stored by name; the interface decides the exact shade.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TrackColor {
    Gold,
    Sky,
    Tangerine,
    Leaf,
    Teal,
    Lime,
}

impl TrackColor {
    pub const ALL: [TrackColor; 6] = [
        TrackColor::Gold,
        TrackColor::Sky,
        TrackColor::Tangerine,
        TrackColor::Leaf,
        TrackColor::Teal,
        TrackColor::Lime,
    ];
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
    #[serde(default)]
    pub fade_in: Fade,
    #[serde(default)]
    pub fade_out: Fade,
}

/// A straight ramp between silence and full volume.
///
/// When a clip is divided in the middle of a fade, each half keeps its part of
/// the same ramp. `skipped` is the piece of the ramp that fell outside.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Fade {
    pub length: u64,
    #[serde(default)]
    pub skipped: u64,
}

impl Fade {
    pub fn new(length: u64) -> Self {
        Self { length, skipped: 0 }
    }

    /// Volume at `distance` samples from the edge of the clip.
    pub fn gain(self, distance: u64) -> f32 {
        let position = distance + self.skipped;
        if position >= self.length {
            1.0
        } else {
            position as f32 / self.length as f32
        }
    }

    /// What is left of the fade after removing `samples` from its edge.
    pub fn cut(self, samples: u64) -> Self {
        let skipped = self.skipped + samples;
        if skipped < self.length {
            Self { skipped, ..self }
        } else {
            Self::default()
        }
    }

    /// The same visible fade starting from silence, never longer than `max`.
    pub fn restart(self, max: u64) -> Self {
        Self::new((self.length - self.skipped.min(self.length)).min(max))
    }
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

    /// Volume of the fades at a position counted from the clip's start.
    pub fn fade_gain(&self, position: u64) -> f32 {
        self.fade_in.gain(position) * self.fade_out.gain(self.length - position)
    }
}

impl Project {
    /// Position where the last clip ends, or 0 in an empty project.
    pub fn length(&self) -> u64 {
        self.clips().map(Clip::timeline_end).max().unwrap_or(0)
    }

    pub fn clips(&self) -> impl Iterator<Item = &Clip> {
        self.tracks.iter().flat_map(|track| &track.clips)
    }

    pub fn track_mut(&mut self, id: TrackId) -> Result<&mut Track> {
        self.tracks
            .iter_mut()
            .find(|track| track.id == id)
            .ok_or(Error::UnknownTrack)
    }

    pub fn clip_mut(&mut self, id: ClipId) -> Result<&mut Clip> {
        self.tracks
            .iter_mut()
            .flat_map(|track| &mut track.clips)
            .find(|clip| clip.id == id)
            .ok_or(Error::UnknownClip)
    }

    pub fn next_clip_id(&self) -> ClipId {
        self.clips().map(|clip| clip.id).max().unwrap_or(0) + 1
    }

    /// Adds an empty track with the next color and returns its id.
    pub fn add_track(&mut self, name: Option<String>) -> TrackId {
        let id = self.tracks.iter().map(|track| track.id).max().unwrap_or(0) + 1;
        self.tracks.push(Track {
            id,
            name: name.unwrap_or_else(|| format!("Pista {id}")),
            color: TrackColor::ALL[(id as usize - 1) % TrackColor::ALL.len()],
            volume_db: 0.0,
            pan: 0.0,
            muted: false,
            soloed: false,
            clips: Vec::new(),
        });
        id
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing;

    #[test]
    fn length_is_the_end_of_the_last_clip() {
        assert_eq!(testing::project().length(), 300);
    }

    #[test]
    fn empty_project_has_no_length() {
        let project = Project {
            tracks: Vec::new(),
            ..testing::project()
        };

        assert_eq!(project.length(), 0);
    }

    #[test]
    fn a_cut_fade_continues_the_same_ramp() {
        let fade = Fade::new(100);

        assert_eq!(fade.cut(30).gain(10), fade.gain(40));
        assert_eq!(fade.cut(100), Fade::default());
        assert_eq!(fade.cut(30).restart(500), Fade::new(70));
        assert_eq!(fade.restart(20), Fade::new(20));
    }
}
