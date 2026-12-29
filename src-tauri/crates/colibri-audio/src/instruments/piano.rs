//! A grand piano. Each note is a recording of the real instrument: one string
//! out of every three, played with four different strengths. The ones in
//! between use the closest string, a little faster or slower.
//!
//! The recordings are of the Salamander Grand Piano, by Alexander Holm, with a
//! Creative Commons license (see `assets/piano/LEEME.md`).

use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::files::decode::decode_embedded;
use crate::model::piano::Piano;

const LAYERS: usize = 4;
const LOWEST: u8 = 21;
/// Semitones from one recorded string to the next one.
const DISTANCE: u8 = 3;
/// The shortest strings of a real piano have no dampers: they always ring.
const UNDAMPED_FROM: u8 = 90;
/// Leaves room for several notes at once.
const GAIN: f32 = 0.5;

/// One string, from the softest to the strongest.
macro_rules! note {
    ($pitch:literal) => {
        [
            include_bytes!(concat!("../../assets/piano/", $pitch, "-1.ogg")),
            include_bytes!(concat!("../../assets/piano/", $pitch, "-2.ogg")),
            include_bytes!(concat!("../../assets/piano/", $pitch, "-3.ogg")),
            include_bytes!(concat!("../../assets/piano/", $pitch, "-4.ogg")),
        ]
    };
}

static FILES: [[&[u8]; LAYERS]; 30] = [
    note!("021"),
    note!("024"),
    note!("027"),
    note!("030"),
    note!("033"),
    note!("036"),
    note!("039"),
    note!("042"),
    note!("045"),
    note!("048"),
    note!("051"),
    note!("054"),
    note!("057"),
    note!("060"),
    note!("063"),
    note!("066"),
    note!("069"),
    note!("072"),
    note!("075"),
    note!("078"),
    note!("081"),
    note!("084"),
    note!("087"),
    note!("090"),
    note!("093"),
    note!("096"),
    note!("099"),
    note!("102"),
    note!("105"),
    note!("108"),
];

/// Hundredths of a semitone that put each recorded string in tune.
const TUNING: [f32; FILES.len()] = [
    10.0, 13.0, 11.0, -3.0, -9.0, -9.0, -11.0, -7.0, -4.0, 0.0, -6.0, -3.0, -3.0, -6.0, -3.0, 0.0,
    -4.0, -8.0, -8.0, -5.0, -7.0, -8.0, -12.0, -13.0, -12.0, -17.0, -17.0, -27.0, -38.0, -38.0,
];

/// One recorded note. 16 bits, because all of them are in memory.
#[derive(Default)]
struct Recording {
    frames: Vec<[i16; 2]>,
    rate: f32,
}

static RECORDINGS: [[OnceLock<Recording>; LAYERS]; FILES.len()] =
    [const { [const { OnceLock::new() }; LAYERS] }; FILES.len()];

/// Decompresses every recording, which takes a moment. Without this, each one
/// is decompressed the first time it is needed, and a live note would be late.
pub fn prepare() {
    let next = AtomicUsize::new(0);
    let threads = std::thread::available_parallelism().map_or(2, |count| count.get().min(8));
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                loop {
                    let index = next.fetch_add(1, Ordering::Relaxed);
                    if index >= FILES.len() * LAYERS {
                        break;
                    }
                    recording(index / LAYERS, index % LAYERS);
                }
            });
        }
    });
}

fn recording(string: usize, layer: usize) -> &'static Recording {
    RECORDINGS[string][layer].get_or_init(|| {
        // They travel inside the application, so they are always whole.
        let audio = decode_embedded("piano.ogg", FILES[string][layer]);
        audio.map_or_else(
            |_| Recording::default(),
            |audio| {
                let whole = |sample: f32| (sample * f32::from(i16::MAX)).round() as i16;
                let frames = audio.samples.as_chunks::<2>().0;
                Recording {
                    frames: frames.iter().map(|frame| frame.map(whole)).collect(),
                    rate: audio.sample_rate as f32,
                }
            },
        )
    })
}

#[derive(Clone, Copy)]
pub struct Tone {
    recording: &'static Recording,
    /// Recorded frames that pass in each sample.
    step: f64,
    gain: f32,
    /// In samples.
    release: f32,
}

impl PartialEq for Tone {
    fn eq(&self, other: &Self) -> bool {
        let values = |tone: &Self| (tone.step, tone.gain, tone.release);
        std::ptr::eq(self.recording, other.recording) && values(self) == values(other)
    }
}

impl Tone {
    /// `velocity` goes from 0 to 1.
    pub fn new(piano: Piano, pitch: u8, velocity: f32, sample_rate: u32) -> Self {
        let piano = piano.limited();
        let above = pitch.saturating_sub(LOWEST) + DISTANCE / 2;
        let string = usize::from(above / DISTANCE).min(FILES.len() - 1);
        let recorded = f32::from(LOWEST) + (string * usize::from(DISTANCE)) as f32;

        // How hard the hammer seems to hit, apart from how loud it is.
        let strength = velocity + piano.brightness - 0.5;
        let layer = (strength * LAYERS as f32 - 0.5).clamp(0.0, 3.0) as usize;
        let recording = recording(string, layer);

        let semitones = f32::from(pitch) - recorded + TUNING[string] / 100.0;
        let speed = 2.0_f64.powf(f64::from(semitones) / 12.0);
        Self {
            recording,
            step: speed * f64::from(recording.rate) / f64::from(sample_rate),
            gain: GAIN * velocity.powf(2.0 * piano.dynamics),
            release: if pitch < UNDAMPED_FROM {
                piano.release * sample_rate as f32
            } else {
                f32::INFINITY
            },
        }
    }

