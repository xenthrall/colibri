//! What a base and a change have in common: how the model writes instruments
//! and patterns, and how it is told what is wrong.

use colibri_audio::model::composer::Composer;
use colibri_audio::model::effects::EffectsPreset;
use colibri_audio::model::guitar::GuitarPreset;
use colibri_audio::model::instrument::{DrumKit, DrumSound, Instrument};
use colibri_audio::model::key::{Key, Scale};
use colibri_audio::model::notation;
use colibri_audio::model::pattern::PatternId;
use colibri_audio::model::piano::PianoPreset;
use colibri_audio::model::project::TrackId;
use colibri_audio::model::strumming::Strumming;
use colibri_audio::model::synth::SynthPreset;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use crate::tidy;

/// Longer than any song, so a mistake does not make an endless one.
pub const MAX_BARS: u64 = 400;

#[derive(Clone, Deserialize)]
pub struct WrittenKey {
    pub root: String,
    pub scale: Scale,
}

impl WrittenKey {
    pub fn key(&self) -> Written<Key> {
        let root = ROOTS.iter().position(|root| *root == self.root);
        let root = root.ok_or("key.root is not one of the allowed notes")? as u8;
        let scale = self.scale;
        Ok(Key { root, scale })
    }
}

#[derive(Clone, Deserialize)]
pub struct Pattern {
    pub name: String,
    pub notes: Option<String>,
    pub drums: Option<Drums>,
    pub chords: Option<String>,
    pub strokes: Option<String>,
    /// Of the notes of a melody.
    pub velocity: Option<u8>,
}

#[derive(Clone, Deserialize)]
pub struct Drums {
    pub swing: u8,
    pub rows: Vec<Row>,
}

#[derive(Clone, Deserialize)]
pub struct Row {
    pub sound: DrumSound,
    pub steps: String,
}

impl From<Key> for WrittenKey {
    fn from(key: Key) -> Self {
        Self {
            root: ROOTS[usize::from(key.root % 12)].into(),
            scale: key.scale,
        }
    }
}

pub const ROOTS: [&str; 12] = [
    "C", "C#", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B",
];

pub const TRACKS_AS_TEXT: &str =
    "`tracks` must be a list, without quotes around it, and with all its braces closed";

/// Some models send the whole thing, or its tracks, as text.
pub fn unwrapped(value: &Value) -> Value {
    let inside = |value: &Value| {
        let read = value.as_str().and_then(|text| {
            let read = serde_json::from_str(text);
            read.or_else(|_| serde_json::from_str(&closed(text))).ok()
        });
        read.unwrap_or_else(|| value.clone())
    };
    let mut value = inside(value);
    if let Some(tracks) = value.get_mut("tracks") {
        *tracks = inside(tracks);
    }
    value
}

/// Closes the braces and brackets that the model forgot in the middle: with so
/// many inside others it loses count, and repeats the same mistake when it is
/// told. What is cut at the end stays so, because some music would be missing.
fn closed(text: &str) -> String {
    let mut fixed = String::with_capacity(text.len() + 8);
    let mut open = Vec::new();
    let (mut quoted, mut escaped) = (false, false);
    let mut comma = 0;
    for letter in text.chars() {
        if quoted {
            quoted = escaped || letter != '"';
            escaped = letter == '\\' && !escaped;
        } else {
            match letter {
                '"' => quoted = true,
                ',' => comma = fixed.len(),
                '{' => open.push('}'),
                '[' => open.push(']'),
                // A list has no names: it ended before this one.
                ':' if open.last() == Some(&']') => {
                    fixed.insert(comma, ']');
                    open.pop();
                }
                '}' | ']' if open.contains(&letter) => {
                    while let Some(missing) = open.pop().filter(|last| *last != letter) {
                        fixed.push(missing);
                    }
                }
                _ => {}
            }
        }
        fixed.push(letter);
    }
    fixed
}

/// Keeps what went wrong to tell it to the model, all together.
pub fn note<T>(problems: &mut Vec<String>, place: &str, written: Written<T>) -> Option<T> {
    written
        .map_err(|Wrong(problem)| problems.push(format!("{place}: {problem}")))
        .ok()
}

pub type Written<T> = Result<T, Wrong>;

/// A sentence for the model.
pub struct Wrong(pub String);

impl From<&str> for Wrong {
    fn from(problem: &str) -> Self {
        Self(problem.into())
    }
}

impl From<colibri_audio::Error> for Wrong {
    fn from(error: colibri_audio::Error) -> Self {
        Self(match error {
            colibri_audio::Error::WrongNotation { detail } => detail,
            colibri_audio::Error::InvalidBars => {
                "a pattern has exactly 1, 2, 4 or 8 bars, not another number".into()
            }
            other => other.to_string(),
        })
    }
}

/// How a new track sounds.
pub struct Sound<'a> {
    pub name: &'a str,
    /// Family and preset, such as `piano.intimate`.
    pub instrument: &'a str,
    pub volume_db: f32,
    pub pan: f32,
    pub echo: f32,
    pub reverb: f32,
}

pub fn instrument(name: &str) -> Written<Instrument> {
    let (family, sound) = name.split_once('.').unwrap_or_default();
    Ok(match family {
        "piano" => Instrument::Piano(named::<PianoPreset>(sound)?.piano()),
        "guitar" => Instrument::Guitar(named::<GuitarPreset>(sound)?.guitar()),
        "synth" => Instrument::Synth(named::<SynthPreset>(sound)?.synth()),
        "drums" => Instrument::Drums(DrumKit {
            preset: named(sound)?,
            humanize: 0.25,
            ..DrumKit::default()
        }),
        _ => return Err(Wrong(format!("there is no instrument called «{name}»"))),
    })
}

