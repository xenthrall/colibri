//! How loud each frequency is in every moment of a recording.

use std::f32::consts::TAU;

use realfft::RealFftPlanner;

pub struct Spectrum {
    /// Seconds between two moments.
    pub hop: f64,
    /// Hertz between two values.
    pub bin: f64,
    /// Each one is centered on its moment.
    pub moments: Vec<Vec<f32>>,
}

impl Spectrum {
    pub fn new(samples: &[f32], sample_rate: u32, window: usize, hop: usize) -> Self {
        let transform = RealFftPlanner::<f32>::new().plan_fft_forward(window);
        let shape: Vec<f32> = (0..window)
            .map(|at| 0.5 - 0.5 * (TAU * at as f32 / window as f32).cos())
            .collect();
        let mut heard = transform.make_input_vec();
        let mut found = transform.make_output_vec();
        let moments = (0..=samples.len() / hop).map(|moment| {
            let center = moment * hop;
            for (at, value) in heard.iter_mut().enumerate() {
                let sample = (center + at).checked_sub(window / 2);
                let sample = sample.and_then(|at| samples.get(at));
                *value = sample.map_or(0.0, |sample| sample * shape[at]);
            }
            // It only fails if the sizes are wrong, and they are its own.
            if transform.process(&mut heard, &mut found).is_err() {
                return vec![0.0; found.len()];
            }
            let scale = 4.0 / window as f32;
            found.iter().map(|value| value.norm() * scale).collect()
        });
        Self {
            moments: moments.collect(),
            hop: hop as f64 / f64::from(sample_rate),
            bin: f64::from(sample_rate) / window as f64,
        }
    }

    /// How much louder a range of frequencies gets in each moment: the hits.
    pub fn rises(&self, from: f64, to: f64) -> Vec<f32> {
        let last = self.moments.first().map_or(0, Vec::len);
        let from = ((from / self.bin) as usize).min(last);
        let to = ((to / self.bin) as usize).clamp(from, last);
        let loudness = |value: f32| (1.0 + 1_000.0 * value).ln();
        let rise = |at: usize| {
            let Some(before) = at.checked_sub(2) else {
                return 0.0;
            };
            let now = &self.moments[at][from..to];
            let before = &self.moments[before][from..to];
            let rises = now.iter().zip(before);
            let rises = rises.map(|(now, before)| (loudness(*now) - loudness(*before)).max(0.0));
            rises.sum::<f32>() / (to - from).max(1) as f32
        };
        (0..self.moments.len()).map(rise).collect()
    }
}
