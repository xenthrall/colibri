//! Three acoustic guitars. Each note is a recording of the real instrument,
//! and the ones that nobody recorded use the closest, a little faster or
//! slower.
//!
//! The recordings are not part of the program: they are files next to it, each
//! guitar with its own license (see `assets/guitars/LEEME.md`). A file is
//! called `040-2-3.ogg`: pitch 40, second strength, third take. It is already
//! in tune.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock, PoisonError};

use crate::files::decode::decode;
use crate::instruments::recording::{Recording, fade};
use crate::model::guitar::{Guitar, GuitarPreset};
use crate::{Error, Result};

/// Leaves room for several notes at once.
const GAIN: f32 = 0.5;
/// How far a recording can lend its sound to another note, in semitones.
const NEIGHBOR: u8 = 2;
/// Where the filter of the brightness looks, in recorded frames to each side.
const REACH: f64 = 2.0;
/// The strength that sounds as it was recorded.
const NATURAL: f32 = 0.7;

/// The recordings of one guitar, in order of pitch.
struct Set {
    notes: Vec<Note>,
}

struct Note {
    pitch: u8,
    /// From the softest to the strongest, and the takes of each one.
    layers: Vec<Vec<Recording>>,
}

static FOLDER: OnceLock<PathBuf> = OnceLock::new();
static SETS: [OnceLock<Set>; GuitarPreset::ALL.len()] =
    [const { OnceLock::new() }; GuitarPreset::ALL.len()];

/// Where the recordings are. Without this, in the source code.
pub fn set_folder(folder: PathBuf) {
    // The application only does it once, when it starts.
    let _ = FOLDER.set(folder);
}

/// Reads the recordings of a guitar, which takes a moment. Until then it is
/// silent.
pub fn prepare(preset: GuitarPreset) -> Result<()> {
    let set = &SETS[preset as usize];
    if set.get().is_none() {
        let name = match preset {
            GuitarPreset::Steel => "steel",
            GuitarPreset::Nylon => "nylon",
            GuitarPreset::Jazz => "jazz",
        };
        let source = || Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/guitars");
        let folder = FOLDER.get().cloned().unwrap_or_else(source).join(name);
        // If someone else finished before, theirs is the same.
        let _ = set.set(read(&folder)?);
    }
    Ok(())
}

fn read(folder: &Path) -> Result<Set> {
    let missing = || {
        Error::Invalid(
            "Faltan las grabaciones de una guitarra, que no puede sonar. Vuelve a instalar Colibrí para recuperarlas.",
        )
    };
    let files = std::fs::read_dir(folder).map_err(|_| missing())?;
    let mut files: Vec<_> = files
        .flatten()
        .filter_map(|file| Some((place(&file.path())?, file.path())))
        .collect();
    files.sort();

    let next = AtomicUsize::new(0);
    let done = Mutex::new(Vec::new());
    let threads = std::thread::available_parallelism().map_or(2, |count| count.get().min(8));
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                while let Some((place, path)) = files.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let recording = decode(path).map(|audio| Recording::new(&audio));
                    let mut done = done.lock().unwrap_or_else(PoisonError::into_inner);
                    done.push((*place, recording));
                }
            });
        }
    });

    let mut done = done.into_inner().unwrap_or_else(PoisonError::into_inner);
    done.sort_by_key(|(place, _)| *place);
    let mut notes: Vec<Note> = Vec::new();
    let mut last = None;
    for ([pitch, layer, _], recording) in done {
        if notes.last().is_none_or(|note| note.pitch != pitch) {
            notes.push(Note {
                pitch,
                layers: Vec::new(),
            });
        }
        if let Some(note) = notes.last_mut() {
            if last != Some((pitch, layer)) {
                note.layers.push(Vec::new());
            }
            if let Some(takes) = note.layers.last_mut() {
                takes.push(recording?);
            }
        }
        last = Some((pitch, layer));
    }
    if notes.is_empty() {
        return Err(missing());
    }
    Ok(Set { notes })
}

/// Pitch, strength and take of a file, or `None` if it is something else.
fn place(path: &Path) -> Option<[u8; 3]> {
    let name = path.file_name()?.to_str()?.strip_suffix(".ogg")?;
    let numbers: Option<Vec<u8>> = name.split('-').map(|part| part.parse().ok()).collect();
    numbers?.try_into().ok()
}

