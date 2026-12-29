//! Real drum kits: each hit is a recording. How hard the drum was hit changes
//! its sound and not only its volume, and no hit sounds twice in a row.
//!
//! In `assets/drums/`, `038-5-2.ogg` is the sound 38 (the snare, see
//! [`DrumSound::pitch`]), fifth strength, second take. What a kit does not have
//! sounds like the electronic one.

use std::sync::OnceLock;

use crate::Result;
use crate::instruments::recording::{Recording, Set};
use crate::model::instrument::{DrumPreset, DrumSound};

const MISSING: &str = "Faltan las grabaciones de una batería, que sonará como la electrónica. Vuelve a instalar Colibrí para recuperarlas.";

static ACOUSTIC: OnceLock<Set> = OnceLock::new();
static ROCK: OnceLock<Set> = OnceLock::new();
static JAZZ: OnceLock<Set> = OnceLock::new();

/// Where the recordings of a kit are kept, and their folder.
fn place(preset: DrumPreset) -> Option<(&'static OnceLock<Set>, &'static str)> {
    match preset {
        DrumPreset::Electronic => None,
        DrumPreset::Acoustic => Some((&ACOUSTIC, "drums/acoustic")),
        DrumPreset::Rock => Some((&ROCK, "drums/rock")),
        DrumPreset::Jazz => Some((&JAZZ, "drums/jazz")),
    }
}

/// Reads the recordings of a kit, which takes a moment.
pub fn prepare(preset: DrumPreset) -> Result<()> {
    if let Some((set, folder)) = place(preset)
        && set.get().is_none()
    {
        // If someone else finished before, theirs is the same.
        let _ = set.set(Set::read(folder, MISSING)?);
    }
    Ok(())
}

/// `None` if it has no recordings, or nobody has prepared them.
pub fn recordings(preset: DrumPreset) -> Option<&'static Set> {
    place(preset)?.0.get()
}

/// The hit number `take` of a sound. `velocity` goes from 0 to 1.
pub fn hit(set: &Set, sound: DrumSound, velocity: f32, take: usize) -> Option<&Recording> {
    let note = set.notes.iter().find(|note| note.pitch == sound.pitch())?;
    let layer = (velocity * note.layers.len() as f32) as usize;
    let takes = note.layers.get(layer.min(note.layers.len() - 1))?;
    // Each round begins one take later, so that bars are not identical.
    let round = if takes.len() > 2 {
        take / takes.len()
    } else {
        0
    };
    takes.get((take + round) % takes.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    const REAL: [DrumPreset; 3] = [DrumPreset::Acoustic, DrumPreset::Rock, DrumPreset::Jazz];

    fn set(preset: DrumPreset) -> &'static Set {
        prepare(preset).unwrap();
        recordings(preset).unwrap()
    }

    #[test]
    fn every_kit_has_every_drum() {
        for preset in REAL {
            for sound in DrumSound::ALL {
                let found = hit(set(preset), sound, 0.8, 0).is_some();
                // Nobody claps in a drum kit.
                assert_eq!(found, sound != DrumSound::Clap, "{preset:?} {sound:?}");
            }
        }
    }

    #[test]
    fn every_recording_begins_at_once_and_ends_in_silence() {
        for preset in REAL {
            for note in &set(preset).notes {
                for recording in note.layers.iter().flatten() {
                    let level = |at| {
                        let sides = [0, 1].map(|side| recording.frame(at, side).abs());
                        sides[0].max(sides[1])
                    };
                    let loudest = (0..recording.frames()).map(level).fold(0.0, f32::max);
                    let begins = (0..recording.frames()).position(|at| level(at) > loudest * 0.1);
                    let name = format!("{preset:?} {}", note.pitch);
                    assert!(begins.unwrap() < 480, "{name} begins at {begins:?}");
                    assert!(level(recording.frames() - 1) < 60.0, "{name}");
                }
            }
        }
    }

    #[test]
    fn no_hit_sounds_twice_in_a_row() {
        for preset in REAL {
            for sound in DrumSound::ALL {
                for take in 0..20 {
                    let hits = [take, take + 1].map(|take| hit(set(preset), sound, 0.7, take));
                    if let [Some(first), Some(second)] = hits {
                        assert!(!std::ptr::eq(first, second), "{preset:?} {sound:?} {take}");
                    }
                }
            }
        }
    }

    #[test]
    fn strength_chooses_another_recording() {
        let kit = set(DrumPreset::Acoustic);
        let hits = [0.0, 0.5, 1.0].map(|velocity| hit(kit, DrumSound::Snare, velocity, 0).unwrap());
        assert!(!std::ptr::eq(hits[0], hits[1]) && !std::ptr::eq(hits[1], hits[2]));
    }
}
