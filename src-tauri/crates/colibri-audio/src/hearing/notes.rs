//! The notes of a recording. A small model hears how much each key of a piano
//! sounds and begins in every moment; here that becomes notes. It is
//! [Basic Pitch](https://github.com/spotify/basic-pitch), by Spotify, and this
//! follows its way of reading what it says.

use rten::{Model, NodeId};
use rten_tensor::NdTensor;
use rten_tensor::prelude::*;

use crate::engine::resample::resample;
use crate::{Error, Result};

const MODEL: &[u8] = include_bytes!("../../assets/notes/basic-pitch.onnx");
/// What the model expects.
const RATE: u32 = 22_050;
const WINDOW: usize = 43_844;
const HOP: usize = 256;
const MOMENTS: usize = 172;
/// The edges of each window are heard worse, so windows overlap and these
/// moments are not used.
const EDGE: usize = 15;
const STRIDE: usize = WINDOW - 2 * EDGE * HOP;

const KEYS: usize = 88;
const LOWEST: u8 = 21;
/// How much a key has to sound to go on.
const SOUNDING: f32 = 0.3;
/// A note ends when it has not sounded for this many moments, and it has to
/// last more than them.
const PAUSE: usize = 11;

type Keys = [f32; KEYS];

/// What the model heard, to look for more or fewer notes without hearing again.
pub struct Sounding {
    /// Samples of the recording that a moment lasts.
    samples_per_moment: f64,
    moments: Vec<Moment>,
}

struct Moment {
    /// In samples of the recording.
    at: f64,
    sounds: Keys,
    begins: Keys,
}

/// Places are samples of the recording.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HeardNote {
    pub start: u64,
    pub length: u64,
    pub pitch: u8,
    /// From 0 to 1.
    pub strength: f32,
}

impl Sounding {
    /// Takes about a second for each minute of recording.
    pub fn new(mono: Vec<f32>, sample_rate: u32) -> Result<Self> {
        let scale = f64::from(sample_rate) / f64::from(RATE);
        let mut samples = vec![0.0; EDGE * HOP];
        samples.extend(resample(mono, 1, sample_rate, RATE)?);

        let ear = Ear::new().ok_or(Error::NotesNotHeard)?;
        let mut moments: Vec<Moment> = Vec::new();
        for first in (0..samples.len()).step_by(STRIDE) {
            let end = samples.len().min(first + WINDOW);
            let mut window = samples[first..end].to_vec();
            window.resize(WINDOW, 0.0);
            let heard = ear.hear(window).ok_or(Error::NotesNotHeard)?;
            for (moment, (sounds, begins)) in heard.into_iter().enumerate() {
                let inside = (EDGE..MOMENTS - EDGE).contains(&moment);
                let at = ((first + moment * HOP) as f64 - (EDGE * HOP) as f64) * scale;
                // A window is not a whole number of moments: some would repeat.
                let new = moments
                    .last()
                    .is_none_or(|last| at > last.at + 0.4 * HOP as f64 * scale);
                if inside && new {
                    moments.push(Moment { at, sounds, begins });
                }
            }
        }
        Ok(Self {
            samples_per_moment: HOP as f64 * scale,
            moments,
        })
    }

    /// `amount` goes from 0, only the clearest ones, to 1.
    pub fn notes(&self, amount: f32) -> Vec<HeardNote> {
        let needed = 0.9 - 0.4 * amount.clamp(0.0, 1.0);
        let begins = self.beginnings();
        let mut left: Vec<Keys> = self.moments.iter().map(|moment| moment.sounds).collect();
        let mut notes = Vec::new();
        // From the end: each note stops where the next one of its key begins.
        for at in (1..begins.len().saturating_sub(1)).rev() {
            for key in (0..KEYS).rev() {
                let strength = begins[at][key];
                // Two moments in a row can be exactly as strong.
                let is_peak = strength > begins[at - 1][key] && strength >= begins[at + 1][key];
                if strength < needed || !is_peak {
                    continue;
                }
                let end = ending(&left, at, key);
                if end <= at + PAUSE {
                    continue;
                }
                // Its neighbors were only its echo.
                let around = key.saturating_sub(1)..=(key + 1).min(KEYS - 1);
                left[at..end]
                    .iter_mut()
                    .for_each(|keys| keys[around.clone()].fill(0.0));
                let sounded = self.moments[at..end].iter();
                let sum: f32 = sounded.map(|moment| moment.sounds[key]).sum();
                notes.push(HeardNote {
                    start: self.moments[at].at.max(0.0) as u64,
                    length: ((end - at) as f64 * self.samples_per_moment) as u64,
                    pitch: LOWEST + key as u8,
                    strength: sum / (end - at) as f32,
                });
            }
        }
        notes.reverse();
        notes
    }

    /// What the model says, and also where a key suddenly sounds louder.
    fn beginnings(&self) -> Vec<Keys> {
        let rise = |at: usize, key: usize| {
            let sounds = |at: usize| self.moments[at].sounds[key];
            if at < 2 {
                return 0.0;
            }
            let before = sounds(at - 1).max(sounds(at - 2));
            (sounds(at) - before).max(0.0)
        };
        let rises: Vec<Keys> = (0..self.moments.len())
            .map(|at| std::array::from_fn(|key| rise(at, key)))
            .collect();
        let most =
            |keys: &mut dyn Iterator<Item = &Keys>| keys.flatten().copied().fold(0.0_f32, f32::max);
        let begins = most(&mut self.moments.iter().map(|moment| &moment.begins));
        let scale = begins / most(&mut rises.iter()).max(1e-9);
        let both = self.moments.iter().zip(&rises);
        both.map(|(moment, rises)| {
            std::array::from_fn(|key| moment.begins[key].max(rises[key] * scale))
        })
        .collect()
    }
}

