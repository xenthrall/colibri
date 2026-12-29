//! The hits of a drum track, each one on its exact sample.
//!
//! Rendering only depends on the position, never on what was rendered before.
//! That is why the size of the blocks cannot change the result.

use std::ops::Range;
use std::sync::Arc;

use crate::engine::mix::db_to_gain;
use crate::engine::span::Span;
use crate::instruments::drums::DrumSounds;
use crate::model::instrument::{DrumKit, DrumSound};
use crate::model::pattern::{MAX_VELOCITY, Pattern};
use crate::model::project::{PatternClip, Project};
use crate::model::tempo::{Clock, Tempo};

/// How long a sound takes to disappear when another one cuts it.
const CUT_SECONDS: f32 = 0.004;

pub struct DrumPart {
    sounds: Arc<DrumSounds>,
    clock: Clock,
    /// In order.
    hits: Vec<Hit>,
    /// Ticks after which everything repeats, forever.
    cycle: Option<u64>,
    longest: u64,
    cut_frames: f32,
}

struct Hit {
    tick: u64,
    sound: DrumSound,
    gain: f32,
    /// Tick of the hit that silences this one.
    cut: Option<u64>,
}

impl DrumPart {
    /// The clips of a track.
    pub fn from_clips(
        project: &Project,
        clips: &[PatternClip],
        kit: &DrumKit,
        sounds: Arc<DrumSounds>,
    ) -> Self {
        let mut hits = Vec::new();
        for clip in clips {
            if let Ok(pattern) = project.pattern(clip.pattern) {
                add_clip(&mut hits, clip, pattern, project.tempo, kit);
            }
        }
        Self::new(hits, None, project.clock(), sounds)
    }

    /// One pattern that never stops repeating.
    pub fn repeating(
        project: &Project,
        pattern: &Pattern,
        kit: &DrumKit,
        sounds: Arc<DrumSounds>,
    ) -> Self {
        let cycle = pattern.length(project.tempo);
        let clip = PatternClip {
            id: 0,
            pattern: pattern.id,
            start: 0,
            offset: 0,
            length: cycle,
        };
        let mut hits = Vec::new();
        add_clip(&mut hits, &clip, pattern, project.tempo, kit);
        Self::new(hits, Some(cycle), project.clock(), sounds)
    }

    fn new(mut hits: Vec<Hit>, cycle: Option<u64>, clock: Clock, sounds: Arc<DrumSounds>) -> Self {
        hits.sort_by_key(|hit| hit.tick);
        find_cuts(&mut hits, cycle);
        let longest = DrumSound::ALL.map(|sound| sounds.samples(sound).len() as u64);
        Self {
            clock,
            hits,
            cycle,
            longest: longest.into_iter().max().unwrap_or(0),
            cut_frames: clock.sample_rate as f32 * CUT_SECONDS,
            sounds,
        }
    }

    /// First sample where everything is silent again.
    pub fn end(&self) -> u64 {
        let ends = self
            .hits
            .iter()
            .map(|hit| self.clock.samples(hit.tick) + self.sounds.samples(hit.sound).len() as u64);
        ends.max().unwrap_or(0)
    }

    /// Adds the part to interleaved stereo.
    pub fn render(&self, position: u64, span: Span, out: &mut [f32]) {
        let end = position + (out.len() / 2) as u64;
        for repeat in self.repeats(position, end) {
            let shift = repeat * self.cycle.unwrap_or(0);
            // Only what may still be ringing, or begins, inside the block. One
            // extra tick on each side forgives the rounding.
            let from = self.clock.ticks(position.saturating_sub(self.longest));
            let from = from.saturating_sub(shift + 1);
            let to = self.clock.ticks(end) + 1;
            let first = self.hits.partition_point(|hit| hit.tick < from);

            for hit in &self.hits[first..] {
                let tick = hit.tick + shift;
                if tick > to {
                    break;
                }
                let start = self.clock.samples(tick);
                if !span.includes_start(start) {
                    continue;
                }
                let samples = self.sounds.samples(hit.sound);
                let cut = hit
                    .cut
                    .map_or(u64::MAX, |cut| self.clock.samples(cut + shift));
                let last = (start + samples.len() as u64).min(end);
                for at in start.max(position)..last {
                    let fade = 1.0 - at.saturating_sub(cut) as f32 / self.cut_frames;
                    if fade <= 0.0 {
                        break;
                    }
                    let sample = samples[(at - start) as usize] * hit.gain * fade;
                    let index = (at - position) as usize * 2;
                    out[index] += sample;
                    out[index + 1] += sample;
                }
            }
        }
    }

