//! What a pattern of chords says: which ones, when, and how the hand moves.
//! Turning it into notes is the work of [`crate::engine::strum`].

use serde::{Deserialize, Serialize};

use crate::model::tempo::{MAX_BEATS, TICKS_PER_STEP};
use crate::{Error, Result};

const MAX_CAPO: u8 = 7;
const MAX_CHORDS: usize = 512;
/// The steps of the longest bar.
const MAX_STROKES: usize = MAX_BEATS as usize * 8;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Strumming {
    /// In order. Each one lasts until the next.
    pub chords: Vec<PlacedChord>,
    /// One for each sixteenth of a bar, and the same in every bar. If the bar is
    /// longer, the rest is silent; if it is shorter, what is left waits.
    pub strokes: Vec<Stroke>,
    /// The fret where the capo is, or 0. It changes the shapes, not the chords.
    pub capo: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlacedChord {
    /// Ticks from the beginning of the pattern.
    pub start: u64,
    pub chord: Chord,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Chord {
    /// Semitones above C, from 0 to 11.
    pub root: u8,
    pub kind: ChordKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ChordKind {
    Major,
    Minor,
    Seventh,
    MajorSeventh,
    MinorSeventh,
    Sus2,
    Sus4,
    Sixth,
    AddNinth,
    Power,
    Diminished,
    HalfDiminished,
    Augmented,
}

/// What the right hand does in a step.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Stroke {
    /// Nothing: what was sounding goes on.
    Rest,
    Down,
    Up,
    /// All the strings, with the hand resting on them.
    Muted,
    /// The lowest string of the chord.
    Bass,
    /// One string, counted as guitarists do: the first is the thinnest.
    Third,
    Second,
    First,
}

impl Default for Strumming {
    /// A rhythm for almost any song, waiting for its chords.
    fn default() -> Self {
        use Stroke::{Down, Rest, Up};
        let eighths = [Down, Rest, Down, Up, Rest, Up, Down, Up];
        Self {
            chords: Vec::new(),
            strokes: eighths.into_iter().flat_map(|one| [one, Rest]).collect(),
            capo: 0,
        }
    }
}

impl Strumming {
    /// In order and with only one chord in each place: the last one.
    pub fn tidy(mut self) -> Result<Self> {
        self.chords.reverse();
        self.chords.sort_by_key(|placed| placed.start);
        self.chords.dedup_by_key(|placed| placed.start);
        self.check()?;
        Ok(self)
    }

    /// Also protects from project files edited by hand.
    pub fn check(&self) -> Result<()> {
        let valid = self.capo <= MAX_CAPO
            && self.chords.len() <= MAX_CHORDS
            && self.strokes.len() <= MAX_STROKES
            && self.chords.is_sorted_by(|a, b| a.start < b.start)
            && self.chords.iter().all(|placed| {
                placed.chord.root < 12 && placed.start.is_multiple_of(TICKS_PER_STEP)
            });
        if valid {
            Ok(())
        } else {
            Err(Error::Invalid("Esos acordes no son válidos."))
        }
    }

    /// The chord that sounds at a tick, and when it ends if another follows.
    pub fn chord_at(&self, tick: u64) -> Option<(Chord, Option<u64>)> {
        let next = self.chords.partition_point(|placed| placed.start <= tick);
        let current = self.chords.get(next.checked_sub(1)?)?;
        let end = self.chords.get(next).map(|placed| placed.start);
        Some((current.chord, end))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn placed(start: u64, root: u8) -> PlacedChord {
        let kind = ChordKind::Major;
        PlacedChord {
            start,
            chord: Chord { root, kind },
        }
    }

    #[test]
    fn chords_are_ordered_and_the_last_of_each_place_stays() {
        let strumming = Strumming {
            chords: vec![placed(960, 1), placed(0, 2), placed(960, 3)],
            ..Strumming::default()
        };
        let tidy = strumming.tidy().unwrap();
        assert_eq!(tidy.chords, [placed(0, 2), placed(960, 3)]);
        assert_eq!(tidy.chord_at(959), Some((placed(0, 2).chord, Some(960))));
        assert_eq!(tidy.chord_at(5_000), Some((placed(0, 3).chord, None)));
    }

    #[test]
    fn impossible_values_are_refused() {
        let with = |chords, capo| Strumming {
            chords,
            capo,
            ..Strumming::default()
        };
        assert!(with(vec![placed(0, 12)], 0).tidy().is_err());
        assert!(with(vec![placed(7, 0)], 0).tidy().is_err());
        assert!(with(vec![], 8).tidy().is_err());
        assert_eq!(with(vec![placed(960, 0)], 0).chord_at(0), None);
    }
}
