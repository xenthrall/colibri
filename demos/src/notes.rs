//! Reads melodies written as text.
//!
//! `"A3:4 -:2 C4+E4:8"` is an A for four sixteenths, a rest of two, and a C and
//! an E together for eight. `|` only helps to see the bars.

pub struct Note {
    /// Sixteenths from the beginning of the phrase.
    pub start: u32,
    pub length: u32,
    /// Semitones, as in the project: 60 is the middle C.
    pub pitch: u8,
}

impl Note {
    pub fn frequency(&self) -> f32 {
        440.0 * 2.0_f32.powf((f32::from(self.pitch) - 69.0) / 12.0)
    }
}

/// The notes and the total length, in sixteenths. Panics with a clear message
/// if the text is wrong: only who composes a demo sees it.
pub fn parse(text: &str) -> (Vec<Note>, u32) {
    let mut notes = Vec::new();
    let mut start = 0;
    for token in text.split_whitespace().filter(|token| *token != "|") {
        let parts = token.split_once(':');
        let Some((names, Ok(length))) = parts.map(|(names, length)| (names, length.parse::<u32>()))
        else {
            panic!("«{token}» debe ser nota:duración, como A3:4");
        };
        for name in names.split('+').filter(|name| *name != "-") {
            notes.push(Note {
                start,
                length,
                pitch: pitch(name),
            });
        }
        start += length;
    }
    (notes, start)
}

fn pitch(name: &str) -> u8 {
    let (letter, rest) = name.split_at(1);
    let semitone = match letter {
        "C" => 0,
        "D" => 2,
        "E" => 4,
        "F" => 5,
        "G" => 7,
        "A" => 9,
        "B" => 11,
        _ => panic!("«{name}» no es una nota"),
    };
    let (accidental, octave) = match rest.strip_prefix('#') {
        Some(octave) => (1, octave),
        None => match rest.strip_prefix('b') {
            Some(octave) => (-1, octave),
            None => (0, rest),
        },
    };
    let Ok(octave) = octave.parse::<i32>() else {
        panic!("«{name}» necesita su octava, como A3");
    };
    let pitch = (octave + 1) * 12 + semitone + accidental;
    u8::try_from(pitch).unwrap_or_else(|_| panic!("«{name}» es demasiado grave o aguda"))
}