    /// Until it is silent, for a note held during `held` samples.
    pub fn length(&self, held: u64) -> u64 {
        let recorded = self.recording.frames.len() as f64 / self.step.max(0.01);
        // An endless release becomes the largest number.
        held.saturating_add(self.release as u64)
            .min(recorded as u64)
    }

    /// The sound `age` samples after the hammer.
    pub fn at(&self, age: u64, held: u64) -> [f32; 2] {
        let place = age as f64 * self.step;
        let (index, x) = (place as usize, place.fract() as f32);
        let frame = |index: Option<usize>| {
            let found = index.and_then(|index| self.recording.frames.get(index));
            found.map_or([0.0; 2], |frame| frame.map(f32::from))
        };
        let [a, b, c, d] = [
            frame(index.checked_sub(1)),
            frame(Some(index)),
            frame(Some(index + 1)),
            frame(Some(index + 2)),
        ];
        let mut gain = self.gain / f32::from(i16::MAX);
        if age > held {
            let progress = ((age - held) as f32 / self.release).min(1.0);
            gain *= (-5.0 * progress).exp() * (1.0 - progress);
        }
        // A smooth curve through the four closest samples.
        std::array::from_fn(|side| {
            let [a, b, c, d] = [a[side], b[side], c[side], d[side]];
            let curve = (3.0 * (b - c) + d - a) * x + 2.0 * a - 5.0 * b + 4.0 * c - d;
            gain * (b + 0.5 * x * (c - a + x * curve))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::piano::PianoPreset;

    const RATE: u32 = 48_000;

    fn play(pitch: u8, velocity: f32, held: u64, rate: u32) -> Vec<[f32; 2]> {
        let tone = Tone::new(PianoPreset::Concert.piano(), pitch, velocity, rate);
        (0..tone.length(held))
            .map(|age| tone.at(age, held))
            .collect()
    }

    fn loudness(sound: &[[f32; 2]]) -> f32 {
        let power: f32 = sound.iter().flatten().map(|sample| sample * sample).sum();
        (power / (sound.len() * 2) as f32).sqrt()
    }

    #[test]
    fn every_recording_is_complete_and_begins_at_once() {
        prepare();
        for (string, layers) in RECORDINGS.iter().enumerate() {
            for (layer, recording) in layers.iter().enumerate() {
                let recording = recording.get().unwrap();
                let name = format!("string {string}, layer {layer}");
                assert_eq!(recording.rate, 48_000.0, "{name}");
                assert!(recording.frames.len() > 2 * 48_000, "{name}");
                let loud = |frame: &[i16; 2]| frame.iter().any(|side| side.abs() > 200);
                let begins = recording.frames.iter().position(loud).unwrap();
                assert!(begins < 600, "{name} begins at {begins}");
                let end = recording.frames.last().unwrap();
                assert!(end.iter().all(|side| side.abs() < 8), "{name}");
            }
        }
    }

    #[test]
    fn notes_are_in_tune_at_any_rate() {
        for rate in [44_100, 48_000] {
            for pitch in [45, 57, 58, 59, 69, 76, 80] {
                let sound = play(pitch, 0.8, u64::from(rate) * 2, rate);
                let sound = &sound[rate as usize / 10..][..rate as usize];
                let expected = 440.0 * 2.0_f64.powf((f64::from(pitch) - 69.0) / 12.0);
                // How much of the sound is at some hundredths from the note.
                let power = |cents: i32| {
                    let frequency = expected * 2.0_f64.powf(f64::from(cents) / 1200.0);
                    let turn = std::f64::consts::TAU * frequency / f64::from(rate);
                    let mut sum = (0.0, 0.0);
                    for (index, [left, right]) in sound.iter().enumerate() {
                        let at = index as f64 / sound.len() as f64;
                        let window = (std::f64::consts::PI * at).sin().powi(2);
                        let value = f64::from(left + right) * window;
                        let (sin, cos) = (turn * index as f64).sin_cos();
                        sum = (sum.0 + value * cos, sum.1 + value * sin);
                    }
                    sum.0 * sum.0 + sum.1 * sum.1
                };
                let best = (-40..=40)
                    .step_by(4)
                    .max_by(|a, b| power(*a).total_cmp(&power(*b)));
                assert!(best.unwrap().abs() <= 12, "{pitch} is {best:?} off");
            }
        }
    }

    #[test]
    fn playing_harder_is_always_louder() {
        for pitch in [30, 60, 85] {
            let levels: Vec<_> = (1..=8)
                .map(|step| loudness(&play(pitch, step as f32 / 8.0, 48_000, RATE)))
                .collect();
            assert!(levels.is_sorted(), "{pitch}: {levels:?}");
        }
    }

    #[test]
    fn a_released_string_stops_and_the_shortest_ones_ring() {
        let released = play(60, 0.8, 4_800, RATE);
        assert_eq!(released.len(), 4_800 + 12_000);
        assert!(loudness(&released[released.len() - 200..]) < 0.001);
        assert!(play(96, 0.8, 4_800, RATE).len() > 48_000);
    }
}
