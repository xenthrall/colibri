//! Audio engine and project model for Colibrí.
//!
//! This crate knows nothing about Tauri or the interface, so everything in it
//! can be tested without a window and without a sound card.

pub mod demo;
pub mod error;
pub mod peaks;
pub mod project;

pub use error::{Error, Result};
