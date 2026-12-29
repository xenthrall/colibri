//! Cleans a recorded voice: the noise of the room, what sounds between the
//! phrases, the S that hurts and the phrases that are too quiet or too loud.
//!
//! [`Listened`] is the slow part, done once for each recording: it learns how
//! the noise sounds in the silences and removes all of it. [`CleanVoice`]
//! decides how much of each remedy is heard, which is immediate, and then any
//! sample can be calculated without the ones before it.

use std::f32::consts::PI;
use std::sync::Arc;

use realfft::num_complex::Complex;
use realfft::{ComplexToReal, RealFftPlanner, RealToComplex};

use crate::engine::pitch;
use crate::files::source::{Source, frame};
use crate::model::cleaning::Cleaning;

/// Windows that overlap in every sample.
const OVERLAP: usize = 4;
/// What is left of the noise, so that it does not sound like water.
const LEAST: f32 = 0.05;
/// The noise is learned from its quietest moments: usually there is more.
const MORE_NOISE: f32 = 1.6;
/// How much each window trusts the one before.
const MEMORY: f32 = 0.97;
/// If the quietest moments are not this far below the voice, in decibels,
/// they are not silences and nothing can be learned from them.
const SILENCE: f32 = 12.0;
/// Below this there is not even noise.
const NOTHING_DB: f32 = -90.0;
/// Windows that are cleaned together, and the ones before that they need to
/// hear. They are fixed so that the result does not depend on the computer.
const TOGETHER: usize = 512;
const WARM_UP: usize = 40;

/// Between these, in hertz, begins the band of the S.
const HISS: (f32, f32) = (4_000.0, 6_000.0);
/// An S louder than this, compared with the voice, is softened.
const HISS_DB: f32 = -18.0;
const MOST_SOFTENED_DB: f32 = 15.0;

/// Compared with the voice, what is quieter than this is a gap.
const GAP_DB: f32 = -24.0;
/// In seconds: a noise shorter than the first one is not a voice, and the
/// others are kept open before and after each phrase.
const KNOCK: f32 = 0.04;
const BEFORE: f32 = 0.08;
const AFTER: f32 = 0.25;
const CLOSING: f32 = 0.04;

/// The level of a phrase is measured this far to each side, in seconds.
const PHRASE: f32 = 0.6;
/// Compared with the voice, what is quieter than this is not a phrase.
const QUIET_PHRASE_DB: f32 = -12.0;
const MOST_EVENED_DB: f32 = 9.0;

/// What has to be known of a recording in order to clean it.
pub struct Listened {
    channels: usize,
    /// The recording without its noise, and the part of it that hisses.
    quiet: Vec<f32>,
    hiss: Vec<f32>,
    /// Frames between two measures.
    hop: usize,
    measures_per_second: f32,
    /// In decibels, without the noise.
    levels: Vec<f32>,
    hiss_levels: Vec<f32>,
    /// The usual one of the voice.
    usual: f32,
}

impl Listened {
    pub fn new(samples: &[f32], channels: usize, sample_rate: u32) -> Self {
        let hop = pitch::hop(sample_rate);
        let (quiet, hiss) = Remover::new(sample_rate, channels).split(samples);
        let levels = levels(&quiet, hop * channels);
        Self {
            channels,
            hop,
            measures_per_second: sample_rate as f32 / hop as f32,
            usual: usual(&levels),
            hiss_levels: self::levels(&hiss, hop * channels),
            levels,
            quiet,
            hiss,
        }
    }

    fn measures(&self, seconds: f32) -> usize {
        (seconds * self.measures_per_second) as usize
    }

    /// 1 in the phrases and 0 between them, with a slope.
    fn open(&self) -> Vec<f32> {
        let mut open = vec![0.0; self.levels.len()];
        let (before, after) = (self.measures(BEFORE), self.measures(AFTER));
        let mut from = 0;
        for phrase in self
            .levels
            .chunk_by(|a, b| (*a > self.usual + GAP_DB) == (*b > self.usual + GAP_DB))
        {
            let to = from + phrase.len();
            if phrase[0] > self.usual + GAP_DB && phrase.len() > self.measures(KNOCK) {
                let last = (to + after).min(open.len());
                open[from.saturating_sub(before)..last].fill(1.0);
            }
            from = to;
        }
        around(&open, self.measures(CLOSING))
    }

