//! Finds the height of a voice in every moment of a recording.

/// Moments per second in which the height is measured.
const PER_SECOND: usize = 200;
/// The voices that can be found, in hertz.
const LOWEST: f32 = 72.0;
const HIGHEST: f32 = 600.0;
/// Enough to hear them, and much faster than the whole recording.
const LISTENING_RATE: u32 = 12_000;
/// What it costs to say that there is no voice. A repetition is better the
/// closer it is to 0.
const NO_VOICE: f32 = 0.5;
const WORST_REPETITION: f32 = 0.75;
/// What it costs to begin or to end a voice, and to jump an octave.
const CHANGE: f32 = 0.18;
const JUMP: f32 = 1.2;

/// Samples between two measures.
pub fn hop(sample_rate: u32) -> usize {
    (sample_rate as usize / PER_SECOND).max(1)
}

#[derive(Clone, Copy)]
struct Candidate {
    /// Hertz, or 0 without a voice.
    frequency: f32,
    cost: f32,
}

/// Hertz every [`hop`] samples, or 0 where nothing has a height.
pub fn track(samples: &[f32], sample_rate: u32) -> Vec<f32> {
    let together = (sample_rate / LISTENING_RATE).max(1) as usize;
    let heard: Vec<f32> = samples
        .chunks(together)
        .map(|chunk| chunk.iter().sum::<f32>() / chunk.len() as f32)
        .collect();
    let rate = sample_rate as f32 / together as f32;
    let hop = hop(sample_rate);
    let moments = samples.len() / hop;

    // Each moment is measured on its own, so every core can take a part.
    let cores = std::thread::available_parallelism().map_or(1, usize::from);
    let part = moments.div_ceil(cores).max(1);
    let candidates: Vec<Vec<Candidate>> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..moments)
            .step_by(part)
            .map(|first| {
                let heard = &heard;
                scope.spawn(move || {
                    (first..(first + part).min(moments))
                        .map(|moment| candidates(heard, moment * hop / together, rate))
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|worker| worker.join().unwrap_or_default())
            .collect()
    });
    smoothest(&candidates)
}

/// The distances at which the sound repeats itself (the YIN method).
fn candidates(heard: &[f32], center: usize, rate: f32) -> Vec<Candidate> {
    let mut found = vec![Candidate {
        frequency: 0.0,
        cost: NO_VOICE,
    }];
    let (shortest, longest) = ((rate / HIGHEST) as usize, (rate / LOWEST) as usize);
    let window = rate as usize / 30;
    let reach = window + longest + 1;
    let Some(around) = center
        .checked_sub(reach / 2)
        .and_then(|from| heard.get(from..from + reach))
    else {
        return found;
    };
    let power = around[..window].iter().map(|v| v * v).sum::<f32>() / window as f32;
    if power < 1e-6 {
        return found;
    }

    let mut sum = 0.0;
    let mut different = vec![1.0; longest + 1];
    for distance in 1..=longest {
        let pairs = around[..window].iter().zip(&around[distance..]);
        let difference: f32 = pairs.map(|(a, b)| (a - b) * (a - b)).sum();
        sum += difference;
        different[distance] = difference * distance as f32 / sum.max(1e-9);
    }
    for distance in shortest.max(2)..longest {
        let [before, here, after] = [-1, 0, 1].map(|d| different[distance.wrapping_add_signed(d)]);
        if here < before && here <= after && here < WORST_REPETITION {
            // Between two samples, where the curve would have its lowest point.
            let bend = (before - 2.0 * here + after).max(1e-9);
            let shift = ((before - after) / (2.0 * bend)).clamp(-0.5, 0.5);
            let lowest = (here - 0.25 * (before - after) * shift).max(0.0);
            let exact = distance as f32 + shift;
            found.push(Candidate {
                frequency: rate / exact,
                // Twice the distance repeats as well: the shortest wins.
                cost: lowest + 0.08 * distance as f32 / longest as f32,
            });
        }
    }
    found
}

/// Chooses a candidate in every moment, so that the whole line costs the least.
fn smoothest(candidates: &[Vec<Candidate>]) -> Vec<f32> {
    let mut costs: Vec<f32> = Vec::new();
    let mut came_from: Vec<Vec<usize>> = Vec::with_capacity(candidates.len());
    let mut previous: &[Candidate] = &[];
    for current in candidates {
        let (next, from) = current
            .iter()
            .map(|candidate| {
                let arrivals = previous.iter().zip(&costs).map(|(before, cost)| {
                    cost + match (before.frequency > 0.0, candidate.frequency > 0.0) {
                        (true, true) => {
                            JUMP * (candidate.frequency / before.frequency).log2().abs()
                        }
                        (false, false) => 0.0,
                        _ => CHANGE,
                    }
                });
                let best = arrivals.enumerate().min_by(|a, b| a.1.total_cmp(&b.1));
                let (from, cost) = best.unwrap_or((0, 0.0));
                (cost + candidate.cost, from)
            })
            .unzip();
        costs = next;
        came_from.push(from);
        previous = current;
    }

    let last = costs.iter().enumerate().min_by(|a, b| a.1.total_cmp(b.1));
    let mut chosen = last.map_or(0, |(index, _)| index);
    let mut line = vec![0.0; candidates.len()];
    for moment in (0..candidates.len()).rev() {
        line[moment] = candidates[moment][chosen].frequency;
        chosen = came_from[moment][chosen];
    }
    line
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{RATE, spoken};

    #[test]
    fn the_height_of_a_voice_is_found() {
        for frequency in [85.0, 110.0, 220.0, 400.0] {
            let line = track(&spoken(frequency, 700.0, RATE as usize / 2), RATE);
            for found in &line[10..line.len() - 10] {
                assert!((found / frequency - 1.0).abs() < 0.01, "{found}");
            }
        }
    }

    #[test]
    fn silence_and_very_short_sounds_have_no_height() {
        assert!(track(&vec![0.0; 9_600], RATE).iter().all(|f| *f == 0.0));
        assert!(track(&[0.5; 100], RATE).is_empty());
        assert!(track(&[], RATE).is_empty());
    }
}
