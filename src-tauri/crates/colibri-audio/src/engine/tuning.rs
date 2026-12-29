//! Which notes a voice sang, and how much it has to move to be in tune.
//!
//! It works on the height that [`crate::engine::pitch`] measured, in moments.
//! [`crate::engine::voice`] is what moves the voice.

use serde::Serialize;

use crate::engine::around;
use crate::engine::voice::Analysis;
use crate::model::key::Key;
use crate::model::tuning::Tuning;

/// What it costs to change from one note to another: less than this is
/// vibrato, or the way to the next one.
const NEW_NOTE: f32 = 8.0;
/// Being further than this from a note, in semitones, does not cost more.
const FARTHEST: f32 = 2.0;
/// The slowest correction looks this many moments to each side.
const CALM: f32 = 40.0;
/// The same for the singers of a choir, who are always in tune.
const HARMONY_CALM: usize = 12;
/// One of this many moments is enough to draw the voice.
const DRAWN: usize = 2;

/// A note that was sung, in moments.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SungNote {
    pub from: usize,
    pub to: usize,
    /// The one of the song that is closest to it.
    pub pitch: i32,
}

/// Semitones above the lowest `Do`, as in the notes of a pattern. The numbers
/// in between are out of tune.
pub fn semitones(frequency: f32) -> f32 {
    69.0 + 12.0 * (frequency / 440.0).log2()
}

/// The notes of a line of hertz, where 0 has no height. Without a key, every
/// semitone is a note.
pub fn notes(line: &[f32], key: Option<Key>) -> Vec<SungNote> {
    let mut found = Vec::new();
    let mut from = 0;
    for part in line.chunk_by(|a, b| (*a > 0.0) == (*b > 0.0)) {
        if part[0] > 0.0 {
            let sung: Vec<f32> = part.iter().map(|hertz| semitones(*hertz)).collect();
            find_notes(&sung, key, from, &mut found);
        }
        from += part.len();
    }
    found
}

/// Chooses a note for every moment of a phrase, so that all of them together
/// are the closest and change the least.
fn find_notes(sung: &[f32], key: Option<Key>, from: usize, found: &mut Vec<SungNote>) {
    let lowest = sung.iter().copied().fold(f32::MAX, f32::min) as i32 - 3;
    let highest = sung.iter().copied().fold(f32::MIN, f32::max) as i32 + 4;
    let choices: Vec<i32> = (lowest..=highest)
        .filter(|pitch| key.is_none_or(|key| key.has(*pitch)))
        .collect();
    let mut costs = vec![0.0_f32; choices.len()];
    // For every moment and note, whether it is cheaper to arrive from the best.
    let mut arrivals = Vec::with_capacity(sung.len());
    for sung in sung {
        let best = (0..costs.len()).min_by(|a, b| costs[*a].total_cmp(&costs[*b]));
        let best = best.unwrap_or(0);
        let least = costs[best] + NEW_NOTE;
        let changed: Vec<bool> = costs.iter().map(|cost| *cost > least).collect();
        for ((cost, changed), pitch) in costs.iter_mut().zip(&changed).zip(&choices) {
            let away = (sung - *pitch as f32).abs().min(FARTHEST);
            *cost = if *changed { least } else { *cost } + away * away;
        }
        arrivals.push((best, changed));
    }

    let last = (0..costs.len()).min_by(|a, b| costs[*a].total_cmp(&costs[*b]));
    let Some(mut chosen) = last else {
        return;
    };
    let first = found.len();
    let mut to = sung.len();
    for (moment, (best, changed)) in arrivals.iter().enumerate().rev() {
        if moment == 0 || changed[chosen] {
            found.push(SungNote {
                from: from + moment,
                to: from + to,
                pitch: choices[chosen],
            });
            to = moment;
            chosen = *best;
        }
    }
    found[first..].reverse();
}

/// What was sung in a recording, to draw it. Places are samples of it.
#[derive(Debug, Serialize)]
pub struct Singing {
    /// Samples between two values of `line`.
    pub step: usize,
    /// Hundredths of a semitone, or 0 where nothing has a height.
    pub line: Vec<i32>,
    pub notes: Vec<DrawnNote>,
}

#[derive(Debug, Serialize)]
pub struct DrawnNote {
    pub start: usize,
    pub length: usize,
    pub pitch: i32,
}

impl Singing {
    pub fn new(analysis: &Analysis, key: Option<Key>) -> Self {
        let cents = |hertz: &f32| match hertz {
            0.0 => 0,
            hertz => (semitones(*hertz) * 100.0).round() as i32,
        };
        let (line, hop) = (analysis.line(), analysis.hop());
        Self {
            step: hop * DRAWN,
            line: line.iter().step_by(DRAWN).map(cents).collect(),
            notes: notes(line, key)
                .into_iter()
                .map(|note| DrawnNote {
                    start: note.from * hop,
                    length: (note.to - note.from) * hop,
                    pitch: note.pitch,
                })
                .collect(),
        }
    }
}

/// Semitones that the voice has to move in every moment, once it has been
/// raised `shift`.
pub fn correction(line: &[f32], key: Option<Key>, shift: f32, tuning: Tuning) -> Vec<f32> {
    let calm = (1.0 - tuning.quickness) * (1.0 - tuning.quickness);
    let reach = (CALM * calm).round() as usize;
    let mut missing = vec![0.0; line.len()];
    for note in notes(line, key) {
        let place = closest(note.pitch as f32 + shift, key);
        for moment in note.from..note.to {
            let raised = semitones(line[moment]) + shift;
            missing[moment] = (place - raised) * tuning.amount;
        }
    }
    calm_phrases(line, &mut missing, reach);
    missing
}

