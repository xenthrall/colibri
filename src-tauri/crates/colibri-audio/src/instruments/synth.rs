//! The sound of one note of the synthesizer:
//!
//! ```text
//! two oscillators -> filter -> vowel -> volume -> saturation
//! ```
//!
//! A [`Tone`] is everything that does not change during the note, and a
//! [`Voice`] is what it has to remember from one sample to the next. The result
//! only depends on how many samples have passed since the note began, so a
//! voice that starts over and catches up sounds identical.

use std::f32::consts::{PI, TAU};

use crate::model::synth::{Envelope, Synth, Vowel, Wave};

/// Envelopes and filter are calculated once every this many samples and move
/// in straight lines in between.
pub const CONTROL_FRAMES: u64 = 8;
/// Leaves room for several notes at once.
const VOICE_GAIN: f32 = 0.2;
/// Turns of the first oscillator, at most, that the second one shakes it.
const MAX_MODULATION: f32 = 1.3;
const MIDDLE_C: f32 = 60.0;
/// Time constant of the fall of `punch`.
const PUNCH_SECONDS: f32 = 0.03;
/// Trembles per second, and when they begin and are complete.
const VIBRATO_RATE: f32 = 5.4;
const VIBRATO_SECONDS: [f32; 2] = [0.2, 0.6];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tone {
    synth: Synth,
    rate: f32,
    /// Fraction of a turn that each oscillator advances per sample.
    steps: [f64; 2],
    /// Semitones from this note to the one it comes from.
    origin: f32,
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
    /// Speed of the oscillators: 1 is the pitch of the note.
    bend: Line,
    filter: Filter,
    mouth: [Filter; 3],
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
    damping: f32,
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
            origin: 0.0,
            cutoff: synth.cutoff * 2.0_f32.powf((pitch - MIDDLE_C) / 24.0),
            sweep: synth.sweep * touch,
            modulation: modulation.min((room as f32 / TAU).max(0.0)),
            gain: VOICE_GAIN * velocity.powf(1.5),
            synth,
        }
    }

    pub fn glides(&self) -> bool {
        self.synth.glide > 0.0
    }

    /// The same note, arriving from another one.
    pub fn coming_from(self, semitones: f32) -> Self {
        Self {
            origin: semitones,
            ..self
        }
    }

    /// Speed of the oscillators at an instant.
    fn bend(&self, now: f32) -> f32 {
        let synth = &self.synth;
        let mut semitones = synth.punch * (-now / PUNCH_SECONDS).exp();
        if now < synth.glide {
            let x = now / synth.glide;
            semitones += self.origin * (1.0 - x * x * (3.0 - 2.0 * x));
        }
        let [begins, complete] = VIBRATO_SECONDS;
        let depth = ((now - begins) / (complete - begins)).clamp(0.0, 1.0);
        semitones += synth.vibrato * depth * (TAU * VIBRATO_RATE * now).sin();
        // No oscillator may go beyond what fits in the sample rate.
        let fastest = self.steps[0].max(self.steps[1]) as f32;
        2.0_f32
            .powf(semitones / 12.0)
            .min((0.45 / fastest).max(1.0))
    }

    /// Until it is silent, for a note held during `held` samples.
    pub fn length(&self, held: u64) -> u64 {
        let release = (self.synth.volume.release * self.rate) as u64;
        let end = held.saturating_add(release);
        end.checked_next_multiple_of(CONTROL_FRAMES)
            .unwrap_or(u64::MAX)
    }
}

impl Voice {
    /// Fills `out` with the samples that follow.
    pub fn render(&mut self, tone: &Tone, held: u64, out: &mut [f32]) {
        for sample in out {
            *sample = self.next(tone, held);
        }
    }

