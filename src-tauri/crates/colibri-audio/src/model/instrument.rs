//! Instruments that can own a track. Only their settings live here; how they
//! sound is in [`crate::instruments`].

use serde::{Deserialize, Serialize};

use crate::model::guitar::Guitar;
use crate::model::pattern::PatternKind;
use crate::model::piano::Piano;
use crate::model::synth::Synth;

/// A new kind of instrument is a new variant here, and a new arm wherever the
/// compiler complains.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Instrument {
    Drums(DrumKit),
    Synth(Synth),
    /// Recordings of a grand piano.
    Piano(Piano),
    /// Recordings of acoustic guitars.
    Guitar(Guitar),
}

impl Instrument {
    /// Drums play rhythms, and the rest everything else.
    pub fn plays(&self, kind: PatternKind) -> bool {
        matches!(self, Instrument::Drums(_)) == (kind == PatternKind::Drums)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DrumSound {
    Kick,
    Snare,
    ClosedHat,
    OpenHat,
    Clap,
    /// The stick against the edge of the snare.
    Rim,
    LowTom,
    MidTom,
    HighTom,
    Crash,
    Ride,
}

impl DrumSound {
    pub const ALL: [DrumSound; 11] = [
        DrumSound::Kick,
        DrumSound::Snare,
        DrumSound::ClosedHat,
        DrumSound::OpenHat,
        DrumSound::Clap,
        DrumSound::Rim,
        DrumSound::LowTom,
        DrumSound::MidTom,
        DrumSound::HighTom,
        DrumSound::Crash,
        DrumSound::Ride,
    ];

    /// The number other programs use for this sound (General MIDI).
    pub fn pitch(self) -> u8 {
        match self {
            DrumSound::Kick => 36,
            DrumSound::Rim => 37,
            DrumSound::Snare => 38,
            DrumSound::Clap => 39,
            DrumSound::ClosedHat => 42,
            DrumSound::LowTom => 43,
            DrumSound::OpenHat => 46,
            DrumSound::MidTom => 47,
            DrumSound::Crash => 49,
            DrumSound::HighTom => 50,
            DrumSound::Ride => 51,
        }
    }

    pub fn from_pitch(pitch: u8) -> Option<Self> {
        Self::ALL.into_iter().find(|sound| sound.pitch() == pitch)
    }

    /// Whether a hit of `self` silences what still rings of `other`. Both hats
    /// are the same piece of metal. In a drum machine a drum also restarts when
    /// hit again; a real one goes on ringing, like any large cymbal.
    pub fn cuts(self, other: Self, preset: DrumPreset) -> bool {
        let hat = |sound| matches!(sound, DrumSound::ClosedHat | DrumSound::OpenHat);
        if preset != DrumPreset::Electronic {
            return self == DrumSound::ClosedHat && other == DrumSound::OpenHat;
        }
        let rings = matches!(self, DrumSound::Crash | DrumSound::Ride);
        (self == other && !rings) || (hat(self) && hat(other))
    }
}

/// How the whole kit sounds. The rhythm and the pads do not change with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DrumPreset {
    /// Made with formulas.
    Electronic,
    // Recordings of real kits.
    Acoustic,
    Rock,
    Jazz,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DrumKit {
    pub preset: DrumPreset,
    /// How far from a machine it plays, from 0 to 1: hits arrive a little late
    /// and none is as strong as the last one.
    pub humanize: f32,
    /// Only the sounds that exist in the file; the rest use the defaults, so
    /// adding sounds never breaks old projects.
    pub pads: Vec<Pad>,
}

/// Mixer of one sound.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Pad {
    pub sound: DrumSound,
    pub volume_db: f32,
    pub muted: bool,
    pub soloed: bool,
}

impl Pad {
    fn new(sound: DrumSound) -> Self {
        Self {
            sound,
            volume_db: 0.0,
            muted: false,
            soloed: false,
        }
    }
}

impl Default for DrumKit {
    fn default() -> Self {
        Self {
            preset: DrumPreset::Electronic,
            humanize: 0.0,
            pads: DrumSound::ALL.map(Pad::new).to_vec(),
        }
    }
}

impl DrumKit {
    pub fn pad(&self, sound: DrumSound) -> Pad {
        let found = self.pads.iter().find(|pad| pad.sound == sound);
        found.copied().unwrap_or(Pad::new(sound))
    }

    pub fn pad_mut(&mut self, sound: DrumSound) -> &mut Pad {
        let index = match self.pads.iter().position(|pad| pad.sound == sound) {
            Some(index) => index,
            None => {
                self.pads.push(Pad::new(sound));
                self.pads.len() - 1
            }
        };
        &mut self.pads[index]
    }

    pub fn is_heard(&self, sound: DrumSound) -> bool {
        let any_solo = self.pads.iter().any(|pad| pad.soloed);
        let pad = self.pad(sound);
        !pad.muted && (pad.soloed || !any_solo)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sound_has_its_own_pitch() {
        for sound in DrumSound::ALL {
            assert_eq!(DrumSound::from_pitch(sound.pitch()), Some(sound));
        }
        assert_eq!(DrumSound::from_pitch(60), None);
    }

    #[test]
    fn a_kit_saved_with_fewer_sounds_still_works() {
        let mut kit = DrumKit {
            pads: Vec::new(),
            ..DrumKit::default()
        };
        assert!(kit.is_heard(DrumSound::Clap));

        kit.pad_mut(DrumSound::Kick).soloed = true;
        assert!(kit.is_heard(DrumSound::Kick));
        assert!(!kit.is_heard(DrumSound::Clap));
    }
}
