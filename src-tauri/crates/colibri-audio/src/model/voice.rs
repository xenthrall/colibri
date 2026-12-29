//! How the voice of an audio track is changed. The recording stays as it is:
//! [`crate::engine::voice`] turns it into another voice while mixing.

use serde::{Deserialize, Serialize};

use crate::model::effects::limit;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct VoiceChange {
    pub enabled: bool,
    /// Semitones up or down.
    pub pitch: f32,
    /// Where the resonances of the mouth and the throat go, as a proportion:
    /// above 1 they are those of a smaller person.
    pub timbre: f32,
    /// Breath added to the voice, from 0 to 1.
    pub air: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum VoicePreset {
    Feminine,
    /// An exact octave, so it stays in tune with the song.
    HighFeminine,
    Deep,
    Child,
}

impl Default for VoiceChange {
    fn default() -> Self {
        Self {
            enabled: false,
            pitch: 0.0,
            timbre: 1.0,
            air: 0.0,
        }
    }
}

impl VoiceChange {
    pub fn limited(self) -> Self {
        Self {
            enabled: self.enabled,
            pitch: limit(self.pitch, -12.0..=12.0),
            timbre: limit(self.timbre, 0.7..=1.4),
            air: limit(self.air, 0.0..=1.0),
        }
    }

    /// Whether anything would sound different.
    pub fn is_heard(self) -> bool {
        self.enabled && (self.pitch != 0.0 || self.timbre != 1.0 || self.air != 0.0)
    }

    /// Out of what is turned off, nothing is heard.
    pub fn heard(self) -> Self {
        if self.is_heard() {
            self.limited()
        } else {
            Self::default()
        }
    }
}

impl VoicePreset {
    pub const ALL: [Self; 4] = [Self::Feminine, Self::HighFeminine, Self::Deep, Self::Child];

    pub fn voice(self) -> VoiceChange {
        let (pitch, timbre, air) = match self {
            VoicePreset::Feminine => (9.0, 1.17, 0.3),
            VoicePreset::HighFeminine => (12.0, 1.2, 0.3),
            VoicePreset::Deep => (-4.0, 0.88, 0.0),
            VoicePreset::Child => (12.0, 1.35, 0.1),
        };
        VoiceChange {
            enabled: true,
            pitch,
            timbre,
            air,
        }
    }
}
