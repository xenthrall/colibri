//! Turns the model into sound.
//!
//! ```text
//! Project -> Mix -> Plan -> Sequencer -> Player -> speakers
//!             \-> export
//! ```
//!
//! Everything up to [`sequencer`] is pure calculation, tested without a sound
//! card. Only [`player`], [`input`] and [`devices`] talk to the hardware.

pub mod devices;
mod drum_part;
pub mod input;
pub mod metronome;
pub mod mix;
mod note_part;
pub mod player;
pub mod resample;
pub mod sequencer;
mod span;
