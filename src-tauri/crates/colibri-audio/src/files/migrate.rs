//! Brings `project.json` files from older versions up to date.
//!
//! Each step turns one version into the next one, working on plain JSON: the
//! current types can change freely without breaking old steps. To change the
//! format, raise [`FORMAT_VERSION`], add a step and keep a file of the previous
//! version in `tests/fixtures/`.

use serde_json::{Value, json};

use crate::{Error, Result};

/// Written in every `project.json`.
pub const FORMAT_VERSION: u64 = 15;

pub fn upgrade(mut file: Value) -> Result<Value> {
    let version = file.get("version").and_then(Value::as_u64);
    let version = version.ok_or(Error::DamagedProject)?;
    if version > FORMAT_VERSION {
        return Err(Error::NewerProject);
    }

    if version < 2 {
        add_music(&mut file);
    }
    if version < 3 {
        add_pattern_kinds(&mut file);
    }
    if version < 4 {
        add_effects(&mut file);
    }
    if version < 5 {
        add_movement(&mut file);
    }
    // Version 6, the piano; 7, the guitar; and 8, patterns of chords. Nothing to add to older
    // songs, but an older Colibrí has to know that it cannot open the new ones.
    if version < 9 {
        add_drum_presets(&mut file);
    }
    if version < 10 {
        add_humanize(&mut file);
    }
    if version < 11 {
        add_voices(&mut file);
    }
    if version < 12 {
        add_cleaning(&mut file);
    }
    if version < 13 {
        add_tuning(&mut file);
    }
    if version < 14 {
        add_choir(&mut file);
    }
    if version < 15 {
        // Version 15: several recordings of the same part.
        set_in_audio(&mut file, "takes", &json!([]));
    }
    file["version"] = json!(FORMAT_VERSION);
    Ok(file)
}

/// Version 2: tempo, loop, patterns, and tracks that can be instruments.
fn add_music(file: &mut Value) {
    file["tempo"] = json!({ "centiBpm": 9000, "beats": 4, "beatUnit": 4 });
    file["loop"] = json!({ "enabled": false, "start": 0, "end": 15360 });
    file["patterns"] = json!([]);
    let tracks = file.get_mut("tracks").and_then(Value::as_array_mut);
    for track in tracks.into_iter().flatten() {
        if let Some(track) = track.as_object_mut() {
            let clips = track.remove("clips").unwrap_or(json!([]));
            track.insert("content".into(), json!({ "type": "audio", "clips": clips }));
        }
    }
}

/// Version 3: melodies. Until then every pattern was for drums.
fn add_pattern_kinds(file: &mut Value) {
    let patterns = file.get_mut("patterns").and_then(Value::as_array_mut);
    for pattern in patterns.into_iter().flatten() {
        pattern["kind"] = json!("drums");
    }
}

/// Version 5: pitch that moves, saturation and vowels, all turned off.
fn add_movement(file: &mut Value) {
    let tracks = file.get_mut("tracks").and_then(Value::as_array_mut);
    for track in tracks.into_iter().flatten() {
        let Some(instrument) = track.pointer_mut("/content/instrument") else {
            continue;
        };
        if instrument["type"] == "synth" {
            for name in ["punch", "glide", "vibrato", "drive"] {
                instrument[name] = json!(0.0);
            }
            instrument["vowel"] = json!(null);
        }
    }
}

/// Version 9: real drum kits. Until then there was only the electronic one.
fn add_drum_presets(file: &mut Value) {
    set_in_drums(file, "preset", &json!("electronic"));
}

/// Version 10: drums that do not play like a machine, turned off.
fn add_humanize(file: &mut Value) {
    set_in_drums(file, "humanize", &json!(0.0));
}

/// Version 11: voices that can be changed, turned off.
fn add_voices(file: &mut Value) {
    let nothing = json!({ "enabled": false, "pitch": 0.0, "timbre": 1.0, "air": 0.0 });
    set_in_audio(file, "voice", &nothing);
}

/// Version 12: voices that can be cleaned, turned off.
fn add_cleaning(file: &mut Value) {
    let nothing = json!({
        "enabled": false,
        "noise": 0.0,
        "gaps": 0.0,
        "hiss": 0.0,
        "evenness": 0.0,
    });
    set_in_audio(file, "cleaning", &nothing);
}

/// Version 13: voices brought into tune, turned off.
fn add_tuning(file: &mut Value) {
    let nothing = json!({ "enabled": false, "amount": 0.8, "quickness": 0.4 });
    set_in_audio(file, "tuning", &nothing);
}

/// Version 14: singers that accompany the voice, turned off.
fn add_choir(file: &mut Value) {
    let nothing = json!({
        "enabled": false,
        "doubles": 0.6,
        "above": 0.0,
        "below": 0.0,
        "octave": 0.0,
        "width": 0.8,
    });
    set_in_audio(file, "choir", &nothing);
}

fn set_in_audio(file: &mut Value, name: &str, value: &Value) {
    let tracks = file.get_mut("tracks").and_then(Value::as_array_mut);
    for track in tracks.into_iter().flatten() {
        if let Some(content) = track.get_mut("content")
            && content["type"] == "audio"
        {
            content[name] = value.clone();
        }
    }
}

fn set_in_drums(file: &mut Value, name: &str, value: &Value) {
    let tracks = file.get_mut("tracks").and_then(Value::as_array_mut);
    for track in tracks.into_iter().flatten() {
        if let Some(instrument) = track.pointer_mut("/content/instrument")
            && instrument["type"] == "drums"
        {
            instrument[name] = value.clone();
        }
    }
}

/// Version 4: the mixing desk. Everything begins turned off, so the song
/// sounds as it did.
fn add_effects(file: &mut Value) {
    file["mixer"] = json!({
        "volumeDb": 0.0,
        "echo": { "time": "dottedEighth", "feedback": 0.35, "tone": 4000.0, "volumeDb": 0.0 },
        "reverb": { "space": "hall", "seconds": 2.0, "tone": 6000.0, "volumeDb": 0.0 },
    });
    let tracks = file.get_mut("tracks").and_then(Value::as_array_mut);
    for track in tracks.into_iter().flatten() {
        track["effects"] = json!({
            "equalizer": {
                "enabled": false,
                "lowCut": 20.0,
                "low": { "frequency": 120.0, "gainDb": 0.0 },
                "mid": { "frequency": 1000.0, "gainDb": 0.0 },
                "high": { "frequency": 8000.0, "gainDb": 0.0 },
            },
            "compressor": {
                "enabled": false,
                "amount": 0.4,
                "ratio": 3.0,
                "attack": 0.01,
                "release": 0.15,
            },
            "echo": 0.0,
            "reverb": 0.0,
        });
    }
}
