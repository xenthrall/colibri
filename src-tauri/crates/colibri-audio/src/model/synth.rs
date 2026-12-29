//! Settings of the synthesizer. How they become sound is in
//! [`crate::instruments::synth`].

use std::ops::RangeInclusive;

use serde::{Deserialize, Serialize};

/// Two oscillators, a filter that darkens them, and two envelopes: one for the
/// volume and one for the tone.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Synth {
    /// Where the settings started from. Only to show its name.
    pub preset: SynthPreset,
    pub first: Wave,
    pub second: Wave,
    /// 0 is only the first oscillator and 1 only the second.
    pub blend: f32,
    /// Semitones from the first oscillator to the second.
    pub interval: i32,
    /// The same in hundredths of a semitone: it thickens the sound.
    pub detune: f32,
    /// How much the second oscillator shakes the phase of the first, from 0 to
    /// 1. That is where bells and electric pianos come from.
    pub modulation: f32,
    /// In Hz, for the middle C. Higher notes open the filter a little more.
    pub cutoff: f32,
    pub resonance: f32,
    /// Octaves that the tone envelope opens the filter.
    pub sweep: f32,
    /// Semitones above the note where it begins. It falls at once, like the
    /// skin of a drum.
    pub punch: f32,
    /// Seconds to arrive from the previous note when both touch. Above 0 only
    /// one note sounds at a time.
    pub glide: f32,
    /// Semitones that the note trembles once it has been held for a while.
    pub vibrato: f32,
    /// Saturation, from 0 to 1. The louder part of the note is the dirtiest.
    pub drive: f32,
    /// Shapes the sound like a mouth.
    pub vowel: Option<Vowel>,
    pub volume: Envelope,
    pub tone: Envelope,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Wave {
    Sine,
    Triangle,
    Saw,
    Square,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Vowel {
    A,
    E,
    I,
    O,
    U,
}

/// Times in seconds. `sustain` is the level while the note is held.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Envelope {
    pub attack: f32,
    pub decay: f32,
    pub sustain: f32,
    pub release: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SynthPreset {
    Bass,
    SubBass,
    Bass808,
    ElectricPiano,
    Organ,
    Pad,
    Bell,
    Pluck,
    Lead,
    Voice,
}

impl Envelope {
    const fn new(attack: f32, decay: f32, sustain: f32, release: f32) -> Self {
        Self {
            attack,
            decay,
            sustain,
            release,
        }
    }

    /// Never so short that it clicks.
    fn limited(self) -> Self {
        Self {
            attack: limit(self.attack, 0.002..=4.0),
            decay: limit(self.decay, 0.01..=8.0),
            sustain: limit(self.sustain, 0.0..=1.0),
            release: limit(self.release, 0.01..=6.0),
        }
    }
}

impl Synth {
    /// Every value inside what the sound can use.
    pub fn limited(self) -> Self {
        Self {
            blend: limit(self.blend, 0.0..=1.0),
            interval: self.interval.clamp(-24, 36),
            detune: limit(self.detune, 0.0..=50.0),
            modulation: limit(self.modulation, 0.0..=1.0),
            cutoff: limit(self.cutoff, 40.0..=16_000.0),
            resonance: limit(self.resonance, 0.0..=1.0),
            sweep: limit(self.sweep, 0.0..=6.0),
            punch: limit(self.punch, 0.0..=36.0),
            glide: limit(self.glide, 0.0..=1.0),
            vibrato: limit(self.vibrato, 0.0..=1.0),
            drive: limit(self.drive, 0.0..=1.0),
            volume: self.volume.limited(),
            tone: self.tone.limited(),
            ..self
        }
    }
}

fn limit(value: f32, range: RangeInclusive<f32>) -> f32 {
    value.clamp(*range.start(), *range.end())
}

impl SynthPreset {
    pub const ALL: [SynthPreset; 10] = [
        SynthPreset::Bass,
        SynthPreset::SubBass,
        SynthPreset::Bass808,
        SynthPreset::ElectricPiano,
        SynthPreset::Organ,
        SynthPreset::Pad,
        SynthPreset::Bell,
        SynthPreset::Pluck,
        SynthPreset::Lead,
        SynthPreset::Voice,
    ];

    pub fn synth(self) -> Synth {
        use Wave::{Saw, Sine, Square, Triangle};

        // What the sounds have in common; each one says how it is different.
        let plain = Synth {
            preset: self,
            first: Saw,
            second: Saw,
            blend: 0.5,
            interval: 0,
            detune: 0.0,
            modulation: 0.0,
            cutoff: 2_000.0,
            resonance: 0.1,
            sweep: 0.0,
            punch: 0.0,
            glide: 0.0,
            vibrato: 0.0,
            drive: 0.0,
            vowel: None,
            volume: Envelope::new(0.005, 0.5, 0.7, 0.15),
            tone: Envelope::new(0.002, 0.3, 0.0, 0.2),
        };
        match self {
            SynthPreset::Bass => Synth {
                second: Square,
                interval: -12,
                detune: 4.0,
                cutoff: 420.0,
                resonance: 0.25,
                sweep: 2.4,
                volume: Envelope::new(0.003, 0.5, 0.65, 0.08),
                tone: Envelope::new(0.002, 0.22, 0.15, 0.1),
                ..plain
            },
            SynthPreset::SubBass => Synth {
                first: Sine,
                second: Triangle,
                blend: 0.25,
                cutoff: 900.0,
                resonance: 0.0,
                volume: Envelope::new(0.006, 0.8, 0.85, 0.09),
                ..plain
            },
            SynthPreset::Bass808 => Synth {
                first: Sine,
                blend: 0.12,
                cutoff: 700.0,
                resonance: 0.0,
                punch: 24.0,
                drive: 0.45,
                volume: Envelope::new(0.002, 6.0, 0.0, 0.08),
                ..plain
            },
            SynthPreset::ElectricPiano => Synth {
                first: Sine,
                second: Sine,
                blend: 0.0,
                detune: 3.0,
                modulation: 0.24,
                cutoff: 6_000.0,
                resonance: 0.0,
                volume: Envelope::new(0.002, 3.2, 0.0, 0.25),
                tone: Envelope::new(0.002, 1.1, 0.12, 0.25),
                ..plain
            },
            SynthPreset::Organ => Synth {
                first: Triangle,
                second: Sine,
                blend: 0.45,
                interval: 19,
                cutoff: 5_000.0,
                resonance: 0.0,
                volume: Envelope::new(0.008, 0.1, 1.0, 0.06),
                ..plain
            },
            SynthPreset::Pad => Synth {
                detune: 14.0,
                cutoff: 700.0,
                resonance: 0.1,
                sweep: 1.6,
                volume: Envelope::new(0.6, 1.5, 0.8, 1.4),
                tone: Envelope::new(1.4, 3.0, 0.5, 1.4),
                ..plain
            },
            SynthPreset::Bell => Synth {
                first: Sine,
                second: Sine,
                blend: 0.0,
                interval: 22,
                modulation: 0.36,
                cutoff: 12_000.0,
                resonance: 0.0,
                volume: Envelope::new(0.002, 4.5, 0.0, 2.2),
                tone: Envelope::new(0.002, 2.6, 0.0, 2.0),
                ..plain
            },
            SynthPreset::Pluck => Synth {
                second: Square,
                blend: 0.35,
                detune: 6.0,
                cutoff: 500.0,
                resonance: 0.3,
                sweep: 3.6,
                volume: Envelope::new(0.002, 0.9, 0.0, 0.25),
                tone: Envelope::new(0.002, 0.28, 0.0, 0.2),
                ..plain
            },
            SynthPreset::Lead => Synth {
                first: Square,
                blend: 0.55,
                detune: 9.0,
                cutoff: 2_200.0,
                resonance: 0.3,
                sweep: 1.0,
                volume: Envelope::new(0.01, 0.4, 0.8, 0.18),
                tone: Envelope::new(0.01, 0.5, 0.3, 0.2),
                ..plain
            },
            SynthPreset::Voice => Synth {
                detune: 7.0,
                cutoff: 5_000.0,
                resonance: 0.0,
                glide: 0.14,
                vibrato: 0.3,
                vowel: Some(Vowel::A),
                volume: Envelope::new(0.06, 0.6, 0.8, 0.25),
                ..plain
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_are_already_inside_the_limits() {
        for preset in SynthPreset::ALL {
            assert_eq!(preset.synth().limited(), preset.synth());
            assert_eq!(preset.synth().preset, preset);
        }
    }
}
