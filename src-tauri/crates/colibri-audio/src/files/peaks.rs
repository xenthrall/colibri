//! Waveform overviews. The interface never receives raw samples, only the
//! minimum and maximum of each block, at several zoom levels.

use crate::{Error, Result};

/// Samples summarized by each peak, from the closest zoom to the farthest.
/// Mirrored in `src/lib/peaks.ts`.
pub const LEVELS: [u32; 4] = [64, 256, 1024, 4096];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Peak {
    pub min: i16,
    pub max: i16,
}

impl Peak {
    fn from_samples(samples: &[f32]) -> Self {
        let mut min = f32::INFINITY;
        let mut max = f32::NEG_INFINITY;
        for &sample in samples {
            min = min.min(sample);
            max = max.max(sample);
        }
        Self {
            min: to_i16(min),
            max: to_i16(max),
        }
    }

    fn merge(peaks: &[Peak]) -> Self {
        let mut merged = Peak {
            min: i16::MAX,
            max: i16::MIN,
        };
        for peak in peaks {
            merged.min = merged.min.min(peak.min);
            merged.max = merged.max.max(peak.max);
        }
        merged
    }
}

/// Level used to draw a recording while it grows.
pub const LIVE_LEVEL: u32 = 256;

/// Summarizes a recording as its samples arrive.
pub struct LivePeaks {
    block: usize,
    current: Vec<f32>,
    peaks: Vec<Peak>,
}

impl LivePeaks {
    pub fn new(channels: usize) -> Self {
        let block = LIVE_LEVEL as usize * channels;
        Self {
            block,
            current: Vec::with_capacity(block),
            peaks: Vec::new(),
        }
    }

    pub fn push(&mut self, sample: f32) {
        self.current.push(sample);
        if self.current.len() == self.block {
            self.peaks.push(Peak::from_samples(&self.current));
            self.current.clear();
        }
    }

    /// Takes the peaks finished since the last call.
    pub fn take(&mut self) -> Vec<Peak> {
        std::mem::take(&mut self.peaks)
    }
}

/// The same waveform summarized once per entry in [`LEVELS`].
#[derive(Debug, Clone)]
pub struct PeakPyramid {
    levels: Vec<Vec<Peak>>,
}

impl PeakPyramid {
    /// Builds every level from interleaved samples. All channels are merged
    /// into a single waveform.
    pub fn new(interleaved: &[f32], channels: usize) -> Self {
        let block = LEVELS[0] as usize * channels.max(1);
        let mut levels = vec![
            interleaved
                .chunks(block)
                .map(Peak::from_samples)
                .collect::<Vec<_>>(),
        ];

        // Each level is a summary of the previous one, so the samples are
        // only read once.
        for pair in LEVELS.windows(2) {
            let ratio = (pair[1] / pair[0]) as usize;
            let previous = &levels[levels.len() - 1];
            let next = previous.chunks(ratio).map(Peak::merge).collect();
            levels.push(next);
        }

        Self { levels }
    }

    pub fn level(&self, samples_per_peak: u32) -> Result<&[Peak]> {
        LEVELS
            .iter()
            .position(|&level| level == samples_per_peak)
            .map(|index| self.levels[index].as_slice())
            .ok_or(Error::UnknownPeakLevel {
                level: samples_per_peak,
            })
    }
}

/// Packs peaks as little-endian `min, max` pairs, ready for an `Int16Array`.
pub fn to_bytes(peaks: &[Peak]) -> Vec<u8> {
    peaks
        .iter()
        .flat_map(|peak| [peak.min.to_le_bytes(), peak.max.to_le_bytes()])
        .flatten()
        .collect()
}

fn to_i16(sample: f32) -> i16 {
    (sample.clamp(-1.0, 1.0) * f32::from(i16::MAX)).round() as i16
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_single_loud_sample_survives_in_every_level() {
        let mut samples = vec![0.0; 10_000];
        samples[5_000] = 1.0;
        samples[5_001] = -1.0;
        let pyramid = PeakPyramid::new(&samples, 1);

        for level in LEVELS {
            let peak = pyramid.level(level).unwrap()[5_000 / level as usize];
            assert_eq!(peak.max, i16::MAX, "level {level}");
            assert_eq!(peak.min, -i16::MAX, "level {level}");
        }
    }

    #[test]
    fn live_peaks_match_the_final_ones() {
        let samples: Vec<f32> = (0..5_120).map(|i| (i as f32 * 0.013).sin()).collect();
        let mut live = LivePeaks::new(2);
        for &sample in &samples {
            live.push(sample);
        }

        let pyramid = PeakPyramid::new(&samples, 2);
        assert_eq!(live.take(), pyramid.level(LIVE_LEVEL).unwrap());
        assert!(live.take().is_empty());
    }

    #[test]
    fn the_last_incomplete_block_is_kept() {
        let pyramid = PeakPyramid::new(&[0.5; 65], 1);

        assert_eq!(pyramid.level(64).unwrap().len(), 2);
        assert_eq!(pyramid.level(4096).unwrap().len(), 1);
    }

    #[test]
    fn channels_are_merged_and_blocks_count_frames() {
        // Left is silent and right is loud, for exactly one block of frames.
        let interleaved = [0.0, 0.5].repeat(64);
        let pyramid = PeakPyramid::new(&interleaved, 2);

        let level = pyramid.level(64).unwrap();
        assert_eq!(level.len(), 1);
        assert_eq!((level[0].min, level[0].max), (0, to_i16(0.5)));
    }

    #[test]
    fn silence_without_samples_gives_no_peaks() {
        let pyramid = PeakPyramid::new(&[], 1);

        assert!(pyramid.level(4096).unwrap().is_empty());
    }

    #[test]
    fn unknown_levels_are_an_error() {
        let pyramid = PeakPyramid::new(&[0.0; 10], 1);

        assert_eq!(
            pyramid.level(100),
            Err(Error::UnknownPeakLevel { level: 100 })
        );
    }

    #[test]
    fn bytes_are_little_endian_pairs() {
        let bytes = to_bytes(&[Peak { min: -2, max: 258 }]);

        assert_eq!(bytes, [0xFE, 0xFF, 0x02, 0x01]);
    }
}
