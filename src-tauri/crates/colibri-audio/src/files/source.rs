//! Audio already loaded in memory, always at the project's sample rate.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use crate::engine::resample::resample;
use crate::files::peaks::PeakPyramid;
use crate::{Result, files::wav};

/// Loaded audio by file name. `Arc` lets the playback thread share the samples
/// without copying them.
pub type Sources = HashMap<String, Arc<Source>>;

pub struct Source {
    /// Interleaved samples.
    samples: Vec<f32>,
    channels: usize,
    peaks: PeakPyramid,
}

impl Source {
    pub fn new(samples: Vec<f32>, channels: usize) -> Self {
        let peaks = PeakPyramid::new(&samples, channels);
        Self {
            samples,
            channels: channels.max(1),
            peaks,
        }
    }

    /// Reads a WAV of the project, converting it if it has another rate.
    pub fn load(path: &Path, sample_rate: u32) -> Result<Self> {
        let audio = wav::read(path)?;
        let samples = resample(
            audio.samples,
            audio.channels,
            audio.sample_rate,
            sample_rate,
        )?;
        Ok(Self::new(samples, audio.channels))
    }

    pub fn frames(&self) -> u64 {
        (self.samples.len() / self.channels) as u64
    }

    /// Left and right values. A mono source sounds equal on both sides.
    /// Positions after the end are silent.
    pub fn frame(&self, position: u64) -> (f32, f32) {
        let first = position as usize * self.channels;
        match self.samples.get(first..first + self.channels) {
            Some([mono]) => (*mono, *mono),
            Some([left, right, ..]) => (*left, *right),
            _ => (0.0, 0.0),
        }
    }

    pub fn peaks(&self) -> &PeakPyramid {
        &self.peaks
    }
}
