//! Fast and bright pop in D major. The layers enter one by one.

use std::path::Path;

use colibri_audio::Result;
use colibri_audio::model::instrument::DrumSound::{Clap, ClosedHat, Kick, OpenHat, Snare};

use crate::song::Song;
use crate::synth;

pub fn compose(folder: &Path) -> Result<Song> {
    let mut song = Song::new(folder, 118, 4)?;

    let drums = song.drum_track(-6.0)?;
    let pulse = song.pattern(
        "Pulso",
        1,
        0,
        &[
            (Kick, "X... X... X... X..."),
            (ClosedHat, "..o. ..o. ..o. ..o."),
        ],
    )?;
    let chorus = song.pattern(
        "Coro",
        2,
        0,
        &[
            (Kick, "X... X... X... X... X... X... X..x X..."),
            (Snare, ".... X... .... X... .... X... .... X..o"),
            (Clap, ".... x... .... x... .... x... .... x..."),
            (ClosedHat, "x.oo ..oo x.oo ..oo x.oo ..oo x.oo ...."),
            (OpenHat, "..x. ..x. ..x. ..x. ..x. ..x. ..x. ..x."),
        ],
    )?;
    let rise = song.pattern(
        "Subida",
        1,
        0,
        &[
            (Kick, "X... X... X... ...."),
            (Snare, "o.o. o.o. xxxx XXXX"),
        ],
    )?;
    song.repeat(drums, pulse, 5, 7)?;
    song.repeat(drums, rise, 12, 1)?;
    song.repeat(drums, chorus, 13, 8)?;
    song.repeat(drums, pulse, 23, 1)?;
    song.repeat(drums, rise, 24, 1)?;
    song.repeat(drums, chorus, 25, 8)?;

    let bass = song.audio_track("Bajo", -8.0, 0.0)?;
    song.phrase(
        bass,
        "bajo",
        synth::bass,
        "B1:2 B1:2 B1:2 B2:2 B1:2 B1:2 F#2:2 A2:2 |
         G1:2 G1:2 G1:2 G2:2 G1:2 G1:2 D2:2 F#2:2 |
         D2:2 D2:2 D2:2 D3:2 D2:2 D2:2 A2:2 F#2:2 |
         A1:2 A1:2 A1:2 A2:2 A1:2 A1:2 E2:2 A2:2",
        &[9, 13, 17, 25, 29],
    )?;

    let strings = song.audio_track("Cuerda pulsada", -11.0, -0.35)?;
    song.phrase(
        strings,
        "arpegio",
        synth::pluck,
        "B3:2 D4:2 F#4:2 B4:2 F#4:2 D4:2 F#4:2 D4:2 |
         G3:2 B3:2 D4:2 G4:2 D4:2 B3:2 D4:2 B3:2 |
         A3:2 D4:2 F#4:2 A4:2 F#4:2 D4:2 F#4:2 D4:2 |
         A3:2 C#4:2 E4:2 A4:2 E4:2 C#4:2 E4:2 C#4:2",
        &[1, 5, 9, 13, 17, 21, 25, 29],
    )?;

    let pad = song.audio_track("Colchón", -12.0, 0.0)?;
    song.phrase(
        pad,
        "colchon",
        synth::pad,
        "D4+F#4+B4:16 D4+G4+B4:16 D4+F#4+A4:16 C#4+E4+A4:16",
        &[5, 9, 13, 17, 21, 25, 29],
    )?;

    let melody = song.audio_track("Silbido", -11.0, 0.15)?;
    song.phrase(
        melody,
        "coro",
        synth::whistle,
        "F#5:6 E5:2 D5:4 F#5:4 | G5:6 F#5:2 D5:8 |
         A5:6 F#5:2 D5:4 E5:4 | E5:6 C#5:2 A4:8",
        &[13, 25],
    )?;
    song.phrase(
        melody,
        "coro alto",
        synth::whistle,
        "F#5:4 A5:4 B5:4 A5:4 | G5:6 B5:2 A5:4 G5:4 |
         F#5:6 E5:2 D5:4 F#5:4 | E5:12 -:4",
        &[17, 29],
    )?;
    let last = song.audio_track("Final", -9.0, 0.0)?;
    song.phrase(last, "final", synth::keys, "B2+F#3+B3+D4+F#4:16", &[33])?;

    song.mark_loop(13, 8)?;
    Ok(song)
}
