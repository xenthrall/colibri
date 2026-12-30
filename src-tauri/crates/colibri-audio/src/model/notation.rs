//! Reads melodies written as text.
//!
//! `"A3:4 -:2 C4+E4:8"` is an A for four sixteenths, a rest of two, and a C and
//! an E together for eight. `|` only helps to see the bars.

use crate::model::pattern::MAX_PITCH;
use crate::{Error, Result};

pub struct Note {
    /// Sixteenths from the beginning of the phrase.
    pub start: u64,
    pub length: u64,
    /// Semitones, as in the project: 60 is the middle C.
    pub pitch: u8,
}

/// The notes and the total length, in sixteenths.
pub fn parse(text: &str) -> Result<(Vec<Note>, u64)> {
    let mut notes = Vec::new();
    let mut start = 0;
    for token in text.split_whitespace().filter(|token| *token != "|") {
        let parts = token.split_once(':');
        let parts = parts.and_then(|(names, length)| Some((names, length.parse::<u16>().ok()?)));
        let Some((names, length)) = parts.filter(|(_, length)| *length > 0) else {
            return Err(wrong(token, "must be note:length, such as A3:4"));
        };
        let length = u64::from(length);
        for name in names.split('+').filter(|name| *name != "-") {
            notes.push(Note {
                start,
                length,
                pitch: pitch(name)?,
            });
        }
        start += length;
    }
    Ok((notes, start))
}

/// Whether what is between two `|` is always complete bars. It says which ones
/// are not, which is easier to correct than the total.
pub fn check_bars(text: &str, bar: u64) -> Result<()> {
    let mut wrong_bars = Vec::new();
    let mut number = 1;
    for part in text.split('|') {
        let (_, length) = parse(part)?;
        if !length.is_multiple_of(bar) {
            wrong_bars.push(format!("bar {number} has {length} sixteenths"));
        }
        number += length.div_ceil(bar);
    }
    if wrong_bars.is_empty() {
        return Ok(());
    }
    Err(Error::WrongNotation {
        detail: format!("{}, and must have {bar}", wrong_bars.join(", ")),
    })
}

fn pitch(name: &str) -> Result<u8> {
    let mut letters = name.chars();
    let semitone = match letters.next() {
        Some('C') => 0,
        Some('D') => 2,
        Some('E') => 4,
        Some('F') => 5,
        Some('G') => 7,
        Some('A') => 9,
        Some('B') => 11,
        _ => return Err(wrong(name, "is not a note")),
    };
    let rest = letters.as_str();
    let (accidental, octave) = match rest.strip_prefix('#') {
        Some(octave) => (1, octave),
        None => match rest.strip_prefix('b') {
            Some(octave) => (-1, octave),
            None => (0, rest),
        },
    };
    let octave = octave.parse::<i8>();
    let octave = octave.map_err(|_| wrong(name, "needs its octave, such as A3"))?;
    let pitch = (i32::from(octave) + 1) * 12 + semitone + accidental;
    let pitch = u8::try_from(pitch).ok().filter(|pitch| *pitch <= MAX_PITCH);
    pitch.ok_or_else(|| wrong(name, "is too low or too high"))
}

fn wrong(text: &str, problem: &str) -> Error {
    Error::WrongNotation {
        detail: format!("«{text}» {problem}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_melody_is_read_with_its_rests_and_chords() {
        let (notes, length) = parse("A3:4 -:2 C4+Eb4:8 | F#2:2").unwrap();
        let read: Vec<_> = notes
            .iter()
            .map(|note| (note.start, note.length, note.pitch))
            .collect();
        assert_eq!(read, [(0, 4, 57), (6, 8, 60), (6, 8, 63), (14, 2, 42)]);
        assert_eq!(length, 16);
    }

    #[test]
    fn the_bars_that_are_not_complete_are_said() {
        assert!(check_bars("A3:16 | C4:32 | D4:8 E4:8 |", 16).is_ok());
        let detail = "bar 2 has 12 sixteenths, bar 4 has 20 sixteenths, and must have 16";
        assert_eq!(
            check_bars("A3:16 | C4:12 | D4:16 | E4:20", 16),
            Err(Error::WrongNotation {
                detail: detail.into()
            })
        );
    }

    #[test]
    fn what_is_wrong_is_said() {
        for text in [
            "A3", "A3:x", "A3:0", "H3:4", "A:4", "ñ3:4", "+:4", "G12:4", "C-9:4",
        ] {
            assert!(
                matches!(parse(text), Err(Error::WrongNotation { .. })),
                "{text}"
            );
        }
    }
}
