//! Keeps the mix below the maximum. It hears each sample a moment before
//! letting it out, so it can turn the volume down smoothly before a loud one
//! instead of cutting it.
//!
//! What never gets too loud comes out untouched, bit by bit.

use std::collections::VecDeque;

use crate::effects::delay::Delay;

/// Nothing comes out louder than this: a tenth of a decibel below the maximum.
const CEILING: f32 = 0.99;
const AHEAD_SECONDS: f32 = 0.003;
const RELEASE_SECONDS: f32 = 0.12;

#[derive(Clone)]
pub struct Limiter {
    ahead: usize,
    release: f32,
    delay: Delay<[f32; 2]>,
    /// Volume that each recent sample needs, only those that can still be the
    /// lowest: they always grow from front to back.
    lowest: VecDeque<(u64, f32)>,
    now: u64,
    /// The lowest volume of the window, recovering slowly.
    held: f32,
    /// The average of the last ones is a ramp that arrives just in time.
    recent: Delay<f32>,
    /// Volumes are never tiny, so this sum is exact and never drifts.
    sum: f64,
}

impl Limiter {
    pub fn new(sample_rate: u32) -> Self {
        let ahead = (sample_rate as f32 * AHEAD_SECONDS) as usize + 1;
        let mut limiter = Self {
            ahead,
            release: 1.0 - (-1.0 / (RELEASE_SECONDS * sample_rate as f32)).exp(),
            delay: Delay::default(),
            lowest: VecDeque::with_capacity(ahead + 2),
            now: 0,
            held: 1.0,
            recent: Delay::default(),
            sum: (ahead + 1) as f64,
        };
        limiter.delay.reserve(ahead);
        limiter.recent.reserve(ahead + 1);
        (0..=ahead).for_each(|_| limiter.recent.push(1.0));
        limiter
    }

    /// Frames between a sample entering and coming out.
    pub fn ahead(&self) -> usize {
        self.ahead
    }

    /// Returns the lowest volume it used: 1 if it did nothing.
    pub fn process(&mut self, block: &mut [f32]) -> f32 {
        let mut lowest = 1.0_f32;
        for frame in block.as_chunks_mut::<2>().0 {
            let gain = self.next_gain(frame[0].abs().max(frame[1].abs()));
            lowest = lowest.min(gain);
            let heard = self.delay.read(self.ahead);
            self.delay.push(*frame);
            *frame = heard.map(|sample| sample * gain);
        }
        lowest
    }

    fn next_gain(&mut self, peak: f32) -> f32 {
        let needed = if peak > CEILING {
            (CEILING / peak).max(1e-4)
        } else {
            1.0
        };
        while self.lowest.back().is_some_and(|(_, gain)| *gain >= needed) {
            self.lowest.pop_back();
        }
        self.lowest.push_back((self.now, needed));
        // It is remembered until its sample comes out.
        let oldest = self.now.saturating_sub(self.ahead as u64);
        while self.lowest.front().is_some_and(|(at, _)| *at < oldest) {
            self.lowest.pop_front();
        }
        self.now += 1;
        let target = self.lowest.front().map_or(1.0, |(_, gain)| *gain);

        // The second step makes sure that it arrives instead of approaching
        // forever.
        let recovered = self.held + (target - self.held) * self.release;
        self.held = recovered.max(self.held + 1e-6).min(target);
        self.sum += f64::from(self.held) - f64::from(self.recent.read(self.ahead + 1));
        self.recent.push(self.held);
        (self.sum / (self.ahead + 1) as f64) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::effects::testing::*;

    /// The sound without the wait.
    fn limited(sound: &[f32]) -> Vec<f32> {
        let mut limiter = Limiter::new(RATE);
        let mut out = sound.to_vec();
        out.extend(vec![0.0; limiter.ahead() * 2]);
        limiter.process(&mut out);
        out.split_off(limiter.ahead() * 2)
    }

    #[test]
    fn what_fits_is_not_touched() {
        let sound = noise(50_000);
        assert!(limited(&sound) == sound);
    }

    #[test]
    fn nothing_goes_over_and_it_recovers_completely() {
        let mut sound = noise(200_000);
        sound[20_000] = 9.0;
        sound[20_441] = -3.0;
        let loud = sound[40_000..60_000].iter_mut();
        loud.for_each(|sample| *sample *= 6.0);
        let out = limited(&sound);
        let peak = out.iter().fold(0.0_f32, |peak, s| peak.max(s.abs()));
        assert!(peak <= 0.9901 && peak > 0.95, "{peak}");
        assert!(out[..19_000] == sound[..19_000]);
        assert!(out[380_000..] == sound[380_000..]);
    }

    #[test]
    fn it_turns_down_without_clicks() {
        let mut sound = sine(200.0, 0.5, 48_000);
        // Where the wave crosses zero, so the jump is only in the volume.
        sound[38_400..].iter_mut().for_each(|sample| *sample *= 4.0);
        let steepest = |sound: &[f32]| {
            let sides = sound.windows(3).map(|w| (w[2] - w[0]).abs());
            sides.fold(0.0_f32, f32::max)
        };
        let out = limited(&sound);
        // It ends almost twice as loud as it began, so twice as steep.
        assert!(steepest(&out) < steepest(&sound[..38_000]) * 2.4);
    }

    #[test]
    fn the_size_of_the_blocks_changes_nothing() {
        let sound: Vec<_> = noise(20_000).iter().map(|sample| sample * 5.0).collect();
        assert_any_block(&sound, |blocks| {
            let mut limiter = Limiter::new(RATE);
            for block in blocks {
                limiter.process(block);
            }
        });
    }
}
