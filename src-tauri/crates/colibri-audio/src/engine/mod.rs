//! Turns the model into sound.
//!
//! ```text
//! Project -> Mix -> Plan -> Sequencer -> Player -> speakers
//!                                \-> export
//! ```
//!
//! Everything up to [`sequencer`] is pure calculation, tested without a sound
//! card. The same with [`keys`], what is played live. Only [`player`],
//! [`keyboard`], [`input`] and [`devices`] talk to the hardware.

mod choir;
pub(crate) mod cleaning;
pub mod desk;
pub mod devices;
mod drum_part;
pub(crate) mod head;
pub mod input;
pub mod keyboard;
pub mod keys;
pub mod metronome;
pub mod mix;
pub(crate) mod note_part;
mod pitch;
pub mod player;
pub mod resample;
pub mod sequencer;
pub(crate) mod span;
pub(crate) mod strum;
pub(crate) mod tuning;
pub(crate) mod voice;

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
