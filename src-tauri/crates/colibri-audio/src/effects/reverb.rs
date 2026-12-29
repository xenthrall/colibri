//! The sound of a place. Eight delays of different length feed each other, so
//! every sound becomes thousands of reflections that lose strength and
//! brightness, as between the walls of a room.

use std::f32::consts::TAU;

use crate::effects::delay::Delay;
use crate::effects::{one_pole, settle};
use crate::model::effects::{Reverb as Settings, Space};

const LINES: usize = 8;
/// Milliseconds of each delay in a hall. They have nothing in common, so the
/// reflections never fall together, which would sound like metal.
const LENGTHS: [f32; LINES] = [31.71, 37.11, 40.23, 44.14, 52.67, 59.93, 66.37, 73.81];
/// Before that, these ones turn every sound into a dense cloud.
const CLOUD: [f32; 4] = [4.77, 3.59, 12.73, 9.31];
const CLOUD_GAIN: f32 = 0.62;
/// The delays move a little, slowly, for the same reason.
const DRIFT_MS: f32 = 0.16;
const DRIFT_HZ: f32 = 0.55;
/// A place with too much low end is mud.
const LOW_CUT: f32 = 150.0;

pub struct Reverb {
    before: usize,
    cloud: [usize; 4],
    lengths: [f32; LINES],
    gains: [f32; LINES],
    /// Keeps the volume whatever the duration.
    level: f32,
    dark: f32,
    low: f32,
    drift: f32,
    /// One step of the slow wave: cosine and sine of its angle.
    turn: [f32; 2],
    decay: u64,
}

#[derive(Clone)]
pub struct Memory {
    before: Delay<[f32; 2]>,
    cloud: [Delay<[f32; 2]>; 4],
    low: [f32; 2],
    lines: [Delay<f32>; LINES],
    dark: [f32; LINES],
    wave: [f32; 2],
}

impl Default for Memory {
    fn default() -> Self {
        Self {
            before: Delay::default(),
            cloud: Default::default(),
            low: [0.0; 2],
            lines: Default::default(),
            dark: [0.0; LINES],
            wave: [1.0, 0.0],
        }
    }
}

impl Reverb {
    pub fn new(settings: Settings, sample_rate: u32) -> Self {
        let settings = settings.limited();
        let rate = sample_rate as f32;
        // How big it is, and how long the first reflection takes to arrive.
        let (size, before) = match settings.space {
            Space::Room => (0.42, 3.0),
            Space::Hall => (1.0, 18.0),
            Space::Cathedral => (1.65, 34.0),
        };
        let frames = |milliseconds: f32| milliseconds * rate / 1_000.0;
        let lengths = LENGTHS.map(|length| frames(length * size));
        // In `seconds`, whatever goes around falls 60 decibels.
        let gains = lengths.map(|length| 0.001_f32.powf(length / (settings.seconds * rate)));
        let lost = gains.iter().map(|gain| 1.0 - gain * gain).sum::<f32>() / LINES as f32;
        let angle = TAU * DRIFT_HZ / rate;
        Self {
            before: frames(before) as usize,
            cloud: CLOUD.map(|length| frames(length * size.sqrt()) as usize),
            lengths,
            gains,
            level: lost.sqrt(),
            dark: one_pole(settings.tone, sample_rate),
            low: one_pole(LOW_CUT, sample_rate),
            drift: frames(DRIFT_MS),
            turn: [angle.cos(), angle.sin()],
            decay: (settings.seconds * rate) as u64,
        }
    }

    /// Replaces the sound with its reflections.
    pub fn process(&self, memory: &mut Memory, block: &mut [f32]) {
        memory.reserve(self);
        for frame in block.as_chunks_mut::<2>().0 {
            let mut input = memory.before.read(self.before);
            memory.before.push(*frame);
            for (sample, low) in input.iter_mut().zip(&mut memory.low) {
                *low = settle(*low + (*sample - *low) * self.low);
                *sample -= *low;
            }
            for (cloud, length) in memory.cloud.iter_mut().zip(self.cloud) {
                let old = cloud.read(length);
                let new = [0, 1].map(|side| settle(input[side] - old[side] * CLOUD_GAIN));
                input = [0, 1].map(|side| old[side] + new[side] * CLOUD_GAIN);
                cloud.push(new);
            }

            let mut lines = [0.0; LINES];
            for (index, line) in lines.iter_mut().enumerate() {
                // Neighbors move in opposite directions.
                let wave = memory.wave[index / 2 % 2];
                let wave = if index % 2 == 0 { wave } else { -wave };
                let ago = self.lengths[index] + wave * self.drift;
                let (whole, part) = (ago as usize, ago.fract());
                let delay = &memory.lines[index];
                let (near, far) = (delay.read(whole), delay.read(whole + 1));
                let heard = (near + (far - near) * part) * self.gains[index];
                let dark = &mut memory.dark[index];
                *dark = settle(*dark + (heard - *dark) * self.dark);
                *line = *dark;
            }
            memory.advance_wave(self.turn);

            // Half of the lines for each side, with changing signs.
            let side = |first: usize| {
                lines[first] - lines[first + 2] + lines[first + 4] - lines[first + 6]
            };
            *frame = [side(0), side(1)];

            mix(&mut lines);
            for (index, line) in lines.iter().enumerate() {
                let entering = input[index % 2] * self.level;
                memory.lines[index].push(line + entering);
            }
        }
    }