    /// Decibels that would leave every phrase at the usual level.
    fn evening(&self) -> Vec<f32> {
        let reach = self.measures(PHRASE);
        let powers: Vec<f32> = self
            .levels
            .iter()
            .map(|db| 10_f32.powf(db / 10.0))
            .collect();
        let squares: Vec<f32> = powers.iter().map(|power| power * power).collect();
        // Each moment counts as much as it is loud: a pause does not make a
        // phrase quieter.
        let phrases: Vec<f32> = around(&squares, reach)
            .iter()
            .zip(around(&powers, reach))
            .map(|(squares, power)| decibels(squares / power.max(1e-12)))
            .collect();
        let usual = usual(&phrases);
        let mut last = 0.0;
        let evening: Vec<f32> = phrases
            .iter()
            .map(|level| {
                // Between the phrases, the last one is remembered.
                if *level > usual + QUIET_PHRASE_DB {
                    last = (usual - level).clamp(-MOST_EVENED_DB, MOST_EVENED_DB);
                }
                last
            })
            .collect();
        around(&evening, reach / 2)
    }
}

/// The average of each value with the ones at its sides.
fn around(values: &[f32], reach: usize) -> Vec<f32> {
    let mut sums = Vec::with_capacity(values.len() + 1);
    let mut sum = 0.0_f64;
    sums.push(sum);
    for value in values {
        sum += f64::from(*value);
        sums.push(sum);
    }
    (0..values.len())
        .map(|at| {
            let (from, to) = (at.saturating_sub(reach), (at + reach + 1).min(values.len()));
            ((sums[to] - sums[from]) / (to - from) as f64) as f32
        })
        .collect()
}

/// Decibels every `hop` samples, hearing also the ones at its sides: a low
/// voice does not fit in only one.
fn levels(samples: &[f32], hop: usize) -> Vec<f32> {
    let powers: Vec<f32> = samples.chunks(hop).map(power).collect();
    around(&powers, 2).into_iter().map(decibels).collect()
}

fn power(samples: &[f32]) -> f32 {
    samples.iter().map(|v| v * v).sum::<f32>() / samples.len().max(1) as f32
}

fn decibels(power: f32) -> f32 {
    10.0 * power.max(1e-12).log10()
}

/// The middle one of the levels, without counting the silences.
fn usual(levels: &[f32]) -> f32 {
    let sorted = sorted(levels.to_vec());
    let loud = sorted.get(sorted.len() * 95 / 100).copied().unwrap_or(0.0);
    let voice = &sorted[sorted.partition_point(|level| *level < loud - 25.0)..];
    voice.get(voice.len() / 2).copied().unwrap_or(0.0)
}

fn sorted(mut values: Vec<f32>) -> Vec<f32> {
    values.sort_unstable_by(f32::total_cmp);
    values
}

/// Splits the sound into windows, and each one into frequencies: the noise is
/// removed from every frequency on its own.
struct Remover {
    channels: usize,
    size: usize,
    hop: usize,
    window: Vec<f32>,
    /// How much of each frequency belongs to an S.
    hissing: Vec<f32>,
    forward: Arc<dyn RealToComplex<f32>>,
    backward: Arc<dyn ComplexToReal<f32>>,
}

impl Remover {
    fn new(sample_rate: u32, channels: usize) -> Self {
        // Long enough to tell apart the harmonics of a low voice.
        let size = (sample_rate as usize / 24).next_power_of_two().max(64);
        let mut planner = RealFftPlanner::new();
        let hissing = (0..=size / 2).map(|bin| {
            let frequency = (bin * sample_rate as usize) as f32 / size as f32;
            let place = ((frequency - HISS.0) / (HISS.1 - HISS.0)).clamp(0.0, 1.0);
            0.5 - 0.5 * (PI * place).cos()
        });
        Self {
            channels,
            size,
            hop: size / OVERLAP,
            window: (0..size)
                .map(|at| (PI * at as f32 / size as f32).sin())
                .collect(),
            hissing: hissing.collect(),
            forward: planner.plan_fft_forward(size),
            backward: planner.plan_fft_inverse(size),
        }
    }