#[derive(Clone, Copy)]
pub struct Tone {
    guitar: Guitar,
    pitch: u8,
    /// From 0 to 1.
    velocity: f32,
    sample_rate: u32,
    take: usize,
    /// `None` if its files are missing.
    recording: Option<&'static Recording>,
    /// Recorded frames that pass in each sample.
    step: f64,
    /// High frequencies that are added, or removed if it is negative.
    air: f32,
}

impl PartialEq for Tone {
    fn eq(&self, other: &Self) -> bool {
        // The rest comes from these.
        let values = |tone: &Self| (tone.guitar, tone.pitch, tone.velocity, tone.sample_rate);
        values(self) == values(other)
            && self.take == other.take
            && self.recording.is_some() == other.recording.is_some()
    }
}

impl Tone {
    /// `velocity` goes from 0 to 1.
    pub fn new(guitar: Guitar, pitch: u8, velocity: f32, sample_rate: u32) -> Self {
        let tone = Self {
            guitar: guitar.limited(),
            pitch,
            velocity,
            sample_rate,
            take: 0,
            recording: None,
            step: 1.0,
            air: 0.0,
        };
        tone.taken(0)
    }

    /// The same note, plucked another time. No string sounds twice the same, so
    /// each take is a different recording.
    pub fn taken(self, take: usize) -> Self {
        let Some(set) = SETS[self.guitar.preset as usize].get() else {
            return Self { take, ..self };
        };
        // How hard the string seems to be plucked, apart from how loud it is.
        let strength = self.velocity + self.guitar.brightness - 0.5;
        let layer_of = |note: &'static Note| {
            let count = note.layers.len();
            let layer = (strength * count as f32).clamp(0.0, count as f32 - 1.0);
            &note.layers[layer as usize]
        };
        let distance = |note: &Note| note.pitch.abs_diff(self.pitch);
        let closest = (0..set.notes.len()).min_by_key(|index| distance(&set.notes[*index]));
        let closest = closest.unwrap_or(0);
        let mut note = &set.notes[closest];
        let mut takes = layer_of(note);
        if takes.len() == 1 {
            // With only one, the notes at each side lend theirs.
            let sides = [
                Some(closest),
                closest.checked_add(1),
                closest.checked_sub(1),
            ];
            let sides = sides.map(|index| set.notes.get(index?));
            let near = sides[take % 3].filter(|note| distance(note) <= NEIGHBOR);
            note = near.unwrap_or(note);
            takes = layer_of(note);
        }
        let recording = &takes[take % takes.len()];

