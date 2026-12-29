//! Slow ballad in D minor, played almost like a band in a small room: piano,
//! electric guitar and a drummer who does not hurry.

use std::path::Path;

use colibri_audio::Result;
use colibri_audio::model::edit::Edit;
use colibri_audio::model::effects::{Echo, EchoTime, EffectsPreset, Reverb, Space};
use colibri_audio::model::guitar::{Guitar, GuitarPreset};
use colibri_audio::model::instrument::DrumPreset;
use colibri_audio::model::instrument::DrumSound::{
    ClosedHat, Crash, HighTom, Kick, LowTom, MidTom, Ride, Rim, Snare,
};
use colibri_audio::model::key::{Key, Scale};
use colibri_audio::model::piano::{Piano, PianoPreset};
use colibri_audio::model::strumming::ChordKind::{MajorSeventh, Minor, MinorSeventh, Seventh};
use colibri_audio::model::strumming::Stroke::{Bass, First, Rest, Second, Third};
use colibri_audio::model::synth::SynthPreset;

use crate::song::Song;

/// Where each part begins, in bars.
const VERSE: u64 = 5;
const CHORUS: u64 = 13;
const PAUSE: u64 = 21;
const VERSE_2: u64 = 25;
const CHORUS_2: u64 = 33;
const END: u64 = 41;