    /// The frequencies of one channel in the window that begins at `start`,
    /// which can be before the recording.
    fn listen(&self, samples: &[f32], start: isize, channel: usize) -> Vec<Complex<f32>> {
        let mut heard: Vec<f32> = (start..)
            .zip(&self.window)
            .map(|(at, window)| {
                let index = usize::try_from(at).map(|at| at * self.channels + channel);
                let sample = index.ok().and_then(|index| samples.get(index));
                sample.map_or(0.0, |sample| sample * window)
            })
            .collect();
        let mut spectrum = self.forward.make_output_vec();
        // It can only fail with the wrong lengths, and these are its own.
        let _ = self.forward.process(&mut heard, &mut spectrum);
        spectrum
    }

    fn powers(&self, spectra: &[Vec<Complex<f32>>]) -> Vec<f32> {
        (0..=self.size / 2)
            .map(|bin| {
                spectra
                    .iter()
                    .map(|spectrum| spectrum[bin].norm_sqr())
                    .sum()
            })
            .collect()
    }

    fn spectra(&self, samples: &[f32], start: isize) -> Vec<Vec<Complex<f32>>> {
        (0..self.channels)
            .map(|channel| self.listen(samples, start, channel))
            .collect()
    }

    /// The power of the noise in each frequency, learned from the silences.
    fn noise(&self, samples: &[f32]) -> Option<Vec<f32>> {
        let mut moments: Vec<(f32, usize)> = samples
            .chunks_exact(self.size * self.channels)
            .enumerate()
            .map(|(index, chunk)| (decibels(power(chunk)), index * self.size))
            .filter(|(level, _)| *level > NOTHING_DB)
            .collect();
        moments.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        let loud = moments.get(moments.len() * 95 / 100)?.0;
        let silences = &moments[..(moments.len() / 20).max(4).min(moments.len())];
        if silences.last()?.0 > loud - SILENCE {
            return None;
        }
        let mut noise = vec![0.0; self.size / 2 + 1];
        for (_, start) in silences {
            let powers = self.powers(&self.spectra(samples, *start as isize));
            for (noise, power) in noise.iter_mut().zip(powers) {
                *noise += power * MORE_NOISE / silences.len() as f32;
            }
        }
        Some(noise)
    }

    /// The recording without noise, and the part of that which hisses.
    fn split(&self, samples: &[f32]) -> (Vec<f32>, Vec<f32>) {
        let noise = self.noise(samples);
        let frames = samples.len() / self.channels;
        let windows = (frames + self.size - self.hop).div_ceil(self.hop);
        let blocks: Vec<usize> = (0..windows).step_by(TOGETHER).collect();
        let cores = std::thread::available_parallelism().map_or(1, usize::from);
        let part = blocks.len().div_ceil(cores).max(1);
        let cleaned: Vec<_> = std::thread::scope(|scope| {
            let workers: Vec<_> = blocks
                .chunks(part)
                .map(|blocks| {
                    let noise = noise.as_deref();
                    scope.spawn(move || {
                        let clean = |first: &usize| {
                            let last = (first + TOGETHER).min(windows);
                            self.clean(samples, noise, *first, last)
                        };
                        blocks.iter().map(clean).collect::<Vec<_>>()
                    })
                })
                .collect();
            workers
                .into_iter()
                .flat_map(|worker| worker.join().unwrap_or_default())
                .collect()
        });

        let mut whole = (vec![0.0; samples.len()], vec![0.0; samples.len()]);
        for (first, (quiet, hiss)) in blocks.iter().zip(cleaned) {
            let start = self.start(*first) * self.channels as isize;
            for (whole, part) in [(&mut whole.0, quiet), (&mut whole.1, hiss)] {
                let skipped = start.min(0).unsigned_abs();
                let whole = whole.iter_mut().skip(start.max(0) as usize);
                for (whole, part) in whole.zip(part.iter().skip(skipped)) {
                    *whole += part;
                }
            }
        }
        whole
    }

    /// The first frame of a window. The first ones begin before the recording,
    /// so that all of it is heard by as many.
    fn start(&self, window: usize) -> isize {
        (window * self.hop) as isize - (self.size - self.hop) as isize
    }

