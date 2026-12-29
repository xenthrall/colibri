//! The sound of one note of the synthesizer:
//!
//! ```text
//! two oscillators -> filter -> volume
//! ```
//!
//! A [`Tone`] is everything that does not change during the note, and a
//! [`Voice`] is what it has to remember from one sample to the next. The result
//! only depends on how many samples have passed since the note began, so a
//! voice that starts over and catches up sounds identical.

use std::f32::consts::{PI, TAU};

use crate::model::synth::{Envelope, Synth, Wave};

/// Envelopes and filter are calculated once every this many samples and move
/// in straight lines in between.
const CONTROL_FRAMES: u64 = 8;
/// Leaves room for several notes at once.
const VOICE_GAIN: f32 = 0.2;
/// Turns of the first oscillator, at most, that the second one shakes it.
const MAX_MODULATION: f32 = 1.3;
const MIDDLE_C: f32 = 60.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tone {
    synth: Synth,
    rate: f32,
    /// Fraction of a turn that each oscillator advances per sample.
    steps: [f64; 2],
    /// Filter frequency before the envelope.
    cutoff: f32,
    sweep: f32,
    modulation: f32,
    gain: f32,
}

#[derive(Debug, Clone, Default)]
pub struct Voice {
    /// Samples since the note began.
    age: u64,
    phases: [f64; 2],
    filter: Filter,
    volume: Line,
    modulation: Line,
}

/// A value that goes straight to its next point.
#[derive(Debug, Clone, Copy, Default)]
struct Line {
    now: f32,
    step: f32,
}

/// Two-pole low-pass that stays stable while its frequency moves.
#[derive(Debug, Clone, Copy, Default)]
struct Filter {
    memory: [f32; 2],
    a: [f32; 3],
}

impl Tone {
    /// `velocity` goes from 0 to 1. Playing softly is also darker.
    pub fn new(synth: Synth, pitch: u8, velocity: f32, sample_rate: u32) -> Self {
        let synth = synth.limited();
        let rate = sample_rate as f32;
        let pitch = f32::from(pitch);
        let step = |semitones: f32| f64::from(frequency(pitch + semitones)) / f64::from(rate);
        let steps = [
            step(0.0),
            step(synth.interval as f32 + synth.detune / 100.0),
        ];

        // Each turn of modulation adds harmonics above the note. Those that do
        // not fit in the sample rate would come back as wrong notes.
        let room = (0.5 - steps[0]) / steps[1] - 1.0;
        let touch = 0.4 + 0.6 * velocity;
        let modulation = synth.modulation * MAX_MODULATION * touch;
        Self {
            rate,
            steps,
            cutoff: synth.cutoff * 2.0_f32.powf((pitch - MIDDLE_C) / 24.0),
            sweep: synth.sweep * touch,
            modulation: modulation.min((room as f32 / TAU).max(0.0)),
            gain: VOICE_GAIN * velocity.powf(1.5),
            synth,
        }
    }

    /// Until it is silent, for a note held during `held` samples.
    pub fn length(&self, held: u64) -> u64 {
        let release = (self.synth.volume.release * self.rate) as u64;
        (held + release).next_multiple_of(CONTROL_FRAMES)
    }
}

impl Voice {
    pub fn age(&self) -> u64 {
        self.age
    }

    /// Fills `out` with the samples that follow.
    pub fn render(&mut self, tone: &Tone, held: u64, out: &mut [f32]) {
        let synth = &tone.synth;
        for sample in out {
            if self.age.is_multiple_of(CONTROL_FRAMES) {
                self.control(tone, held);
            }
            self.age += 1;

            let [first, second] = self.phases;
            let second = wave(synth.second, second as f32, tone.steps[1] as f32);
            let shaken = first as f32 + self.modulation.next() * second;
            let first = wave(synth.first, shaken - shaken.floor(), tone.steps[0] as f32);
            let mixed = first + (second - first) * synth.blend;
            *sample = self.filter.process(mixed) * self.volume.next() * tone.gain;

            for (phase, step) in self.phases.iter_mut().zip(tone.steps) {
                *phase += step;
                *phase -= phase.floor();
            }
        }
    }

