//! Settings of the piano. The recordings and how they are played are in
//! [`crate::instruments::piano`].

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Piano {
    /// Where the settings started from. Only to show its name.
    pub preset: PianoPreset,
    /// From 0 (velvety) to 1 (brilliant). In the middle, as it was recorded.
    pub brightness: f32,
    /// How much the volume depends on the strength of each note, from 0 to 1.
    pub dynamics: f32,
    /// Seconds a string rings after its key is released.
    pub release: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PianoPreset {
    Concert,
    Intimate,
    Bright,
}

impl PianoPreset {
    pub const ALL: [PianoPreset; 3] = [
        PianoPreset::Concert,
        PianoPreset::Intimate,
        PianoPreset::Bright,
    ];

    pub fn piano(self) -> Piano {
        let (brightness, dynamics, release) = match self {
            PianoPreset::Concert => (0.5, 0.5, 0.25),
            PianoPreset::Intimate => (0.1, 0.35, 0.45),
            PianoPreset::Bright => (0.9, 0.4, 0.2),
        };
        Piano {
            preset: self,
            brightness,
            dynamics,
            release,
        }
    }
}

impl Piano {
    /// Every value inside what the sound can use.
    pub fn limited(self) -> Self {
        Self {
            brightness: self.brightness.clamp(0.0, 1.0),
            dynamics: self.dynamics.clamp(0.0, 1.0),
            release: self.release.clamp(0.05, 3.0),
            ..self
        }
    }
}
