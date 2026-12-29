//! The singers that accompany the voice of an audio track. There is only one
//! recording: [`crate::engine::choir`] sings it again while mixing.

use serde::{Deserialize, Serialize};

use crate::model::effects::limit;

/// How loud each singer is, from 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Choir {
    pub enabled: bool,
    /// Two that sing the same, never exactly at the same time.
    pub doubles: f32,
    /// A third above, within the key of the song.
    pub above: f32,
    /// A third below, within the key of the song.
    pub below: f32,
    /// An octave below.
    pub octave: f32,
    /// How far to the sides they are, from 0 to 1.
    pub width: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ChoirPreset {
    Doubles,
    Harmony,
    Deep,
    Full,
}

impl Default for Choir {
    fn default() -> Self {
        let mut doubles = ChoirPreset::Doubles.choir();
        doubles.enabled = false;
        doubles
    }
}

impl Choir {
    pub fn limited(self) -> Self {
        let amount = |value| limit(value, 0.0..=1.0);
        Self {
            enabled: self.enabled,
            doubles: amount(self.doubles),
            above: amount(self.above),
            below: amount(self.below),
            octave: amount(self.octave),
            width: amount(self.width),
        }
    }

    /// Whether anyone sings.
    pub fn is_heard(self) -> bool {
        let singers = [self.doubles, self.above, self.below, self.octave];
        self.enabled && singers.iter().any(|volume| *volume > 0.0)
    }
}

impl ChoirPreset {
    pub const ALL: [Self; 4] = [Self::Doubles, Self::Harmony, Self::Deep, Self::Full];

    pub fn choir(self) -> Choir {
        let (doubles, above, below, octave, width) = match self {
            ChoirPreset::Doubles => (0.6, 0.0, 0.0, 0.0, 0.8),
            ChoirPreset::Harmony => (0.0, 0.6, 0.0, 0.0, 0.4),
            ChoirPreset::Deep => (0.3, 0.0, 0.0, 0.6, 0.6),
            ChoirPreset::Full => (0.5, 0.5, 0.5, 0.3, 1.0),
        };
        Choir {
            enabled: true,
            doubles,
            above,
            below,
            octave,
            width,
        }
    }
}
