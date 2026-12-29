//! Settings of the guitar. The recordings and how they are played are in
//! [`crate::instruments::guitar`].

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Guitar {
    /// Which guitar it is. Each one has its own recordings.
    pub preset: GuitarPreset,
    /// From 0 (velvety) to 1 (brilliant). In the middle, as it was recorded.
    pub brightness: f32,
    /// How much the volume depends on the strength of each note, from 0 to 1.
    pub dynamics: f32,
    /// Seconds a string rings after its note ends.
    pub release: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GuitarPreset {
    Steel,
    Nylon,
    Jazz,
}

impl GuitarPreset {
    pub const ALL: [GuitarPreset; 3] =
        [GuitarPreset::Steel, GuitarPreset::Nylon, GuitarPreset::Jazz];

    pub fn guitar(self) -> Guitar {
        Guitar {
            preset: self,
            brightness: 0.5,
            dynamics: 0.5,
            release: 0.25,
        }
    }
}

impl Guitar {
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
