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
pub(crate) mod voice;
