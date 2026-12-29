//! Drum sounds made with formulas: no recordings, no downloads.
//!
//! They are calculated once per sample rate and stay in memory. The noise is
//! always the same, so exporting twice gives the same file.

use std::f32::consts::TAU;

use crate::model::instrument::DrumSound;

/// Silence of the last instants, so no sound ends abruptly.
const RELEASE_SECONDS: f32 = 0.01;

pub struct DrumSounds {
    /// In the order of [`DrumSound::ALL`].
    samples: [Vec<f32>; DrumSound::ALL.len()],
}

impl DrumSounds {
    pub fn new(sample_rate: u32) -> Self {
        let rate = sample_rate as f32;
        Self {
            samples: DrumSound::ALL.map(|sound| match sound {
                DrumSound::Kick => finish(kick(rate), rate, 0.85),
                DrumSound::Snare => finish(snare(rate), rate, 0.6),
                DrumSound::ClosedHat => finish(metal(rate, 0.09, 55.0, 7000.0), rate, 0.3),
                DrumSound::OpenHat => finish(metal(rate, 0.5, 8.0, 7000.0), rate, 0.3),
                DrumSound::Clap => finish(clap(rate), rate, 0.5),
                DrumSound::Rim => finish(rim(rate), rate, 0.45),
                DrumSound::LowTom => finish(tom(rate, 82.0), rate, 0.65),
                DrumSound::MidTom => finish(tom(rate, 116.0), rate, 0.6),
                DrumSound::HighTom => finish(tom(rate, 160.0), rate, 0.55),
                DrumSound::Crash => finish(metal(rate, 1.8, 2.8, 3500.0), rate, 0.4),
                DrumSound::Ride => finish(ride(rate), rate, 0.25),
            }),
        }
    }

    pub fn samples(&self, sound: DrumSound) -> &[f32] {
        &self.samples[sound as usize]
    }
}

fn synthesize(rate: f32, seconds: f32, mut formula: impl FnMut(f32) -> f32) -> Vec<f32> {
    let frames = (rate * seconds) as usize;
    (0..frames)
        .map(|frame| formula(frame as f32 / rate))
        .collect()
}

/// Same loudness at any sample rate, and a silent ending.
fn finish(mut samples: Vec<f32>, rate: f32, peak: f32) -> Vec<f32> {
    let loudest = samples.iter().fold(0.0_f32, |max, s| max.max(s.abs()));
    let gain = if loudest > 0.0 { peak / loudest } else { 0.0 };
    let count = samples.len();
    let release = rate * RELEASE_SECONDS;
    for (index, sample) in samples.iter_mut().enumerate() {
        *sample *= gain * ((count - index - 1) as f32 / release).min(1.0);
    }
    samples
}

/// A sine that falls quickly from 170 Hz to 48 Hz.
fn kick(rate: f32) -> Vec<f32> {
    let mut phase = 0.0;
    synthesize(rate, 0.45, |t| {
        let frequency = 48.0 + 122.0 * (-32.0 * t).exp();
        let sample = (TAU * phase).sin() * (-7.5 * t).exp();
        phase += frequency / rate;
        // A bit of saturation, so it is also heard in small speakers.
        (sample * 1.8).tanh()
    })
}

/// The skin (two tones) and the wires below it (noise).
fn snare(rate: f32) -> Vec<f32> {
    let mut noise = Noise::new(1);
    let mut wires = HighPass::new(1800.0, rate);
    synthesize(rate, 0.28, |t| {
        let skin = (TAU * 186.0 * t).sin() + 0.5 * (TAU * 332.0 * t).sin();
        let wires = wires.next(noise.next());
        0.55 * skin * (-26.0 * t).exp() + 0.8 * wires * (-17.0 * t).exp()
    })
}

/// Six square waves without harmony sound like metal once the lows are gone.
fn metal(rate: f32, seconds: f32, decay: f32, lowest: f32) -> Vec<f32> {
    const METAL: [f32; 6] = [2123.0, 2871.0, 3539.0, 4327.0, 5417.0, 6271.0];
    let mut noise = Noise::new(2);
    let (mut first, mut second) = (HighPass::new(lowest, rate), HighPass::new(lowest, rate));
    synthesize(rate, seconds, |t| {
        let metal: f32 = METAL.iter().map(|f| (TAU * f * t).sin().signum()).sum();
        let filtered = second.next(first.next(metal / 6.0 + 0.6 * noise.next()));
        filtered * (-decay * t).exp()
    })
}

