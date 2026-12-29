//! A recorded note, and how to play it faster or slower.

use crate::files::wav::Audio;

/// 16 bits, because many of them are in memory at once.
#[derive(Default)]
pub struct Recording {
    samples: Vec<i16>,
    /// The first channel is the left one. With only one, both sides are equal.
    channels: usize,
    pub rate: f32,
}

impl Recording {
    pub fn new(audio: &Audio) -> Self {
        let whole = |sample: &f32| (sample * f32::from(i16::MAX)).round() as i16;
        Self {
            samples: audio.samples.iter().map(whole).collect(),
            channels: audio.channels,
            rate: audio.sample_rate as f32,
        }
    }

    pub fn frames(&self) -> usize {
        self.samples.len() / self.channels.max(1)
    }

    /// One side of a frame. Silent outside the recording.
    pub fn frame(&self, index: usize, side: usize) -> f32 {
        let index = index * self.channels + side;
        self.samples.get(index).copied().map_or(0.0, f32::from)
    }

    /// Both sides at any place, counted in recorded frames: a smooth curve
    /// through the four closest ones.
    pub fn at(&self, place: f64) -> [f32; 2] {
        let (index, x) = (place as usize, place.fract() as f32);
        let curve = |side: usize| {
            let a = index.checked_sub(1).map_or(0.0, |at| self.frame(at, side));
            let [b, c, d] = [0, 1, 2].map(|next| self.frame(index + next, side));
            let curve = (3.0 * (b - c) + d - a) * x + 2.0 * a - 5.0 * b + 4.0 * c - d;
            b + 0.5 * x * (c - a + x * curve)
        };
        let left = curve(0);
        [left, if self.channels == 2 { curve(1) } else { left }]
    }
}

/// The gain of a note `age` samples after it began, once it is released.
pub fn fade(age: u64, held: u64, release: f32) -> f32 {
    if age <= held {
        return 1.0;
    }
    let progress = ((age - held) as f32 / release).min(1.0);
    (-5.0 * progress).exp() * (1.0 - progress)
}
