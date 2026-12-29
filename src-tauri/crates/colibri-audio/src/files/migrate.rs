//! Brings `project.json` files from older versions up to date.
//!
//! Each step turns one version into the next one, working on plain JSON: the
//! current types can change freely without breaking old steps. To change the
//! format, raise [`FORMAT_VERSION`], add a step and keep a file of the previous
//! version in `tests/fixtures/`.

use serde_json::{Value, json};

use crate::{Error, Result};

/// Written in every `project.json`.
pub const FORMAT_VERSION: u64 = 3;

pub fn upgrade(mut file: Value) -> Result<Value> {
    let version = file.get("version").and_then(Value::as_u64);
    let version = version.ok_or(Error::Invalid(
        "El archivo del proyecto está dañado: no dice su versión.",
    ))?;
    if version > FORMAT_VERSION {
        return Err(Error::Invalid(
            "Este proyecto se creó con una versión más nueva de Colibrí.",
        ));
    }

    if version < 2 {
        add_music(&mut file);
    }
    if version < 3 {
        add_pattern_kinds(&mut file);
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
