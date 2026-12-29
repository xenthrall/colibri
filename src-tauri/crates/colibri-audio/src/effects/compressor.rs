//! Lowers what is too loud. Both sides move together, so nothing changes its
//! place.

use crate::effects::settle;
use crate::engine::mix::db_to_gain;
use crate::model::effects::Compressor as Settings;

/// Where it begins to act with the amount at its maximum, in decibels.
const LOWEST_THRESHOLD: f32 = -45.0;
/// It enters little by little around the threshold, so it is not noticed.
const KNEE_DB: f32 = 8.0;
/// Part of the lost volume that is given back.
const RECOVERED: f32 = 0.5;

pub struct Compressor {
    active: bool,
    threshold: f32,
    /// Part that is removed of what goes over the threshold.
    slope: f32,
    makeup: f32,
    attack: f32,
    release: f32,
}

#[derive(Clone, Copy, Default)]
pub struct Memory {
    /// Decibels being removed now.
    reduction: f32,
}

impl Compressor {
    pub fn new(settings: Settings, sample_rate: u32) -> Self {
        let settings = settings.limited();
        let step = |seconds: f32| 1.0 - (-1.0 / (seconds * sample_rate as f32)).exp();
        let threshold = LOWEST_THRESHOLD * settings.amount;
        let slope = 1.0 - 1.0 / settings.ratio;
        Self {
            active: settings.enabled && settings.amount > 0.0,
            threshold,
            slope,
            makeup: db_to_gain(-threshold * slope * RECOVERED),
            attack: step(settings.attack),
            release: step(settings.release),
        }
    }

    /// Returns the most that it removed, in decibels.
    pub fn process(&self, memory: &mut Memory, block: &mut [f32]) -> f32 {
        if !self.active {
            *memory = Memory::default();
            return 0.0;
        }
        let mut most = 0.0_f32;
        for frame in block.as_chunks_mut::<2>().0 {
            let level = frame[0].abs().max(frame[1].abs());
            let wanted = self.wanted(level);
            let step = if wanted > memory.reduction {
                self.attack
            } else {
                self.release
            };
            memory.reduction = settle(memory.reduction + (wanted - memory.reduction) * step);
            most = most.max(memory.reduction);
            let gain = self.makeup * 10.0_f32.powf(memory.reduction / -20.0);
            frame[0] *= gain;
            frame[1] *= gain;
        }
        most
    }

    /// Decibels to remove from a sound that stays at this level.
    fn wanted(&self, level: f32) -> f32 {
        let over = 20.0 * level.max(1e-6).log10() - self.threshold;
        if over <= -KNEE_DB / 2.0 {
            0.0
        } else if over < KNEE_DB / 2.0 {
            self.slope * (over + KNEE_DB / 2.0).powi(2) / (2.0 * KNEE_DB)
        } else {
            self.slope * over
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::effects::testing::*;

    fn settings() -> Settings {
        Settings {
            enabled: true,
            amount: 0.6,
            ratio: 4.0,
            attack: 0.002,
            release: 0.1,
        }
    }

    fn output_db(level: f32) -> f32 {
        let mut sound = sine(1_000.0, level, 48_000);
        Compressor::new(settings(), RATE).process(&mut Memory::default(), &mut sound);
        db(rms(&sound[48_000..]) * 2.0_f32.sqrt())
    }

    #[test]
    fn loud_sounds_grow_less_than_quiet_ones() {
        // The threshold is at -27 dB. Below it, everything goes up together.
        let quiet = output_db(0.01) - output_db(0.005);
        assert!((quiet - 6.02).abs() < 0.1, "{quiet}");
        // Above it, with a ratio of 4, 12 decibels become 3.
        let loud = output_db(0.8) - output_db(0.2);
        assert!((loud - 3.0).abs() < 0.3, "{loud}");
        assert!(output_db(0.01) > db(0.01) && output_db(0.9) < db(0.9));
    }

    #[test]
    fn it_acts_and_lets_go_in_its_time() {
        let compressor = Compressor::new(settings(), RATE);
        let mut memory = Memory::default();
        let mut second = [0.9, 0.9].repeat(4_800);
        let most = compressor.process(&mut memory, &mut second);
        assert!((most - memory.reduction).abs() < 0.1 && most > 15.0);
        // After its release time, about a third is left.
        compressor.process(&mut memory, &mut [0.0; 9_600]);
        let left = memory.reduction / most;
        assert!((left - 0.37).abs() < 0.02, "{left}");
    }

    #[test]
    fn turned_off_it_changes_nothing() {
        let sound = noise(1_000);
        let (mut off, mut nothing) = (settings(), settings());
        off.enabled = false;
        nothing.amount = 0.0;
        for settings in [off, nothing] {
            let mut out = sound.clone();
            Compressor::new(settings, RATE).process(&mut Memory::default(), &mut out);
            assert!(out == sound);
        }
    }

    #[test]
    fn the_size_of_the_blocks_changes_nothing() {
        assert_any_block(&noise(5_000), |blocks| {
            let compressor = Compressor::new(settings(), RATE);
            let mut memory = Memory::default();
            for block in blocks {
                compressor.process(&mut memory, block);
            }
        });
    }
}
