//! Turns a recorded voice into another one.
//!
//! A voice is a train of pulses that resound in the throat and the mouth. The
//! recording is cut into grains, one around each pulse. Placing them closer
//! raises the pitch, and reading each one faster makes the mouth smaller:
//! that is why the two can be changed apart (the PSOLA method).
//!
//! [`Analysis`] finds the pulses, which takes a moment and is done once for
//! each recording. [`ChangedVoice`] places the grains, which is immediate, and
//! then any sample can be calculated without the ones before it.

use std::f32::consts::PI;
use std::sync::Arc;

use crate::engine::cleaning::CleanVoice;
use crate::engine::{pitch, tuning};
use crate::model::key::Key;
use crate::model::tuning::Tuning;
use crate::model::voice::VoiceChange;

/// The strongest breath, compared with the voice.
const MAX_AIR: f32 = 0.18;

struct Pulse {
    at: usize,
    /// Samples until the next one. `None` in what has no pitch, like an S.
    period: Option<f32>,
}

/// Where the pulses of a recording are.
pub struct Analysis {
    pulses: Vec<Pulse>,
    hop: usize,
    /// Its height every `hop` samples, in hertz, or 0 where there is none.
    line: Vec<f32>,
    /// How loud the voice is every `hop` samples, or 0 where there is none.
    loudness: Vec<f32>,
}

impl Analysis {
    pub fn new(samples: &[f32], sample_rate: u32) -> Self {
        let hop = pitch::hop(sample_rate);
        let line = pitch::track(samples, sample_rate);
        let loudness = samples
            .chunks_exact(hop)
            .zip(&line)
            .map(|(chunk, frequency)| {
                let power = chunk.iter().map(|v| v * v).sum::<f32>() / hop as f32;
                if *frequency > 0.0 { power.sqrt() } else { 0.0 }
            })
            .collect();
        let period = |at: usize| {
            let frequency = line.get(at / hop).copied().unwrap_or(0.0);
            (frequency > 0.0).then_some(sample_rate as f32 / frequency)
        };
        Self {
            pulses: find_pulses(samples, hop, period),
            hop,
            line,
            loudness,
        }
    }

    pub fn hop(&self) -> usize {
        self.hop
    }

    pub fn line(&self) -> &[f32] {
        &self.line
    }

    fn loudness(&self, position: u64) -> f32 {
        let place = position as f32 / self.hop as f32;
        let at = |index: usize| self.loudness.get(index).copied().unwrap_or(0.0);
        let index = position as usize / self.hop;
        at(index) + (at(index + 1) - at(index)) * (place - index as f32)
    }
}

fn find_pulses(samples: &[f32], hop: usize, period: impl Fn(usize) -> Option<f32>) -> Vec<Pulse> {
    let mut pulses: Vec<Pulse> = Vec::new();
    let mut from = 0;
    while from < samples.len() {
        let Some(length) = period(from) else {
            pulses.push(Pulse {
                at: from,
                period: None,
            });
            from += hop;
            continue;
        };
        let at = match pulses.last() {
            Some(last) if last.period.is_some() => next_pulse(samples, last.at, length),
            // The first one of a phrase: the highest peak.
            _ => {
                let to = (from + length as usize).min(samples.len());
                let peak =
                    (from..to).max_by(|a, b| samples[*a].abs().total_cmp(&samples[*b].abs()));
                peak.unwrap_or(from)
            }
        };
        if at >= samples.len() {
            break;
        }
        pulses.push(Pulse {
            at,
            period: Some(length),
        });
        // Where the next one is expected, there may be no voice any more.
        from = at + length as usize;
    }
    pulses
}

/// About a period later, where the sound is most like the pulse before.
fn next_pulse(samples: &[f32], last: usize, period: f32) -> usize {
    let expected = last + period as usize;
    let margin = (period * 0.15) as isize;
    let half = (period / 2.0) as isize;
    let sample = |at: usize, offset: isize| {
        let index = at.checked_add_signed(offset);
        index
            .and_then(|index| samples.get(index))
            .copied()
            .unwrap_or(0.0)
    };
    let likeness = |at: usize| {
        let (mut both, mut one, mut other) = (0.0, 1e-9, 1e-9);
        for offset in (-half..half).step_by(2) {
            let (a, b) = (sample(last, offset), sample(at, offset));
            both += a * b;
            one += a * a;
            other += b * b;
        }
        both / f32::sqrt(one * other)
    };
    (-margin..=margin)
        .map(|shift| {
            let at = expected.saturating_add_signed(shift).max(last + 1);
            let away = shift as f32 / margin.max(1) as f32;
            (at, likeness(at) - 0.1 * away * away)
        })
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map_or(expected, |(at, _)| at)
}

/// A piece of the recording in its new place.
struct Grain {
    at: f64,
    /// Its center in the recording.
    from: f64,
    half: f32,
    gain: f32,
}

/// A recording with another voice. It lasts the same.
pub struct ChangedVoice {
    voice: Arc<CleanVoice>,
    grains: Vec<Grain>,
    longest: f64,
    timbre: f32,
    air: f32,
}

