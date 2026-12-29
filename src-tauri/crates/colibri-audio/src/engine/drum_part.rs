//! The hits of a drum track, each one on its exact sample.
//!
//! Rendering only depends on the position, never on what was rendered before.
//! That is why the size of the blocks cannot change the result.

use std::ops::Range;
use std::sync::Arc;

use crate::engine::mix::db_to_gain;
use crate::engine::span::Span;
use crate::instruments::drum_kit;
use crate::instruments::drums::DrumSounds;
use crate::instruments::recording::{Recording, Set};
use crate::model::instrument::{DrumKit, DrumPreset, DrumSound};
use crate::model::pattern::{MAX_VELOCITY, Pattern};
use crate::model::project::{PatternClip, Project};
use crate::model::tempo::{Clock, Tempo};

/// How long a sound takes to disappear when another one cuts it.
const CUT_SECONDS: f32 = 0.004;
/// The same when real cymbals close.
const CLOSE_SECONDS: f32 = 0.03;
/// What a hand is late, at most. Never early: the first hit of a song or of a
/// loop would begin before there is anything to hear.
const LATE_SECONDS: f32 = 0.012;
/// How much the strength of a hit can go up or down.
const UNEVENNESS: f32 = 0.25;

pub struct DrumPart {
    sounds: Arc<DrumSounds>,
    /// Those of a real kit.
    recordings: Option<&'static Set>,
    clock: Clock,
    /// In order.
    hits: Vec<Hit>,
    /// Ticks after which everything repeats, forever.
    cycle: Option<u64>,
    /// How many hits of each sound there are in a cycle.
    counts: [usize; DrumSound::ALL.len()],
    longest: u64,
    cut_frames: f32,
    humanize: f32,
}

struct Hit {
    tick: u64,
    sound: DrumSound,
    /// From 0 to 1, as it is written.
    velocity: f32,
    /// Volume of its pad.
    volume: f32,
    /// How many of the same sound come before.
    take: usize,
    /// The hit that silences this one, which may be late.
    cut: Option<(u64, DrumSound)>,
}

