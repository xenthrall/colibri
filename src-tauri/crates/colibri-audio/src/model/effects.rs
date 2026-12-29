//! Settings of the mixing desk. How they become sound is in
//! [`crate::effects`].

use std::ops::RangeInclusive;

use serde::{Deserialize, Serialize};

use crate::model::edit::{MAX_VOLUME_DB, MIN_VOLUME_DB};
use crate::model::tempo::TICKS_PER_QUARTER;

/// What a track goes through, always in this order: equalizer, compressor,
/// volume, and what it sends to the shared echo and reverb.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct TrackEffects {
    pub equalizer: Equalizer,
    pub compressor: Compressor,
    /// How much goes to the echo, from 0 to 1.
    pub echo: f32,
    pub reverb: f32,
}

/// One for the whole song.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Mixer {
    pub volume_db: f32,
    pub echo: Echo,
    pub reverb: Reverb,
}

/// The effects that every track shares.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Send {
    Echo,
    Reverb,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Equalizer {
    pub enabled: bool,
    /// Removes what is below, in Hz. At its minimum it does nothing.
    pub low_cut: f32,
    /// Everything below its frequency.
    pub low: Band,
    /// What surrounds its frequency.
    pub mid: Band,
    /// Everything above its frequency.
    pub high: Band,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Band {
    pub frequency: f32,
    pub gain_db: f32,
}

/// Evens out the volume: what is too loud comes down and the rest goes up.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Compressor {
    pub enabled: bool,
    /// From 0, which does nothing, to 1.
    pub amount: f32,
    /// How many decibels have to come in for one more to come out.
    pub ratio: f32,
    /// Seconds.
    pub attack: f32,
    pub release: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Echo {
    pub time: EchoTime,
    /// How much of each repetition is left in the next one, from 0 to 1.
    pub feedback: f32,
    /// In Hz: each repetition is darker than this.
    pub tone: f32,
    pub volume_db: f32,
}

/// Musical value between two repetitions, so the echo follows the tempo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum EchoTime {
    Sixteenth,
    EighthTriplet,
    Eighth,
    DottedEighth,
    QuarterTriplet,
    Quarter,
    Half,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Reverb {
    pub space: Space,
    /// Until the sound is a thousandth of what it was.
    pub seconds: f32,
    /// In Hz: the walls absorb what is above.
    pub tone: f32,
    pub volume_db: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Space {
    Room,
    Hall,
    Cathedral,
}

/// Starting points for the equalizer and the compressor of a track.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum EffectsPreset {
    /// Nothing at all.
    Clean,
    Voice,
    Bass,
    Drums,
    Pad,
}

impl EffectsPreset {
    pub const ALL: [Self; 5] = [Self::Clean, Self::Voice, Self::Bass, Self::Drums, Self::Pad];
}

pub const MIN_FREQUENCY: f32 = 20.0;
pub const MAX_FREQUENCY: f32 = 20_000.0;
const MAX_BAND_DB: f32 = 15.0;

impl Band {
    const fn new(frequency: f32, gain_db: f32) -> Self {
        Self { frequency, gain_db }
    }

    fn limited(self) -> Self {
        Self {
            frequency: limit(self.frequency, MIN_FREQUENCY..=MAX_FREQUENCY),
            gain_db: limit(self.gain_db, -MAX_BAND_DB..=MAX_BAND_DB),
        }
    }
}

impl Default for Equalizer {
    fn default() -> Self {
        Self {
            enabled: false,
            low_cut: MIN_FREQUENCY,
            low: Band::new(120.0, 0.0),
            mid: Band::new(1_000.0, 0.0),
            high: Band::new(8_000.0, 0.0),
        }
    }
}

impl Equalizer {
    pub fn limited(self) -> Self {
        Self {
            enabled: self.enabled,
            low_cut: limit(self.low_cut, MIN_FREQUENCY..=1_000.0),
            low: self.low.limited(),
            mid: self.mid.limited(),
            high: self.high.limited(),
        }
    }
}

impl Default for Compressor {
    fn default() -> Self {
        Self {
            enabled: false,
            amount: 0.4,
            ratio: 3.0,
            attack: 0.01,
            release: 0.15,
        }
    }
}

impl Compressor {
    pub fn limited(self) -> Self {
        Self {
            enabled: self.enabled,
            amount: limit(self.amount, 0.0..=1.0),
            ratio: limit(self.ratio, 1.0..=20.0),
            attack: limit(self.attack, 0.000_5..=0.2),
            release: limit(self.release, 0.02..=2.0),
        }
    }
}

impl TrackEffects {
    /// The sends stay as they were: they depend on the song, not on the sound.
    pub fn start_from(&mut self, preset: EffectsPreset) {
        let equalizer = |low_cut, low, mid, high| Equalizer {
            enabled: true,
            low_cut,
            low,
            mid,
            high,
        };
        let compressor = |amount, ratio, attack, release| Compressor {
            enabled: true,
            amount,
            ratio,
            attack,
            release,
        };
        (self.equalizer, self.compressor) = match preset {
            EffectsPreset::Clean => (Equalizer::default(), Compressor::default()),
            EffectsPreset::Voice => (
                equalizer(
                    90.0,
                    Band::new(220.0, -2.0),
                    Band::new(3_000.0, 2.5),
                    Band::new(10_000.0, 2.5),
                ),
                compressor(0.45, 3.0, 0.008, 0.14),
            ),
            EffectsPreset::Bass => (
                equalizer(
                    35.0,
                    Band::new(90.0, 2.0),
                    Band::new(350.0, -3.0),
                    Band::new(5_000.0, 0.0),
                ),
                compressor(0.45, 4.0, 0.02, 0.18),
            ),
            EffectsPreset::Drums => (
                equalizer(
                    30.0,
                    Band::new(80.0, 2.0),
                    Band::new(450.0, -2.5),
                    Band::new(9_000.0, 2.0),
                ),
                compressor(0.35, 4.0, 0.025, 0.1),
            ),
            EffectsPreset::Pad => (
                equalizer(
                    140.0,
                    Band::new(250.0, -2.0),
                    Band::new(1_800.0, -1.5),
                    Band::new(9_000.0, 1.5),
                ),
                Compressor::default(),
            ),
        };
    }
}

impl Default for Echo {
    fn default() -> Self {
        Self {
            time: EchoTime::DottedEighth,
            feedback: 0.35,
            tone: 4_000.0,
            volume_db: 0.0,
        }
    }
}

impl Echo {
    pub fn limited(self) -> Self {
        Self {
            time: self.time,
            feedback: limit(self.feedback, 0.0..=0.85),
            tone: limit(self.tone, 500.0..=16_000.0),
            volume_db: limit(self.volume_db, MIN_VOLUME_DB..=MAX_VOLUME_DB),
        }
    }
}

impl EchoTime {
    pub fn ticks(self) -> u64 {
        match self {
            EchoTime::Sixteenth => TICKS_PER_QUARTER / 4,
            EchoTime::EighthTriplet => TICKS_PER_QUARTER / 3,
            EchoTime::Eighth => TICKS_PER_QUARTER / 2,
            EchoTime::DottedEighth => TICKS_PER_QUARTER * 3 / 4,
            EchoTime::QuarterTriplet => TICKS_PER_QUARTER * 2 / 3,
            EchoTime::Quarter => TICKS_PER_QUARTER,
            EchoTime::Half => TICKS_PER_QUARTER * 2,
        }
    }
}

impl Default for Reverb {
    fn default() -> Self {
        Space::Hall.reverb(0.0)
    }
}

impl Reverb {
    pub fn limited(self) -> Self {
        Self {
            space: self.space,
            seconds: limit(self.seconds, 0.2..=12.0),
            tone: limit(self.tone, 1_000.0..=16_000.0),
            volume_db: limit(self.volume_db, MIN_VOLUME_DB..=MAX_VOLUME_DB),
        }
    }
}

impl Space {
    /// How each place usually sounds.
    pub fn reverb(self, volume_db: f32) -> Reverb {
        let (seconds, tone) = match self {
            Space::Room => (0.6, 7_000.0),
            Space::Hall => (2.0, 6_000.0),
            Space::Cathedral => (5.5, 4_500.0),
        };
        Reverb {
            space: self,
            seconds,
            tone,
            volume_db,
        }
    }
}

pub(super) fn limit(value: f32, range: RangeInclusive<f32>) -> f32 {
    value.clamp(*range.start(), *range.end())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_that_can_be_chosen_is_inside_the_limits() {
        for preset in EffectsPreset::ALL {
            let mut effects = TrackEffects {
                echo: 0.3,
                ..TrackEffects::default()
            };
            effects.start_from(preset);
            assert_eq!(effects.equalizer.limited(), effects.equalizer);
            assert_eq!(effects.compressor.limited(), effects.compressor);
            assert_eq!(effects.echo, 0.3);
        }
        for space in [Space::Room, Space::Hall, Space::Cathedral] {
            assert_eq!(space.reverb(-3.0).limited(), space.reverb(-3.0));
        }
        assert_eq!(Echo::default().limited(), Echo::default());
    }
}
