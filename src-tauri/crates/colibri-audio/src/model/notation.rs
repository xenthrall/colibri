//! Music as text, to write it with code and to show it to a language model.
//!
//! - **Melodies**: `"A3:4 -:2 C4+E4:8"` is an A for four sixteenths, a rest of
//!   two, and a C and an E together for eight. `|` only helps to see the bars,
//!   and `/` goes back to the beginning for another voice.
//! - **Chords**: `"Dm7:16 G7:16"`, in the same way.
//! - **Rhythms**: one character per sixteenth (see [`velocity`]).

use std::collections::BTreeMap;

use crate::model::instrument::DrumSound;
use crate::model::pattern::{self, MAX_PITCH, Pattern};
use crate::model::strumming::{Chord, ChordKind, PlacedChord, Stroke};
use crate::model::tempo::TICKS_PER_STEP;
use crate::{Error, Result};

const NAMES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];
const CHORDS: [(ChordKind, &str); 13] = [
    (ChordKind::Major, ""),
    (ChordKind::Minor, "m"),
    (ChordKind::Seventh, "7"),
    (ChordKind::MajorSeventh, "maj7"),
    (ChordKind::MinorSeventh, "m7"),
    (ChordKind::Sus2, "sus2"),
    (ChordKind::Sus4, "sus4"),
    (ChordKind::Sixth, "6"),
    (ChordKind::AddNinth, "add9"),
    (ChordKind::Power, "5"),
    (ChordKind::Diminished, "dim"),
    (ChordKind::HalfDiminished, "m7b5"),
    (ChordKind::Augmented, "aug"),
];
const STROKES: [(Stroke, char); 8] = [
    (Stroke::Rest, '.'),
    (Stroke::Down, 'D'),
    (Stroke::Up, 'U'),
    (Stroke::Muted, 'M'),
    (Stroke::Bass, 'B'),
    (Stroke::Third, '3'),
    (Stroke::Second, '2'),
    (Stroke::First, '1'),
];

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
    let mut longest = 0;
    for voice in text.split('/') {
        let mut start = 0;
        for (names, length) in tokens(voice)? {
            for name in names.split('+').filter(|name| *name != "-") {
                notes.push(Note {
                    start,
                    length,
                    pitch: pitch(name)?,
                });
            }
            start += length;
        }
        longest = longest.max(start);
    }
    Ok((notes, longest))
}

/// What is before each `:`, with its length.
fn tokens(text: &str) -> Result<Vec<(&str, u64)>> {
    let tokens = text.split_whitespace().filter(|token| *token != "|");
    tokens
        .map(|token| {
            let parts = token.split_once(':');
            let parts =
                parts.and_then(|(names, length)| Some((names, length.parse::<u16>().ok()?)));
            match parts.filter(|(_, length)| *length > 0) {
                Some((names, length)) => Ok((names, u64::from(length))),
                None => Err(wrong(token, "must be note:length, such as A3:4")),
            }
        })
        .collect()
}

/// Whether what is between two `|` is always complete bars. It says which ones
/// are not, which is easier to correct than the total.
pub fn check_bars(text: &str, bar: u64) -> Result<()> {
    let mut wrong_bars = Vec::new();
    for voice in text.split('/') {
        let mut number = 1;
        for part in voice.split('|') {
            let length: u64 = tokens(part)?.iter().map(|(_, length)| length).sum();
            if !length.is_multiple_of(bar) {
                wrong_bars.push(format!("bar {number} has {length} sixteenths"));
            }
            number += length.div_ceil(bar);
        }
    }
    if wrong_bars.is_empty() {
        return Ok(());
    }
    Err(Error::WrongNotation {
        detail: format!("{}, and must have {bar}", wrong_bars.join(", ")),
    })
}

/// The opposite of [`parse`], for a pattern of `length` sixteenths. What was not
/// exactly on a sixteenth goes to the closest one.
pub fn write(notes: &[pattern::Note], length: u64, bar: u64) -> String {
    let mut together: BTreeMap<(u64, u64), Vec<&pattern::Note>> = BTreeMap::new();
    for note in notes {
        let start = steps(note.start);
        if start < length {
            let end = steps(note.start + note.length).clamp(start + 1, length);
            // The longest first, so it stays in the first voice.
            let place = together.entry((start, length - end)).or_default();
            place.push(note);
        }
    }

    let mut voices = vec![Voice::default()];
    for ((start, after), notes) in together {
        let names: Vec<_> = notes.iter().map(|note| pitch_name(note.pitch)).collect();
        let free = voices.iter().position(|voice| voice.end <= start);
        let free = free.unwrap_or_else(|| {
            voices.push(Voice::default());
            voices.len() - 1
        });
        let voice = &mut voices[free];
        voice.rest(start, bar);
        voice.add(&names.join("+"), length - after - start, bar);
    }
    let voices = voices.into_iter().map(|mut voice| {
        voice.rest(length, bar);
        voice.text
    });
    voices.collect::<Vec<_>>().join(" / ")
}

