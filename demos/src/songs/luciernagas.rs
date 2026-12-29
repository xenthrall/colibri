//! Calm electronic song in D minor, played entirely by the synthesizer: every
//! note can be changed in the piano roll.

use std::path::Path;

use colibri_audio::Result;
use colibri_audio::model::edit::Edit;
use colibri_audio::model::effects::{Echo, EchoTime, EffectsPreset, Reverb, Space};
use colibri_audio::model::instrument::DrumSound::{Clap, ClosedHat, Kick, OpenHat};
use colibri_audio::model::key::{Key, Scale};
use colibri_audio::model::synth::SynthPreset;

use crate::song::Song;

pub fn compose(folder: &Path) -> Result<Song> {
    let mut song = Song::new(folder, 100, 4)?;
    song.edit(Edit::SetKey {
        key: Some(Key {
            root: 2,
            scale: Scale::Minor,
        }),
    })?;

    let drums = song.drum_track(-10.0)?;
    let soft = song.pattern(
        "Pasos",
        1,
        30,
        &[
            (Kick, "x... .... x... ...."),
            (ClosedHat, "..o. ..o. ..o. ..o."),
        ],
    )?;
    let full = song.pattern(
        "Baile",
        2,
        30,
        &[
            (Kick, "X... ..x. x... .... X... ..x. x..x ...."),
            (Clap, ".... x... .... x... .... x... .... x..o"),
            (ClosedHat, "x.o. x.o. x.o. x.o. x.o. x.o. x.o. x..."),
            (OpenHat, ".... .... .... .... .... .... .... ..o."),
        ],
    )?;
    song.repeat(drums, soft, 5, 4)?;
    song.repeat(drums, full, 9, 16)?;
    song.repeat(drums, soft, 25, 4)?;

    // Dm9, Bbmaj7, F and C: two bars for each one.
    let pad = song.synth_track("Colchón", SynthPreset::Pad, -10.0, 0.0)?;
    let chords = song.melody(
        "Acordes largos",
        "D3+A3+C4+F4:32 | Bb2+A3+D4+F4:32 | F3+A3+C4+G4:32 | C3+G3+C4+E4:32",
    )?;
    song.repeat(pad, chords, 1, 32)?;

    let pluck = song.synth_track("Cuerda", SynthPreset::Pluck, -6.0, -0.3)?;
    let sparks = song.melody(
        "Destellos",
        "D4:2 A4:2 F5:2 A4:2 E5:2 A4:2 D5:2 A4:2 | D4:2 A4:2 F5:2 A4:2 G5:2 F5:2 E5:2 A4:2 |
         Bb3:2 F4:2 D5:2 F4:2 A4:2 F4:2 D5:2 F4:2 | Bb3:2 F4:2 D5:2 F4:2 F5:2 D5:2 C5:2 F4:2 |
         F3:2 C4:2 A4:2 C4:2 G4:2 C4:2 A4:2 C4:2 | F3:2 C4:2 A4:2 C4:2 C5:2 A4:2 G4:2 C4:2 |
         C4:2 G4:2 E5:2 G4:2 D5:2 G4:2 C5:2 G4:2 | C4:2 G4:2 E5:2 G4:2 G5:2 E5:2 D5:2 C5:2",
    )?;
    song.repeat(pluck, sparks, 1, 24)?;

    let bass = song.synth_track("Bajo", SynthPreset::Bass, -6.0, 0.0)?;
    let steps = song.melody(
        "Bajo",
        "D2:3 -:3 D2:2 -:2 D2:2 A2:2 C3:2 | D2:3 -:3 D2:2 -:2 F2:2 E2:2 C2:2 |
         Bb1:3 -:3 Bb1:2 -:2 Bb1:2 F2:2 A2:2 | Bb1:3 -:3 Bb1:2 -:2 D2:2 C2:2 Bb1:2 |
         F2:3 -:3 F2:2 -:2 F2:2 C3:2 A2:2 | F2:3 -:3 F2:2 -:2 A2:2 G2:2 F2:2 |
         C2:3 -:3 C2:2 -:2 C2:2 G2:2 E2:2 | C2:3 -:3 C2:2 -:2 E2:2 G2:2 C2:2",
    )?;
    song.repeat(bass, steps, 9, 16)?;

    let lead = song.synth_track("Solista", SynthPreset::Lead, -11.0, 0.15)?;
    let song_line = song.melody(
        "Canto",
        "-:4 A4:4 D5:6 E5:2 | F5:8 E5:4 D5:4 | D5:12 C5:2 Bb4:2 | A4:12 -:4 |
         -:4 A4:4 C5:6 D5:2 | C5:8 A4:4 G4:4 | G4:12 A4:2 C5:2 | E5:8 D5:8",
    )?;
    song.repeat(lead, song_line, 17, 8)?;

    let bell = song.synth_track("Campanas", SynthPreset::Bell, -10.0, 0.35)?;
    let lights = song.melody(
        "Luciérnagas",
        "-:8 A5:8 | -:12 E6:4 | -:8 F5:8 | -:12 D6:4 |
         -:8 C6:8 | -:12 G5:4 | -:8 E5:8 | -:12 G5:4",
    )?;
    song.repeat(bell, lights, 1, 8)?;
    song.repeat(bell, lights, 17, 16)?;

    // Everything in the same hall: the closest sounds, the driest.
    song.edit(Edit::SetReverb {
        reverb: Reverb {
            seconds: 2.8,
            ..Space::Hall.reverb(-2.0)
        },
    })?;
    song.edit(Edit::SetEcho {
        echo: Echo {
            time: EchoTime::DottedEighth,
            feedback: 0.42,
            tone: 3_200.0,
            volume_db: -3.0,
        },
    })?;
    song.effects(drums, EffectsPreset::Drums, 0.0, 0.22)?;
    song.effects(pad, EffectsPreset::Pad, 0.0, 0.55)?;
    song.effects(pluck, EffectsPreset::Clean, 0.55, 0.4)?;
    song.effects(bass, EffectsPreset::Bass, 0.0, 0.0)?;
    song.effects(lead, EffectsPreset::Clean, 0.5, 0.5)?;
    song.effects(bell, EffectsPreset::Clean, 0.45, 0.7)?;

    song.edit(Edit::SetMasterVolume { db: 2.0 })?;

    song.mark_loop(17, 8)?;
    Ok(song)
}
