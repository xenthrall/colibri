//! Renders the whole mix into a WAV that any program can open.

use std::path::Path;

use hound::{SampleFormat, WavSpec, WavWriter};

use crate::engine::mix::{Mix, Voices};
use crate::files::wav::write_error;
use crate::{Error, Result};

const BLOCK_FRAMES: usize = 4096;
const MAX_24_BITS: f32 = 8_388_607.0;

/// Writes a stereo WAV of 24 bits and returns the loudest sample found. More
/// than 1.0 means that the mix was too loud and got clipped.
pub fn export_wav(mix: &Mix, sample_rate: u32, path: &Path) -> Result<f32> {
    if mix.length() == 0 {
        return Err(Error::Invalid(
            "Todavía no hay nada que exportar. Graba, importa un audio o crea un ritmo.",
        ));
    }

    // Written apart, so a failure never leaves a broken file with the name the
    // user chose nor destroys a previous export.
    let temporary = path.with_extension("wav.parcial");
    let result = write_mix(mix, sample_rate, &temporary).and_then(|loudest| {
        std::fs::rename(&temporary, path).map_err(|error| write_error(path, error))?;
        Ok(loudest)
    });
    if result.is_err() {
        let _ = std::fs::remove_file(&temporary);
    }
    result
}

fn write_mix(mix: &Mix, sample_rate: u32, path: &Path) -> Result<f32> {
    let spec = WavSpec {
        channels: 2,
        sample_rate,
        bits_per_sample: 24,
        sample_format: SampleFormat::Int,
    };
    let failed = |error| write_error(path, error);
    let mut writer = WavWriter::create(path, spec).map_err(failed)?;
    let mut block = vec![0.0; BLOCK_FRAMES * 2];
    let mut loudest = 0.0_f32;
    let mut position = 0;
    let mut voices = Voices::default();

    while position < mix.length() {
        let frames = (mix.length() - position).min(BLOCK_FRAMES as u64);
        let block = &mut block[..frames as usize * 2];
        mix.render(position, &mut voices, block);
        for &mut sample in block {
            loudest = loudest.max(sample.abs());
            let value = (sample.clamp(-1.0, 1.0) * MAX_24_BITS).round() as i32;
            writer.write_sample(value).map_err(failed)?;
        }
        position += frames;
    }
    writer.finalize().map_err(failed)?;
    Ok(loudest)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::project::Project;
    use crate::{files::wav, testing};

    #[test]
    fn the_file_contains_the_same_mix_that_is_heard() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("mezcla.wav");
        let mix = Mix::new(&testing::project(), &testing::bank());
        export_wav(&mix, testing::RATE, &path).unwrap();

        let mut expected = vec![0.0; 2 * 300];
        mix.render(0, &mut Voices::default(), &mut expected);
        let written = wav::read(&path).unwrap();
        assert_eq!((written.channels, written.sample_rate), (2, testing::RATE));
        assert_eq!(written.samples.len(), expected.len());
        for (written, expected) in written.samples.iter().zip(&expected) {
            assert!((written - expected).abs() < 1e-6);
        }
        assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 1);
    }

    #[test]
    fn a_mix_that_is_too_loud_is_reported() {
        let folder = tempfile::tempdir().unwrap();
        let mut project = testing::project();
        project.tracks[0].audio_clips_mut().unwrap()[0].source_start = 800;
        let mut louder = project.tracks[0].clone();
        louder.id = 9;
        louder.volume_db = 6.0;
        project.tracks.push(louder);

        let mix = Mix::new(&project, &testing::bank());
        let loudest = export_wav(&mix, testing::RATE, &folder.path().join("a.wav")).unwrap();
        assert!(loudest > 1.0);
    }

    #[test]
    fn an_empty_project_is_not_exported() {
        let empty = Project {
            tracks: Vec::new(),
            ..testing::project()
        };
        let mix = Mix::new(&empty, &testing::bank());

        assert!(export_wav(&mix, testing::RATE, Path::new("nada.wav")).is_err());
    }
}