    /// Advances without anybody listening.
    pub fn skip(&mut self, tone: &Tone, held: u64, mut frames: u64) {
        let mut unheard = [0.0; 256];
        while frames > 0 {
            let count = frames.min(unheard.len() as u64);
            self.render(tone, held, &mut unheard[..count as usize]);
            frames -= count;
        }
    }

    fn control(&mut self, tone: &Tone, held: u64) {
        let synth = &tone.synth;
        let held = held as f32 / tone.rate;
        let now = self.age as f32 / tone.rate;
        let next = (self.age + CONTROL_FRAMES) as f32 / tone.rate;

        let bright = level(synth.tone, now, held);
        self.volume = Line::between(
            level(synth.volume, now, held),
            level(synth.volume, next, held),
        );
        self.modulation = Line::between(
            bright * tone.modulation,
            level(synth.tone, next, held) * tone.modulation,
        );
        let cutoff = tone.cutoff * 2.0_f32.powf(tone.sweep * bright);
        self.filter.tune(cutoff / tone.rate, synth.resonance);
    }
}

impl Line {
    fn between(now: f32, next: f32) -> Self {
        Self {
            now,
            step: (next - now) / CONTROL_FRAMES as f32,
        }
    }

    fn next(&mut self) -> f32 {
        let value = self.now;
        self.now += self.step;
        value
    }
}

impl Filter {
    /// `frequency` is a fraction of the sample rate.
    fn tune(&mut self, frequency: f32, resonance: f32) {
        let g = (PI * frequency.clamp(0.0004, 0.45)).tan();
        let damping = 1.41 - 1.25 * resonance;
        let a = 1.0 / (1.0 + g * (g + damping));
        self.a = [a, g * a, g * g * a];
    }

    fn process(&mut self, input: f32) -> f32 {
        let [band, low] = self.memory;
        let [a, b, c] = self.a;
        let rest = input - low;
        let new_band = a * band + b * rest;
        let new_low = low + b * band + c * rest;
        self.memory = [2.0 * new_band - band, 2.0 * new_low - low];
        new_low
    }
}

/// In Hz. Note 69 is the A of 440.
fn frequency(pitch: f32) -> f32 {
    440.0 * 2.0_f32.powf((pitch - 69.0) / 12.0)
}

/// Level of an envelope at an instant, in seconds. It always reaches zero at
/// the end of the release.
fn level(envelope: Envelope, now: f32, held: f32) -> f32 {
    let while_held = |at: f32| {
        if at < envelope.attack {
            at / envelope.attack
        } else {
            let fall = (-5.0 * (at - envelope.attack) / envelope.decay).exp();
            envelope.sustain + (1.0 - envelope.sustain) * fall
        }
    };
    if now <= held {
        return while_held(now);
    }
    let progress = ((now - held) / envelope.release).min(1.0);
    while_held(held) * (-5.0 * progress).exp() * (1.0 - progress)
}

/// One sample of a wave. `phase` goes from 0 to 1 and `step` is how much it
/// advances: the corners are rounded by that much, because sharp ones contain
/// frequencies that do not fit in the sample rate.
fn wave(wave: Wave, phase: f32, step: f32) -> f32 {
    let half = |phase: f32| {
        if phase < 0.5 {
            phase + 0.5
        } else {
            phase - 0.5
        }
    };
    match wave {
        Wave::Sine => (TAU * phase).sin(),
        Wave::Triangle => {
            let phase = if phase < 0.75 {
                phase + 0.25
            } else {
                phase - 0.75
            };
            let corners = corner(phase, step) - corner(half(phase), step);
            1.0 - 4.0 * (phase - 0.5).abs() + 8.0 * step * corners
        }
        Wave::Saw => {
            let phase = half(phase);
            2.0 * phase - 1.0 - jump(phase, step)
        }
        Wave::Square => {
            let side = if phase < 0.5 { 1.0 } else { -1.0 };
            side + jump(phase, step) - jump(half(phase), step)
        }
    }
}

/// Rounds a jump upwards of 2 at phase 0 (polyBLEP).
fn jump(phase: f32, step: f32) -> f32 {
    if phase < step {
        let x = phase / step;
        2.0 * x - x * x - 1.0
    } else if phase > 1.0 - step {
        let x = (phase - 1.0) / step;
        x * x + 2.0 * x + 1.0
    } else {
        0.0
    }
}