    /// Repetitions that can be heard between two samples.
    fn repeats(&self, position: u64, end: u64) -> Range<u64> {
        match self.cycle {
            None => 0..1,
            Some(cycle) => {
                let first = self.clock.ticks(position.saturating_sub(self.longest));
                (first.saturating_sub(1) / cycle)..(self.clock.ticks(end) + 1) / cycle + 1
            }
        }
    }
}

/// Repeats the pattern until the clip is full.
fn add_clip(
    hits: &mut Vec<Hit>,
    clip: &PatternClip,
    pattern: &Pattern,
    tempo: Tempo,
    kit: &DrumKit,
) {
    let cycle = pattern.length(tempo);
    let window = clip.offset..clip.offset + clip.length;
    for repeat in window.start / cycle..window.end.div_ceil(cycle) {
        for note in &pattern.notes {
            // Notes beyond the end wait there, hidden, in case the pattern or
            // the bar gets longer again.
            let Some(sound) = DrumSound::from_pitch(note.pitch) else {
                continue;
            };
            let tick = repeat * cycle + pattern.swung(note.start);
            if note.start >= cycle || !window.contains(&tick) || !kit.is_heard(sound) {
                continue;
            }
            let velocity = f32::from(note.velocity) / f32::from(MAX_VELOCITY);
            hits.push(Hit {
                tick: clip.start + tick - clip.offset,
                sound,
                gain: db_to_gain(kit.pad(sound).volume_db) * velocity.powf(1.5),
                cut: None,
            });
        }
    }
}