pub fn instrument_name(instrument: &Instrument) -> String {
    let (family, preset) = match instrument {
        Instrument::Piano(piano) => ("piano", json!(piano.preset)),
        Instrument::Guitar(guitar) => ("guitar", json!(guitar.preset)),
        Instrument::Synth(synth) => ("synth", json!(synth.preset)),
        Instrument::Drums(kit) => ("drums", json!(kit.preset)),
    };
    format!("{family}.{}", preset.as_str().unwrap_or_default())
}

pub fn add_track(song: &mut Composer, sound: &Sound) -> Written<TrackId> {
    let (name, db, pan) = (sound.name, sound.volume_db, sound.pan);
    let (id, preset) = match instrument(sound.instrument)? {
        Instrument::Piano(piano) => (
            song.piano_track(name, piano, db, pan)?,
            EffectsPreset::Clean,
        ),
        Instrument::Guitar(guitar) => (
            song.guitar_track(name, guitar, db, pan)?,
            EffectsPreset::Clean,
        ),
        Instrument::Synth(synth) => {
            let effects = match synth.preset {
                SynthPreset::Bass | SynthPreset::SubBass | SynthPreset::Bass808 => {
                    EffectsPreset::Bass
                }
                SynthPreset::Pad => EffectsPreset::Pad,
                _ => EffectsPreset::Clean,
            };
            (song.synth_track(name, synth, db, pan)?, effects)
        }
        Instrument::Drums(kit) => (
            song.drum_track(name, kit.preset, kit.humanize, db)?,
            EffectsPreset::Drums,
        ),
    };
    song.effects(id, preset, sound.echo, sound.reverb)?;
    Ok(id)
}

/// `drums` is whether the track that is going to play it is a drum machine.
pub fn add_pattern(song: &mut Composer, drums: bool, pattern: &Pattern) -> Written<PatternId> {
    let bar = song.steps_per_bar();
    let name = &pattern.name;
    if drums {
        let written = pattern.drums.as_ref().ok_or("drums need `drums`")?;
        let steps: Vec<_> = written.rows.iter().map(|row| &row.steps[..]).collect();
        let (bars, steps) = tidy::rhythm(&steps, bar);
        let rows = written.rows.iter().zip(&steps);
        let rows: Vec<_> = rows.map(|(row, steps)| (row.sound, &steps[..])).collect();
        return Ok(song.pattern(name, bars, written.swing, &rows)?);
    }
    if let Some(chords) = &pattern.chords {
        let chords = tidy::melody(chords, bar);
        notation::check_bars(&chords, bar)?;
        let (chords, length) = notation::parse_chords(&chords)?;
        let mut strumming = Strumming {
            chords,
            ..Strumming::default()
        };
        if let Some(strokes) = &pattern.strokes {
            strumming.strokes = notation::parse_strokes(strokes)?;
        }
        return Ok(song.chords(name, (length / bar) as u32, strumming)?);
    }
    let notes = pattern.notes.as_ref();
    let notes = notes.ok_or("this instrument needs `notes`")?;
    let velocity = pattern.velocity.unwrap_or(100).clamp(40, 120);
    Ok(song.melody(name, velocity, &tidy::melody(notes, bar))?)
}

fn named<T: DeserializeOwned>(name: &str) -> Written<T> {
    serde_json::from_value(name.into())
        .map_err(|_| Wrong(format!("there is no sound called «{name}»")))
}

pub fn key_schema() -> Value {
    json!({
        "type": "object",
        "required": ["root", "scale"],
        "properties": {
            "root": {"type": "string", "enum": ROOTS},
            "scale": {"type": "string", "enum": ["major", "minor", "harmonicMinor", "dorian"]}
        }
    })
}

pub fn instrument_schema() -> Value {
    json!({"type": "string", "enum": [
        "piano.concert", "piano.intimate", "piano.bright",
        "guitar.steel", "guitar.nylon", "guitar.jazz",
        "synth.bass", "synth.subBass", "synth.bass808", "synth.electricPiano",
        "synth.organ", "synth.pad", "synth.bell", "synth.pluck", "synth.lead",
        "drums.electronic", "drums.acoustic", "drums.rock", "drums.jazz"
    ]})
}

pub fn drums_schema() -> Value {
    json!({
        "type": "object",
        "description": "Only for drums",
        "required": ["swing", "rows"],
        "properties": {
            "swing": {"type": "integer", "minimum": 0, "maximum": 60},
            "rows": {"type": "array", "items": {
                "type": "object",
                "required": ["sound", "steps"],
                "properties": {
                    "sound": {"type": "string", "enum": [
                        "kick", "snare", "closedHat", "openHat", "clap", "rim",
                        "lowTom", "midTom", "highTom", "crash", "ride"
                    ]},
                    "steps": {"type": "string"}
                }
            }}
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forgotten_braces_are_closed() {
        let right = json!([{
            "name": "a ]} \\\" b, c: d",
            "patterns": [{"drums": {"rows": [{"steps": "x."}]}}],
            "place": [{"bar": 1}]
        }]);
        let text = right.to_string();
        for forgotten in ["}]}]", "}]}}"] {
            let text = text.replacen("}]}}]", forgotten, 1);
            let read = unwrapped(&json!({"tracks": text}));
            assert_eq!(read["tracks"], right, "{text}");
        }
        for unreadable in ["I cannot", &text[..text.len() - 2]] {
            let arguments = json!({"tracks": unreadable});
            assert_eq!(unwrapped(&arguments), arguments);
        }
    }
}
