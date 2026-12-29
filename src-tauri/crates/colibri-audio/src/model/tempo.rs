//! Musical time. Notes live in ticks and sound lives in samples; [`Clock`] is
//! the only place where one becomes the other.
//!
//! Conversions always start from the beginning of the song and use whole
//! numbers, so a rounding is never added to the previous one: bar 500 is as
//! exact as bar 1.

use serde::{Deserialize, Serialize};

use crate::{Error, Result};

/// A quarter note. Divisible by 2, 3 and 5, so triplets are exact too.
pub const TICKS_PER_QUARTER: u64 = 960;
/// A sixteenth note: one step of the drum machine.
pub const TICKS_PER_STEP: u64 = TICKS_PER_QUARTER / 4;

const MIN_CENTI_BPM: u32 = 3_000;
const MAX_CENTI_BPM: u32 = 30_000;
pub const MAX_BEATS: u32 = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Tempo {
    /// Quarter notes per minute, in hundredths: 9250 is 92.5 BPM.
    pub centi_bpm: u32,
    /// Upper number of the time signature.
    pub beats: u32,
    /// Lower number of the time signature: 4 is a quarter, 8 is an eighth.
    pub beat_unit: u32,
}

impl Default for Tempo {
    fn default() -> Self {
        Self {
            centi_bpm: 9_000,
            beats: 4,
            beat_unit: 4,
        }
    }
}

impl Tempo {
    pub fn with_bpm(self, centi_bpm: u32) -> Self {
        Self {
            centi_bpm: centi_bpm.clamp(MIN_CENTI_BPM, MAX_CENTI_BPM),
            ..self
        }
    }

    pub fn with_signature(self, beats: u32, beat_unit: u32) -> Result<Self> {
        let changed = Self {
            beats,
            beat_unit,
            ..self
        };
        changed.check()?;
        Ok(changed)
    }

    /// Also protects from project files edited by hand.
    pub fn check(self) -> Result<()> {
        let valid = (MIN_CENTI_BPM..=MAX_CENTI_BPM).contains(&self.centi_bpm)
            && (1..=MAX_BEATS).contains(&self.beats)
            && matches!(self.beat_unit, 2 | 4 | 8 | 16);
        if valid {
            Ok(())
        } else {
            Err(Error::Invalid("Ese tempo o compás no es válido."))
        }
    }

    pub fn ticks_per_beat(self) -> u64 {
        TICKS_PER_QUARTER * 4 / u64::from(self.beat_unit)
    }

    pub fn ticks_per_bar(self) -> u64 {
        self.ticks_per_beat() * u64::from(self.beats)
    }
}

/// Converts between ticks and samples at a tempo and a sample rate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Clock {
    pub tempo: Tempo,
    pub sample_rate: u32,
}

impl Clock {
    /// Sample closest to a tick.
    pub fn samples(self, ticks: u64) -> u64 {
        let (samples, ticks_in) = self.ratio();
        divide_rounding(u128::from(ticks) * samples, ticks_in)
    }

    /// Tick closest to a sample. It undoes [`Clock::samples`] exactly, because
    /// a tick always lasts several samples.
    pub fn ticks(self, samples: u64) -> u64 {
        let (samples_in, ticks) = self.ratio();
        divide_rounding(u128::from(samples) * ticks, samples_in)
    }

    /// How many samples last how many ticks, without decimals.
    fn ratio(self) -> (u128, u128) {
        (
            60 * 100 * u128::from(self.sample_rate),
            u128::from(self.tempo.centi_bpm) * u128::from(TICKS_PER_QUARTER),
        )
    }
}

fn divide_rounding(value: u128, by: u128) -> u64 {
    ((value * 2 + by) / (by * 2)) as u64
}

/// A region of the song that repeats, in ticks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoopRegion {
    pub enabled: bool,
    pub start: u64,
    pub end: u64,
}

impl LoopRegion {
    /// Shorter regions would be a buzz, not a loop.
    pub const MIN_LENGTH: u64 = TICKS_PER_STEP;
}

impl Default for LoopRegion {
    fn default() -> Self {
        Self {
            enabled: false,
            start: 0,
            end: 4 * Tempo::default().ticks_per_bar(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clock(centi_bpm: u32, sample_rate: u32) -> Clock {
        Clock {
            tempo: Tempo::default().with_bpm(centi_bpm),
            sample_rate,
        }
    }

    #[test]
    fn a_quarter_note_lasts_what_music_says() {
        for (centi_bpm, rate, expected) in [
            (6_000, 44_100, 44_100),
            (6_000, 48_000, 48_000),
            (12_000, 44_100, 22_050),
            (12_000, 48_000, 24_000),
            (9_000, 44_100, 29_400),
            (9_000, 48_000, 32_000),
            (9_250, 48_000, 31_135),
            (3_000, 44_100, 88_200),
            (30_000, 48_000, 9_600),
        ] {
            let samples = clock(centi_bpm, rate).samples(TICKS_PER_QUARTER);
            assert_eq!(samples, expected, "{centi_bpm} at {rate}");
        }
    }

    #[test]
    fn five_hundred_bars_later_nothing_has_drifted() {
        for rate in [44_100, 48_000] {
            for centi_bpm in [3_000, 9_000, 9_253, 13_333, 17_499, 30_000] {
                let clock = clock(centi_bpm, rate);
                for step in 0..=500 * 16_u64 {
                    let exact = step as f64 * 15.0 * f64::from(rate) * 100.0 / f64::from(centi_bpm);
                    let error = clock.samples(step * TICKS_PER_STEP) as f64 - exact;
                    assert!(error.abs() <= 0.5 + 1e-6, "step {step}: {error}");
                }
            }
        }
    }

    #[test]
    fn samples_and_ticks_are_inverse() {
        for rate in [44_100, 48_000] {
            for centi_bpm in [3_000, 9_731, 30_000] {
                let clock = clock(centi_bpm, rate);
                for tick in (0..2_000_000).step_by(977) {
                    assert_eq!(clock.ticks(clock.samples(tick)), tick);
                }
            }
        }
    }

    #[test]
    fn bars_follow_the_time_signature() {
        let bar = |beats, unit| {
            let tempo = Tempo::default().with_signature(beats, unit).unwrap();
            tempo.ticks_per_bar() / TICKS_PER_STEP
        };
        assert_eq!((bar(4, 4), bar(3, 4), bar(6, 8)), (16, 12, 12));
        assert!(Tempo::default().with_signature(0, 4).is_err());
        assert!(Tempo::default().with_signature(4, 3).is_err());
    }
}
