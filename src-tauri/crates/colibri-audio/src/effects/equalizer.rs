//! Four filters in a row: one that removes the lowest sounds and three that
//! raise or lower a zone.

use std::f64::consts::{FRAC_1_SQRT_2, PI, TAU};

use crate::model::effects::{Equalizer as Settings, MAX_FREQUENCY, MIN_FREQUENCY};

/// Width of the middle band: about an octave and a half.
const MID_Q: f64 = 0.9;

pub struct Equalizer {
    /// Only those that do something.
    filters: Vec<(usize, Filter)>,
}

/// One for each possible filter, so turning on one does not disturb the rest.
#[derive(Clone, Copy, Default)]
pub struct Memory([[State; 2]; 4]);

#[derive(Clone, Copy, Default)]
struct State {
    first: f64,
    second: f64,
}

/// The usual second order filter, with the formulas of Robert
/// Bristow-Johnson's "Audio EQ Cookbook".
#[derive(Clone, Copy)]
struct Filter {
    b: [f64; 3],
    a: [f64; 2],
}

impl Equalizer {
    pub fn new(settings: Settings, sample_rate: u32) -> Self {
        let settings = settings.limited();
        let mut filters = Vec::new();
        if settings.enabled {
            let angle = |frequency: f32| {
                // The filters stop working at half the sample rate.
                let highest = f64::from(sample_rate) * 0.47;
                TAU * f64::from(frequency).min(highest) / f64::from(sample_rate)
            };
            if settings.low_cut > MIN_FREQUENCY {
                filters.push((0, Filter::low_cut(angle(settings.low_cut))));
            }
            let bands = [settings.low, settings.mid, settings.high];
            for (index, band) in (1..).zip(bands) {
                if band.gain_db != 0.0 {
                    let gain = f64::from(band.gain_db);
                    filters.push((index, Filter::band(index, angle(band.frequency), gain)));
                }
            }
        }
        Self { filters }
    }

    pub fn process(&self, memory: &mut Memory, block: &mut [f32]) {
        for (index, filter) in &self.filters {
            let [left, right] = &mut memory.0[*index];
            for frame in block.as_chunks_mut::<2>().0 {
                frame[0] = left.next(filter, frame[0]);
                frame[1] = right.next(filter, frame[1]);
            }
        }
    }
}

/// Decibels that the equalizer adds at `points` frequencies, from the lowest
/// to the highest that can be heard and equally spaced for the ear. It is what
/// the interface draws.
pub fn curve(settings: Settings, sample_rate: u32, points: usize) -> Vec<f32> {
    let equalizer = Equalizer::new(settings, sample_rate);
    let last = points.saturating_sub(1).max(1) as f32;
    let frequencies = (0..points)
        .map(|point| MIN_FREQUENCY * (MAX_FREQUENCY / MIN_FREQUENCY).powf(point as f32 / last));
    let decibels = frequencies.map(|frequency| {
        let angle = (TAU * f64::from(frequency) / f64::from(sample_rate)).min(PI);
        let filters = equalizer.filters.iter();
        filters.map(|(_, filter)| filter.decibels(angle)).sum()
    });
    decibels.collect()
}

impl State {
    fn next(&mut self, Filter { b, a }: &Filter, sample: f32) -> f32 {
        let input = f64::from(sample);
        let out = b[0] * input + self.first;
        self.first = settle(b[1] * input - a[0] * out + self.second);
        self.second = settle(b[2] * input - a[1] * out);
        out as f32
    }
}

fn settle(value: f64) -> f64 {
    if value.abs() < 1e-20 { 0.0 } else { value }
}

impl Filter {
    fn new(b: [f64; 3], [a0, a1, a2]: [f64; 3]) -> Self {
        Self {
            b: b.map(|value| value / a0),
            a: [a1 / a0, a2 / a0],
        }
    }

    fn low_cut(angle: f64) -> Self {
        let (sin, cos) = angle.sin_cos();
        let alpha = sin * FRAC_1_SQRT_2;
        let side = (1.0 + cos) / 2.0;
        Self::new(
            [side, -(1.0 + cos), side],
            [1.0 + alpha, -2.0 * cos, 1.0 - alpha],
        )
    }

