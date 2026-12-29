//! How a guitarist plays a pattern of chords: where the fingers go and in
//! which order the strings sound. The result is plain notes, so any melodic
//! instrument can play them.

use crate::model::pattern::Pattern;
use crate::model::strumming::{Chord, ChordKind, Stroke};
use crate::model::tempo::{Clock, TICKS_PER_STEP};

/// The open strings, from the thickest to the thinnest.
const STRINGS: [u8; 6] = [40, 45, 50, 55, 59, 64];

/// What the hand takes from one string to the next one.
const DOWN_SECONDS: f32 = 0.010;
const UP_SECONDS: f32 = 0.007;
/// How long a muted string sounds.
const MUTED_SECONDS: f32 = 0.03;
/// Going up, the hand only reaches the thinnest strings.
const UP_STRINGS: usize = 4;
/// Penalty of the shapes that leave the thick strings out, in frets.
const SMALL_SHAPE: u8 = 2;

/// Fret of each string, from the thickest one. `x` is not played.
struct Shape {
    kind: ChordKind,
    root: u8,
    frets: &'static str,
    slides: Slides,
}

#[derive(Clone, Copy, PartialEq)]
enum Slides {
    /// It needs its open strings.
    No,
    /// The index finger can replace the nut, so it works anywhere.
    Yes,
    /// The same, but with only four strings.
    Small,
}

const fn shape(kind: ChordKind, root: u8, frets: &'static str, slides: Slides) -> Shape {
    Shape {
        kind,
        root,
        frets,
        slides,
    }
}

const C: u8 = 0;
const D: u8 = 2;
const E: u8 = 4;
const F: u8 = 5;
const G: u8 = 7;
const A: u8 = 9;
const B: u8 = 11;

/// The shapes that people learn. The first of those in the same place wins.
const SHAPES: &[Shape] = {
    use ChordKind::*;
    use Slides::{No, Small, Yes};
    &[
        shape(Major, C, "x32010", No),
        shape(Major, G, "320003", No),
        shape(Major, E, "022100", Yes),
        shape(Major, A, "x02220", Yes),
        shape(Major, D, "xx0232", Small),
        shape(Minor, E, "022000", Yes),
        shape(Minor, A, "x02210", Yes),
        shape(Minor, D, "xx0231", Small),
        shape(Seventh, C, "x32310", No),
        shape(Seventh, G, "320001", No),
        shape(Seventh, B, "x21202", No),
        shape(Seventh, E, "020100", Yes),
        shape(Seventh, A, "x02020", Yes),
        shape(Seventh, D, "xx0212", Small),
        shape(MajorSeventh, C, "x32000", No),
        shape(MajorSeventh, G, "320002", No),
        shape(MajorSeventh, F, "xx3210", No),
        shape(MajorSeventh, E, "021100", No),
        shape(MajorSeventh, E, "0x110x", Yes),
        shape(MajorSeventh, A, "x02120", Yes),
        shape(MajorSeventh, D, "xx0222", Small),
        shape(MinorSeventh, E, "020000", Yes),
        shape(MinorSeventh, A, "x02010", Yes),
        shape(MinorSeventh, D, "xx0211", Small),
        shape(Sus2, C, "x30013", No),
        shape(Sus2, F, "xx3013", No),
        shape(Sus2, G, "3x0233", No),
        shape(Sus2, E, "024400", No),
        shape(Sus2, A, "x02200", Yes),
        shape(Sus2, D, "xx0230", Small),
        shape(Sus4, C, "x33011", No),
        shape(Sus4, G, "3x0013", No),
        shape(Sus4, E, "022200", Yes),
        shape(Sus4, A, "x02230", Yes),
        shape(Sus4, D, "xx0233", Small),
        shape(Sixth, C, "x32210", No),
        shape(Sixth, G, "320000", No),
        shape(Sixth, E, "022120", Yes),
        shape(Sixth, A, "x02222", Yes),
        shape(Sixth, D, "xx0202", Small),
        shape(AddNinth, C, "x32030", No),
        shape(AddNinth, D, "x54230", No),
        shape(AddNinth, F, "xx3213", No),
        shape(AddNinth, G, "320203", No),
        shape(AddNinth, E, "024100", Yes),
        shape(AddNinth, A, "x02420", Yes),
        shape(Power, E, "022xxx", Yes),
        shape(Power, A, "x022xx", Yes),
        shape(Power, D, "xx023x", Small),
        shape(Diminished, E, "0120xx", Yes),
        shape(Diminished, A, "x0121x", Yes),
        shape(Diminished, D, "xx0131", Small),
        shape(HalfDiminished, E, "0100xx", Yes),
        shape(HalfDiminished, A, "x0101x", Yes),
        shape(HalfDiminished, D, "xx0111", Small),
        shape(Augmented, C, "x32110", No),
        shape(Augmented, E, "032110", Yes),
        shape(Augmented, A, "x03221", Yes),
        shape(Augmented, D, "xx0332", Small),
    ]
};