    /// Frames until a sound of level 1 falls to `silence`.
    pub fn tail(&self, silence: f32) -> u64 {
        let times = (silence.ln() / 0.001_f32.ln()).max(0.0);
        self.before as u64 + (self.decay as f32 * times) as u64
    }
}

impl Memory {
    fn reserve(&mut self, reverb: &Reverb) {
        self.before.reserve(reverb.before);
        for (cloud, length) in self.cloud.iter_mut().zip(reverb.cloud) {
            cloud.reserve(length);
        }
        for (line, length) in self.lines.iter_mut().zip(reverb.lengths) {
            line.reserve((length + reverb.drift) as usize + 2);
        }
    }

    /// The wave is a point that goes around a circle. The rounding of each
    /// step is corrected, or it would slowly leave it.
    fn advance_wave(&mut self, [cos, sin]: [f32; 2]) {
        let [x, y] = self.wave;
        let next = [x * cos - y * sin, x * sin + y * cos];
        let fix = 1.5 - 0.5 * (next[0] * next[0] + next[1] * next[1]);
        self.wave = next.map(|value| value * fix);
    }
}

/// Every line receives something of all the others, without gaining or losing
/// energy (a Hadamard matrix).
fn mix(lines: &mut [f32; LINES]) {
    for distance in [1, 2, 4] {
        for index in (0..LINES).filter(|index| index & distance == 0) {
            let (a, b) = (lines[index], lines[index + distance]);
            (lines[index], lines[index + distance]) = (a + b, a - b);
        }
    }
    let scale = 1.0 / (LINES as f32).sqrt();
    lines.iter_mut().for_each(|line| *line *= scale);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::effects::testing::*;

    const SPACES: [Space; 3] = [Space::Room, Space::Hall, Space::Cathedral];

    /// What is left after a second of noise.
    fn after_noise(settings: Settings, seconds: usize) -> Vec<f32> {
        let mut sound = noise(48_000);
        sound.resize((1 + seconds) * 96_000, 0.0);
        Reverb::new(settings, RATE).process(&mut Memory::default(), &mut sound);
        sound
    }

    #[test]
    fn it_fades_in_the_time_it_says() {
        for space in SPACES {
            let settings = Settings {
                seconds: 2.0,
                tone: 16_000.0,
                ..space.reverb(0.0)
            };
            let sound = after_noise(settings, 3);
            let level = |at: f32| {
                let from = (at * 48_000.0) as usize * 2;
                db(rms(&sound[from..from + 9_600]))
            };
            // A second should lose 30 dB; the brightest part goes a bit sooner.
            let lost = level(1.2) - level(2.2);
            assert!((27.0..42.0).contains(&lost), "{space:?}: {lost}");
        }
    }

    #[test]
    fn every_place_has_a_similar_volume() {
        for space in SPACES {
            let sound = after_noise(space.reverb(0.0), 0);
            let level = db(rms(&sound[48_000..]) / rms(&noise(48_000)));
            assert!((-9.0..0.0).contains(&level), "{space:?}: {level}");
        }
    }

    #[test]
    fn both_sides_are_different() {
        let mut sound = vec![0.0; 2 * 48_000];
        sound[..2].fill(1.0);
        Reverb::new(Space::Hall.reverb(0.0), RATE).process(&mut Memory::default(), &mut sound);
        let (mut same, mut left, mut right) = (0.0, 0.0, 0.0);
        for frame in sound.as_chunks::<2>().0 {
            same += frame[0] * frame[1];
            left += frame[0] * frame[0];
            right += frame[1] * frame[1];
        }
        let likeness = same / (left * right).sqrt();
        assert!(likeness.abs() < 0.3, "{likeness}");
    }

    #[test]
    fn it_never_grows_and_ends_in_silence() {
        for space in SPACES {
            let settings = Settings {
                seconds: 12.0,
                ..space.reverb(0.0)
            };
            let sound = after_noise(settings, 20);
            assert!(sound.iter().all(|sample| sample.abs() < 2.0));
            assert!(rms(&sound[sound.len() - 9_600..]) < 1e-4);
        }
    }

    #[test]
    fn the_size_of_the_blocks_changes_nothing() {
        assert_any_block(&noise(20_000), |blocks| {
            let reverb = Reverb::new(Space::Hall.reverb(0.0), RATE);
            let mut memory = Memory::default();
            blocks.for_each(|block| reverb.process(&mut memory, block));
        });
    }
}