    /// 1 is the low band, 2 the middle one and 3 the high one.
    fn band(index: usize, angle: f64, gain_db: f64) -> Self {
        let (sin, cos) = angle.sin_cos();
        let a = 10.0_f64.powf(gain_db / 40.0);
        if index == 2 {
            let alpha = sin / (2.0 * MID_Q);
            return Self::new(
                [1.0 + alpha * a, -2.0 * cos, 1.0 - alpha * a],
                [1.0 + alpha / a, -2.0 * cos, 1.0 - alpha / a],
            );
        }
        // Both shelves are the same filter, seen in a mirror.
        let mirror = if index == 1 { 1.0 } else { -1.0 };
        let (up, down) = (a + 1.0, a - 1.0);
        let slope = 2.0 * a.sqrt() * sin * FRAC_1_SQRT_2;
        let turn = mirror * cos;
        Self::new(
            [
                a * (up - down * turn + slope),
                mirror * 2.0 * a * (down - up * turn),
                a * (up - down * turn - slope),
            ],
            [
                up + down * turn + slope,
                mirror * -2.0 * (down + up * turn),
                up + down * turn - slope,
            ],
        )
    }

    fn decibels(&self, angle: f64) -> f32 {
        let size = |[zero, one, two]: [f64; 3]| {
            let real = zero + one * angle.cos() + two * (2.0 * angle).cos();
            let imaginary = one * angle.sin() + two * (2.0 * angle).sin();
            real * real + imaginary * imaginary
        };
        let power = size(self.b) / size([1.0, self.a[0], self.a[1]]);
        (10.0 * power.max(1e-12).log10()) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::effects::testing::*;
    use crate::model::effects::Band;

    fn settings() -> Settings {
        let band = |frequency, gain_db| Band { frequency, gain_db };
        Settings {
            enabled: true,
            low_cut: 60.0,
            low: band(200.0, 6.0),
            mid: band(1_500.0, -9.0),
            high: band(7_000.0, 4.0),
        }
    }

    #[test]
    fn the_curve_that_is_drawn_is_what_is_heard() {
        let points = 32;
        let curve = curve(settings(), RATE, points);
        for (point, drawn) in curve.iter().enumerate().take(31) {
            let frequency = 20.0 * 1000.0_f32.powf(point as f32 / 31.0);
            let mut sound = sine(frequency, 0.1, 48_000);
            let equalizer = Equalizer::new(settings(), RATE);
            equalizer.process(&mut Memory::default(), &mut sound);
            let heard = db(rms(&sound[48_000..]) / (0.1 / 2.0_f32.sqrt()));
            assert!(
                (heard - drawn).abs() < 0.2,
                "{frequency} Hz: {heard} and {drawn}"
            );
        }
    }

    #[test]
    fn each_band_does_what_it_says() {
        let at = |settings, frequency: f32| {
            let place = (frequency / 20.0).log10() / 3.0;
            curve(settings, RATE, 1001)[(place * 1000.0).round() as usize]
        };
        let flat = Settings {
            enabled: true,
            ..Settings::default()
        };
        let mut low = flat;
        low.low.gain_db = 6.0;
        assert!((at(low, 21.0) - 6.0).abs() < 0.3 && at(low, 5_000.0).abs() < 0.1);
        let mut mid = flat;
        mid.mid.gain_db = -9.0;
        assert!((at(mid, 1_000.0) + 9.0).abs() < 0.1 && at(mid, 30.0).abs() < 0.1);
        let mut high = flat;
        high.high.gain_db = 5.0;
        assert!((at(high, 19_500.0) - 5.0).abs() < 0.4 && at(high, 100.0).abs() < 0.1);
        let cut = Settings {
            low_cut: 200.0,
            ..flat
        };
        assert!((at(cut, 200.0) + 3.0).abs() < 0.2);
        assert!((at(cut, 50.0) + 24.0).abs() < 0.5);
    }

    #[test]
    fn it_does_not_touch_the_sound_when_it_has_nothing_to_do() {
        let sound = noise(1_000);
        let off = Settings {
            enabled: false,
            ..settings()
        };
        let flat = Settings {
            enabled: true,
            ..Settings::default()
        };
        for settings in [off, flat] {
            let mut out = sound.clone();
            Equalizer::new(settings, RATE).process(&mut Memory::default(), &mut out);
            assert!(out == sound);
        }
    }

    #[test]
    fn the_size_of_the_blocks_changes_nothing() {
        assert_any_block(&noise(5_000), |blocks| {
            let equalizer = Equalizer::new(settings(), RATE);
            let mut memory = Memory::default();
            blocks.for_each(|block| equalizer.process(&mut memory, block));
        });
    }
}
