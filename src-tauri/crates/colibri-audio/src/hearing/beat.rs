//! The tempo of a recording and where its bars begin.

use std::f64::consts::TAU;

use realfft::RealFftPlanner;
use realfft::num_complex::Complex;

use super::harmony::Notes;
use super::spectrum::Spectrum;

const WINDOW: usize = 2_048;
const HOP: usize = 512;
const SLOWEST: f64 = 55.0;
const FASTEST: f64 = 185.0;
/// What most songs have. A rhythm also fits half and double its tempo, so the
/// closest one to this is chosen.
const USUAL: f64 = 90.0;
const SHORTEST_SECONDS: f64 = 6.0;

/// How strong something begins to sound in every moment.
pub struct Hits {
    hop: f64,
    all: Vec<f32>,
    /// Where the kick is, and the snare.
    low: Vec<f32>,
    middle: Vec<f32>,
}

impl Hits {
    pub fn new(samples: &[f32], sample_rate: u32) -> Self {
        let spectrum = Spectrum::new(samples, sample_rate, WINDOW, HOP);
        let low = spectrum.rises(35.0, 130.0);
        let middle = spectrum.rises(180.0, 3_000.0);
        let high = spectrum.rises(7_000.0, 16_000.0);
        let whole = spectrum.rises(40.0, 16_000.0);
        // The parts count again, so that one with few frequencies is heard.
        let all = (0..whole.len()).map(|at| whole[at] + low[at] + middle[at] + high[at]);
        Self {
            hop: spectrum.hop,
            all: all.collect(),
            low,
            middle,
        }
    }

    /// The strongest one close to each step.
    fn in_steps(&self, hits: &[f32], grid: &Grid) -> Vec<f32> {
        let around = (grid.step * 0.45 / self.hop).min(6.0);
        let strongest = |step: usize| {
            let center = grid.time(step) / self.hop;
            let from = ((center - around).max(0.0) as usize).min(hits.len());
            let to = ((center + around) as usize + 1).clamp(from, hits.len());
            hits[from..to].iter().copied().fold(0.0, f32::max)
        };
        (0..grid.steps).map(strongest).collect()
    }
}

/// Sixteenths that are always equally long, as in music made with a computer.
pub struct Grid {
    /// Seconds before the first one, and seconds that each one lasts.
    first: f64,
    pub step: f64,
    /// How many fit in the recording.
    pub steps: usize,
}

impl Grid {
    /// The one that fits the hits of the whole recording best.
    pub fn new(hits: &Hits, seconds: f64) -> Option<Self> {
        let count = hits.all.len();
        let mean = hits.all.iter().sum::<f32>() / count.max(1) as f32;
        if seconds < SHORTEST_SECONDS || mean <= f32::EPSILON {
            return None;
        }
        // How much each frequency is repeated in the hits. With this many
        // values, two neighbors are less than a hundredth of a BPM apart.
        let size = (120_000.0 / hits.hop) as usize;
        let size = size.next_power_of_two();
        let transform = RealFftPlanner::<f32>::new().plan_fft_forward(size);
        let mut input = transform.make_input_vec();
        for (value, hit) in input.iter_mut().zip(&hits.all) {
            *value = hit - mean;
        }
        let mut waves: Vec<Complex<f32>> = transform.make_output_vec();
        transform.process(&mut input, &mut waves).ok()?;
        let index = |frequency: f64| (frequency * hits.hop * size as f64).round() as usize;
        let strength = |frequency| waves.get(index(frequency)).map_or(0.0, |wave| wave.norm());

        let score = |bpm: f64| {
            let beat = bpm / 60.0;
            let usual = (-0.5 * ((bpm / USUAL).log2() / 0.7).powi(2)).exp() as f32;
            // Beats, eighths and sixteenths, and every two beats.
            let fits = strength(beat) + strength(2.0 * beat) + strength(4.0 * beat);
            usual * (fits + 0.5 * strength(beat / 2.0))
        };
        let tempos = ((SLOWEST * 100.0) as u32..=(FASTEST * 100.0) as u32).map(|centi| {
            let bpm = f64::from(centi) / 100.0;
            (score(bpm), bpm)
        });
        let (_, bpm) = tempos.max_by(|one, other| one.0.total_cmp(&other.0))?;

        let step = 15.0 / bpm;
        let mut wave = Complex::new(0.0, 0.0);
        for (at, hit) in hits.all.iter().enumerate() {
            let turn = TAU * at as f64 * hits.hop / step;
            wave += Complex::from_polar(f64::from(hit - mean), turn);
        }
        let first = (wave.arg() / TAU * step).rem_euclid(step);
        let steps = ((seconds - first) / step).max(0.0) as usize;
        Some(Self { first, step, steps })
    }

    pub fn centi_bpm(&self) -> u32 {
        (1_500.0 / self.step).round() as u32
    }

    /// Seconds from the beginning of the recording.
    pub fn time(&self, step: usize) -> f64 {
        self.first + step as f64 * self.step
    }
}

/// The step where the first bar begins. Chords change there, and the kick
/// sounds; the snare does later.
pub fn first_bar(hits: &Hits, notes: &Notes, grid: &Grid, steps_per_bar: usize) -> usize {
    let changes = notes.changes();
    let kick = hits.in_steps(&hits.low, grid);
    let snare = hits.in_steps(&hits.middle, grid);
    let score = |first: usize| {
        let at = |values: &[f32], beat: usize| {
            standing(values, (first + beat * 4) % steps_per_bar, steps_per_bar)
        };
        let backbeat = ((at(&snare, 1) + at(&snare, 3)) / 2.0).max(at(&snare, 2));
        1.5 * at(&changes, 0) + at(&kick, 0) - 0.5 * at(&snare, 0) + 0.75 * backbeat
    };
    let best = (0..steps_per_bar).max_by(|one, other| score(*one).total_cmp(&score(*other)));
    best.unwrap_or(0)
}

/// How far from the mean is one step of the bar, in deviations.
fn standing(values: &[f32], step: usize, steps_per_bar: usize) -> f32 {
    let mean = |values: &mut dyn Iterator<Item = f32>| {
        let (sum, count) = values.fold((0.0, 0), |(sum, count), value| (sum + value, count + 1));
        sum / count.max(1) as f32
    };
    let all = mean(&mut values.iter().copied());
    let spread = mean(&mut values.iter().map(|value| (value - all).powi(2))).sqrt();
    let there = mean(&mut values.iter().copied().skip(step).step_by(steps_per_bar));
    (there - all) / spread.max(1e-9)
}
