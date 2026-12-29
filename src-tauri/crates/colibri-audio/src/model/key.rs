//! The key of a song: which notes belong together. It guides the
//! editor, and the voices that are brought into tune.

use serde::{Deserialize, Serialize};

use crate::{Error, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Key {
    /// Semitones above C, from 0 to 11.
    pub root: u8,
    pub scale: Scale,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Scale {
    Major,
    Minor,
    HarmonicMinor,
    Dorian,
    MajorPentatonic,
    MinorPentatonic,
    Blues,
}

impl Key {
    pub fn check(self) -> Result<()> {
        if self.root < 12 {
            Ok(())
        } else {
            Err(Error::Invalid("Esa tonalidad no existe."))
        }
    }

    pub fn has(self, pitch: i32) -> bool {
        let step = (pitch - i32::from(self.root)).rem_euclid(12);
        self.scale.steps().contains(&step)
    }
}

impl Scale {
    /// Semitones above the root. The same as `SCALES` in `notes.ts`.
    fn steps(self) -> &'static [i32] {
        match self {
            Scale::Major => &[0, 2, 4, 5, 7, 9, 11],
            Scale::Minor => &[0, 2, 3, 5, 7, 8, 10],
            Scale::HarmonicMinor => &[0, 2, 3, 5, 7, 8, 11],
            Scale::Dorian => &[0, 2, 3, 5, 7, 9, 10],
            Scale::MajorPentatonic => &[0, 2, 4, 7, 9],
            Scale::MinorPentatonic => &[0, 3, 5, 7, 10],
            Scale::Blues => &[0, 3, 5, 6, 7, 10],
        }
    }
}
