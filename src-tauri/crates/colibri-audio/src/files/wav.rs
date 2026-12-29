//! Reading and writing WAV files with hound.

use std::fs::File;
use std::io::BufWriter;
use std::path::Path;

use hound::{SampleFormat, WavReader, WavSpec, WavWriter};

use crate::{Action, Error, Result};

/// Interleaved samples with what is needed to understand them.
pub struct Audio {
    pub samples: Vec<f32>,
    pub channels: usize,
    pub sample_rate: u32,
}

/// Project audio is stored as 32-bit float, the same format used in memory.
pub fn create(
    path: &Path,
    channels: usize,
    sample_rate: u32,
) -> Result<WavWriter<BufWriter<File>>> {
    let spec = WavSpec {
        channels: channels as u16,
        sample_rate,
        bits_per_sample: 32,
        sample_format: SampleFormat::Float,
    };
    WavWriter::create(path, spec).map_err(|error| write_error(path, error))
}

pub fn write(path: &Path, audio: &Audio) -> Result<()> {
    let mut writer = create(path, audio.channels, audio.sample_rate)?;
    for &sample in &audio.samples {
        writer
            .write_sample(sample)
            .map_err(|error| write_error(path, error))?;
    }
    writer.finalize().map_err(|error| write_error(path, error))
}

pub fn read(path: &Path) -> Result<Audio> {
    let mut reader = WavReader::open(path).map_err(|error| read_error(path, error))?;
    let spec = reader.spec();
    let samples = match spec.sample_format {
        SampleFormat::Float => reader.samples::<f32>().collect::<hound::Result<Vec<_>>>(),
        SampleFormat::Int => {
            let scale = 1.0 / (1_i64 << (spec.bits_per_sample - 1)) as f32;
            reader
                .samples::<i32>()
                .map(|sample| Ok(sample? as f32 * scale))
                .collect()
        }
    }
    .map_err(|error| read_error(path, error))?;

    Ok(Audio {
        samples,
        channels: usize::from(spec.channels),
        sample_rate: spec.sample_rate,
    })
}

pub fn write_error(path: &Path, error: impl std::fmt::Display) -> Error {
    failed(Action::WriteFile, path, error)
}

pub fn read_error(path: &Path, error: impl std::fmt::Display) -> Error {
    failed(Action::ReadFile, path, error)
}

fn failed(action: Action, path: &Path, error: impl std::fmt::Display) -> Error {
    let name = path.file_name().unwrap_or(path.as_os_str());
    Error::Failed {
        action,
        file: Some(name.to_string_lossy().into_owned()),
        detail: error.to_string(),
    }
}