/// How a recording is sung again.
pub struct Performance<'a> {
    /// Semitones up or down in every moment.
    pub movement: &'a [f32],
    pub timbre: f32,
    /// Volume of what has no pitch.
    pub consonants: f32,
    /// Samples to wait in every place. It has to change slowly.
    pub late: &'a dyn Fn(f64) -> f64,
}

impl ChangedVoice {
    pub fn new(
        voice: Arc<CleanVoice>,
        change: VoiceChange,
        tuning: Tuning,
        key: Option<Key>,
    ) -> Self {
        let change = change.heard();
        let line = voice.source().analysis().line();
        let mut movement = vec![change.pitch; line.len()];
        if tuning.is_heard() {
            let tuned = tuning::correction(line, key, change.pitch, tuning.limited());
            for (moved, tuned) in movement.iter_mut().zip(tuned) {
                *moved += tuned;
            }
        }
        let performance = Performance {
            movement: &movement,
            timbre: change.timbre,
            consonants: 1.0,
            late: &|_| 0.0,
        };
        Self {
            air: change.air,
            ..Self::performed(voice, performance)
        }
    }

    pub fn performed(voice: Arc<CleanVoice>, performance: Performance) -> Self {
        let source = voice.source();
        let grains = place_grains(source.analysis(), source.frames(), &performance);
        let longest = grains.iter().fold(0.0, |most, grain| grain.half.max(most));
        Self {
            voice,
            grains,
            longest: f64::from(longest),
            timbre: performance.timbre,
            air: 0.0,
        }
    }

    /// Left and right values, as in [`Source::frame`].
    pub fn frame(&self, position: u64) -> (f32, f32) {
        let here = position as f64;
        let first = self
            .grains
            .partition_point(|grain| grain.at <= here - self.longest);
        let (mut left, mut right) = (0.0, 0.0);
        for grain in &self.grains[first..] {
            if grain.at >= here + self.longest {
                break;
            }
            let distance = (here - grain.at) as f32;
            if distance.abs() >= grain.half {
                continue;
            }
            let place = grain.from + f64::from(distance * self.timbre);
            let sample = between(&self.voice, place);
            let gain = grain.gain * (0.5 + 0.5 * (PI * distance / grain.half).cos());
            left += sample.0 * gain;
            right += sample.1 * gain;
        }
        if self.air > 0.0 {
            let loudness = self.voice.source().analysis().loudness(position);
            let strength = self.air * MAX_AIR * loudness;
            let air = breath(position) * strength * self.voice.gain(position);
            left += air;
            right += air;
        }
        (left, right)
    }
}

fn place_grains(analysis: &Analysis, frames: u64, performance: &Performance) -> Vec<Grain> {
    let mut grains = Vec::new();
    let mut at = 0.0_f64;
    let mut index = 0;
    while at < frames as f64 {
        let away = |index: usize| {
            let pulse: Option<&Pulse> = analysis.pulses.get(index);
            pulse.map(|pulse| (pulse.at as f64 - at).abs())
        };
        while away(index + 1).is_some_and(|next| away(index).is_none_or(|this| next <= this)) {
            index += 1;
        }
        let Some(pulse) = analysis.pulses.get(index) else {
            break;
        };
        let (step, grain) = match pulse.period {
            Some(period) => {
                let moved = performance.movement.get(pulse.at / analysis.hop);
                let ratio = 2.0_f32.powf(moved.copied().unwrap_or(0.0) / 12.0);
                let (step, half) = (period / ratio, period / performance.timbre);
                let grain = Grain {
                    at,
                    from: pulse.at as f64,
                    half,
                    // Closer grains add up: this keeps the energy.
                    gain: (step / half).sqrt(),
                };
                (step, grain)
            }
            // Without a pitch there is nothing to raise, only the timbre.
            None => {
                let half = analysis.hop as f32;
                let grain = Grain {
                    at,
                    from: at,
                    half,
                    gain: performance.consonants,
                };
                (half, grain)
            }
        };
        grains.push(Grain {
            at: at + (performance.late)(at),
            ..grain
        });
        at += f64::from(step);
    }
    grains
}

/// The recording between two of its samples, with a curve through four.
fn between(voice: &CleanVoice, place: f64) -> (f32, f32) {
    let whole = place.floor();
    let part = (place - whole) as f32;
    let [a, b, c, d] = [-1.0, 0.0, 1.0, 2.0].map(|offset| {
        let index = whole + offset;
        if index < 0.0 {
            (0.0, 0.0)
        } else {
            voice.frame(index as u64)
        }
    });
    let curve = |a: f32, b: f32, c: f32, d: f32| {
        let bend = 2.0 * a - 5.0 * b + 4.0 * c - d + part * (3.0 * (b - c) + d - a);
        b + 0.5 * part * (c - a + part * bend)
    };
    (curve(a.0, b.0, c.0, d.0), curve(a.1, b.1, c.1, d.1))
}