/// What is heard when a drum is hit.
enum Strike<'a> {
    Made(&'a [f32]),
    /// And the recorded frames that pass in each sample.
    Recorded(&'a Recording, f64),
}

impl Strike<'_> {
    fn length(&self) -> u64 {
        match self {
            Self::Made(samples) => samples.len() as u64,
            Self::Recorded(recording, step) => (recording.frames() as f64 / step) as u64,
        }
    }

    fn at(&self, age: u64) -> [f32; 2] {
        match self {
            Self::Made(samples) => [samples[age as usize]; 2],
            Self::Recorded(recording, step) => {
                let sides = recording.at(age as f64 * step);
                sides.map(|side| side / f32::from(i16::MAX))
            }
        }
    }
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
        Self::new(hits, None, project.clock(), kit, sounds)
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
        Self::new(hits, Some(cycle), project.clock(), kit, sounds)
    }

    fn new(
        mut hits: Vec<Hit>,
        cycle: Option<u64>,
        clock: Clock,
        kit: &DrumKit,
        sounds: Arc<DrumSounds>,
    ) -> Self {
        hits.sort_by_key(|hit| hit.tick);
        find_cuts(&mut hits, cycle, kit.preset);
        let mut counts = [0; DrumSound::ALL.len()];
        for hit in &mut hits {
            let count = &mut counts[hit.sound as usize];
            hit.take = *count;
            *count += 1;
        }

        let recordings = drum_kit::recordings(kit.preset);
        let made = DrumSound::ALL.map(|sound| Strike::Made(sounds.samples(sound)));
        let recorded = recordings.into_iter().flat_map(Set::recordings);
        let recorded = recorded.map(|recording| recorded_strike(recording, clock));
        let longest = made.into_iter().chain(recorded);
        let longest = longest.map(|strike| strike.length()).max().unwrap_or(0);
        let cut_seconds = match recordings {
            Some(_) => CLOSE_SECONDS,
            None => CUT_SECONDS,
        };
        Self {
            clock,
            hits,
            cycle,
            counts,
            // A late hit also ends later.
            longest: longest + (clock.sample_rate as f32 * LATE_SECONDS) as u64,
            humanize: kit.humanize,
            cut_frames: clock.sample_rate as f32 * cut_seconds,
            recordings,
            sounds,
        }
    }

    /// The sound of a hit, the time number `repeat` that the cycle passes.
    fn strike(&self, hit: &Hit, velocity: f32, repeat: u64) -> Strike<'_> {
        let take = hit.take + repeat as usize * self.counts[hit.sound as usize];
        let recording = self
            .recordings
            .and_then(|set| drum_kit::hit(set, hit.sound, velocity, take));
        match recording {
            Some(recording) => recorded_strike(recording, self.clock),
            None => Strike::Made(self.sounds.samples(hit.sound)),
        }
    }

    /// The sample where a hit is heard. What the hand does depends only on the
    /// place in the song, which is why it can be calculated from anywhere.
    fn moment(&self, tick: u64, sound: DrumSound) -> u64 {
        let late = chance(tick, sound, 0) * self.humanize * LATE_SECONDS;
        self.clock.samples(tick) + (late * self.clock.sample_rate as f32) as u64
    }

    fn velocity(&self, hit: &Hit, tick: u64) -> f32 {
        let change = 2.0 * chance(tick, hit.sound, 1) - 1.0;
        (hit.velocity * (1.0 + change * self.humanize * UNEVENNESS)).min(1.0)
    }

    /// First sample where everything is silent again.
    pub fn end(&self) -> u64 {
        let ends = self.hits.iter().map(|hit| {
            let velocity = self.velocity(hit, hit.tick);
            self.moment(hit.tick, hit.sound) + self.strike(hit, velocity, 0).length()
        });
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
                if !span.includes_start(self.clock.samples(tick)) {
                    continue;
                }
                let start = self.moment(tick, hit.sound);
                let velocity = self.velocity(hit, tick);
                let gain = hit.volume * velocity.powf(1.5);
                let strike = self.strike(hit, velocity, repeat);
                let cut = hit
                    .cut
                    .map_or(u64::MAX, |(tick, sound)| self.moment(tick + shift, sound));
                let last = (start + strike.length()).min(end);
                for at in start.max(position)..last {
                    let fade = 1.0 - at.saturating_sub(cut) as f32 / self.cut_frames;
                    if fade <= 0.0 {
                        break;
                    }
                    let [left, right] = strike.at(at - start);
                    let index = (at - position) as usize * 2;
                    out[index] += left * gain * fade;
                    out[index + 1] += right * gain * fade;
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

fn recorded_strike(recording: &Recording, clock: Clock) -> Strike<'_> {
    let step = f64::from(recording.rate) / f64::from(clock.sample_rate);
    Strike::Recorded(recording, step)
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
                velocity,
                take: 0,
                volume: db_to_gain(kit.pad(sound).volume_db),
                cut: None,
            });
        }
    }
}

/// A number from 0 to 1 that seems random and is always the same in the same
/// place (splitmix64).
fn chance(tick: u64, sound: DrumSound, what: u64) -> f32 {
    let place = (tick << 8) | (sound as u64) << 1 | what;
    let mut mixed = place.wrapping_add(0x9E37_79B9_7F4A_7C15);
    mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    ((mixed ^ (mixed >> 31)) >> 48) as f32 / f32::from(u16::MAX)
}

