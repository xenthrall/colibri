//! How a recorded voice is cleaned. The recording stays as it is:
//! [`crate::engine::cleaning`] does the work while mixing.

use serde::{Deserialize, Serialize};

use crate::model::effects::limit;

/// How much of each remedy, from 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Cleaning {
    pub enabled: bool,
    /// Removes the noise of the room, also under the voice.
    pub noise: f32,
    /// Silences what sounds between the phrases.
    pub gaps: f32,
    /// Softens each S.
    pub hiss: f32,
    /// Brings quiet phrases and loud ones closer.
    pub evenness: f32,
}

impl Default for Cleaning {
    fn default() -> Self {
        Self {
            enabled: false,
            noise: 0.0,
            gaps: 0.0,
            hiss: 0.0,
            evenness: 0.0,
        }
    }
}

impl Cleaning {
    /// A good beginning for almost any voice.
    pub const IMPROVED: Self = Self {
        enabled: true,
        noise: 0.8,
        gaps: 0.8,
        hiss: 0.5,
        evenness: 0.5,
    };

    pub fn limited(self) -> Self {
        let amount = |value| limit(value, 0.0..=1.0);
        Self {
            enabled: self.enabled,
            noise: amount(self.noise),
            gaps: amount(self.gaps),
            hiss: amount(self.hiss),
            evenness: amount(self.evenness),
        }
    }

    /// Whether anything would sound different.
    pub fn is_heard(self) -> bool {
        let most = self.noise.max(self.gaps).max(self.hiss).max(self.evenness);
        self.enabled && most > 0.0
    }
}