/// Noise with only its highest part. It depends on the place, not on chance,
/// so the song always sounds the same.
pub fn breath(position: u64) -> f32 {
    let noise = |at: u64| {
        let mut bits = at.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        bits = (bits ^ (bits >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        (bits >> 40) as f32 / (1 << 23) as f32 - 1.0
    };
    noise(position + 1) - 0.5 * (noise(position) + noise(position + 2))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::source::Source;
    use crate::model::cleaning::Cleaning;
    use crate::testing::{RATE, spoken};

    fn changed(samples: Vec<f32>, change: VoiceChange) -> Vec<f32> {
        let frames = samples.len() as u64;
        let source = Arc::new(Source::new(samples, 1, RATE));
        let voice = ChangedVoice::new(
            Arc::new(CleanVoice::new(source, Cleaning::default())),
            change,
            Tuning::default(),
            None,
        );
        (0..frames).map(|at| voice.frame(at).0).collect()
    }

    fn change(pitch: f32, timbre: f32, air: f32) -> VoiceChange {
        VoiceChange {
            enabled: true,
            pitch,
            timbre,
            air,
        }
    }

    fn power(samples: &[f32]) -> f32 {
        samples.iter().map(|v| v * v).sum::<f32>() / samples.len() as f32
    }

    /// How strong a frequency is, with a window that ignores the edges.
    fn strength(samples: &[f32], frequency: f32) -> f32 {
        let (mut real, mut imaginary) = (0.0, 0.0);
        for (index, sample) in samples.iter().enumerate() {
            let window = 0.5 - 0.5 * (2.0 * PI * index as f32 / samples.len() as f32).cos();
            let turn = 2.0 * PI * (frequency * index as f32 / RATE as f32).fract();
            real += sample * window * turn.cos();
            imaginary += sample * window * turn.sin();
        }
        f32::hypot(real, imaginary)
    }

    /// The loudest harmonic of a voice.
    fn resonance(samples: &[f32], pitch: f32) -> f32 {
        let harmonics = (1..).map(|n| n as f32 * pitch).take_while(|f| *f < 3_000.0);
        harmonics
            .max_by(|a, b| strength(samples, *a).total_cmp(&strength(samples, *b)))
            .unwrap()
    }

    #[test]
    fn the_pitch_changes_and_the_timbre_stays() {
        let voice = spoken(110.0, 1_100.0, RATE as usize);
        for (semitones, expected) in [(12.0, 220.0), (-5.0, 82.4), (7.0, 164.8)] {
            let result = changed(voice.clone(), change(semitones, 1.0, 0.0));
            let line = pitch::track(&result, RATE);
            for found in &line[20..line.len() - 20] {
                assert!(
                    (found / expected - 1.0).abs() < 0.02,
                    "{found} no es {expected}"
                );
            }
            let resonance = resonance(&result[4_800..43_200], expected);
            assert!((resonance - 1_100.0).abs() <= expected, "{resonance}");
        }
    }

    #[test]
    fn the_timbre_changes_and_the_pitch_stays() {
        let voice = spoken(110.0, 1_100.0, RATE as usize);
        let result = changed(voice, change(0.0, 1.3, 0.0));
        let line = pitch::track(&result, RATE);
        assert!(line[20..180].iter().all(|f| (f / 110.0 - 1.0).abs() < 0.02));
        let resonance = resonance(&result[4_800..43_200], 110.0);
        assert!((resonance - 1_430.0).abs() <= 110.0, "{resonance}");
    }

    #[test]
    fn the_volume_and_the_length_stay() {
        let voice = spoken(110.0, 900.0, RATE as usize);
        for semitones in [-7.0, 0.0, 9.0, 12.0] {
            let result = changed(voice.clone(), change(semitones, 1.1, 0.0));
            assert_eq!(result.len(), voice.len());
            let louder = power(&result[4_800..43_200]) / power(&voice[4_800..43_200]);
            assert!((0.5..2.0).contains(&louder), "{semitones}: {louder}");
        }
    }

    #[test]
    fn what_has_no_pitch_is_not_lost() {
        let hiss: Vec<f32> = (0..24_000).map(|at| breath(at) * 0.1).collect();
        let result = changed(hiss.clone(), change(12.0, 1.0, 0.0));
        let kept = power(&result[2_400..21_600]) / power(&hiss[2_400..21_600]);
        assert!((0.5..1.5).contains(&kept), "{kept}");
    }

    #[test]
    fn air_only_accompanies_the_voice() {
        let mut voice = spoken(110.0, 900.0, 24_000);
        voice.extend(vec![0.0; 24_000]);
        let dry = changed(voice.clone(), change(9.0, 1.17, 0.0));
        let airy = changed(voice, change(9.0, 1.17, 1.0));
        let air: Vec<f32> = airy.iter().zip(&dry).map(|(a, b)| a - b).collect();
        assert!(power(&air[4_800..20_000]) > 1e-6);
        assert_eq!(power(&air[26_000..]), 0.0);
    }

    #[test]
    fn strange_recordings_do_not_break_it() {
        for samples in [vec![], vec![0.3], vec![0.5; 700], vec![0.0; 5_000]] {
            let result = changed(samples, change(12.0, 1.4, 1.0));
            assert!(result.iter().all(|sample| sample.is_finite()));
        }
    }
}
