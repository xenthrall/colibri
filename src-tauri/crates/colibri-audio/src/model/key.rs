//! The key of a song: which notes belong together. It is only a guide for the
//! editor; it never changes what sounds.

use serde::{Deserialize, Serialize};

use crate::{Error, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Key {
    /// Semitones above C, from 0 to 11.
    pub root: u8,
    pub scale: Scale,
}

/// The interface knows the notes of each one.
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
}