    /// The sample that follows.
    pub fn next(&mut self, tone: &Tone, held: u64) -> f32 {
        let synth = &tone.synth;
        if self.age.is_multiple_of(CONTROL_FRAMES) {
            self.control(tone, held);
        }
        self.age += 1;

        let bend = self.bend.next();
        let steps = tone.steps.map(|step| step * f64::from(bend));
        let [first, second] = self.phases;
        let second = wave(synth.second, second as f32, steps[1] as f32);
        let shaken = first as f32 + self.modulation.next() * second;
        let first = wave(synth.first, shaken - shaken.floor(), steps[0] as f32);
        let mixed = first + (second - first) * synth.blend;
        let mut sound = self.filter.process(mixed);
        if synth.vowel.is_some() {
            sound = self.speak(sound);
        }
        sound *= self.volume.next();
        if synth.drive > 0.0 {
            sound = saturate(sound, synth.drive);
        }

        for (phase, step) in self.phases.iter_mut().zip(steps) {
            *phase += step;
            *phase -= phase.floor();
        }
        sound * tone.gain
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

        self.bend = Line::between(tone.bend(now), tone.bend(next));
        if let (0, Some(vowel)) = (self.age, synth.vowel) {
            for (filter, [frequency, width]) in self.mouth.iter_mut().zip(formants(vowel)) {
                filter.tune_band(frequency / tone.rate, width / frequency);
            }
        }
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

impl Voice {
    fn speak(&mut self, input: f32) -> f32 {
        /// The low resonances of a mouth are the strongest.
        const LEVELS: [f32; 3] = [4.0, 2.8, 2.4];
        let resonances = self.mouth.iter_mut().zip(LEVELS);
        resonances
            .map(|(filter, level)| filter.band(input) * level)
            .sum()
    }
}

/// Resonances of the mouth for each vowel, with their width, in Hz.
fn formants(vowel: Vowel) -> [[f32; 2]; 3] {
    match vowel {
        Vowel::A => [[750.0, 110.0], [1_200.0, 130.0], [2_600.0, 220.0]],
        Vowel::E => [[450.0, 90.0], [1_850.0, 150.0], [2_550.0, 220.0]],
        Vowel::I => [[300.0, 80.0], [2_100.0, 160.0], [2_950.0, 240.0]],
        Vowel::O => [[450.0, 90.0], [850.0, 110.0], [2_600.0, 220.0]],
        Vowel::U => [[330.0, 80.0], [720.0, 100.0], [2_500.0, 220.0]],
    }
}

/// Rounds the peaks. Full scale stays where it was.
fn saturate(input: f32, drive: f32) -> f32 {
    let push = 1.0 + 9.0 * drive;
    (input * push).tanh() / push.tanh()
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
        self.set(frequency, 1.41 - 1.25 * resonance);
    }

    /// To be used with `band`. `width` is a fraction of the frequency.
    fn tune_band(&mut self, frequency: f32, width: f32) {
        self.set(frequency, width);
        self.damping = width;
    }

    fn set(&mut self, frequency: f32, damping: f32) {
        let g = (PI * frequency.clamp(0.0004, 0.45)).tan();
        let a = 1.0 / (1.0 + g * (g + damping));
        self.a = [a, g * a, g * g * a];
    }

    /// Only what is around the frequency, which keeps its level.
    fn band(&mut self, input: f32) -> f32 {
        let before = self.memory[0];
        self.process(input);
        // The memory holds twice the new value minus the old one.
        (self.memory[0] + before) * 0.5 * self.damping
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

    /// Which of the notes around is the strongest, in a part of the sound.
    fn heard(sound: &[f32], pitches: std::ops::RangeInclusive<u8>) -> u8 {
        let strength = |pitch: &u8| strength(sound, f64::from(frequency(f32::from(*pitch))));
        pitches
            .max_by(|a, b| strength(a).total_cmp(&strength(b)))
            .unwrap()
    }

    #[test]
    fn a_punch_falls_to_the_note() {
        let synth = Synth {
            punch: 24.0,
            ..only(Wave::Sine)
        };
        let sound = play(synth, 45, 48_000);
        assert!(heard(&sound[..2_400], 36..=75) > 48);
        assert_eq!(heard(&sound[14_400..38_400], 36..=75), 45);
    }

    #[test]
    fn a_glide_arrives_from_the_other_note() {
        let synth = Synth {
            glide: 0.5,
            ..only(Wave::Sine)
        };
        let tone = Tone::new(synth, 66, 0.8, RATE).coming_from(-7.0);
        let mut sound = vec![0.0; 48_000];
        Voice::default().render(&tone, 48_000, &mut sound);
        assert_eq!(heard(&sound[..3_000], 55..=70), 59);
        assert_eq!(heard(&sound[26_000..], 55..=70), 66);
    }

    #[test]
    fn vowels_are_different_and_the_strongest_part_is_their_resonance() {
        // A low note, so its harmonics draw the shape of the mouth.
        let synth = |vowel| Synth {
            vowel: Some(vowel),
            ..only(Wave::Saw)
        };
        for (vowel, expected) in [(Vowel::A, 750.0), (Vowel::I, 300.0), (Vowel::O, 450.0)] {
            let sound = play(synth(vowel), 33, 48_000);
            let harmonics = (1..40).map(|n| f64::from(n) * 55.0);
            let loudest = harmonics
                .max_by(|a, b| {
                    let level = |hz: &f64| strength(&sound[4_800..48_000], *hz);
                    level(a).total_cmp(&level(b))
                })
                .unwrap();
            assert!((loudest - expected).abs() < 60.0, "{vowel:?}: {loudest}");
        }
    }

    #[test]
    fn saturation_adds_harmonics_and_never_more_than_full_scale() {
        let dirty = |drive| Synth {
            drive,
            ..only(Wave::Sine)
        };
        let third = |synth| {
            let sound = play(synth, 45, 48_000);
            assert!(sound.iter().all(|sample| sample.abs() <= VOICE_GAIN));
            strength(&sound[4_800..48_000], 330.0) / strength(&sound[4_800..48_000], 110.0)
        };
        assert!(third(dirty(0.0)) < 0.001);
        assert!(third(dirty(0.6)) > 0.1);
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