/// The pitch of each string, from the thickest one: the easiest shape of the
/// chord. The capo is a new nut, some frets higher.
pub fn voicing(chord: Chord, capo: u8) -> [Option<u8>; 6] {
    let root = (chord.root + 12 - capo % 12) % 12;
    let candidates = SHAPES.iter().filter_map(|shape| {
        let up = (root + 12 - shape.root) % 12;
        let usable = shape.kind == chord.kind && (up == 0 || shape.slides != Slides::No);
        let penalty = if shape.slides == Slides::Small && up > 0 {
            SMALL_SHAPE
        } else {
            0
        };
        usable.then_some((up + penalty, up, shape))
    });
    let mut pitches = [None; 6];
    if let Some((_, up, shape)) = candidates.min_by_key(|(effort, ..)| *effort) {
        for ((pitch, open), fret) in pitches.iter_mut().zip(STRINGS).zip(shape.frets.bytes()) {
            *pitch = fret
                .is_ascii_digit()
                .then(|| open + capo + up + (fret - b'0'));
        }
    }
    pitches
}

/// A string that is plucked. Ticks are those of the pattern, without swing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pluck {
    pub start: u64,
    pub end: u64,
    pub pitch: u8,
    /// From 0 to 1.
    pub velocity: f32,
    pub muted: bool,
}

/// Everything that sounds in one turn of the pattern.
pub fn plucks(pattern: &Pattern, clock: Clock) -> Vec<Pluck> {
    let Some(strumming) = &pattern.strumming else {
        return Vec::new();
    };
    let ticks = |seconds: f32| clock.ticks((seconds * clock.sample_rate as f32) as u64);
    let bar = clock.tempo.ticks_per_bar();
    let length = pattern.length(clock.tempo);
    let mut plucks: Vec<Pluck> = Vec::new();
    // What each string is still playing.
    let mut ringing: [Option<usize>; 6] = [None; 6];

    for step in 0..length / TICKS_PER_STEP {
        let tick = step * TICKS_PER_STEP;
        let inside = tick % bar;
        let stroke = strumming.strokes.get((inside / TICKS_PER_STEP) as usize);
        let stroke = stroke.copied().unwrap_or(Stroke::Rest);
        let Some((chord, next)) = strumming.chord_at(tick) else {
            continue;
        };
        let end = next.unwrap_or(length).min(length);
        let pitches = voicing(chord, strumming.capo);
        let played = strings(stroke, &pitches);
        let muted = stroke == Stroke::Muted;
        if muted {
            for index in ringing.iter_mut().filter_map(Option::take) {
                plucks[index].end = plucks[index].end.min(tick);
            }
        }
        let accent = accent(inside, clock.tempo.ticks_per_beat());
        let (gap, force) = match stroke {
            Stroke::Up => (UP_SECONDS, 0.68),
            Stroke::Muted => (UP_SECONDS, 0.62),
            Stroke::Down => (DOWN_SECONDS, 0.82),
            _ => (0.0, 0.8),
        };
        for (order, string) in played.into_iter().enumerate() {
            let Some(pitch) = pitches[string] else {
                continue;
            };
            let start = tick + ticks(gap * order as f32);
            if let Some(index) = ringing[string].take() {
                plucks[index].end = plucks[index].end.min(start);
            }
            let end = if muted {
                start + ticks(MUTED_SECONDS)
            } else {
                ringing[string] = Some(plucks.len());
                end
            };
            // The hand loses strength on its way, and it is never exact.
            let lost = 1.0 - 0.03 * order as f32;
            plucks.push(Pluck {
                start,
                end: end.max(start + 1),
                pitch,
                velocity: force * accent * lost * unevenness(step, string),
                muted,
            });
        }
    }
    plucks
}

