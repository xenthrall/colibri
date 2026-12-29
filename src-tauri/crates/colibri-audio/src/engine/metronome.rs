//! Clicks on each beat, higher on the first one of the bar. It is part of
//! playback, not of the mix, so it can never be exported.

use std::f32::consts::TAU;

use crate::engine::span::Span;
use crate::model::tempo::Clock;

const CLICK_SECONDS: f32 = 0.045;

#[derive(Debug, Clone, Copy)]
pub struct Metronome {
    pub clock: Clock,
    pub gain: f32,
}

impl Metronome {
    /// Adds the clicks to interleaved stereo.
    pub fn render(&self, position: u64, span: Span, out: &mut [f32]) {
        let end = position + (out.len() / 2) as u64;
        let ticks_per_beat = self.clock.tempo.ticks_per_beat();
        let first = (self.clock.ticks(position) / ticks_per_beat).saturating_sub(1);

        for beat in first.. {
            let start = self.clock.samples(beat * ticks_per_beat);
            if start >= end {
                break;
            }
            if !span.includes_start(start) {
                continue;
            }
            let accent = beat.is_multiple_of(u64::from(self.clock.tempo.beats));
            for at in start.max(position)..end {
                let seconds = (at - start) as f32 / self.clock.sample_rate as f32;
                if seconds >= CLICK_SECONDS {
                    break;
                }
                let sample = self.gain * click(seconds, accent);
                let index = (at - position) as usize * 2;
                out[index] += sample;
                out[index + 1] += sample;
            }
        }
    }
}

fn click(seconds: f32, accent: bool) -> f32 {
    let (frequency, volume) = if accent {
        (1760.0, 0.5)
    } else {
        (1175.0, 0.32)
    };
    let envelope = (-70.0 * seconds).exp() * (1.0 - seconds / CLICK_SECONDS);
    volume * envelope * (TAU * frequency * seconds).sin()
}