#[derive(Default)]
struct Voice {
    text: String,
    end: u64,
}

impl Voice {
    fn add(&mut self, names: &str, length: u64, bar: u64) {
        if self.end > 0 {
            let new_bar = self.end.is_multiple_of(bar);
            self.text += if new_bar { " | " } else { " " };
        }
        self.text += &format!("{names}:{length}");
        self.end += length;
    }

    /// Bar by bar, so they can be counted.
    fn rest(&mut self, until: u64, bar: u64) {
        while self.end < until {
            let next = (self.end / bar + 1) * bar;
            self.add("-", next.min(until) - self.end, bar);
        }
    }
}

/// The sixteenth closest to a tick.
pub fn steps(ticks: u64) -> u64 {
    (ticks + TICKS_PER_STEP / 2) / TICKS_PER_STEP
}

fn pitch_name(pitch: u8) -> String {
    let octave = i32::from(pitch / 12) - 1;
    format!("{}{octave}", NAMES[usize::from(pitch % 12)])
}

/// `X` strong, `x` normal, `o` soft, `g` almost nothing, and from `2` to `4` a
/// roll of that many hits. Anything else is silence.
pub fn velocity(mark: char) -> u8 {
    match mark {
        'X' => 120,
        'x' | '2'..='4' => 92,
        'o' => 50,
        'g' => 24,
        _ => 0,
    }
}

/// The mark whose velocity is the closest one.
pub fn mark(velocity: u8) -> char {
    match velocity {
        0 => '.',
        1..=36 => 'g',
        37..=70 => 'o',
        71..=105 => 'x',
        _ => 'X',
    }
}

/// The rows of a rhythm of `length` sixteenths, only of the sounds it has.
pub fn write_rhythm(pattern: &Pattern, length: u64) -> Vec<(DrumSound, String)> {
    let row = |sound: DrumSound| {
        let mut row = String::new();
        for step in 0..length {
            let from = step * TICKS_PER_STEP;
            let inside = from..from + TICKS_PER_STEP;
            let hits = pattern
                .notes
                .iter()
                .filter(|note| note.pitch == sound.pitch() && inside.contains(&note.start));
            let hits: Vec<_> = hits.map(|note| note.velocity).collect();
            if step > 0 && step.is_multiple_of(4) {
                row.push(' ');
            }
            row.push(match hits[..] {
                [] => '.',
                [velocity] => mark(velocity),
                [_, _] => '2',
                [_, _, _] => '3',
                _ => '4',
            });
        }
        row
    };
    let rows = DrumSound::ALL.into_iter().map(|sound| (sound, row(sound)));
    rows.filter(|(_, row)| row.contains(|mark| !matches!(mark, '.' | ' ')))
        .collect()
}

/// The chords and the total length, in sixteenths.
pub fn parse_chords(text: &str) -> Result<(Vec<PlacedChord>, u64)> {
    let mut chords = Vec::new();
    let mut start = 0;
    for (name, length) in tokens(text)? {
        if name != "-" {
            chords.push(PlacedChord {
                start: start * TICKS_PER_STEP,
                chord: chord(name)?,
            });
        }
        start += length;
    }
    Ok((chords, start))
}

pub fn write_chords(chords: &[PlacedChord], length: u64) -> String {
    let start = |index: usize| chords.get(index).map_or(length, |next| steps(next.start));
    let mut text = match start(0) {
        0 => Vec::new(),
        rest => vec![format!("-:{rest}")],
    };
    for (index, PlacedChord { chord, .. }) in chords.iter().enumerate() {
        let from = start(index);
        let until = start(index + 1).min(length);
        if from < until {
            let suffix = CHORDS.iter().find(|(kind, _)| *kind == chord.kind);
            let suffix = suffix.map_or("", |(_, suffix)| suffix);
            let root = NAMES[usize::from(chord.root % 12)];
            text.push(format!("{root}{suffix}:{}", until - from));
        }
    }
    text.join(" ")
}

