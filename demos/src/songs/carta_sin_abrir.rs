//! Sad trap in E minor: a nylon guitar that never stops, a distant piano, and
//! room for a voice in the verses.

use std::path::Path;

use colibri_audio::Result;
use colibri_audio::model::edit::Edit;
use colibri_audio::model::effects::{Echo, EchoTime, EffectsPreset, Reverb, Space};
use colibri_audio::model::guitar::{Guitar, GuitarPreset};
use colibri_audio::model::instrument::DrumPreset;
use colibri_audio::model::instrument::DrumSound::{
    Clap, ClosedHat, Crash, Kick, OpenHat, Rim, Snare,
};
use colibri_audio::model::key::{Key, Scale};
use colibri_audio::model::piano::{Piano, PianoPreset};
use colibri_audio::model::synth::{Synth, SynthPreset};

use crate::song::Song;

/// Where each part begins, in bars.
const VERSE: u64 = 9;
const HOOK: u64 = 25;
const BREAK: u64 = 41;
const VERSE_2: u64 = 49;
const HOOK_2: u64 = 65;
const END: u64 = 81;

pub fn compose(folder: &Path) -> Result<Song> {
    let mut song = Song::new(folder, 144, 4)?;
    song.edit(Edit::SetKey {
        key: Some(Key {
            root: 4,
            scale: Scale::Minor,
        }),
    })?;

    // Em9, Cmaj7, Am9 and B7, two bars for each one.
    let nylon = Guitar {
        brightness: 0.42,
        release: 1.4,
        ..GuitarPreset::Nylon.guitar()
    };
    let guitar = song.guitar_track("Guitarra", nylon, 6.0, -0.15)?;
    let arpeggio = song.melody(
        "Arpegio",
        104,
        "E3:2 B3:2 G4:2 F#4:4 G4:2 B3:4 | E3:2 B3:2 E4:2 F#4:4 G4:2 B4:4 |
         C3:2 G3:2 E4:2 B4:4 G4:2 E4:4 | C3:2 G3:2 E4:2 G4:4 F#4:2 E4:4 |
         A2:2 E3:2 C4:2 B4:4 C5:2 E4:4 | A2:2 E3:2 A3:2 C4:4 B4:2 G4:4 |
         B2:2 F#3:2 D#4:2 A4:4 F#4:2 D#4:4 | B2:2 F#3:2 B3:2 D#4:4 F#4:2 A4:4",
    )?;
    song.repeat(guitar, arpeggio, 1, 80)?;
    let farewell = song.melody(
        "Despedida",
        74,
        "E3:4 B3:4 G4:4 F#4:4 | E3:4 B3:4 G4:8 | C3:4 G3:4 E4:4 B4:4 | A2:4 E3:4 C4:8 |
         E3:4 B3:4 G4:4 B4:4 | C3:4 G3:4 E4:8 |
         B2:4 F#3:4 D#4:8 | E3+B3+E4+G4+B4:16",
    )?;
    song.repeat(guitar, farewell, END, 8)?;

    let far = Piano {
        release: 1.2,
        ..PianoPreset::Intimate.piano()
    };
    let piano = song.piano_track("Piano", far, 3.5, 0.15)?;
    let letter = song.melody(
        "Carta",
        78,
        "-:4 B4:4 E5:6 D5:2 | B4:12 -:4 | -:4 G4:4 C5:6 B4:2 | G4:12 -:4 |
         -:4 E4:4 A4:6 B4:2 | C5:8 B4:4 A4:4 | A4:6 F#4:6 D#4:4 | F#4:12 -:4",
    )?;
    let answer = song.melody(
        "Respuesta",
        96,
        "E3+B4+E5+G5:8 F#5:4 E5:4 | E3+B4+D5:12 E5:4 | C3+G4+C5+E5:8 D5:4 B4:4 | C3+E4+G4+B4:16 |
         A2+E4+A4+C5:8 D5:4 E5:4 | A2+C5+G5:8 F#5:4 E5:4 | B2+A4+D#5+F#5:8 E5:4 D#5:4 | B2+F#4+B4:16",
    )?;
    song.repeat(piano, letter, 1, 8)?;
    song.repeat(piano, answer, HOOK, 16)?;
    song.repeat(piano, letter, BREAK, 8)?;
    song.repeat(piano, answer, HOOK_2, 16)?;

    let pad = song.synth_track("Colchón", SynthPreset::Pad.synth(), -4.0, 0.0)?;
    let air = song.melody(
        "Aire",
        80,
        "G3+B3+F#4:32 | G3+B3+E4:32 | G3+C4+E4:32 | A3+B3+D#4:32",
    )?;
    song.repeat(pad, air, HOOK, 16)?;
    song.repeat(pad, air, BREAK, 8)?;
    song.repeat(pad, air, HOOK_2, 16)?;

    // Notes that touch slide into each other.
    let sliding = Synth {
        glide: 0.07,
        ..SynthPreset::Bass808.synth()
    };
    let bass = song.synth_track("808", sliding, -4.5, 0.0)?;
    let low = song.melody(
        "808",
        112,
        "E1:9 -:1 E1:6 | E1:12 B1:4 | C2:9 -:1 C2:6 | C2:12 B1:4 |
         A1:9 -:1 A1:6 | A1:12 E2:4 | B1:9 -:1 B1:6 | B1:8 A1:4 F#1:4",
    )?;

    let machine = song.drum_track("Ritmo", DrumPreset::Electronic, 0.15, -8.0)?;
    let trap = song.pattern(
        "Trap",
        2,
        0,
        &[
            (Kick, "X... .... ..x. .... X... .... .... x..."),
            (Clap, ".... .... x... .... .... .... x... ...."),
            (ClosedHat, "x.o. x.o. x.o. x... x.o. x2o. x.o. x.4o"),
            (OpenHat, ".... .... .... ..o. .... .... .... ...."),
        ],
    )?;
    // A real snare below the clap, and the small hits of a hand.
    let real = song.drum_track("Caja real", DrumPreset::Rock, 0.3, -8.5)?;
    let hand = song.pattern(
        "Caja y aro",
        2,
        0,
        &[
            (Snare, ".... .... X... ...g .... .... X... .g.."),
            (Rim, ".... ..o. .... .... .... ..o. .... ..o."),
        ],
    )?;
    let start = song.pattern("Entrada", 1, 0, &[(Crash, "x... .... .... ....")])?;
    for (from, bars) in [(VERSE, 16), (HOOK, 16), (VERSE_2, 16), (HOOK_2, 16)] {
        song.repeat(bass, low, from, bars)?;
        song.repeat(machine, trap, from, bars)?;
        song.repeat(real, hand, from, bars)?;
    }
    let cymbal = song.drum_track("Platillos", DrumPreset::Acoustic, 0.0, -4.0)?;
    for from in [HOOK, BREAK, HOOK_2, END] {
        song.repeat(cymbal, start, from, 1)?;
    }

    song.voice_track()?;

    song.edit(Edit::SetReverb {
        reverb: Reverb {
            seconds: 2.6,
            ..Space::Hall.reverb(-1.0)
        },
    })?;
    song.edit(Edit::SetEcho {
        echo: Echo {
            time: EchoTime::DottedEighth,
            feedback: 0.35,
            tone: 2_600.0,
            volume_db: -4.0,
        },
    })?;
    song.effects(guitar, EffectsPreset::Clean, 0.12, 0.35)?;
    song.effects(piano, EffectsPreset::Clean, 0.25, 0.5)?;
    song.effects(pad, EffectsPreset::Pad, 0.0, 0.5)?;
    song.effects(bass, EffectsPreset::Bass, 0.0, 0.0)?;
    song.effects(machine, EffectsPreset::Clean, 0.0, 0.08)?;
    song.effects(real, EffectsPreset::Drums, 0.0, 0.25)?;
    song.effects(cymbal, EffectsPreset::Clean, 0.0, 0.3)?;
    song.edit(Edit::SetMasterVolume { db: -2.5 })?;
    song.mark_loop(HOOK, 16)?;
    Ok(song)
}
