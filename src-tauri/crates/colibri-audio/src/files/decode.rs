//! Reads the audio formats people already have: WAV, MP3, FLAC, OGG, M4A, AIFF.

use std::fs::File;
use std::io::Cursor;
use std::path::Path;

use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::TrackType;
use symphonia::core::formats::probe::Hint;
use symphonia::core::io::{MediaSource, MediaSourceStream};

use crate::files::wav::{Audio, read_error};
use crate::{Error, Result};

pub const EXTENSIONS: [&str; 9] = [
    "wav", "mp3", "flac", "ogg", "oga", "m4a", "aac", "aiff", "aif",
];

/// Decodes a whole file. Only the first two channels are kept.
pub fn decode(path: &Path) -> Result<Audio> {
    let file = File::open(path).map_err(|error| read_error(path, error))?;
    decode_source(path, Box::new(file))
}

/// The same for a sound that is part of the application. The name says its
/// format.
pub fn decode_embedded(name: &str, bytes: &'static [u8]) -> Result<Audio> {
    decode_source(Path::new(name), Box::new(Cursor::new(bytes)))
}

fn decode_source(path: &Path, source: Box<dyn MediaSource>) -> Result<Audio> {
    let failed = |error: SymphoniaError| read_error(path, error);
    let unsupported = || Error::file("importar el archivo", "no contiene audio compatible");

    let stream = MediaSourceStream::new(source, Default::default());
    let mut hint = Hint::new();
    if let Some(extension) = path.extension().and_then(|extension| extension.to_str()) {
        hint.with_extension(extension);
    }

    let mut format = symphonia::default::get_probe()
        .probe(&hint, stream, Default::default(), Default::default())
        .map_err(|_| unsupported())?;
    let track = format
        .default_track(TrackType::Audio)
        .ok_or_else(unsupported)?;
    let track_id = track.id;
    let parameters = track
        .codec_params
        .as_ref()
        .and_then(|parameters| parameters.audio())
        .ok_or_else(unsupported)?;
    let mut decoder = symphonia::default::get_codecs()
        .make_audio_decoder(parameters, &Default::default())
        .map_err(|_| unsupported())?;

    let mut audio = Audio {
        samples: Vec::new(),
        channels: 0,
        sample_rate: 0,
    };
    let mut block: Vec<f32> = Vec::new();
    while let Some(packet) = format.next_packet().map_err(failed)? {
        if packet.track_id != track_id {
            continue;
        }
        let decoded = match decoder.decode(&packet) {
            Ok(decoded) => decoded,
            // A damaged fragment should not prevent using the rest.
            Err(SymphoniaError::DecodeError(_)) => continue,
            Err(error) => return Err(failed(error)),
        };
        let channels = decoded.spec().channels().count();
        if channels == 0 {
            continue;
        }
        if audio.channels == 0 {
            audio.channels = channels.min(2);
            audio.sample_rate = decoded.spec().rate();
        }
        block.resize(decoded.samples_interleaved(), 0.0);
        decoded.copy_to_slice_interleaved(&mut block);
        for frame in block.chunks_exact(channels) {
            let kept = channels.min(audio.channels);
            audio.samples.extend_from_slice(&frame[..kept]);
        }
    }

    if audio.samples.is_empty() {
        return Err(unsupported());
    }
    Ok(audio)
}
