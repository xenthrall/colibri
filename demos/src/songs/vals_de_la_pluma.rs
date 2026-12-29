//! A short waltz in G major. Its patterns have 12 steps, because it is in 3/4.

use std::path::Path;

use colibri_audio::Result;
use colibri_audio::model::instrument::DrumSound::{ClosedHat, Kick, Snare};

use crate::song::Song;
use crate::synth;

pub fn compose(folder: &Path) -> Result<Song> {
    let mut song = Song::new(folder, 132, 3)?;

    let drums = song.drum_track(-10.0)?;
    let waltz = song.pattern(
        "Vals",
        2,
        0,
        &[
            (Kick, "X... .... .... x... .... ...."),
            (Snare, ".... o... o... .... o... o.oo"),
            (ClosedHat, ".... x... x... .... x... x..."),
        ],
    )?;
    song.repeat(drums, waltz, 9, 24)?;

    let guitar = song.audio_track("Acompañamiento", -9.0, -0.25)?;
    song.phrase(
        guitar,
        "acompanamiento",
        synth::pluck,
        "G2:4 B3+D4:4 B3+D4:4 | D3:4 B3+D4:4 B3+D4:4 |
         E3:4 B3+E4:4 B3+E4:4 | B2:4 B3+E4:4 B3+E4:4 |
         C3:4 C4+E4:4 C4+E4:4 | G2:4 B3+D4:4 B3+D4:4 |
         A2:4 C4+E4:4 C4+E4:4 | D3:4 C4+F#4:4 C4+F#4:4",
        &[1, 9, 17, 25],
    )?;

    let melody = song.audio_track("Silbido", -12.0, 0.2)?;
    song.phrase(
        melody,
        "melodia",
        synth::whistle,
        "D5:8 B4:4 | G4:8 A4:4 | B4:8 E5:4 | E5:12 |
         E5:8 C5:4 | D5:8 B4:4 | C5:4 B4:4 A4:4 | A4:12",
        &[9],
    )?;
    song.phrase(
        melody,
        "melodia alta",
        synth::whistle,
        "G5:8 F#5:4 | G5:4 D5:8 | E5:4 F#5:4 G5:4 | B5:12 |
         A5:4 G5:4 E5:4 | D5:8 B4:4 | C5:4 E5:4 C5:4 | A4:4 B4:4 D5:4",
        &[25],
    )?;

    let keys = song.audio_track("Piano eléctrico", -13.0, 0.3)?;
    song.phrase(
        keys,
        "contracanto",
        synth::keys,
        "B4:4 D5:4 G5:4 | F#5:4 D5:4 B4:4 | G4:4 B4:4 E5:4 | D5:12 |
         C5:4 E5:4 G5:4 | B4:4 D5:4 G5:4 | A4:4 C5:4 E5:4 | F#4:4 A4:4 D5:4",
        &[17],
    )?;
    song.phrase(keys, "final", synth::keys, "G3+B3+D4+G4+B4:12", &[33])?;

    let pad = song.audio_track("Colchón", -13.0, 0.0)?;
    song.phrase(
        pad,
        "colchon",
        synth::pad,
        "G3+B3+D4:24 G3+B3+E4:24 G3+C4+E4:12 G3+B3+D4:12 A3+C4+E4:12 A3+C4+F#4:12",
        &[17, 25],
    )?;

    song.mark_loop(25, 8)?;
    Ok(song)
}
