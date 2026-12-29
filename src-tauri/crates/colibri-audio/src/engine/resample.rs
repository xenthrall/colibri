//! Sample rate conversion with rubato.

use rubato::audioadapter_buffers::direct::InterleavedSlice;
use rubato::{Fft, FixedSync, Resampler};

use crate::{Error, Result};

const CHUNK: usize = 1024;

/// Converts a whole recording. The result starts at the same instant and lasts
/// the same as the original.
pub fn resample(samples: Vec<f32>, channels: usize, from: u32, to: u32) -> Result<Vec<f32>> {
    if from == to || samples.is_empty() {
        return Ok(samples);
    }
    let frames = samples.len() / channels;
    let mut resampler = Fft::<f32>::new(
        from as usize,
        to as usize,
        CHUNK,
        channels,
        FixedSync::Input,
    )
    .map_err(conversion_error)?;
    let input = InterleavedSlice::new(&samples, channels, frames).map_err(conversion_error)?;
    let output = resampler
        .process_all(&input, frames, None)
        .map_err(conversion_error)?;
    Ok(output.take_data())
}

/// Converts stereo sound block by block while it plays.
pub struct StreamResampler {
    resampler: Fft<f32>,
    output: Vec<f32>,
    /// Frames of initial silence, added by the filter, still to be discarded.
    delay: usize,
}

impl StreamResampler {
    pub fn new(from: u32, to: u32) -> Result<Self> {
        let resampler = Fft::<f32>::new(from as usize, to as usize, CHUNK, 2, FixedSync::Input)
            .map_err(conversion_error)?;
        Ok(Self {
            output: vec![0.0; resampler.output_frames_max() * 2],
            delay: resampler.output_delay(),
            resampler,
        })
    }

    /// Stereo frames that `process` needs.
    pub fn input_frames(&self) -> usize {
        self.resampler.input_frames_next()
    }

    pub fn max_output_samples(&self) -> usize {
        self.output.len()
    }

    pub fn process(&mut self, input: &[f32]) -> Result<&[f32]> {
        let frames_in = input.len() / 2;
        let frames_out = self.output.len() / 2;
        let input = InterleavedSlice::new(input, 2, frames_in).map_err(conversion_error)?;
        let mut output =
            InterleavedSlice::new_mut(&mut self.output, 2, frames_out).map_err(conversion_error)?;
        let (_, written) = self
            .resampler
            .process_into_buffer(&input, &mut output, None)
            .map_err(conversion_error)?;

        let skip = self.delay.min(written);
        self.delay -= skip;
        Ok(&self.output[skip * 2..written * 2])
    }
}

fn conversion_error(error: impl std::fmt::Display) -> Error {
    Error::file("convertir la frecuencia del audio", error)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(rate: u32, frames: usize) -> Vec<f32> {
        (0..frames)
            .map(|i| (i as f32 / rate as f32 * 440.0 * std::f32::consts::TAU).sin() * 0.5)
            .collect()
    }

    /// Ignores the edges, where any filter rings a little.
    fn assert_close(actual: &[f32], expected: &[f32]) {
        let edge = 2000;
        for index in edge..actual.len().min(expected.len()) - edge {
            let difference = (actual[index] - expected[index]).abs();
            assert!(difference < 0.01, "sample {index}: {difference}");
        }
    }

    #[test]
    fn a_tone_keeps_its_pitch_length_and_place() {
        for (from, to) in [(44_100, 48_000), (48_000, 44_100), (16_000, 48_000)] {
            let converted = resample(tone(from, from as usize), 1, from, to).unwrap();

            assert!(converted.len().abs_diff(to as usize) <= 1);
            assert_close(&converted, &tone(to, to as usize));
        }
    }

    #[test]
    fn the_same_rate_changes_nothing() {
        let samples = tone(48_000, 500);
        assert_eq!(
            resample(samples.clone(), 1, 48_000, 48_000).unwrap(),
            samples
        );
    }

    #[test]
    fn streaming_in_blocks_stays_aligned() {
        let stereo: Vec<f32> = tone(44_100, 44_100).iter().flat_map(|&s| [s, s]).collect();
        let mut resampler = StreamResampler::new(44_100, 48_000).unwrap();
        let mut left = Vec::new();
        for block in stereo.chunks_exact(resampler.input_frames() * 2) {
            left.extend(resampler.process(block).unwrap().iter().step_by(2));
        }

        assert_close(&left, &tone(48_000, left.len()));
    }
}