    /// Some windows, already added to each other.
    fn clean(
        &self,
        samples: &[f32],
        noise: Option<&[f32]>,
        first: usize,
        last: usize,
    ) -> (Vec<f32>, Vec<f32>) {
        let length = ((last - first) * self.hop + self.size - self.hop) * self.channels;
        let (mut quiet, mut hiss) = (vec![0.0; length], vec![0.0; length]);
        let mut before = vec![0.0; self.size / 2 + 1];
        for window in first.saturating_sub(WARM_UP)..last {
            let mut spectra = self.spectra(samples, self.start(window));
            if let Some(noise) = noise {
                let kept = keep(&self.powers(&spectra), noise, &mut before);
                for spectrum in &mut spectra {
                    for (value, kept) in spectrum.iter_mut().zip(&kept) {
                        *value *= kept;
                    }
                }
            }
            if window < first {
                continue;
            }
            let at = (window - first) * self.hop;
            for (channel, mut spectrum) in spectra.into_iter().enumerate() {
                let mut hissing: Vec<_> = spectrum
                    .iter()
                    .zip(&self.hissing)
                    .map(|(value, hissing)| value * hissing)
                    .collect();
                self.add(&mut spectrum, &mut quiet, at, channel);
                self.add(&mut hissing, &mut hiss, at, channel);
            }
        }
        (quiet, hiss)
    }

    /// Turns frequencies into sound again.
    fn add(&self, spectrum: &mut [Complex<f32>], out: &mut [f32], at: usize, channel: usize) {
        // These two never have an imaginary part, and rounding could leave some.
        spectrum[0].im = 0.0;
        spectrum[self.size / 2].im = 0.0;
        let mut sound = self.backward.make_output_vec();
        let _ = self.backward.process(spectrum, &mut sound);
        // The squares of the windows add up to half of the overlap.
        let gain = 2.0 / (OVERLAP * self.size) as f32;
        let out = out[at * self.channels + channel..].iter_mut();
        let places = out.step_by(self.channels);
        for ((out, sound), window) in places.zip(&sound).zip(&self.window) {
            *out += sound * window * gain;
        }
    }
}

/// How much to keep of each frequency: what stands out of the noise. Looking
/// also at the window before avoids that isolated frequencies come and go.
fn keep(powers: &[f32], noise: &[f32], before: &mut [f32]) -> Vec<f32> {
    powers
        .iter()
        .zip(noise)
        .zip(before)
        .map(|((power, noise), before)| {
            let louder = power / noise.max(1e-12);
            let voice = MEMORY * *before + (1.0 - MEMORY) * (louder - 1.0).max(0.0);
            let kept = voice / (1.0 + voice);
            *before = kept * kept * louder;
            kept.max(LEAST)
        })
        .collect()
}

/// A recording, cleaned as much as was asked. It lasts the same.
pub struct CleanVoice {
    source: Arc<Source>,
    /// `None` leaves the recording as it was.
    remedies: Option<Remedies>,
}

struct Remedies {
    noise: f32,
    /// Volume in every measure.
    gains: Vec<f32>,
    /// How much of the S is removed in every measure.
    softened: Vec<f32>,
}

impl CleanVoice {
    pub fn new(source: Arc<Source>, cleaning: Cleaning) -> Self {
        let cleaning = cleaning.limited();
        let remedies = cleaning
            .is_heard()
            .then(|| Remedies::new(source.listened(), cleaning));
        Self { source, remedies }
    }

    pub fn source(&self) -> &Source {
        &self.source
    }

    /// Left and right values, as in [`Source::frame`].
    pub fn frame(&self, position: u64) -> (f32, f32) {
        let original = self.source.frame(position);
        let Some(remedies) = &self.remedies else {
            return original;
        };
        let listened = self.source.listened();
        let quiet = frame(&listened.quiet, listened.channels, position);
        let hiss = frame(&listened.hiss, listened.channels, position);
        let softened = at(&remedies.softened, position, listened.hop);
        let gain = at(&remedies.gains, position, listened.hop);
        let clean = |original: f32, quiet: f32, hiss: f32| {
            (original + remedies.noise * (quiet - original) - softened * hiss) * gain
        };
        (
            clean(original.0, quiet.0, hiss.0),
            clean(original.1, quiet.1, hiss.1),
        )
    }

