//! Patterns: short groups of notes that clips repeat along the timeline.
//!
//! Notes have pitch and length although the drum machine ignores the latter,
//! so a melodic instrument can use the same patterns.

use serde::{Deserialize, Serialize};

use crate::model::instrument::DrumSound;
use crate::model::strumming::Strumming;
use crate::model::tempo::{MAX_BEATS, TICKS_PER_QUARTER, TICKS_PER_STEP, Tempo};
use crate::{Error, Result};

pub type PatternId = u64;

pub const MAX_SWING: u8 = 100;
pub const MAX_VELOCITY: u8 = 127;
pub const MAX_PITCH: u8 = 127;
/// Hits in one step.
pub const MAX_HITS: u8 = 4;
/// Far beyond what a person writes; it protects from a damaged file.
const MAX_NOTES: usize = 5_000;
/// Eight of the longest bars.
const MAX_END: u64 = 8 * (MAX_BEATS as u64 * 2) * TICKS_PER_QUARTER;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Pattern {
    pub id: PatternId,
    pub name: String,
    pub kind: PatternKind,
    /// 1, 2, 4 or 8. The length in ticks depends on the time signature.
    pub bars: u32,
    /// Delay of every second sixteenth: 0 is straight and 100 is a triplet.
    pub swing: u8,
    pub notes: Vec<Note>,
    /// Only in a pattern of chords, which has no notes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strumming: Option<Strumming>,
}

/// In a drum pattern the pitch chooses a sound; in a melody it is a note. That
/// is why one never plays in the instrument of the other. Chords are played by
/// the same instruments as melodies.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PatternKind {
    Drums,
    Melody,
    Chords,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Note {
    /// Ticks from the beginning of the pattern, without swing.
    pub start: u64,
    pub length: u64,
    pub pitch: u8,
    /// From 1 (barely heard) to 127.
    pub velocity: u8,
}

impl Pattern {
    pub fn new(id: PatternId, name: String, kind: PatternKind) -> Self {
        let strumming = (kind == PatternKind::Chords).then(Strumming::default);
        Self {
            id,
            name,
            kind,
            // The usual length of a progression.
            bars: if strumming.is_some() { 4 } else { 1 },
            swing: 0,
            notes: Vec::new(),
            strumming,
        }
    }

    pub fn length(&self, tempo: Tempo) -> u64 {
        u64::from(self.bars) * tempo.ticks_per_bar()
    }

    pub fn check_bars(bars: u32) -> Result<()> {
        if matches!(bars, 1 | 2 | 4 | 8) {
            Ok(())
        } else {
            Err(Error::Invalid("Un patrón dura 1, 2, 4 u 8 compases."))
        }
    }

    /// Refuses what a file edited by hand could say.
    pub fn check(&self) -> Result<()> {
        Self::check_bars(self.bars)?;
        if (self.kind == PatternKind::Chords) != self.strumming.is_some() {
            return Err(Error::Invalid("El archivo del proyecto está dañado."));
        }
        self.strumming.as_ref().map_or(Ok(()), Strumming::check)
    }

    /// Turns a step on with some velocity, or off with 0.
    pub fn set_step(&mut self, sound: DrumSound, step: u32, velocity: u8) {
        self.set_roll(sound, step, velocity, 1);
    }

    /// A step with several hits, equally spaced.
    pub fn set_roll(&mut self, sound: DrumSound, step: u32, velocity: u8, hits: u8) {
        let start = u64::from(step) * TICKS_PER_STEP;
        let inside = start..start + TICKS_PER_STEP;
        let pitch = sound.pitch();
        self.notes
            .retain(|note| !inside.contains(&note.start) || note.pitch != pitch);
        if velocity > 0 {
            let length = TICKS_PER_STEP / u64::from(hits.clamp(1, MAX_HITS));
            for start in inside.step_by(length as usize) {
                self.notes.push(Note {
                    start,
                    length,
                    pitch,
                    velocity: velocity.min(MAX_VELOCITY),
                });
            }
            self.notes.sort_by_key(|note| (note.start, note.pitch));
        }
    }

