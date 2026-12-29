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
    /// The patterns it can play.
    pub fn plays(&self) -> PatternKind {
        match self {
            Instrument::Drums(_) => PatternKind::Drums,
            Instrument::Synth(_) | Instrument::Piano(_) | Instrument::Guitar(_) => {
                PatternKind::Melody
            }
        }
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
}

impl DrumSound {
    pub const ALL: [DrumSound; 5] = [
        DrumSound::Kick,
        DrumSound::Snare,
        DrumSound::ClosedHat,
        DrumSound::OpenHat,
        DrumSound::Clap,
    ];

    /// The number other programs use for this sound (General MIDI).
    pub fn pitch(self) -> u8 {
        match self {
            DrumSound::Kick => 36,
            DrumSound::Snare => 38,
            DrumSound::Clap => 39,
            DrumSound::ClosedHat => 42,
            DrumSound::OpenHat => 46,
        }
    }

    pub fn from_pitch(pitch: u8) -> Option<Self> {
        Self::ALL.into_iter().find(|sound| sound.pitch() == pitch)
    }

    /// Whether a hit of `self` silences what still rings of `other`. Both hats
    /// are the same piece of metal, and a drum restarts when hit again.
    pub fn cuts(self, other: Self) -> bool {
        let hat = |sound| matches!(sound, DrumSound::ClosedHat | DrumSound::OpenHat);
        self == other || (hat(self) && hat(other))
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DrumKit {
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
        let mut kit = DrumKit { pads: Vec::new() };
        assert!(kit.is_heard(DrumSound::Clap));

        kit.pad_mut(DrumSound::Kick).soloed = true;
        assert!(kit.is_heard(DrumSound::Kick));
        assert!(!kit.is_heard(DrumSound::Clap));
    }
}