    /// The volume in a place, for what has to accompany the voice.
    pub fn gain(&self, position: u64) -> f32 {
        self.remedies.as_ref().map_or(1.0, |remedies| {
            at(&remedies.gains, position, self.source.listened().hop)
        })
    }
}

impl Remedies {
    fn new(listened: &Listened, cleaning: Cleaning) -> Self {
        let ratio = |db: f32| 10.0_f32.powf(db / 20.0);
        let gains = listened
            .open()
            .iter()
            .zip(listened.evening())
            .map(|(open, evening)| {
                let closed = 1.0 - cleaning.gaps;
                (closed + open * cleaning.gaps) * ratio(evening * cleaning.evenness)
            })
            .collect();
        let limit = listened.usual + HISS_DB;
        let softened = listened.hiss_levels.iter().map(|level| {
            let excess = (level - limit).clamp(0.0, MOST_SOFTENED_DB);
            1.0 - ratio(-excess * cleaning.hiss)
        });
        Self {
            noise: cleaning.noise,
            gains,
            softened: softened.collect(),
        }
    }
}

/// Between two measures, each one in the middle of its samples.
fn at(measures: &[f32], position: u64, hop: usize) -> f32 {
    let place = (position as f64 / hop as f64 - 0.5).max(0.0);
    let index = place as usize;
    let one = |index: usize| measures.get(index).or(measures.last()).copied();
    let (this, next) = (one(index).unwrap_or(0.0), one(index + 1).unwrap_or(0.0));
    this + (next - this) * (place - index as f64) as f32
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{RATE, spoken};

    const SECOND: usize = RATE as usize;

    fn noise(frames: usize, gain: f32) -> Vec<f32> {
        let mut bits = 7_u32;
        (0..frames)
            .map(|_| {
                bits = bits.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                ((bits >> 8) as f32 / (1 << 23) as f32 - 1.0) * gain
            })
            .collect()
    }

    /// A second of silence, one of voice, one of silence and one of voice, the
    /// last one with another volume.
    fn phrases(last: f32) -> Vec<f32> {
        let mut take = vec![0.0; SECOND];
        take.extend(spoken(110.0, 900.0, SECOND));
        take.extend(vec![0.0; SECOND]);
        take.extend(spoken(110.0, 900.0, SECOND).iter().map(|v| v * last));
        take
    }

    fn mixed(one: &[f32], other: &[f32]) -> Vec<f32> {
        one.iter().zip(other).map(|(a, b)| a + b).collect()
    }

    fn cleaned(samples: &[f32], channels: usize, cleaning: Cleaning) -> Vec<f32> {
        let frames = (samples.len() / channels) as u64;
        let source = Arc::new(Source::new(samples.to_vec(), channels, RATE));
        let voice = CleanVoice::new(source, cleaning);
        let sides = |at| <[f32; 2]>::from(voice.frame(at)).into_iter().take(channels);
        (0..frames).flat_map(sides).collect()
    }

    fn only(change: impl Fn(&mut Cleaning)) -> Cleaning {
        let mut cleaning = Cleaning {
            enabled: true,
            ..Cleaning::default()
        };
        change(&mut cleaning);
        cleaning
    }

    /// The level of a second, without its edges.
    fn level(samples: &[f32], second: usize) -> f32 {
        let from = second * SECOND;
        decibels(power(
            &samples[from + SECOND * 4 / 10..from + SECOND * 9 / 10],
        ))
    }

    #[test]
    fn the_noise_goes_and_the_voice_stays() {
        let voice = phrases(1.0);
        let take = mixed(&voice, &noise(voice.len(), 0.004));
        let result = cleaned(&take, 1, only(|c| c.noise = 1.0));

        assert!(level(&result, 0) < level(&take, 0) - 20.0);
        assert!(level(&result, 2) < level(&take, 2) - 20.0);
        assert!((level(&result, 1) - level(&voice, 1)).abs() < 1.0);
        // What is different from the voice alone, under it.
        let wrong = |samples: &[f32]| {
            let minus: Vec<f32> = voice.iter().map(|v| -v).collect();
            level(&mixed(samples, &minus), 1)
        };
        assert!(wrong(&result) < wrong(&take) - 3.0);
    }

    #[test]
    fn half_of_the_noise_can_stay() {
        let take = mixed(&phrases(1.0), &noise(4 * SECOND, 0.004));
        let result = cleaned(&take, 1, only(|c| c.noise = 0.5));
        let less = level(&take, 0) - level(&result, 0);
        assert!((4.0..7.0).contains(&less), "{less}");
    }

    #[test]
    fn without_silences_nothing_is_taken_for_noise() {
        let take = spoken(110.0, 900.0, 3 * SECOND);
        let result = cleaned(&take, 1, only(|c| c.noise = 1.0));
        for (a, b) in take.iter().zip(&result) {
            assert!((a - b).abs() < 1e-4, "{a} {b}");
        }
    }

    #[test]
    fn gaps_are_silent_and_phrases_are_whole() {
        let take = mixed(&phrases(1.0), &noise(4 * SECOND, 0.001));
        let result = cleaned(&take, 1, only(|c| c.gaps = 1.0));
        assert_eq!(power(&result[SECOND / 4..SECOND * 3 / 4]), 0.0);
        assert_eq!(result[SECOND..2 * SECOND], take[SECOND..2 * SECOND]);
        // It closes little by little.
        let jump = |samples: &[f32]| {
            let steps = samples.windows(2).map(|pair| (pair[1] - pair[0]).abs());
            steps.fold(0.0, f32::max)
        };
        let silence = 2 * SECOND + SECOND / 10..3 * SECOND - SECOND / 100;
        assert!(jump(&result[silence.clone()]) <= jump(&take[silence]) * 1.01);
    }

    #[test]
    fn a_knock_is_not_a_phrase() {
        let mut take = phrases(1.0);
        take[SECOND / 2..SECOND / 2 + 200].fill(0.1);
        let result = cleaned(&take, 1, only(|c| c.gaps = 1.0));
        assert_eq!(power(&result[..SECOND * 3 / 4]), 0.0);
    }

    #[test]
    fn only_the_hiss_is_softened() {
        let mut take = phrases(1.0);
        let sharp = noise(SECOND / 5, 0.2);
        for pair in 1..sharp.len() {
            take[2 * SECOND + SECOND / 2 + pair] = sharp[pair] - sharp[pair - 1];
        }
        let result = cleaned(&take, 1, only(|c| c.hiss = 1.0));
        let part = 2 * SECOND + SECOND * 11 / 20..2 * SECOND + SECOND * 13 / 20;
        let less = decibels(power(&take[part.clone()])) - decibels(power(&result[part]));
        assert!(less > 4.0, "{less}");
        assert!((level(&result, 1) - level(&take, 1)).abs() < 0.2);
    }

    #[test]
    fn quiet_phrases_come_closer() {
        let take = phrases(0.4);
        let apart = |samples: &[f32]| level(samples, 1) - level(samples, 3);
        assert!((apart(&take) - 8.0).abs() < 0.2);
        let half = apart(&cleaned(&take, 1, only(|c| c.evenness = 0.5)));
        let whole = apart(&cleaned(&take, 1, only(|c| c.evenness = 1.0)));
        assert!((half - 4.0).abs() < 0.8, "{half}");
        assert!(whole.abs() < 1.5, "{whole}");
    }

    #[test]
    fn each_side_is_cleaned_in_its_place() {
        let voice = phrases(1.0);
        let one = mixed(&voice, &noise(voice.len(), 0.002));
        let both: Vec<f32> = one.iter().flat_map(|v| [*v, v * -0.5]).collect();
        let result = cleaned(&both, 2, Cleaning::IMPROVED);
        assert_eq!(result.len(), both.len());
        for frame in result.chunks(2) {
            assert!((frame[0] * -0.5 - frame[1]).abs() < 1e-5);
        }
    }

    #[test]
    fn strange_recordings_do_not_break_it() {
        for samples in [vec![], vec![0.3], vec![0.5; 700], vec![0.0; 60_000]] {
            for channels in [1, 2] {
                let result = cleaned(&samples, channels, Cleaning::IMPROVED);
                assert!(result.iter().all(|sample| sample.is_finite()));
            }
        }
    }
}
