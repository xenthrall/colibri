//! What each starting point of a track contains, so that the interface can
//! tell which one is chosen.

use std::collections::HashMap;

use serde::Serialize;

use crate::model::choir::{Choir, ChoirPreset};
use crate::model::effects::{EffectsPreset, TrackEffects};
use crate::model::tuning::{Tuning, TuningPreset};
use crate::model::voice::{VoiceChange, VoicePreset};

#[derive(Debug, Serialize)]
pub struct Presets {
    voice: HashMap<VoicePreset, VoiceChange>,
    tuning: HashMap<TuningPreset, Tuning>,
    choir: HashMap<ChoirPreset, Choir>,
    /// Only their equalizer and their compressor matter.
    effects: HashMap<EffectsPreset, TrackEffects>,
}

impl Presets {
    pub fn all() -> Self {
        let effects = |preset| {
            let mut effects = TrackEffects::default();
            effects.start_from(preset);
            (preset, effects)
        };
        Self {
            voice: VoicePreset::ALL
                .map(|preset| (preset, preset.voice()))
                .into(),
            tuning: TuningPreset::ALL
                .map(|preset| (preset, preset.tuning()))
                .into(),
            choir: ChoirPreset::ALL
                .map(|preset| (preset, preset.choir()))
                .into(),
            effects: EffectsPreset::ALL.map(effects).into(),
        }
    }
}