        let semitones = f64::from(self.pitch) - f64::from(note.pitch);
        let speed = 2.0_f64.powf(semitones / 12.0);
        // Recordings of different strengths already differ in this.
        let weight = if note.layers.len() > 2 { 0.4 } else { 0.9 };
        Self {
            take,
            recording: Some(recording),
            step: speed * f64::from(recording.rate) / f64::from(self.sample_rate),
            air: ((strength - NATURAL) * weight).clamp(-0.45, 0.6),
            ..self
        }
    }

    fn release(&self) -> f32 {
        self.guitar.release * self.sample_rate as f32
    }

    /// Until it is silent, for a note held during `held` samples.
    pub fn length(&self, held: u64) -> u64 {
        let frames = self.recording.map_or(0, Recording::frames);
        let recorded = frames as f64 / self.step.max(0.01);
        held.saturating_add(self.release() as u64)
            .min(recorded as u64)
    }

    /// The sound `age` samples after the pluck.
    pub fn at(&self, age: u64, held: u64) -> [f32; 2] {
        let Some(recording) = self.recording else {
            return [0.0; 2];
        };
        let loudness = GAIN * self.velocity.powf(2.0 * self.guitar.dynamics);
        let gain = loudness / f32::from(i16::MAX) * fade(age, held, self.release());
        let place = age as f64 * self.step;
        let [middle, before, after] = [
            recording.at(place),
            recording.at((place - REACH).max(0.0)),
            recording.at(place + REACH),
        ];
        std::array::from_fn(|side| {
            let high = middle[side] - 0.5 * (before[side] + after[side]);
            gain * (middle[side] + self.air * high)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 48_000;

    fn play(preset: GuitarPreset, pitch: u8, velocity: f32, take: usize) -> Vec<f32> {
        prepare(preset).unwrap();
        let tone = Tone::new(preset.guitar(), pitch, velocity, RATE).taken(take);
        (0..tone.length(RATE.into()))
            .map(|age| tone.at(age, RATE.into())[0])
            .collect()
    }

    fn loudness(sound: &[f32]) -> f32 {
        let power: f32 = sound.iter().map(|sample| sample * sample).sum();
        (power / sound.len() as f32).sqrt()
    }

    /// How far from its pitch a note is, in hundredths of a semitone.
    fn mistuning(sound: &[f32], pitch: u8) -> i32 {
        let sound = &sound[6_000..sound.len().min(44_000)];
        let expected = 440.0 * 2.0_f64.powf((f64::from(pitch) - 69.0) / 12.0);
        let power = |cents: i32| {
            let frequency = expected * 2.0_f64.powf(f64::from(cents) / 1200.0);
            let harmonics = (1..=3).map(|harmonic| {
                let turn = std::f64::consts::TAU * frequency * f64::from(harmonic) / 48_000.0;
                let mut sum = (0.0, 0.0);
                for (index, sample) in sound.iter().enumerate() {
                    let at = index as f64 / sound.len() as f64;
                    let window = (std::f64::consts::PI * at).sin().powi(2);
                    let (sin, cos) = (turn * index as f64).sin_cos();
                    let value = f64::from(*sample) * window;
                    sum = (sum.0 + value * cos, sum.1 + value * sin);
                }
                sum.0.hypot(sum.1)
            });
            harmonics.sum::<f64>()
        };
        let places = (-60..=60).step_by(4);
        places
            .max_by(|a, b| power(*a).total_cmp(&power(*b)))
            .unwrap()
    }

    #[test]
    fn every_recording_begins_at_once_and_ends_in_silence() {
        for (preset, count) in GuitarPreset::ALL.into_iter().zip([59, 48, 272]) {
            prepare(preset).unwrap();
            let set = SETS[preset as usize].get().unwrap();
            let recordings = set.notes.iter().flat_map(|note| {
                let takes = note.layers.iter().flatten();
                takes.map(|recording| (note.pitch, recording))
            });
            let recordings: Vec<_> = recordings.collect();
            assert_eq!(recordings.len(), count, "{preset:?}");
            for (pitch, recording) in recordings {
                let name = format!("{preset:?} {pitch}");
                let level = |at| recording.frame(at, 0).abs();
                let begins = (0..recording.frames()).position(|at| level(at) > 300.0);
                assert!(begins.unwrap() < 300, "{name} begins at {begins:?}");
                assert!(level(recording.frames() - 1) < 20.0, "{name}");
            }
        }
    }

    #[test]
    fn every_take_is_in_tune() {
        for preset in GuitarPreset::ALL {
            for pitch in [40, 46, 53, 59, 64, 70, 76] {
                for take in 0..3 {
                    let off = mistuning(&play(preset, pitch, 0.8, take), pitch);
                    assert!(off.abs() <= 12, "{preset:?} {pitch}, take {take}: {off}");
                }
            }
        }
    }

    #[test]
    fn repeating_a_note_does_not_repeat_its_sound() {
        for preset in GuitarPreset::ALL {
            for pitch in 40..=80 {
                let tone = Tone::new(preset.guitar(), pitch, 0.6, RATE);
                let sounds = [0, 1].map(|take| tone.taken(take).recording);
                let [Some(first), Some(second)] = sounds else {
                    prepare(preset).unwrap();
                    continue;
                };
                assert!(!std::ptr::eq(first, second), "{preset:?} {pitch}");
            }
        }
    }

    #[test]
    fn playing_harder_is_louder() {
        for preset in GuitarPreset::ALL {
            for pitch in [43, 60, 74] {
                let levels = [0.15, 0.4, 0.7, 1.0]
                    .map(|velocity| loudness(&play(preset, pitch, velocity, 0)));
                assert!(levels.is_sorted(), "{preset:?} {pitch}: {levels:?}");
            }
        }
    }

    #[test]
    fn without_its_files_a_guitar_says_so() {
        let folder = tempfile::tempdir().unwrap();
        std::fs::write(folder.path().join("LICENSE.txt"), "").unwrap();
        assert!(read(folder.path()).is_err());
        assert!(read(&folder.path().join("steel")).is_err());
    }

    #[test]
    fn a_released_string_stops() {
        prepare(GuitarPreset::Steel).unwrap();
        let tone = Tone::new(GuitarPreset::Steel.guitar(), 52, 0.8, RATE);
        assert_eq!(tone.length(4_800), 4_800 + 12_000);
        assert!(tone.at(16_799, 4_800)[0].abs() < 0.001);
    }
}