/// Where a key that begins in `at` stops sounding.
fn ending(left: &[Keys], at: usize, key: usize) -> usize {
    let mut quiet = 0;
    for (moment, keys) in left.iter().enumerate().skip(at + 1) {
        quiet = if keys[key] < SOUNDING { quiet + 1 } else { 0 };
        if quiet == PAUSE {
            return moment + 1 - quiet;
        }
    }
    left.len() - quiet
}

/// The model, ready to hear.
struct Ear {
    model: Model,
    input: NodeId,
    outputs: [NodeId; 2],
}

impl Ear {
    /// It travels inside the application, so it can always be read.
    fn new() -> Option<Self> {
        let model = Model::load_static_slice(MODEL).ok()?;
        let input = *model.input_ids().first()?;
        // How much each key sounds, and how much it begins.
        let outputs = [
            model.node_id("StatefulPartitionedCall:1").ok()?,
            model.node_id("StatefulPartitionedCall:2").ok()?,
        ];
        Some(Self {
            model,
            input,
            outputs,
        })
    }

    fn hear(&self, window: Vec<f32>) -> Option<Vec<(Keys, Keys)>> {
        let window = NdTensor::from_data([1, WINDOW, 1], window);
        let input = vec![(self.input, window.into())];
        let [sounds, begins] = self.model.run_n(input, self.outputs, None).ok()?;
        let sounds: NdTensor<f32, 3> = sounds.try_into().ok()?;
        let begins: NdTensor<f32, 3> = begins.try_into().ok()?;
        if sounds.shape() != [1, MOMENTS, KEYS] || begins.shape() != sounds.shape() {
            return None;
        }
        let keys = |tensor: &NdTensor<f32, 3>, moment: usize| {
            std::array::from_fn(|key| tensor[[0, moment, key]])
        };
        let moments = 0..MOMENTS;
        Some(
            moments
                .map(|moment| (keys(&sounds, moment), keys(&begins, moment)))
                .collect(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::instruments::piano::Tone;
    use crate::model::piano::PianoPreset;

    const HEARD_RATE: u32 = 48_000;

    /// Chords and single notes, with their place in samples.
    fn played() -> Vec<(u64, u8)> {
        let chords: [&[u8]; 6] = [
            &[45, 60, 64],
            &[69],
            &[41, 57, 60],
            &[72],
            &[43, 59, 62],
            &[67],
        ];
        let each = u64::from(HEARD_RATE) * 7 / 10;
        let chords = chords.iter().zip(0..);
        chords
            .flat_map(|(chord, at)| chord.iter().map(move |pitch| (24_000 + at * each, *pitch)))
            .collect()
    }

    fn recording() -> Vec<f32> {
        let mut samples = vec![0.0; HEARD_RATE as usize * 6];
        for (start, pitch) in played() {
            let tone = Tone::new(PianoPreset::Concert.piano(), pitch, 0.7, HEARD_RATE);
            let held = 28_000;
            let room = samples.len() as u64 - start;
            for age in 0..tone.length(held).min(room) {
                let [left, right] = tone.at(age, held);
                samples[(start + age) as usize] += (left + right) / 2.0;
            }
        }
        samples
    }

    #[test]
    fn the_notes_of_a_piano_are_heard() {
        let sounding = Sounding::new(recording(), HEARD_RATE).unwrap();
        let notes = sounding.notes(0.5);
        for (start, pitch) in played() {
            let found = notes.iter().any(|note| {
                note.pitch == pitch && note.start.abs_diff(start) < u64::from(HEARD_RATE) / 20
            });
            assert!(found, "{pitch} at {start} in {notes:?}");
        }
        assert!(notes.len() <= played().len() + 1, "{notes:?}");
        assert!(notes.is_sorted_by_key(|note| note.start));

        let count = |amount| sounding.notes(amount).len();
        assert!(count(0.0) <= count(0.5) && count(0.5) <= count(1.0));
    }

    #[test]
    fn a_note_alone_is_heard() {
        for pitch in [45, 48, 51, 60, 66, 69] {
            let tone = Tone::new(PianoPreset::Concert.piano(), pitch, 0.7, HEARD_RATE);
            let mut samples = vec![0.0; 24_000];
            samples.extend((0..60_000).map(|age| tone.at(age, 40_000)[0]));
            let notes = Sounding::new(samples, HEARD_RATE).unwrap().notes(0.5);
            assert!(
                notes.iter().any(|note| note.pitch == pitch),
                "{pitch}: {notes:?}"
            );
        }
    }

    #[test]
    fn there_are_no_notes_in_silence() {
        let sounding = Sounding::new(vec![0.0; 100_000], 44_100).unwrap();
        assert_eq!(sounding.notes(1.0), []);
        assert_eq!(Sounding::new(Vec::new(), 44_100).unwrap().notes(1.0), []);
    }
}
