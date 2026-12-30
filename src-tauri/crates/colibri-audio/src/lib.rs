//! The audio engine and the project model of Colibrí. It does not know Tauri.
//!
//! - [`model`]: what a song is and how it changes.
//! - [`instruments`]: how each instrument sounds.
//! - [`effects`]: what changes a sound that already exists.
//! - [`engine`]: turns the model into sound and records the microphone.
//! - [`files`]: everything on disk.
//! - [`hearing`]: finds out the tempo, the bars and the key of a recording.
//! - [`studio`]: joins all of the above for the application.

pub mod effects;
pub mod engine;
pub mod error;
pub mod files;
pub mod hearing;
pub mod instruments;
pub mod model;
pub mod settings;
pub mod studio;

#[cfg(test)]
mod testing;

pub use error::{Action, DeviceProblem, Error, FailedImport, Notice, Result};
