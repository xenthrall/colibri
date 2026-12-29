//! A recorded note, how to play it faster or slower, and the files where the
//! recordings of an instrument are.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock, PoisonError};

use crate::files::decode::decode;
use crate::files::wav::Audio;
use crate::{Error, Result};

static FOLDER: OnceLock<PathBuf> = OnceLock::new();

/// Where the recordings are. Without this, in the source code.
pub fn set_folder(folder: PathBuf) {
    // The application only does it once, when it starts.
    let _ = FOLDER.set(folder);
}

/// 16 bits, because many of them are in memory at once.
#[derive(Default)]
pub struct Recording {
    samples: Vec<i16>,
    /// The first channel is the left one. With only one, both sides are equal.
    channels: usize,
    pub rate: f32,
}

impl Recording {
    pub fn new(audio: &Audio) -> Self {
        let whole = |sample: &f32| (sample * f32::from(i16::MAX)).round() as i16;
        Self {
            samples: audio.samples.iter().map(whole).collect(),
            channels: audio.channels,
            rate: audio.sample_rate as f32,
        }
    }

    pub fn frames(&self) -> usize {
        self.samples.len() / self.channels.max(1)
    }

    /// One side of a frame. Silent outside the recording.
    pub fn frame(&self, index: usize, side: usize) -> f32 {
        let index = index * self.channels + side;
        self.samples.get(index).copied().map_or(0.0, f32::from)
    }

    /// Both sides at any place, counted in recorded frames: a smooth curve
    /// through the four closest ones.
    pub fn at(&self, place: f64) -> [f32; 2] {
        let (index, x) = (place as usize, place.fract() as f32);
        let curve = |side: usize| {
            let a = index.checked_sub(1).map_or(0.0, |at| self.frame(at, side));
            let [b, c, d] = [0, 1, 2].map(|next| self.frame(index + next, side));
            let curve = (3.0 * (b - c) + d - a) * x + 2.0 * a - 5.0 * b + 4.0 * c - d;
            b + 0.5 * x * (c - a + x * curve)
        };
        let left = curve(0);
        [left, if self.channels == 2 { curve(1) } else { left }]
    }
}

/// The gain of a note `age` samples after it began, once it is released.
pub fn fade(age: u64, held: u64, release: f32) -> f32 {
    if age <= held {
        return 1.0;
    }
    let progress = ((age - held) as f32 / release).min(1.0);
    (-5.0 * progress).exp() * (1.0 - progress)
}

/// The recordings of one instrument, in order of pitch.
pub struct Set {
    pub notes: Vec<Note>,
}

pub struct Note {
    pub pitch: u8,
    /// From the softest to the strongest, and the takes of each one.
    pub layers: Vec<Vec<Recording>>,
}

impl Set {
    /// Each file is called `040-2-3.ogg`: pitch 40, second strength, third
    /// take. `missing` is the error if they are not there.
    pub fn read(name: &str, missing: &Error) -> Result<Self> {
        let source = || Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
        let folder = FOLDER.get().cloned().unwrap_or_else(source).join(name);
        Self::read_folder(&folder, missing)
    }

    fn read_folder(folder: &Path, missing: &Error) -> Result<Self> {
        let files = std::fs::read_dir(folder).map_err(|_| missing.clone())?;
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
                    while let Some((place, path)) = files.get(next.fetch_add(1, Ordering::Relaxed))
                    {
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
            return Err(missing.clone());
        }
        Ok(Self { notes })
    }

    pub fn recordings(&self) -> impl Iterator<Item = &Recording> {
        self.notes
            .iter()
            .flat_map(|note| note.layers.iter().flatten())
    }
}

/// Pitch, strength and take of a file, or `None` if it is something else.
fn place(path: &Path) -> Option<[u8; 3]> {
    let name = path.file_name()?.to_str()?.strip_suffix(".ogg")?;
    let numbers: Option<Vec<u8>> = name.split('-').map(|part| part.parse().ok()).collect();
    numbers?.try_into().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn without_its_files_an_instrument_says_so() {
        let folder = tempfile::tempdir().unwrap();
        std::fs::write(folder.path().join("LICENSE.txt"), "").unwrap();
        assert!(Set::read_folder(folder.path(), &Error::GuitarRecordingsMissing).is_err());
        assert!(
            Set::read_folder(
                &folder.path().join("steel"),
                &Error::GuitarRecordingsMissing
            )
            .is_err()
        );
    }
}
