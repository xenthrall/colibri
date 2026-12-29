//! What changes a sound that already exists. The settings are in
//! [`crate::model::effects`] and the order in which they are applied, in
//! [`crate::engine::desk`].
//!
//! Every effect has two parts, like the notes of the synthesizer: one that is
//! calculated once from the settings and never changes, and a `Memory` with
//! what it remembers from one sample to the next. All of them work on
//! interleaved stereo, in place, and give the same result with any block size.

pub mod compressor;
pub(crate) mod delay;
pub mod echo;
pub mod equalizer;
pub mod limiter;
pub mod reverb;

/// A sound that fades forever ends in numbers so small that the processor
/// becomes slow with them. From here on, it is silence.
fn settle(sample: f32) -> f32 {
    if sample.abs() < 1e-15 { 0.0 } else { sample }
}

/// How much a filter of one pole advances on each sample.
fn one_pole(frequency: f32, sample_rate: u32) -> f32 {
    1.0 - (-std::f32::consts::TAU * frequency / sample_rate as f32).exp()
}

#[cfg(test)]
mod testing {
    //! Sounds to measure the effects with.

    pub const RATE: u32 = 48_000;

    /// The same wave on both sides.
    pub fn sine(frequency: f32, level: f32, frames: usize) -> Vec<f32> {
        let step = std::f64::consts::TAU * f64::from(frequency) / f64::from(RATE);
        let wave = (0..frames).map(|at| (at as f64 * step).sin() as f32 * level);
        wave.flat_map(|sample| [sample, sample]).collect()
    }

    /// Different on each side, always the same numbers.
    pub fn noise(frames: usize) -> Vec<f32> {
        let mut seed = 7_u32;
        let mut next = || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            seed as f32 / u32::MAX as f32 - 0.5
        };
        (0..frames * 2).map(|_| next()).collect()
    }

    pub fn rms(sound: &[f32]) -> f32 {
        (sound.iter().map(|sample| sample * sample).sum::<f32>() / sound.len() as f32).sqrt()
    }

    pub fn db(gain: f32) -> f32 {
        20.0 * gain.log10()
    }

    /// Checks that a process gives the same result in blocks of any size.
    pub fn assert_any_block(sound: &[f32], process: impl Fn(&mut dyn Iterator<Item = &mut [f32]>)) {
        let run = |size: usize| {
            let mut out = sound.to_vec();
            process(&mut out.chunks_mut(size * 2));
            out
        };
        let whole = run(sound.len());
        for size in [64, 256, 1024, 37] {
            assert!(run(size) == whole, "blocks of {size}");
        }
    }
}