/// What the right hand does in a bar, one character per sixteenth.
pub fn parse_strokes(text: &str) -> Result<Vec<Stroke>> {
    let marks = text.chars().filter(|mark| !matches!(mark, ' ' | '|'));
    marks
        .map(|mark| {
            let stroke = STROKES.iter().find(|(_, known)| *known == mark);
            stroke
                .map(|(stroke, _)| *stroke)
                .ok_or_else(|| wrong(&mark.to_string(), "is not a stroke"))
        })
        .collect()
}

pub fn write_strokes(strokes: &[Stroke]) -> String {
    let mark = |stroke: &Stroke| STROKES.iter().find(|(known, _)| known == stroke);
    let marks = strokes.iter().filter_map(mark);
    marks.map(|(_, mark)| *mark).collect()
}

fn chord(name: &str) -> Result<Chord> {
    let (root, suffix) =
        root(name).ok_or_else(|| wrong(name, "is not a chord, such as Am or Cmaj7"))?;
    let kind = CHORDS.iter().find(|(_, known)| *known == suffix);
    let (kind, _) = kind.ok_or_else(|| {
        let known: Vec<_> = CHORDS.iter().map(|(_, suffix)| *suffix).collect();
        let known = known[1..].join(", ");
        wrong(
            name,
            &format!("must be a note alone or with one of: {known}"),
        )
    })?;
    Ok(Chord {
        root: root.rem_euclid(12) as u8,
        kind: *kind,
    })
}

/// Semitones above C, which can be -1 or 12, and what comes after the note.
fn root(name: &str) -> Option<(i32, &str)> {
    let mut letters = name.chars();
    let semitone = match letters.next()? {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => return None,
    };
    let rest = letters.as_str();
    Some(match (rest.strip_prefix('#'), rest.strip_prefix('b')) {
        (Some(rest), _) => (semitone + 1, rest),
        (_, Some(rest)) => (semitone - 1, rest),
        _ => (semitone, rest),
    })
}

fn pitch(name: &str) -> Result<u8> {
    let (semitone, octave) = root(name).ok_or_else(|| wrong(name, "is not a note"))?;
    let octave = octave.parse::<i8>();
    let octave = octave.map_err(|_| wrong(name, "needs its octave, such as A3"))?;
    let pitch = (i32::from(octave) + 1) * 12 + semitone;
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

    /// Notes of a pattern, from (start, length, pitch) in sixteenths.
    fn notes(places: &[(u64, u64, u8)]) -> Vec<pattern::Note> {
        let notes = places.iter().map(|&(start, length, pitch)| pattern::Note {
            start: start * TICKS_PER_STEP,
            length: length * TICKS_PER_STEP,
            pitch,
            velocity: 90,
        });
        notes.collect()
    }

    #[test]
    fn a_melody_is_written_as_it_is_read() {
        for text in [
            "A3:4 -:2 C4+D#4:10 | F#2:2 -:14",
            "-:16 | -:16",
            // It rings over the next ones, and over the next bar.
            "C2:32 / C4:4 E4:4 G4:8 | -:8 C5:8",
        ] {
            let (read, length) = parse(text).unwrap();
            let read: Vec<_> = read
                .iter()
                .map(|note| (note.start, note.length, note.pitch))
                .collect();
            assert_eq!(length, 32);
            assert_eq!(write(&notes(&read), length, 16), text);
            assert!(check_bars(text, 16).is_ok());
        }
    }

    #[test]
    fn what_a_hand_played_goes_to_the_closest_sixteenth() {
        let mut played = notes(&[(0, 4, 60), (4, 4, 62), (40, 4, 64)]);
        played[0].length += 50;
        played[1].start += 30;
        assert_eq!(write(&played, 16, 16), "C4:4 D4:4 -:8");
    }

    #[test]
    fn chords_and_strokes_are_written_as_they_are_read() {
        let text = "-:4 Dm7:12 A#maj7:8 F#m7b5:8";
        let (chords, length) = parse_chords(text).unwrap();
        assert_eq!(length, 32);
        assert_eq!(write_chords(&chords, length), text);
        assert_eq!(parse_chords("Cb:4").unwrap().0[0].chord.root, 11);
        assert!(parse_chords("H:4").is_err());
        assert!(parse_chords("C13:4").is_err());

        let strokes = parse_strokes("D.U. M.B. 321.").unwrap();
        assert_eq!(write_strokes(&strokes), "D.U.M.B.321.");
        assert!(parse_strokes("z").is_err());
    }

    #[test]
    fn marks_and_velocities_agree() {
        for one in ['X', 'x', 'o', 'g', '.'] {
            assert_eq!(mark(velocity(one)), one);
        }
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