pub fn compose(folder: &Path) -> Result<Song> {
    let mut song = Song::new(folder, 76, 4)?;
    song.edit(Edit::SetKey {
        key: Some(Key {
            root: 2,
            scale: Scale::Minor,
        }),
    })?;

    // Dm, Bbmaj7, Gm7 and A7. The long release is the pedal.
    let pedal = Piano {
        release: 1.6,
        brightness: 0.42,
        ..PianoPreset::Concert.piano()
    };
    let piano = song.piano_track("Piano", pedal, 6.0, 0.0)?;
    let alone = song.melody(
        "Madrugada",
        76,
        "D3+A3+F4:6 E4:2 F4:4 A4:4 | Bb2+F3+D4:6 A4:2 F4:8 |
         G2+D3+Bb3+F4:6 D4:2 Bb3:8 | A2+E3+C#4+G4:8 E4:4 C#4:4",
    )?;
    let open = song.melody(
        "Sin ti",
        98,
        "D3+A3+F4+D5:8 E5:4 F5:4 | Bb2+F3+D4+F5:6 E5:2 D5:8 |
         G2+D3+Bb3+D5:8 C5:4 Bb4:4 | A2+E3+C#4+A4:16 |
         D3+A3+F4+A4:8 D5:4 E5:4 | Bb2+F3+D4+F5:6 G5:2 F5:8 |
         G2+D3+Bb3+F5:4 E5:4 D5:4 Bb4:4 | A2+E3+C#4+C#5:8 E5:8",
    )?;
    let last = song.melody(
        "Final",
        66,
        "D3+A3+F4:6 E4:2 F4:4 A4:4 | Bb2+F3+D4:6 A4:2 F4:8 |
         G2+D3+Bb3+F4:8 E4:8 | D2+A2+F3+A3+E4:16",
    )?;
    song.repeat(piano, alone, 1, 12)?;
    song.repeat(piano, open, CHORUS, 8)?;
    song.repeat(piano, alone, PAUSE, 12)?;
    song.repeat(piano, open, CHORUS_2, 8)?;
    song.repeat(piano, last, END, 4)?;

    let warm = Guitar {
        brightness: 0.4,
        release: 0.8,
        ..GuitarPreset::Jazz.guitar()
    };
    let guitar = song.guitar_track("Guitarra", warm, 4.5, 0.3)?;
    let chords = song.strums(
        "Acordes",
        &[
            (2, Minor, 1),
            (10, MajorSeventh, 1),
            (7, MinorSeventh, 1),
            (9, Seventh, 1),
        ],
        [
            Bass, Rest, Third, Rest, Second, Rest, First, Rest, Third, Rest, Second, Rest, First,
            Rest, Second, Rest,
        ],
    )?;
    song.repeat(guitar, chords, VERSE, 36)?;

    let bass = song.synth_track("Bajo", SynthPreset::SubBass.synth(), -4.0, 0.0)?;
    let low = song.melody(
        "Bajo",
        96,
        "D2:7 -:1 D2:4 A1:4 | Bb1:7 -:1 Bb1:4 F2:4 | G1:7 -:1 G1:4 D2:4 | A1:7 -:1 A1:4 C#2:4",
    )?;
    song.repeat(bass, low, VERSE, 16)?;
    song.repeat(bass, low, VERSE_2, 16)?;

    let pad = song.synth_track("Colchón", SynthPreset::Pad.synth(), -5.0, 0.0)?;
    let air = song.melody(
        "Aire",
        80,
        "F3+A3+D4:16 | F3+A3+D4:16 | F3+Bb3+D4:16 | E3+G3+C#4:16",
    )?;
    song.repeat(pad, air, CHORUS, 12)?;
    song.repeat(pad, air, CHORUS_2, 12)?;

    let drums = song.drum_track("Batería", DrumPreset::Acoustic, 0.35, -8.0)?;
    let quiet = song.pattern(
        "Aro",
        2,
        20,
        &[
            (Kick, "X... ..o. x... .... X... ..o. x... ..o."),
            (Rim, ".... x... .... x... .... x... .... x..o"),
            (ClosedHat, "x.o. o.o. x.o. o.o. x.o. o.o. x.o. o.og"),
        ],
    )?;
    let full = song.pattern(
        "Caja",
        2,
        20,
        &[
            (Kick, "X... ..x. x... .... X... ..x. x.x. ...."),
            (Snare, ".... X..g .g.. X... .... X..g .g.. X..g"),
            (Ride, "x.o. x.o. x.o. x.o. x.o. x.o. x.o. x.o."),
        ],
    )?;
    let fill = song.pattern(
        "Redoble",
        1,
        20,
        &[
            (Kick, "X... ..x. x... ...."),
            (Snare, ".... X... xo.. ...."),
            (HighTom, ".... .... ..x. ...."),
            (MidTom, ".... .... ...x x..."),
            (LowTom, ".... .... .... .xxX"),
            (ClosedHat, "x.o. x.o. .... ...."),
        ],
    )?;
    let start = song.pattern(
        "Golpe",
        1,
        0,
        &[
            (Crash, "x... .... .... ...."),
            (Kick, "X... .... .... ...."),
        ],
    )?;
    for (verse, chorus) in [(VERSE, CHORUS), (VERSE_2, CHORUS_2)] {
        song.repeat(drums, quiet, verse, 7)?;
        song.repeat(drums, fill, verse + 7, 1)?;
        song.repeat(drums, full, chorus, 8)?;
        song.repeat(drums, start, chorus + 8, 1)?;
    }

    song.voice_track()?;

    song.edit(Edit::SetReverb {
        reverb: Reverb {
            seconds: 2.2,
            ..Space::Hall.reverb(-2.0)
        },
    })?;
    song.edit(Edit::SetEcho {
        echo: Echo {
            time: EchoTime::Eighth,
            feedback: 0.3,
            tone: 2_400.0,
            volume_db: -6.0,
        },
    })?;
    song.effects(piano, EffectsPreset::Clean, 0.0, 0.35)?;
    song.effects(guitar, EffectsPreset::Clean, 0.2, 0.35)?;
    song.effects(bass, EffectsPreset::Bass, 0.0, 0.0)?;
    song.effects(pad, EffectsPreset::Pad, 0.0, 0.5)?;
    song.effects(drums, EffectsPreset::Drums, 0.0, 0.2)?;
    song.edit(Edit::SetMasterVolume { db: -2.0 })?;
    song.mark_loop(CHORUS, 8)?;
    Ok(song)
}
