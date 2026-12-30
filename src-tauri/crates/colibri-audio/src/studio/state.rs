//! What the interface receives from Rust.

use std::collections::HashMap;
use std::path::PathBuf;

use serde::Serialize;

use crate::Notice;
use crate::engine::desk::Levels;
use crate::model::pattern::{Note, PatternId};
use crate::model::project::{Project, TrackId};
use crate::settings::Settings;

/// Everything the interface shows, except what changes many times per second.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct State {
    pub project: Option<Project>,
    pub folder: Option<PathBuf>,
    pub dirty: bool,
    pub can_undo: bool,
    pub can_redo: bool,
    /// Whether the last change is the base that the assistant wrote.
    pub base_added: bool,
    pub armed_track: Option<TrackId>,
    /// Length of each audio file, to limit how far a clip can be extended.
    pub source_lengths: HashMap<String, u64>,
    pub settings: Settings,
    pub notices: Vec<Notice>,
    pub revision: u64,
    /// Grows with every answer. They may arrive out of order, and an old one
    /// must not replace a newer one.
    pub answer: u64,
}

/// What changes many times per second.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub transport: Transport,
    pub position: u64,
    /// Beats left before recording begins.
    pub countdown: Option<u32>,
    pub pattern: Option<PatternStatus>,
    /// Sample that is heard of a source alone.
    pub source_position: Option<u64>,
    pub level: f32,
    pub clipped: bool,
    pub take: Option<LiveTake>,
    pub played: Option<PlayedNotes>,
    /// What is being heard, for the meters of the mixer.
    pub levels: Levels,
    pub revision: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Transport {
    Stopped,
    /// The song.
    Playing,
    /// One pattern alone, repeating.
    Pattern,
    /// The source of a clip alone, with clicks.
    Source,
    CountIn,
    Recording,
}

/// The clip being recorded, in project samples.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveTake {
    pub track: TrackId,
    pub timeline_start: u64,
    pub source_start: u64,
    pub length: u64,
    /// Project samples summarized by each live peak.
    pub samples_per_peak: f64,
}

/// What has been recorded from the keyboard and is not yet in its pattern.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PlayedNotes {
    pub pattern: PatternId,
    pub notes: Vec<Note>,
}

/// The pattern that is being heard alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PatternStatus {
    pub track: TrackId,
    pub pattern: PatternId,
    /// Place inside the pattern.
    pub tick: u64,
}
