//! Slow hip hop in A minor, with swing. Verse, melody, a break without drums
//! and the melody again.

use std::path::Path;

use colibri_audio::Result;
use colibri_audio::model::instrument::DrumSound::{Clap, ClosedHat, Kick, OpenHat, Snare};

use crate::song::Song;
use crate::synth;

pub fn compose(folder: &Path) -> Result<Song> {
    let mut song = Song::new(folder, 82, 4)?;

    let drums = song.drum_track(-6.0)?;
    let base = song.pattern(
        "Base",
        2,
        58,
        &[
            (Kick, "X..x ..o. ..X. .... X..x .... o.X. ..x."),
            (Snare, ".... X..o .o.. X... .... X..o .... X..o"),
            (ClosedHat, "x.o. x.xo x.o. x.o. x.o. x.xo x.o. x..."),
            (OpenHat, ".... .... .... .... .... .... .... ..o."),
        ],
    )?;
    let soft = song.pattern(
        "Suave",
        1,
        58,
        &[
            (Kick, "x... .... ..o. ...."),
            (ClosedHat, "o.o. o.o. o.o. o.o."),
        ],
    )?;
    let fill = song.pattern(
        "Remate",
        1,
        58,
        &[
            (Kick, "X..x ..o. ..X. ...."),
            (Snare, ".... X..o .oox xoxX"),
            (Clap, ".... .... .... ...x"),
            (ClosedHat, "x.o. x.o. x... ...."),
        ],
    )?;
    song.repeat(drums, soft, 3, 2)?;
    song.repeat(drums, base, 5, 15)?;
    song.repeat(drums, fill, 20, 1)?;
    song.repeat(drums, soft, 21, 3)?;
    song.repeat(drums, fill, 24, 1)?;
    song.repeat(drums, base, 25, 8)?;

    let bass = song.audio_track("Bajo", -7.0, 0.0)?;
    song.phrase(
        bass,
        "bajo",
        synth::bass,
        "A1:6 -:2 E2:2 G2:2 A2:2 -:2 | D2:6 -:2 A2:2 C3:2 D3:2 -:2 |
         G1:6 -:2 D2:2 F2:2 G2:2 -:2 | C2:6 -:2 G2:2 E2:2 B1:4",
        &[5, 9, 13, 17, 25, 29],
    )?;
    song.phrase(bass, "bajo final", synth::bass, "A1:16", &[33])?;

    let keys = song.audio_track("Piano eléctrico", -9.0, -0.15)?;
    song.phrase(
        keys,
        "acordes",
        synth::keys,
        "G3+B3+C4+E4:10 G3+B3+C4+E4:6 | F3+A3+C4+E4:10 F3+A3+C4+E4:6 |
         F3+A3+B3+E4:10 F3+A3+B3+E4:6 | E3+G3+B3+D4:10 E3+G#3+B3+D4:6",
        &[1, 5, 9, 13, 17, 21, 25, 29],
    )?;
    song.phrase(
        keys,
        "acorde final",
        synth::keys,
        "A2+E3+G3+B3+C4+E4:16",
        &[33],
    )?;

    let pad = song.audio_track("Colchón", -13.0, 0.0)?;
    song.phrase(
        pad,
        "colchon",
        synth::pad,
        "A3+C4+E4:16 A3+C4+F4:16 G3+B3+F4:16 G3+B3+E4:10 G#3+B3+E4:6",
        &[13, 17, 21, 25, 29],
    )?;

    let melody = song.audio_track("Silbido", -13.0, 0.2)?;
    song.phrase(
        melody,
        "melodia",
        synth::whistle,
        "-:4 E5:4 D5:2 C5:2 A4:4 | C5:6 D5:2 F5:4 E5:4 |
         D5:6 B4:2 G4:4 A4:2 B4:2 | C5:10 -:6",
        &[13, 25],
    )?;
    song.phrase(
        melody,
        "respuesta",
        synth::whistle,
        "-:4 E5:4 G5:2 E5:2 D5:4 | F5:6 E5:2 D5:4 C5:4 |
         B4:4 D5:4 F5:4 E5:2 D5:2 | E5:8 B4:8",
        &[17, 29],
    )?;

    song.mark_loop(13, 8)?;
    Ok(song)
}
