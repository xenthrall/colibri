//! Audio already loaded in memory, always at the project's sample rate.

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, OnceLock};

use crate::engine::cleaning::Listened;
use crate::engine::resample::resample;
use crate::engine::voice::Analysis;
use crate::files::peaks::PeakPyramid;
use crate::model::cleaning::Cleaning;
use crate::model::voice::VoiceChange;
use crate::{Result, files::wav};

/// Loaded audio by file name. `Arc` lets the playback thread share the samples
/// without copying them.
pub type Sources = HashMap<String, Arc<Source>>;

pub struct Source {
    /// Interleaved samples.
    samples: Vec<f32>,
    channels: usize,
    sample_rate: u32,
    peaks: PeakPyramid,
    /// Only needed to change the voice.
    analysis: OnceLock<Analysis>,
    /// Only needed to clean it.
    listened: OnceLock<Listened>,
}

impl Source {
    pub fn new(samples: Vec<f32>, channels: usize, sample_rate: u32) -> Self {
        let peaks = PeakPyramid::new(&samples, channels);
        Self {
            samples,
            channels: channels.max(1),
            sample_rate,
            peaks,
            analysis: OnceLock::new(),
            listened: OnceLock::new(),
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
        Ok(Self::new(samples, audio.channels, sample_rate))
    }

    pub fn frames(&self) -> u64 {
        (self.samples.len() / self.channels) as u64
    }

    /// Left and right values. A mono source sounds equal on both sides.
    /// Positions after the end are silent.
    pub fn frame(&self, position: u64) -> (f32, f32) {
        frame(&self.samples, self.channels, position)
    }

    /// The first time it takes a moment: about a second for every few minutes
    /// of recording. Whoever asks meanwhile waits for the same one.
    pub fn analysis(&self) -> &Analysis {
        self.analysis.get_or_init(|| {
            let mono: Vec<f32> = self
                .samples
                .chunks_exact(self.channels)
                .map(|frame| frame.iter().sum::<f32>() / self.channels as f32)
                .collect();
            Analysis::new(&mono, self.sample_rate)
        })
    }

    /// Slow only the first time, as [`Self::analysis`].
    pub fn listened(&self) -> &Listened {
        self.listened
            .get_or_init(|| Listened::new(&self.samples, self.channels, self.sample_rate))
    }

    /// Does ahead of time the slow part of what a track asks for.
    pub fn prepare(&self, cleaning: Cleaning, voice: VoiceChange) {
        if cleaning.is_heard() {
            self.listened();
        }
        if voice.is_heard() {
            self.analysis();
        }
    }

    pub fn peaks(&self) -> &PeakPyramid {
        &self.peaks
    }
}

/// Left and right values of some interleaved samples.
pub fn frame(samples: &[f32], channels: usize, position: u64) -> (f32, f32) {
    let first = position as usize * channels;
    match samples.get(first..first + channels) {
        Some([mono]) => (*mono, *mono),
        Some([left, right, ..]) => (*left, *right),
        _ => (0.0, 0.0),
    }
}
