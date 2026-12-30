//! Which of the twelve notes sound, and the key that they make.

use super::beat::Grid;
use super::spectrum::Spectrum;
use crate::model::key::{Key, Scale};

const WINDOW: usize = 8_192;
const HOP: usize = 2_048;
const LOWEST: usize = 40;
const HIGHEST: usize = 84;

/// How much people feel that each note belongs to a key, from its root
/// (Krumhansl and Kessler).
const MAJOR: [f32; 12] = [
    6.35, 2.23, 3.48, 2.33, 4.38, 4.09, 2.52, 5.19, 2.39, 3.66, 2.29, 2.88,
];
const MINOR: [f32; 12] = [
    6.33, 2.68, 3.52, 5.38, 2.60, 3.53, 2.54, 4.75, 3.98, 2.69, 3.34, 3.17,
];

type Twelve = [f32; 12];

/// How much each note sounds in every step, whatever its octave.
pub struct Notes {
    steps: Vec<Twelve>,
}

impl Notes {
    pub fn new(samples: &[f32], sample_rate: u32, grid: &Grid) -> Self {
        let spectrum = Spectrum::new(samples, sample_rate, WINDOW, HOP);
        let bins: Vec<(usize, usize)> = (LOWEST..HIGHEST)
            .map(|pitch| {
                let hertz = 440.0 * 2f64.powf((pitch as f64 - 69.0) / 12.0);
                (pitch % 12, (hertz / spectrum.bin).round() as usize)
            })
            .collect();
        let steps = (0..grid.steps).map(|step| {
            let middle = (grid.time(step) + grid.step * 0.7) / spectrum.hop;
            let mut notes = [0.0; 12];
            if let Some(moment) = spectrum.moments.get(middle.round() as usize) {
                for (note, bin) in &bins {
                    notes[*note] += moment.get(*bin).map_or(0.0, |value| value.sqrt());
                }
            }
            notes
        });
        Self {
            steps: steps.collect(),
        }
    }

    /// The ones that stand out in some steps.
    fn standing_out(&self, from: usize, to: usize) -> Twelve {
        let mut sum = [0.0; 12];
        for notes in &self.steps[from.min(self.steps.len())..to.min(self.steps.len())] {
            sum.iter_mut()
                .zip(notes)
                .for_each(|(sum, note)| *sum += note);
        }
        let mean = sum.iter().sum::<f32>() / 12.0;
        sum.map(|note| (note - mean).max(0.0))
    }

    /// How different is the beat that begins in each step from the one before.
    pub fn changes(&self) -> Vec<f32> {
        let change = |step: usize| match step.checked_sub(4) {
            Some(before) => {
                let before = self.standing_out(before, step);
                1.0 - likeness(&before, &self.standing_out(step, step + 4))
            }
            None => 0.0,
        };
        (0..self.steps.len()).map(change).collect()
    }

    pub fn key(&self) -> Key {
        let heard = centered(&self.standing_out(0, self.steps.len()));
        let keys = (0..12).flat_map(|root| {
            [(Scale::Major, MAJOR), (Scale::Minor, MINOR)].map(|(scale, expected)| {
                let mut from_root = heard;
                from_root.rotate_left(root as usize);
                (
                    likeness(&from_root, &centered(&expected)),
                    Key { root, scale },
                )
            })
        });
        let best = keys.max_by(|one, other| one.0.total_cmp(&other.0));
        best.map_or(
            Key {
                root: 0,
                scale: Scale::Major,
            },
            |(_, key)| key,
        )
    }
}

fn centered(notes: &Twelve) -> Twelve {
    let mean = notes.iter().sum::<f32>() / 12.0;
    notes.map(|note| note - mean)
}

/// 1 if they have the same proportions, and 0 if they have nothing in common.
fn likeness(one: &Twelve, other: &Twelve) -> f32 {
    let product = |one: &Twelve, other: &Twelve| -> f32 {
        one.iter().zip(other).map(|(one, other)| one * other).sum()
    };
    product(one, other) / (product(one, one) * product(other, other)).sqrt().max(1e-9)
}