    /// Replaces every note. Of two in the same place, the last one stays.
    pub fn set_notes(&mut self, notes: &[Note]) -> Result<()> {
        if notes.len() > MAX_NOTES {
            return Err(Error::Invalid("Son demasiadas notas para un patrón."));
        }
        let mut kept: Vec<Note> = Vec::with_capacity(notes.len());
        for &note in notes {
            let end = note.start.saturating_add(note.length);
            if note.length == 0 || end > MAX_END || note.pitch > MAX_PITCH {
                return Err(Error::Invalid("Esa nota queda fuera del patrón."));
            }
            kept.push(Note {
                velocity: note.velocity.clamp(1, MAX_VELOCITY),
                ..note
            });
        }
        // Stable, so the last one of each place is still the last.
        kept.sort_by_key(|note| (note.start, note.pitch));
        kept.reverse();
        kept.dedup_by_key(|note| (note.start, note.pitch));
        kept.reverse();
        self.notes = kept;
        Ok(())
    }

    /// When a note really sounds. Each eighth is stretched like a rubber band:
    /// its middle arrives late and its ends do not move.
    pub fn swung(&self, tick: u64) -> u64 {
        const EIGHTH: u64 = 2 * TICKS_PER_STEP;
        let delay = TICKS_PER_STEP / 3 * u64::from(self.swing) / u64::from(MAX_SWING);
        let middle = TICKS_PER_STEP + delay;
        let (eighth, inside) = (tick / EIGHTH * EIGHTH, tick % EIGHTH);
        eighth
            + if inside <= TICKS_PER_STEP {
                inside * middle / TICKS_PER_STEP
            } else {
                middle + (inside - TICKS_PER_STEP) * (EIGHTH - middle) / TICKS_PER_STEP
            }
    }

    /// The opposite: where to write a note so that it sounds at `tick`.
    pub fn unswung(&self, tick: u64) -> u64 {
        const EIGHTH: u64 = 2 * TICKS_PER_STEP;
        let eighth = tick / EIGHTH * EIGHTH;
        // The rubber band never goes back, so the first place that reaches the
        // tick is the one.
        let places: Vec<u64> = (eighth..eighth + EIGHTH).collect();
        eighth + places.partition_point(|place| self.swung(*place) < tick) as u64
    }
}

/// Rhythms and melodies to start from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ExamplePattern {
    Pop,
    Ballad,
    HipHop,
    Rock,
    Funk,
    RimBallad,
    Jazz,
    /// A bar that leads to another part, going down the toms.
    TomFill,
    Chords,
    Arpeggio,
    BassLine,
}

impl ExamplePattern {
    pub fn create(self, id: PatternId) -> Pattern {
        match self {
            ExamplePattern::Chords | ExamplePattern::Arpeggio | ExamplePattern::BassLine => {
                self.create_melody(id)
            }
            _ => self.create_rhythm(id),
        }
    }

    /// The three share the same four chords, so they can sound together.
    fn create_melody(self, id: PatternId) -> Pattern {
        // La menor, fa, do and sol, from the lowest note to the highest.
        const CHORDS: [[u8; 4]; 4] = [
            [57, 60, 64, 69],
            [53, 60, 65, 69],
            [55, 60, 64, 67],
            [55, 59, 62, 67],
        ];
        const ROOTS: [u8; 4] = [45, 41, 48, 43];
        const BAR: u64 = 16;

        // Position and length in steps.
        let mut notes = Vec::new();
        let mut add = |step: u64, steps: u64, pitch, velocity| {
            notes.push(Note {
                start: step * TICKS_PER_STEP,
                length: steps * TICKS_PER_STEP,
                pitch,
                velocity,
            });
        };
        let name = match self {
            ExamplePattern::Arpeggio => {
                for (bar, chord) in (0..).zip(CHORDS) {
                    for (step, index) in (0..8).zip([0, 1, 2, 3, 2, 1, 2, 3]) {
                        let velocity = if step % 4 == 0 { 105 } else { 82 };
                        add(bar * BAR + step * 2, 2, chord[index] + 12, velocity);
                    }
                }
                "Arpegio"
            }
            ExamplePattern::BassLine => {
                for (bar, root) in (0..).zip(ROOTS) {
                    let line = [
                        (0, 3, 0),
                        (3, 3, 0),
                        (6, 2, 12),
                        (8, 3, 0),
                        (12, 2, 7),
                        (14, 2, 12),
                    ];
                    for (step, steps, interval) in line {
                        let velocity = if step == 0 { 112 } else { 92 };
                        add(bar * BAR + step, steps, root + interval, velocity);
                    }
                }
                "Línea de bajo"
            }
            _ => {
                for (bar, chord) in (0..).zip(CHORDS) {
                    for pitch in chord {
                        add(bar * BAR, BAR, pitch, 88);
                    }
                }
                "Acordes"
            }
        };
        Pattern {
            bars: 4,
            notes,
            ..Pattern::new(id, name.into(), PatternKind::Melody)
        }
    }