fn find_cuts(hits: &mut [Hit], cycle: Option<u64>, preset: DrumPreset) {
    for index in 0..hits.len() {
        let (tick, sound) = (hits[index].tick, hits[index].sound);
        let cuts = |other: &&Hit| other.tick > tick && other.sound.cuts(sound, preset);
        let later = hits[index..]
            .iter()
            .find(cuts)
            .map(|hit| (hit.tick, hit.sound));
        // In a loop, the first hits also cut the last ones.
        let next_round = cycle.and_then(|cycle| {
            let first = hits.iter().find(|other| other.sound.cuts(sound, preset));
            first.map(|hit| (hit.tick + cycle, hit.sound))
        });
        // Both hats at once: the closed one wins from the very beginning.
        let first = hits.partition_point(|other| other.tick < tick);
        let mut same_time = hits[first..].iter().take_while(|other| other.tick == tick);
        let together = sound == DrumSound::OpenHat
            && same_time.any(|other| other.sound == DrumSound::ClosedHat);
        hits[index].cut = if together {
            Some((tick, DrumSound::ClosedHat))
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
            _ => unreachable!(),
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
        repeats_and_splits(0.0);
        repeats_and_splits(0.5);
    }

    fn repeats_and_splits(humanize: f32) {
        let mut project = testing::drum_project();
        project.patterns[0].swing = 70;
        project.patterns[0].set_step(DrumSound::OpenHat, 15, 90);
        kit(&mut project).humanize = humanize;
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
        let frames = 3 * 128_000 + 25_000;
        let whole = render(&project, frames);
        let repeats = whole[2 * 128_000 + 2_000] == whole[4 * 128_000 + 2_000];
        assert_eq!(repeats, humanize == 0.0);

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
    fn a_real_kit_does_not_depend_on_the_blocks() {
        use DrumSound::{ClosedHat, Crash, OpenHat, Ride, Snare};
        drum_kit::prepare(DrumPreset::Acoustic).unwrap();
        let hits = [(Crash, 0), (Ride, 2), (OpenHat, 3), (ClosedHat, 6)];
        let mut project = hats(&hits);
        project.patterns[0].set_step(Snare, 4, 30);
        project.patterns[0].set_step(Snare, 5, 120);
        kit(&mut project).preset = DrumPreset::Acoustic;
        kit(&mut project).humanize = 0.7;
        let whole = render(&project, 60_000);
        let mix = Mix::new(&project, &testing::bank());
        for size in [64, 777, 10_000] {
            let mut blocks = vec![0.0; whole.len()];
            for (index, block) in blocks.chunks_mut(2 * size).enumerate() {
                let position = (index * size) as u64;
                testing::render(&mix, position, &mut Voices::default(), block);
            }
            assert!(blocks == whole, "blocks of {size}");
        }
    }

    #[test]
    fn a_real_drum_goes_on_ringing_when_hit_again() {
        drum_kit::prepare(DrumPreset::Jazz).unwrap();
        let play = |steps: &[(DrumSound, u32)]| {
            let mut project = hats(steps);
            kit(&mut project).preset = DrumPreset::Jazz;
            render(&project, 40_000)
        };
        let difference = |sound: DrumSound, next: DrumSound| {
            let first = play(&[(sound, 0)]);
            let both = play(&[(sound, 0), (next, 1)]);
            let second = play(&[(next, 1)]);
            let sides = both.iter().zip(first).zip(second);
            // Whether what is heard is simply the sum of the two.
            sides
                .skip(2 * 11_000)
                .map(|((both, first), second)| (both - first - second).abs())
                .fold(0.0, f32::max)
        };
        assert!(difference(DrumSound::Ride, DrumSound::Snare) < 1e-5);
        assert!(difference(DrumSound::OpenHat, DrumSound::ClosedHat) > 0.001);
    }

    #[test]
    fn a_pattern_alone_repeats_like_a_very_long_clip() {
        for preset in [DrumPreset::Electronic, DrumPreset::Rock] {
            drum_kit::prepare(preset).unwrap();
            repeats_like_a_very_long_clip(preset, 0.0);
            repeats_like_a_very_long_clip(preset, 1.0);
        }
    }

    #[test]
    fn a_human_is_late_and_uneven_but_only_a_little() {
        let mut project = hats(&[]);
        for step in 0..16 {
            project.patterns[0].set_step(DrumSound::ClosedHat, step, 90);
        }
        let hits = |project: &Project| {
            let sound = render(project, 128_000);
            let bars = sound.as_chunks::<{ 2 * 8_000 }>().0.iter();
            let hits = bars.map(|step| {
                let begins = step.iter().position(|sample| sample.abs() > 0.001);
                let loudest = step.iter().fold(0.0_f32, |max, s| max.max(s.abs()));
                (begins.unwrap() / 2, loudest)
            });
            hits.collect::<Vec<_>>()
        };
        let machine = hits(&project);
        assert!(machine.iter().all(|hit| *hit == machine[0]));

        kit(&mut project).humanize = 1.0;
        let human = hits(&project);
        assert_eq!(human, hits(&project));
        let late = human.iter().map(|hit| hit.0 - machine[0].0);
        assert!(late.clone().all(|late| late <= 580), "{human:?}");
        assert!(late.clone().max().unwrap() > late.min().unwrap() + 200);
        let forces = human.iter().map(|hit| hit.1 / machine[0].1);
        assert!(forces.clone().all(|force| (0.6..1.45).contains(&force)));
        assert!(forces.clone().any(|force| force < 0.9) && forces.clone().any(|f| f > 1.1));
    }

    fn repeats_like_a_very_long_clip(preset: DrumPreset, humanize: f32) {
        let mut project = testing::drum_project();
        kit(&mut project).preset = preset;
        kit(&mut project).humanize = humanize;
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