fn find_cuts(hits: &mut [Hit], cycle: Option<u64>) {
    for index in 0..hits.len() {
        let (tick, sound) = (hits[index].tick, hits[index].sound);
        let cuts = |other: &&Hit| other.tick > tick && other.sound.cuts(sound);
        let later = hits[index..].iter().find(cuts).map(|hit| hit.tick);
        // In a loop, the first hits also cut the last ones.
        let next_round = cycle.and_then(|cycle| {
            let first = hits.iter().find(|other| other.sound.cuts(sound));
            first.map(|hit| hit.tick + cycle)
        });
        // Both hats at once: the closed one wins from the very beginning.
        let first = hits.partition_point(|other| other.tick < tick);
        let mut same_time = hits[first..].iter().take_while(|other| other.tick == tick);
        let together = sound == DrumSound::OpenHat
            && same_time.any(|other| other.sound == DrumSound::ClosedHat);
        hits[index].cut = if together {
            Some(tick)
        } else {
            later.or(next_round)
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::mix::{Mix, SoundBank};
    use crate::engine::note_part::Voices;
    use crate::model::edit::Edit;
    use crate::model::instrument::{Instrument, Pad};
    use crate::testing;

    fn render(project: &Project, frames: usize) -> Vec<f32> {
        let mut out = vec![0.0; frames * 2];
        testing::render(
            &Mix::new(project, &testing::bank()),
            0,
            &mut Voices::default(),
            &mut out,
        );
        out
    }

    fn kit(project: &mut Project) -> &mut DrumKit {
        match project.tracks[0].instrument_mut().unwrap() {
            Instrument::Drums(kit) => kit,
            Instrument::Synth(_) => unreachable!(),
        }
    }

    fn hats(steps: &[(DrumSound, u32)]) -> Project {
        let mut project = testing::drum_project();
        project.patterns[0].notes.clear();
        for (sound, step) in steps {
            project.patterns[0].set_step(*sound, *step, 127);
        }
        project
    }

    #[test]
    fn the_closed_hat_cuts_the_open_one() {
        use DrumSound::{ClosedHat, OpenHat};
        // At 90 BPM a step lasts 8000 samples; the open hat rings for 24000.
        let alone = render(&hats(&[(OpenHat, 0)]), 30_000);
        let cut = render(&hats(&[(OpenHat, 0), (ClosedHat, 1)]), 30_000);
        let closed = render(&hats(&[(ClosedHat, 1)]), 30_000);

        assert_eq!(cut[..2 * 8_000], alone[..2 * 8_000]);
        // After the ramp only the closed hat remains.
        let after = 2 * (8_000 + 193);
        assert_eq!(cut[after..], closed[after..]);
        assert!(alone[after..].iter().any(|sample| sample.abs() > 0.02));
    }

    #[test]
    fn a_clip_repeats_its_pattern_and_can_be_split_anywhere() {
        let mut project = testing::drum_project();
        project.patterns[0].swing = 70;
        project.patterns[0].set_step(DrumSound::OpenHat, 15, 90);
        let edit = |project: &mut Project, edit: Edit| {
            edit.apply(project, &testing::sources()).unwrap();
        };
        edit(
            &mut project,
            Edit::TrimPatternEnd {
                clip: 1,
                to: 3 * 3840,
            },
        );
        let frames = 3 * 128_000 + 24_000;
        let whole = render(&project, frames);
        assert_eq!(whole[2 * 128_000 + 2_000], whole[4 * 128_000 + 2_000]);

        for at in [1_000, 128_000, 130_001, 200_000] {
            let mut split = project.clone();
            edit(&mut split, Edit::SplitClip { clip: 1, at });
            assert!(render(&split, frames) == whole, "cut at {at}");
        }
    }

    #[test]
    fn pads_have_their_own_mixer() {
        let mut project = testing::drum_project();
        let loud = render(&project, 5_000);
        let kick = |project: &mut Project| {
            let kit = kit(project);
            *kit.pad_mut(DrumSound::Kick) = Pad {
                sound: DrumSound::Kick,
                volume_db: 20.0 * 0.5_f32.log10(),
                muted: false,
                soloed: false,
            };
        };
        kick(&mut project);
        let quiet = render(&project, 5_000);
        assert!((quiet[2_000] - loud[2_000] * 0.5).abs() < 1e-6);

        let kit = kit(&mut project);
        kit.pad_mut(DrumSound::Clap).soloed = true;
        assert!(render(&project, 5_000).iter().all(|sample| *sample == 0.0));
    }

    #[test]
    fn a_pattern_alone_repeats_like_a_very_long_clip() {
        let mut project = testing::drum_project();
        project.patterns[0].set_step(DrumSound::OpenHat, 15, 110);
        project.patterns[0].set_step(DrumSound::ClosedHat, 0, 110);
        let forever = Mix::of_pattern(&project, 1, 1, &SoundBank::new(testing::RATE)).unwrap();
        let clip = Edit::TrimPatternEnd {
            clip: 1,
            to: 40 * 3840,
        };
        clip.apply(&mut project, &testing::sources()).unwrap();
        let long = Mix::new(&project, &testing::bank());

        for position in [0, 127_900, 30 * 128_000 - 777] {
            let (mut a, mut b) = (vec![0.0; 9_000], vec![0.0; 9_000]);
            testing::render(&forever, position, &mut Voices::default(), &mut a);
            testing::render(&long, position, &mut Voices::default(), &mut b);
            assert!(a == b, "at {position}");
        }
    }
}
