//! Repeats the sound, each time softer and darker.

use crate::effects::delay::Delay;
use crate::effects::{one_pole, settle};
use crate::model::effects::Echo as Settings;
use crate::model::tempo::Clock;

/// The repetitions also lose their lowest part, or they would pile up.
const LOW_CUT: f32 = 90.0;

pub struct Echo {
    /// Frames between repetitions.
    distance: usize,
    feedback: f32,
    dark: f32,
    low: f32,
}

#[derive(Clone, Default)]
pub struct Memory {
    delay: Delay<[f32; 2]>,
    dark: [f32; 2],
    low: [f32; 2],
}

impl Echo {
    pub fn new(settings: Settings, clock: Clock) -> Self {
        let settings = settings.limited();
        Self {
            distance: clock.samples(settings.time.ticks()).max(1) as usize,
            feedback: settings.feedback,
            dark: one_pole(settings.tone, clock.sample_rate),
            low: one_pole(LOW_CUT, clock.sample_rate),
        }
    }

    /// Replaces the sound with its repetitions.
    pub fn process(&self, memory: &mut Memory, block: &mut [f32]) {
        memory.delay.reserve(self.distance);
        for frame in block.as_chunks_mut::<2>().0 {
            let mut heard = memory.delay.read(self.distance);
            for (side, sample) in heard.iter_mut().enumerate() {
                let (dark, low) = (&mut memory.dark[side], &mut memory.low[side]);
                *dark = settle(*dark + (*sample - *dark) * self.dark);
                *low = settle(*low + (*dark - *low) * self.low);
                *sample = *dark - *low;
            }
            memory.delay.push([
                frame[0] + heard[0] * self.feedback,
                frame[1] + heard[1] * self.feedback,
            ]);
            *frame = heard;
        }
    }

    /// Frames until a sound of level 1 falls to `silence`.
    pub fn tail(&self, silence: f32) -> u64 {
        let repeats = if self.feedback > 0.0 {
            (silence.ln() / self.feedback.ln()).max(0.0).ceil() as u64
        } else {
            0
        };
        (repeats + 1) * self.distance as u64
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::effects::testing::*;
    use crate::model::effects::EchoTime;
    use crate::model::tempo::Tempo;

    fn echo(centi_bpm: u32) -> Echo {
        let settings = Settings {
            time: EchoTime::Eighth,
            feedback: 0.5,
            tone: 16_000.0,
            volume_db: 0.0,
        };
        let clock = Clock {
            tempo: Tempo::default().with_bpm(centi_bpm),
            sample_rate: RATE,
        };
        Echo::new(settings, clock)
    }

    /// Loudest frame between two places.
    fn peak(sound: &[f32], frames: std::ops::Range<usize>) -> (usize, f32) {
        let frames = frames.map(|at| (at, sound[at * 2].abs()));
        frames.fold(
            (0, 0.0),
            |best, now| if now.1 > best.1 { now } else { best },
        )
    }

    #[test]
    fn it_repeats_with_the_tempo_and_fades() {
        // At 120 BPM an eighth note lasts a quarter of a second.
        let mut sound = vec![0.0; 2 * 48_000];
        sound[..2].fill(1.0);
        echo(12_000).process(&mut Memory::default(), &mut sound);
        assert_eq!(peak(&sound, 0..11_990).1, 0.0);
        let (first, loud) = peak(&sound, 11_990..20_000);
        let (second, soft) = peak(&sound, 23_990..30_000);
        assert!(first.abs_diff(12_000) <= 1 && second.abs_diff(24_000) <= 2);
        assert!(loud > 0.7 && (0.3..0.5).contains(&(soft / loud)));
    }

    #[test]
    fn it_ends_when_it_says() {
        let echo = echo(12_000);
        let mut sound = vec![0.0; 2 * 300_000];
        sound[..2].fill(1.0);
        echo.process(&mut Memory::default(), &mut sound);
        let tail = echo.tail(0.001) as usize;
        assert!(tail < 200_000);
        assert!(peak(&sound, tail..300_000).1 < 0.001);
    }

    #[test]
    fn the_size_of_the_blocks_and_a_new_time_change_nothing_else() {
        assert_any_block(&noise(60_000), |blocks| {
            let (slow, fast) = (echo(9_000), echo(17_000));
            let mut memory = Memory::default();
            let mut done = 0;
            for block in blocks {
                let split = (60_000_usize.saturating_sub(done)).min(block.len());
                done += block.len();
                let (before, after) = block.split_at_mut(split);
                for (echo, part) in [(&fast, before), (&slow, after)] {
                    if !part.is_empty() {
                        echo.process(&mut memory, part);
                    }
                }
            }
        });
    }
}
