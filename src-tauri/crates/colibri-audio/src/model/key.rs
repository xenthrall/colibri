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
            Err(Error::InvalidKey)
        }
    }

    pub fn has(self, pitch: i32) -> bool {
        let step = (pitch - i32::from(self.root)).rem_euclid(12);
        self.scale.steps().contains(&step)
    }

    /// The note that sounds together with this one, a third above or below.
    /// From a note out of the key, the one of its closest neighbor below.
    pub fn third(self, pitch: i32, up: bool) -> i32 {
        let steps = self.scale.complete().steps();
        let has = |pitch: &i32| steps.contains(&(pitch - i32::from(self.root)).rem_euclid(12));
        let start = (0..12).map(|down| pitch - down).find(has).unwrap_or(pitch);
        let direction = if up { 1 } else { -1 };
        let mut others = (1..12).map(|away| start + direction * away).filter(has);
        others.nth(1).unwrap_or(start)
    }
}

impl Scale {
    /// The one of seven notes that it comes from: a third skips one of them.
    fn complete(self) -> Self {
        match self {
            Scale::MajorPentatonic => Scale::Major,
            Scale::MinorPentatonic | Scale::Blues => Scale::Minor,
            complete => complete,
        }
    }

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thirds_stay_in_the_key() {
        let third = |scale, pitch, up| Key { root: 9, scale }.third(pitch, up);
        // From La: Do in minor and Do sharp in major. From Si, Re in both.
        assert_eq!(third(Scale::Minor, 69, true), 72);
        assert_eq!(third(Scale::Major, 69, true), 73);
        assert_eq!(third(Scale::Minor, 71, true), 74);
        assert_eq!(third(Scale::Minor, 69, false), 65);
        assert_eq!(third(Scale::MinorPentatonic, 69, true), 72);
        assert_eq!(third(Scale::MajorPentatonic, 69, false), 66);
        // Si flat is not in the key: it is taken as a La.
        assert_eq!(third(Scale::Minor, 70, true), 72);
    }
}
