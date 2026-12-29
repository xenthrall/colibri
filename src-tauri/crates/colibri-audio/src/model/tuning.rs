//! How a sung voice is brought to the notes of the song. The recording stays
//! as it is: [`crate::engine::tuning`] does the work while mixing.

use serde::{Deserialize, Serialize};

use crate::model::effects::limit;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Tuning {
    pub enabled: bool,
    /// How close each note gets to the right one, from 0 to 1.
    pub amount: f32,
    /// From 0, which follows each note calmly and keeps its vibrato, to 1,
    /// which leaves it completely still.
    pub quickness: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TuningPreset {
    Natural,
    Marked,
    Robot,
}

impl Default for Tuning {
    fn default() -> Self {
        let mut natural = TuningPreset::Natural.tuning();
        natural.enabled = false;
        natural
    }
}

impl Tuning {
    pub fn limited(self) -> Self {
        Self {
            enabled: self.enabled,
            amount: limit(self.amount, 0.0..=1.0),
            quickness: limit(self.quickness, 0.0..=1.0),
        }
    }

    /// Whether anything would sound different.
    pub fn is_heard(self) -> bool {
        self.enabled && self.amount > 0.0
    }
}

impl TuningPreset {
    pub const ALL: [Self; 3] = [Self::Natural, Self::Marked, Self::Robot];

    pub fn tuning(self) -> Tuning {
        let (amount, quickness) = match self {
            TuningPreset::Natural => (0.8, 0.4),
            TuningPreset::Marked => (1.0, 0.7),
            TuningPreset::Robot => (1.0, 1.0),
        };
        Tuning {
            enabled: true,
            amount,
            quickness,
        }
    }
}