/// Semitones that the voice has to move in every moment to sing another note
/// for each one, `goal`, without losing its vibrato.
pub fn harmony(line: &[f32], notes: &[SungNote], goal: impl Fn(i32) -> f32) -> Vec<f32> {
    let mut away = vec![0.0; line.len()];
    for note in notes {
        let goal = goal(note.pitch);
        for moment in note.from..note.to {
            away[moment] = goal - semitones(line[moment]);
        }
    }
    calm_phrases(line, &mut away, HARMONY_CALM);
    away
}

/// Every phrase on its own: silence has nothing to correct.
fn calm_phrases(line: &[f32], movement: &mut [f32], reach: usize) {
    let mut from = 0;
    for part in line.chunk_by(|a, b| (*a > 0.0) == (*b > 0.0)) {
        let to = from + part.len();
        let calmed = around(&movement[from..to], reach);
        movement[from..to].copy_from_slice(&calmed);
        from = to;
    }
}

/// The note of the song next to a place, so that a voice that was raised is
/// still in tune. Between two, the lower one.
pub fn closest(place: f32, key: Option<Key>) -> f32 {
    let middle = place.round() as i32;
    (middle - 6..=middle + 6)
        .filter(|pitch| key.is_none_or(|key| key.has(*pitch)))
        .map(|pitch| pitch as f32)
        .min_by(|a, b| (a - place).abs().total_cmp(&(b - place).abs()))
        .unwrap_or(place)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::key::Scale;
    use crate::model::tuning::TuningPreset;

    const B_MINOR: Option<Key> = Some(Key {
        root: 11,
        scale: Scale::Minor,
    });

    fn hertz(semitones: f32) -> f32 {
        440.0 * 2.0_f32.powf((semitones - 69.0) / 12.0)
    }

    fn sung(parts: &[(f32, usize)]) -> Vec<f32> {
        let part = |(pitch, moments): &(f32, usize)| {
            let value = if *pitch > 0.0 { hertz(*pitch) } else { 0.0 };
            vec![value; *moments]
        };
        parts.iter().flat_map(part).collect()
    }

    fn pitches(line: &[f32], key: Option<Key>) -> Vec<(i32, usize)> {
        let notes = notes(line, key);
        notes.iter().map(|n| (n.pitch, n.to - n.from)).collect()
    }

    #[test]
    fn each_note_goes_to_the_closest_of_the_key() {
        // Si, almost Do♯, silence, and a Do that is not in the key.
        let line = sung(&[(47.3, 60), (48.8, 60), (0.0, 30), (48.4, 60)]);
        assert_eq!(pitches(&line, B_MINOR), [(47, 60), (49, 60), (49, 60)]);
        assert_eq!(pitches(&line, None), [(47, 60), (49, 60), (48, 60)]);
        assert_eq!(pitches(&[], None), []);
    }

    #[test]
    fn vibrato_is_only_one_note() {
        let turn = |at: usize| (at as f32 / 200.0 * 5.5 * std::f32::consts::TAU).sin();
        let line: Vec<f32> = (0..400).map(|at| hertz(50.2 + 0.7 * turn(at))).collect();
        assert_eq!(pitches(&line, B_MINOR), [(50, 400)]);
    }

    #[test]
    fn a_robot_is_exactly_in_tune_and_a_natural_voice_keeps_its_vibrato() {
        let turn = |at: usize| (at as f32 / 200.0 * 5.5 * std::f32::consts::TAU).sin();
        let line: Vec<f32> = (0..400).map(|at| hertz(50.4 + 0.3 * turn(at))).collect();
        let tuned = |preset: TuningPreset| {
            let moved = correction(&line, B_MINOR, 0.0, preset.tuning());
            let result = line
                .iter()
                .zip(moved)
                .map(|(line, by)| semitones(*line) + by);
            result.skip(50).take(300).collect::<Vec<_>>()
        };
        for pitch in tuned(TuningPreset::Robot) {
            assert!((pitch - 50.0).abs() < 0.001);
        }
        let natural = tuned(TuningPreset::Natural);
        let average = natural.iter().sum::<f32>() / 300.0;
        assert!((average - 50.08).abs() < 0.05, "{average}");
        let highest = natural.iter().copied().fold(f32::MIN, f32::max);
        assert!((0.2..0.35).contains(&(highest - average)));
    }

    #[test]
    fn a_raised_voice_lands_on_the_song() {
        // Nine semitones above Si is Sol♯, which is not in the key.
        let line = sung(&[(47.2, 60)]);
        let moved = correction(&line, B_MINOR, 9.0, TuningPreset::Robot.tuning());
        assert!((47.2 + 9.0 + moved[30] - 55.0).abs() < 0.001);
        let octave = correction(&line, B_MINOR, 12.0, TuningPreset::Robot.tuning());
        assert!((octave[30] + 0.2).abs() < 0.001);
    }

    #[test]
    fn what_was_sung_can_be_drawn() {
        let voice = crate::testing::spoken(123.5, 900.0, 24_000);
        let analysis = Analysis::new(&voice, crate::testing::RATE);
        let singing = Singing::new(&analysis, B_MINOR);
        let [note] = &singing.notes[..] else {
            panic!("{:?}", singing.notes);
        };
        assert_eq!(note.pitch, 47);
        assert!(note.start + note.length <= 24_000);
        let middle = singing.line[12_000 / singing.step];
        assert!((middle - 4_700).abs() < 5, "{middle}");
    }

    #[test]
    fn silence_is_not_moved() {
        let line = sung(&[(47.4, 40), (0.0, 40), (47.4, 40)]);
        let moved = correction(&line, B_MINOR, 0.0, TuningPreset::Natural.tuning());
        assert!(moved[40..80].iter().all(|by| *by == 0.0));
        assert!((moved[79..81][1] + 0.32).abs() < 0.001);
    }
}