/// The tip of the stick, clear, over the metal that keeps trembling.
fn ride(rate: f32) -> Vec<f32> {
    let mut samples = metal(rate, 1.2, 4.0, 6000.0);
    for (index, sample) in samples.iter_mut().enumerate() {
        let t = index as f32 / rate;
        let tip = (TAU * 3170.0 * t).sin() + (TAU * 4730.0 * t).sin();
        *sample = 0.6 * *sample + 0.12 * tip * (-14.0 * t).exp();
    }
    samples
}

/// Like the kick, higher and with less of a fall.
fn tom(rate: f32, pitch: f32) -> Vec<f32> {
    let mut phase = 0.0;
    synthesize(rate, 0.5, |t| {
        let frequency = pitch * (1.0 + 0.7 * (-28.0 * t).exp());
        let sample = (TAU * phase).sin() * (-8.0 * t).exp();
        phase += frequency / rate;
        (sample * 1.4).tanh()
    })
}

/// Wood against metal: two short tones.
fn rim(rate: f32) -> Vec<f32> {
    synthesize(rate, 0.07, |t| {
        let wood = (TAU * 1720.0 * t).sin() + 0.7 * (TAU * 540.0 * t).sin();
        wood * (-75.0 * t).exp()
    })
}

/// Several hands that never arrive at the same time.
fn clap(rate: f32) -> Vec<f32> {
    const HANDS: [f32; 3] = [0.0, 0.011, 0.022];
    const ROOM: f32 = 0.031;
    let mut noise = Noise::new(3);
    let (mut low, mut high) = (HighPass::new(900.0, rate), LowPass::new(3200.0, rate));
    synthesize(rate, 0.26, |t| {
        let hand = HANDS.iter().rfind(|start| t >= **start).unwrap_or(&0.0);
        let envelope = if t < ROOM {
            (-180.0 * (t - hand)).exp()
        } else {
            0.8 * (-19.0 * (t - ROOM)).exp()
        };
        high.next(low.next(noise.next())) * envelope
    })
}

/// Repeatable noise between -1 and 1 (xorshift).
struct Noise(u32);

impl Noise {
    fn new(seed: u32) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B9))
    }

    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as f32 / u32::MAX as f32 * 2.0 - 1.0
    }
}

struct LowPass {
    amount: f32,
    last: f32,
}

impl LowPass {
    fn new(frequency: f32, rate: f32) -> Self {
        Self {
            amount: 1.0 - (-TAU * frequency / rate).exp(),
            last: 0.0,
        }
    }

    fn next(&mut self, input: f32) -> f32 {
        self.last += self.amount * (input - self.last);
        self.last
    }
}

struct HighPass(LowPass);

impl HighPass {
    fn new(frequency: f32, rate: f32) -> Self {
        Self(LowPass::new(frequency, rate))
    }

    fn next(&mut self, input: f32) -> f32 {
        input - self.0.next(input)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sound_is_audible_never_clips_and_ends_in_silence() {
        for rate in [44_100, 48_000, 96_000] {
            let sounds = DrumSounds::new(rate);
            for sound in DrumSound::ALL {
                let samples = sounds.samples(sound);
                let loudest = samples.iter().fold(0.0_f32, |max, s| max.max(s.abs()));
                assert!((0.2..=0.9).contains(&loudest), "{sound:?}: {loudest}");
                assert_eq!(samples.last(), Some(&0.0));
                assert!(samples.iter().all(|sample| sample.is_finite()));
            }
        }
    }

    #[test]
    fn sounds_are_always_the_same() {
        let (first, second) = (DrumSounds::new(48_000), DrumSounds::new(48_000));
        for sound in DrumSound::ALL {
            assert_eq!(first.samples(sound), second.samples(sound));
        }
    }

    #[test]
    fn the_open_hat_rings_longer() {
        let sounds = DrumSounds::new(48_000);
        let length = |sound| sounds.samples(sound).len();
        assert!(length(DrumSound::OpenHat) > 4 * length(DrumSound::ClosedHat));
    }
}
