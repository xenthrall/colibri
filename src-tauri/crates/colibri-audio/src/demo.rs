//! SAMPLE DATA. An invented project with synthetic sound, only used to show
//! the interface before recording exists. Nothing here is a real recording.

use std::f32::consts::TAU;

use crate::project::{Clip, Project, Track, TrackColor};
use crate::{Error, Result};

const SAMPLE_RATE: u32 = 48_000;
const SOURCE_SECONDS: u32 = 40;

const GUITAR: &str = "ejemplo-guitarra.wav";
const VOICE: &str = "ejemplo-voz.wav";
const HARMONY: &str = "ejemplo-segunda-voz.wav";
const CLAPS: &str = "ejemplo-palmas.wav";

pub const SOURCES: [&str; 4] = [GUITAR, VOICE, HARMONY, CLAPS];

pub fn project() -> Project {
    Project {
        name: "Canción de ejemplo".into(),
        sample_rate: SAMPLE_RATE,
        tracks: vec![
            Track {
                volume_db: -3.5,
                pan: -0.2,
                clips: vec![clip(1, GUITAR, 0.0, 0.0, 38.0, 0.4, 3.0)],
                ..track(1, "Guitarra", TrackColor::Gold)
            },
            Track {
                armed: true,
                clips: vec![
                    clip(2, VOICE, 4.2, 0.5, 13.6, 0.1, 0.4),
                    clip(3, VOICE, 19.5, 16.0, 15.5, 0.1, 1.2),
                ],
                ..track(2, "Voz principal", TrackColor::Sky)
            },
            Track {
                volume_db: -8.0,
                pan: 0.35,
                clips: vec![clip(4, HARMONY, 20.0, 2.0, 14.0, 1.5, 2.0)],
                ..track(3, "Segunda voz", TrackColor::Tangerine)
            },
            Track {
                volume_db: -6.0,
                muted: true,
                clips: vec![
                    clip(5, CLAPS, 8.0, 0.0, 8.0, 0.0, 0.0),
                    clip(6, CLAPS, 24.0, 8.0, 12.0, 0.0, 0.5),
                ],
                ..track(4, "Palmas", TrackColor::Leaf)
            },
        ],
    }
}

/// Generates the mono sound that stands in for one of [`SOURCES`].
pub fn samples(source: &str) -> Result<Vec<f32>> {
    let voice: fn(f32, &mut Noise) -> f32 = match source {
        GUITAR => guitar,
        VOICE => |t, noise| sung_phrase(t, 220.0, noise),
        HARMONY => |t, noise| sung_phrase(t + 1.3, 277.0, noise) * 0.7,
        CLAPS => claps,
        _ => return Err(Error::UnknownSource(source.into())),
    };

    let mut noise = Noise(0x2545_F491);
    Ok((0..SAMPLE_RATE * SOURCE_SECONDS)
        .map(|index| voice(index as f32 / SAMPLE_RATE as f32, &mut noise))
        .collect())
}

fn track(id: u64, name: &str, color: TrackColor) -> Track {
    Track {
        id,
        name: name.into(),
        color,
        volume_db: 0.0,
        pan: 0.0,
        muted: false,
        soloed: false,
        armed: false,
        clips: Vec::new(),
    }
}

/// Times are written in seconds for readability and stored in samples.
fn clip(
    id: u64,
    source: &str,
    timeline_start: f64,
    source_start: f64,
    length: f64,
    fade_in: f64,
    fade_out: f64,
) -> Clip {
    let samples = |seconds: f64| (seconds * f64::from(SAMPLE_RATE)).round() as u64;
    Clip {
        id,
        source: source.into(),
        timeline_start: samples(timeline_start),
        source_start: samples(source_start),
        length: samples(length),
        fade_in: samples(fade_in),
        fade_out: samples(fade_out),
    }
}

/// Plucked strings: a sharp attack that fades, stronger on every fourth note.
fn guitar(t: f32, noise: &mut Noise) -> f32 {
    let note = (t / 0.5).floor();
    let since_pluck = t - note * 0.5;
    let accent = if note % 4.0 == 0.0 { 0.85 } else { 0.5 };
    let pitch = [110.0, 164.8, 220.0, 196.0][note as usize % 4];
    let tone = (TAU * pitch * t).sin() + 0.4 * (TAU * pitch * 2.01 * t).sin();
    accent * (-5.0 * since_pluck).exp() * (0.6 * tone + 0.15 * noise.next())
}

/// Syllables grouped in phrases, with a pause to breathe between them.
fn sung_phrase(t: f32, pitch: f32, noise: &mut Noise) -> f32 {
    let in_phrase = t % 5.0;
    if in_phrase > 4.1 {
        return 0.004 * noise.next();
    }
    let phrase = (TAU / 2.0 * in_phrase / 4.1).sin().sqrt();
    let syllable = (TAU * 0.9 * t + (0.7 * t).sin() * 2.0)
        .sin()
        .abs()
        .powf(0.6);
    let vibrato = 3.0 * (TAU * 5.5 * t).sin() / 5.5;
    let tone = (TAU * pitch * t + vibrato).sin() + 0.35 * (TAU * pitch * 3.0 * t).sin();
    phrase * syllable * (0.5 * tone + 0.08 * noise.next())
}

/// Two short bursts of noise per second.
fn claps(t: f32, noise: &mut Noise) -> f32 {
    let since_clap = t % 0.5;
    0.8 * (-38.0 * since_clap).exp() * noise.next()
}

/// Tiny repeatable noise generator (xorshift), enough for sample data.
struct Noise(u32);

impl Noise {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as f32 / u32::MAX as f32 * 2.0 - 1.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_clip_stays_inside_its_source() {
        for clip in project().tracks.iter().flat_map(|track| &track.clips) {
            let available = samples(&clip.source).unwrap().len() as u64;

            assert!(clip.source_end() <= available, "clip {}", clip.id);
            assert!(clip.fade_in + clip.fade_out <= clip.length);
        }
    }

    #[test]
    fn sample_sound_is_audible_and_never_clips() {
        for source in SOURCES {
            let loudest = samples(source)
                .unwrap()
                .iter()
                .fold(0.0_f32, |loudest, sample| loudest.max(sample.abs()));

            assert!(loudest > 0.2 && loudest <= 1.0, "{source}: {loudest}");
        }
    }

    #[test]
    fn unknown_sources_are_an_error() {
        assert!(samples("otro.wav").is_err());
    }
}