/// Rounds a change of slope at phase 0 (polyBLAMP).
fn corner(phase: f32, step: f32) -> f32 {
    let distance = phase.min(1.0 - phase) / step;
    (1.0 - distance).max(0.0).powi(3) / 6.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::synth::SynthPreset;

    const RATE: u32 = 48_000;

    fn play(synth: Synth, pitch: u8, held: u64) -> Vec<f32> {
        let tone = Tone::new(synth, pitch, 0.8, RATE);
        let mut out = vec![0.0; tone.length(held) as usize];
        Voice::default().render(&tone, held, &mut out);
        out
    }

    fn only(wave: Wave) -> Synth {
        Synth {
            first: wave,
            blend: 0.0,
            modulation: 0.0,
            cutoff: 16_000.0,
            resonance: 0.0,
            ..SynthPreset::Organ.synth()
        }
    }

    /// Strength of one frequency, comparable between calls.
    fn strength(sound: &[f32], frequency: f64) -> f64 {
        let count = sound.len() as f64;
        let (mut real, mut imaginary) = (0.0, 0.0);
        for (index, sample) in sound.iter().enumerate() {
            let at = index as f64;
            let window = 0.5 - 0.5 * (std::f64::consts::TAU * at / count).cos();
            let angle = std::f64::consts::TAU * frequency * at / f64::from(RATE);
            real += f64::from(*sample) * window * angle.cos();
            imaginary += f64::from(*sample) * window * angle.sin();
        }
        real.hypot(imaginary) / count
    }

    #[test]
    fn every_note_is_in_tune() {
        for pitch in (24..=108).step_by(7) {
            for wave in [Wave::Sine, Wave::Triangle, Wave::Saw, Wave::Square] {
                let sound = play(only(wave), pitch, 48_000);
                let sound = &sound[4_800..48_000];
                let expected = 440.0 * 2.0_f64.powf((f64::from(pitch) - 69.0) / 12.0);
                // As strong 1 Hz below as above: the center is the right note.
                let low = strength(sound, expected - 1.0);
                let high = strength(sound, expected + 1.0);
                assert!((low / high - 1.0).abs() < 0.02, "{pitch} {wave:?}");
            }
        }
    }

    #[test]
    fn high_notes_do_not_bring_false_ones() {
        // Harmonics of 3520 Hz above 24 kHz would come back at these places.
        for wave in [Wave::Triangle, Wave::Saw, Wave::Square] {
            let sound = play(only(wave), 105, 48_000);
            let sound = &sound[4_800..48_000];
            let note = strength(sound, 3_520.0);
            for harmonic in 7..=13 {
                let folded = (48_000.0 - 3_520.0 * f64::from(harmonic)).abs();
                let ratio = 20.0 * (strength(sound, folded) / note).log10();
                assert!(ratio < -24.0, "{wave:?} {harmonic}: {ratio:.1} dB");
            }
        }
    }

    #[test]
    fn catching_up_is_identical_to_listening() {
        for preset in SynthPreset::ALL {
            let tone = Tone::new(preset.synth(), 57, 0.7, RATE);
            let held = 30_001;
            let mut whole = vec![0.0; tone.length(held) as usize];
            Voice::default().render(&tone, held, &mut whole);

            let mut late = Voice::default();
            late.skip(&tone, held, 12_345);
            let mut rest = vec![0.0; whole.len() - 12_345];
            for block in rest.chunks_mut(77) {
                late.render(&tone, held, block);
            }
            assert!(rest == whole[12_345..], "{preset:?}");
        }
    }

    #[test]
    fn notes_begin_and_end_in_silence_without_jumps() {
        for preset in SynthPreset::ALL {
            // Also when released in the middle of the attack.
            for held in [100, 30_000] {
                let sound = play(preset.synth(), 45, held);
                let peak = sound.iter().fold(0.0_f32, |max, s| max.max(s.abs()));
                assert!(sound.iter().all(|sample| sample.is_finite()));
                assert!(sound[0].abs() < 1e-4 && sound[sound.len() - 1].abs() < peak * 0.001);
            }
        }
    }
}
