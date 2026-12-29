//! Small synthesizers, only for the demos. They are not instruments of the
//! application: the result reaches the project as recorded audio.

use std::f32::consts::TAU;

/// `time` and `length` in seconds. Returns left and right.
pub type Voice = fn(time: f32, length: f32, frequency: f32) -> (f32, f32);

/// Silence that is left after the last note for it to fade out.
pub const TAIL_SECONDS: f32 = 1.2;

/// Round and short, like a bass played with the fingers.
pub fn bass(time: f32, length: f32, frequency: f32) -> (f32, f32) {
    let body = wave(time, frequency, 1.0)
        + 0.45 * wave(time, frequency, 2.0) * (-time * 5.0).exp()
        + 0.25 * wave(time, frequency, 3.0) * (-time * 9.0).exp();
    let level = envelope(time, length, 0.006, 0.07) * (-time * 0.9).exp();
    (body * level, body * level)
}

/// Electric piano: a bell at the start that becomes a soft tone, moving slowly
/// from side to side.
pub fn keys(time: f32, length: f32, frequency: f32) -> (f32, f32) {
    let bell = 1.1 * (-time * 5.0).exp() * wave(time, frequency, 1.0)
        + 0.25 * (-time * 12.0).exp() * wave(time, frequency, 7.0);
    let tone = (TAU * frequency * time + bell).sin();
    let level = envelope(time, length, 0.004, 0.25) * (-time * 1.1).exp();
    let sway = 0.22 * (TAU * 1.3 * time).sin();
    (tone * level * (1.0 - sway), tone * level * (1.0 + sway))
}

/// Slow and wide, to fill the background.
pub fn pad(time: f32, length: f32, frequency: f32) -> (f32, f32) {
    let side = |detune: f32| {
        (1..=6)
            .map(|harmonic| {
                let harmonic = harmonic as f32;
                let pair = wave(time, frequency * detune, harmonic)
                    + wave(time, frequency / detune, harmonic + 0.0015);
                pair / harmonic.powf(1.7)
            })
            .sum::<f32>()
    };
    let level = envelope(time, length, 0.35, 0.9);
    (side(1.0025) * level, side(1.004) * level)
}

/// Plucked string: the high harmonics fade first.
pub fn pluck(time: f32, length: f32, frequency: f32) -> (f32, f32) {
    let string: f32 = (1..=9)
        .map(|harmonic| {
            let harmonic = harmonic as f32;
            wave(time, frequency, harmonic) / harmonic * (-time * (1.6 + 1.5 * harmonic)).exp()
        })
        .sum();
    let level = envelope(time, length, 0.002, 0.6);
    (string * level, string * level)
}

/// A whistle with vibrato, to sing the melody.
pub fn whistle(time: f32, length: f32, frequency: f32) -> (f32, f32) {
    // The vibrato arrives when the note is already settled.
    let depth = 0.12 * (time * 3.0 - 0.6).clamp(0.0, 1.0);
    let phase = TAU * frequency * time + depth * frequency / 100.0 * (TAU * 5.2 * time).sin();
    let tone = phase.sin() + 0.28 * (2.0 * phase).sin() + 0.12 * (3.0 * phase).sin();
    let level = envelope(time, length, 0.03, 0.16);
    (tone * level, tone * level)
}

fn wave(time: f32, frequency: f32, harmonic: f32) -> f32 {
    (TAU * frequency * harmonic * time).sin()
}

/// Rises in `attack` seconds and, after `length`, fades in `release`.
fn envelope(time: f32, length: f32, attack: f32, release: f32) -> f32 {
    let rise = (time / attack).min(1.0);
    let fall = (1.0 - (time - length) / release).clamp(0.0, 1.0);
    rise * fall * fall
}
