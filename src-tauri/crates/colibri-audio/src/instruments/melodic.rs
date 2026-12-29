//! What the instruments that play notes have in common.

use crate::Result;
use crate::instruments::{guitar, piano, synth};
use crate::model::guitar::Guitar;
use crate::model::instrument::Instrument;
use crate::model::piano::Piano;
use crate::model::synth::Synth;

/// Settings of an instrument that plays melodies.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Melodic {
    Synth(Synth),
    Piano(Piano),
    Guitar(Guitar),
}

/// Everything about a note that does not change while it sounds.
#[derive(Clone, Copy, PartialEq)]
pub enum Tone {
    Synth(synth::Tone),
    Piano(piano::Tone),
    Guitar(guitar::Tone),
}

/// What a note remembers from one sample to the next.
#[derive(Clone)]
pub struct Voice {
    /// Samples since the note began.
    age: u64,
    /// Recordings need nothing else.
    synth: synth::Voice,
}

impl Melodic {
    /// `None` if it plays drums.
    pub fn of(instrument: &Instrument) -> Option<Self> {
        match instrument {
            Instrument::Drums(_) => None,
            Instrument::Synth(synth) => Some(Self::Synth(*synth)),
            Instrument::Piano(piano) => Some(Self::Piano(*piano)),
            Instrument::Guitar(guitar) => Some(Self::Guitar(*guitar)),
        }
    }

    /// Reads its recordings, if it has them and it is the first time. It takes
    /// a moment.
    pub fn prepare(self) -> Result<()> {
        match self {
            Self::Synth(_) => {}
            Self::Piano(_) => piano::prepare(),
            Self::Guitar(guitar) => guitar::prepare(guitar.preset)?,
        }
        Ok(())
    }

    /// The same with the hand resting on it: dull, and it stops at once.
    pub fn muted(self) -> Self {
        const RELEASE: f32 = 0.05;
        match self {
            Self::Synth(mut synth) => {
                synth.volume.release = RELEASE;
                Self::Synth(synth)
            }
            Self::Piano(piano) => Self::Piano(Piano {
                brightness: 0.0,
                release: RELEASE,
                ..piano
            }),
            Self::Guitar(guitar) => Self::Guitar(Guitar {
                brightness: 0.0,
                release: RELEASE,
                ..guitar
            }),
        }
    }

    /// `velocity` goes from 0 to 1.
    pub fn tone(self, pitch: u8, velocity: f32, sample_rate: u32) -> Tone {
        match self {
            Self::Synth(synth) => {
                Tone::Synth(synth::Tone::new(synth, pitch, velocity, sample_rate))
            }
            Self::Piano(piano) => {
                Tone::Piano(piano::Tone::new(piano, pitch, velocity, sample_rate))
            }
            Self::Guitar(guitar) => {
                Tone::Guitar(guitar::Tone::new(guitar, pitch, velocity, sample_rate))
            }
        }
    }
}

impl Tone {
    pub fn glides(&self) -> bool {
        match self {
            Self::Synth(tone) => tone.glides(),
            Self::Piano(_) | Self::Guitar(_) => false,
        }
    }

    /// The same note, arriving from another one some semitones away.
    pub fn coming_from(self, semitones: f32) -> Self {
        match self {
            Self::Synth(tone) => Self::Synth(tone.coming_from(semitones)),
            Self::Piano(_) | Self::Guitar(_) => self,
        }
    }

    /// The same note after playing it `take` times.
    pub fn taken(self, take: usize) -> Self {
        match self {
            Self::Guitar(tone) => Self::Guitar(tone.taken(take)),
            Self::Synth(_) | Self::Piano(_) => self,
        }
    }

    /// Until it is silent, for a note held during `held` samples.
    pub fn length(&self, held: u64) -> u64 {
        match self {
            Self::Synth(tone) => tone.length(held),
            Self::Piano(tone) => tone.length(held),
            Self::Guitar(tone) => tone.length(held),
        }
    }
}

impl Voice {
    /// The voice of a note after `age` samples. Nobody hears it catching up.
    pub fn at(tone: &Tone, held: u64, age: u64) -> Self {
        let mut synth = synth::Voice::default();
        if let Tone::Synth(tone) = tone {
            synth.skip(tone, held, age);
        }
        Self { age, synth }
    }

    pub fn age(&self) -> u64 {
        self.age
    }

    /// Fills `out` with the samples that follow.
    pub fn render(&mut self, tone: &Tone, held: u64, out: &mut [[f32; 2]]) {
        match tone {
            Tone::Synth(tone) => {
                for frame in out.iter_mut() {
                    *frame = [self.synth.next(tone, held); 2];
                }
            }
            Tone::Piano(tone) => {
                for (frame, age) in out.iter_mut().zip(self.age..) {
                    *frame = tone.at(age, held);
                }
            }
            Tone::Guitar(tone) => {
                for (frame, age) in out.iter_mut().zip(self.age..) {
                    *frame = tone.at(age, held);
                }
            }
        }
        self.age += out.len() as u64;
    }
}