/// The strings of a stroke, in the order the hand finds them.
fn strings(stroke: Stroke, pitches: &[Option<u8>; 6]) -> Vec<usize> {
    let sounding = || (0..pitches.len()).filter(|string| pitches[*string].is_some());
    let thinnest = |position: usize| sounding().rev().skip(position).take(1).collect();
    match stroke {
        Stroke::Rest => Vec::new(),
        Stroke::Down | Stroke::Muted => sounding().collect(),
        Stroke::Up => sounding().rev().take(UP_STRINGS).collect(),
        Stroke::Bass => sounding().take(1).collect(),
        Stroke::Third => thinnest(2),
        Stroke::Second => thinnest(1),
        Stroke::First => thinnest(0),
    }
}

/// How much the hand leans on each place of the bar.
fn accent(inside: u64, beat: u64) -> f32 {
    if inside == 0 {
        1.0
    } else if inside.is_multiple_of(beat) {
        0.9
    } else if inside.is_multiple_of(2 * TICKS_PER_STEP) {
        0.8
    } else {
        0.72
    }
}

/// Up to 6 % more or less. It depends only on the place, so the song always
/// sounds the same.
fn unevenness(step: u64, string: usize) -> f32 {
    let mixed = (step * 6 + string as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    let random = (mixed >> 48) as f32 / f32::from(u16::MAX);
    0.94 + 0.12 * random
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::pattern::PatternKind;
    use crate::model::strumming::{PlacedChord, Strumming};
    use crate::model::tempo::Tempo;

    const KINDS: &[(ChordKind, &[u8])] = &[
        (ChordKind::Major, &[0, 4, 7]),
        (ChordKind::Minor, &[0, 3, 7]),
        (ChordKind::Seventh, &[0, 4, 7, 10]),
        (ChordKind::MajorSeventh, &[0, 4, 7, 11]),
        (ChordKind::MinorSeventh, &[0, 3, 7, 10]),
        (ChordKind::Sus2, &[0, 2, 7]),
        (ChordKind::Sus4, &[0, 5, 7]),
        (ChordKind::Sixth, &[0, 4, 7, 9]),
        (ChordKind::AddNinth, &[0, 2, 4, 7]),
        (ChordKind::Power, &[0, 7]),
        (ChordKind::Diminished, &[0, 3, 6]),
        (ChordKind::HalfDiminished, &[0, 3, 6, 10]),
        (ChordKind::Augmented, &[0, 4, 8]),
    ];

    fn chord(root: u8, kind: ChordKind) -> Chord {
        Chord { root, kind }
    }

    fn played(strokes: &[Stroke], chords: &[(u64, Chord)]) -> Vec<Pluck> {
        let mut pattern = Pattern::new(1, "Prueba".into(), PatternKind::Chords);
        pattern.bars = 1;
        let place = |(start, chord): &(u64, Chord)| PlacedChord {
            start: *start,
            chord: *chord,
        };
        pattern.strumming = Some(Strumming {
            chords: chords.iter().map(place).collect(),
            strokes: strokes.to_vec(),
            capo: 0,
        });
        let clock = Clock {
            tempo: Tempo::default(),
            sample_rate: 48_000,
        };
        plucks(&pattern, clock)
    }

    #[test]
    fn every_chord_has_all_its_notes_and_its_root_below() {
        for (kind, steps) in KINDS {
            for root in 0..12 {
                for capo in 0..=7 {
                    let name = format!("{kind:?} {root}, capo {capo}");
                    let pitches = voicing(chord(root, *kind), capo);
                    let pitches: Vec<u8> = pitches.into_iter().flatten().collect();
                    assert_eq!(pitches[0] % 12, root, "{name}");
                    let mut found: Vec<_> = pitches.iter().map(|p| (p + 12 - root) % 12).collect();
                    found.sort_unstable();
                    found.dedup();
                    // The fifth is the only one that a shape may leave out.
                    let needed = steps.iter().filter(|step| **step != 7 || steps.len() < 4);
                    assert!(found.iter().all(|step| steps.contains(step)), "{name}");
                    assert!(
                        needed.into_iter().all(|step| found.contains(step)),
                        "{name}"
                    );
                }
            }
        }
    }

    #[test]
    fn the_shapes_are_the_ones_that_people_play() {
        let frets = |root, kind, capo| {
            let pitches = voicing(chord(root, kind), capo);
            let frets = pitches.iter().zip(STRINGS).map(|(pitch, open)| {
                pitch.map_or("x".into(), |pitch| (pitch - open - capo).to_string())
            });
            frets.collect::<String>()
        };
        assert_eq!(frets(C, ChordKind::Major, 0), "x32010");
        assert_eq!(frets(F, ChordKind::Major, 0), "133211");
        assert_eq!(frets(B, ChordKind::Minor, 0), "x24432");
        assert_eq!(frets(3, ChordKind::Major, 0), "xx1343");
        // A with the shape of G.
        assert_eq!(frets(A, ChordKind::Major, 2), "320003");
    }

    #[test]
    fn the_strings_sound_one_after_another() {
        let am = chord(A, ChordKind::Minor);
        let down = played(&[Stroke::Down], &[(0, am)]);
        let pitches: Vec<_> = down.iter().map(|pluck| pluck.pitch).collect();
        assert_eq!(pitches, [45, 52, 57, 60, 64]);
        assert!(down.is_sorted_by(|a, b| a.start < b.start));
        assert!(down.iter().all(|pluck| pluck.end == 3_840));

        let up = played(&[Stroke::Up], &[(0, am)]);
        assert_eq!((up.len(), up[0].pitch), (4, 64));
        assert!(up[0].velocity < down[0].velocity);
    }

    #[test]
    fn a_string_rings_until_it_is_used_again() {
        use Stroke::{Bass, First, Muted, Rest};
        let am = chord(A, ChordKind::Minor);
        let strokes = [Bass, First, First, Rest, Muted];
        let list = played(&strokes, &[(0, am)]);
        assert_eq!((list[0].start, list[0].end), (0, 960));
        assert_eq!((list[1].start, list[1].end), (240, 480));
        assert_eq!((list[2].start, list[2].end), (480, 960));
        assert!(list[3..].iter().all(|pluck| pluck.muted));
        assert!(list[3..].iter().all(|pluck| pluck.end - pluck.start < 60));
    }

    #[test]
    fn another_chord_stops_the_previous_one() {
        let (am, em) = (chord(A, ChordKind::Minor), chord(E, ChordKind::Minor));
        let mut strokes = [Stroke::Rest; 16];
        strokes[0] = Stroke::Down;
        strokes[10] = Stroke::Down;
        let list = played(&strokes, &[(0, am), (1_920, em)]);
        assert!(list[..5].iter().all(|pluck| pluck.end == 1_920));
        assert_eq!((list[5].start, list[5].pitch), (2_400, 40));
        // Nothing sounds before the first chord.
        assert!(played(&strokes, &[(2_880, em)]).is_empty());
    }
}
