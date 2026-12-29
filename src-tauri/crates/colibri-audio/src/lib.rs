//! Audio engine and project model for Colibrí.
//!
//! This crate knows nothing about Tauri or the interface, so everything in it
//! can be tested without a window and almost everything without a sound card.
//!
//! - Model: [`project`], [`edit`], [`history`]
//! - Files: [`session`], [`source`], [`wav`], [`decode`], [`export`]
//! - Sound: [`mix`], [`resample`], [`devices`], [`player`], [`input`]
//! - Everything together: [`studio`]

pub mod decode;
pub mod devices;
pub mod edit;
pub mod error;
pub mod export;
pub mod history;
pub mod input;
pub mod mix;
pub mod peaks;
pub mod player;
pub mod project;
pub mod resample;
pub mod session;
pub mod settings;
pub mod source;
pub mod studio;
pub mod wav;

#[cfg(test)]
mod testing;

pub use error::{Error, Result};