    fn create_rhythm(self, id: PatternId) -> Pattern {
        use DrumSound::{
            Clap, ClosedHat, HighTom, Kick, LowTom, MidTom, OpenHat, Ride, Rim, Snare,
        };

        // One character per sixteenth: `X` strong, `x` normal, `o` soft and `g`
        // almost nothing, what a drummer plays without thinking.
        let (name, swing, rows): (_, _, &[(DrumSound, &str)]) = match self {
            ExamplePattern::Pop => (
                "Pop",
                0,
                &[
                    (Kick, "X.....x.X......."),
                    (Snare, "....X.......X..."),
                    (Clap, "............x..."),
                    (ClosedHat, "x.o.x.o.x.o.x..."),
                    (OpenHat, "..............x."),
                ],
            ),
            ExamplePattern::Ballad => (
                "Balada",
                0,
                &[
                    (Kick, "X.........x....."),
                    (Snare, "........X......."),
                    (ClosedHat, "x.o.o.o.x.o.o.o."),
                ],
            ),
            ExamplePattern::Rock => (
                "Rock",
                0,
                &[
                    (Kick, "X.....x.X.x.....X.....x.X......x"),
                    (Snare, "....X.......X.......X..g....X.g."),
                    (ClosedHat, "x.o.x.o.x.o.x.o.x.o.x.o.x.o.x..."),
                    (OpenHat, "..............................x."),
                ],
            ),
            ExamplePattern::Funk => (
                "Funk",
                15,
                &[
                    (Kick, "X.x.......x..x..X.x.......x....."),
                    (Snare, "....X..g.g..X..g....X..g.g.gX..g"),
                    (ClosedHat, "x.o.x.o.x.o.x.o.x.o.x.o.x.o.x..."),
                    (OpenHat, "..............................o."),
                ],
            ),
            ExamplePattern::RimBallad => (
                "Balada con aro",
                0,
                &[
                    (Kick, "X.....o.x.......X.....o.x.....o."),
                    (Rim, "....x.......x.......x.......x..o"),
                    (ClosedHat, "x.o.o.o.x.o.o.o.x.o.o.o.x.o.o.o."),
                ],
            ),
            // Two bars of jazz in each one: the eighths are its quarters.
            ExamplePattern::Jazz => (
                "Jazz",
                100,
                &[
                    (Kick, "o.g.g.g.o.g.g.g.o.g.g.g.o.g.g..o"),
                    (Snare, ".......g.....g.......g.o.....g.."),
                    (Ride, "o.xoo.xoo.xoo.xoo.xoo.xoo.xoo.xo"),
                    (ClosedHat, "..o...o...o...o...o...o...o...o."),
                ],
            ),
            ExamplePattern::TomFill => (
                "Redoble de toms",
                0,
                &[
                    (Kick, "X.....x.X.....x."),
                    (Snare, "....X...xX......"),
                    (HighTom, "..........xX...."),
                    (MidTom, "............xX.."),
                    (LowTom, "..............xX"),
                    (ClosedHat, "x.o.x.o........."),
                ],
            ),
            _ => (
                "Hip hop",
                55,
                &[
                    (Kick, "X..x...o..X....."),
                    (Snare, "....X..o.o..X..."),
                    (ClosedHat, "x.x.x.xox.x.x..."),
                    (OpenHat, "..............o."),
                ],
            ),
        };

        let mut pattern = Pattern {
            swing,
            bars: (rows[0].1.len() / 16) as u32,
            ..Pattern::new(id, name.into(), PatternKind::Drums)
        };
        for (sound, row) in rows {
            for (step, mark) in (0..).zip(row.chars()) {
                let velocity = match mark {
                    'X' => 120,
                    'x' => 95,
                    'o' => 50,
                    'g' => 22,
                    _ => 0,
                };
                pattern.set_step(*sound, step, velocity);
            }
        }
        pattern
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_step_is_replaced_and_removed() {
        let mut pattern = Pattern::new(1, "Prueba".into(), PatternKind::Drums);
        pattern.set_step(DrumSound::Snare, 4, 90);
        pattern.set_step(DrumSound::Snare, 4, 200);
        pattern.set_step(DrumSound::Kick, 0, 100);

        let notes: Vec<_> = pattern
            .notes
            .iter()
            .map(|note| (note.start, note.velocity))
            .collect();
        assert_eq!(notes, [(0, 100), (960, 127)]);

        pattern.set_step(DrumSound::Snare, 4, 0);
        assert_eq!(pattern.notes.len(), 1);
    }

    #[test]
    fn notes_are_ordered_and_the_last_one_wins_its_place() {
        let mut pattern = Pattern::new(1, "Prueba".into(), PatternKind::Melody);
        let note = |start, pitch, velocity| Note {
            start,
            length: 240,
            pitch,
            velocity,
        };
        let notes = [note(480, 60, 90), note(0, 64, 0), note(480, 60, 33)];
        pattern.set_notes(&notes).unwrap();
        assert_eq!(pattern.notes, [note(0, 64, 1), note(480, 60, 33)]);

        let before = pattern.clone();
        for wrong in [
            note(0, 128, 90),
            note(u64::MAX, 60, 90),
            Note {
                length: 0,
                ..note(0, 60, 90)
            },
        ] {
            assert!(pattern.set_notes(&[wrong]).is_err());
        }
        assert_eq!(pattern, before);
    }

    #[test]
    fn swing_only_delays_the_second_sixteenth() {
        let mut pattern = Pattern::new(1, "Prueba".into(), PatternKind::Drums);
        pattern.swing = 100;
        let swung: Vec<_> = (0..5).map(|step| pattern.swung(step * 240)).collect();
        assert_eq!(swung, [0, 320, 480, 800, 960]);

        // What is played over a swung beat is written on its step.
        let written: Vec<_> = swung.iter().map(|tick| pattern.unswung(*tick)).collect();
        assert_eq!(written, [0, 240, 480, 720, 960]);

        pattern.swing = 0;
        assert!((0..960).all(|tick| pattern.unswung(tick) == tick));
        assert!((0..960).all(|tick| pattern.swung(tick) == tick));
    }

    #[test]
    fn example_rhythms_fit_in_their_bars() {
        for example in [
            ExamplePattern::Pop,
            ExamplePattern::Ballad,
            ExamplePattern::HipHop,
            ExamplePattern::Rock,
            ExamplePattern::Funk,
            ExamplePattern::RimBallad,
            ExamplePattern::Jazz,
            ExamplePattern::TomFill,
        ] {
            let pattern = example.create(1);
            let end = pattern.length(Tempo::default());
            assert!(pattern.notes.len() > 8);
            assert!(pattern.notes.iter().all(|note| note.start < end));
        }
    }

    #[test]
    fn example_melodies_fit_in_their_bars() {
        for example in [
            ExamplePattern::Chords,
            ExamplePattern::Arpeggio,
            ExamplePattern::BassLine,
        ] {
            let pattern = example.create(1);
            let end = pattern.length(Tempo::default());
            assert_eq!(pattern.kind, PatternKind::Melody);
            assert!(pattern.notes.is_sorted_by_key(|note| note.start));
            assert!(pattern.notes.iter().all(|n| n.start + n.length <= end));
        }
    }
}
