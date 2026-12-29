//! Decides which part of the song goes in each block: count-in, loop, and
//! changes made while it sounds.
//!
//! It is a pure calculation. The caller asks for blocks of any size and always
//! gets the same samples.

use std::ops::Range;
use std::sync::Arc;

use crate::engine::metronome::Metronome;
use crate::engine::mix::{Mix, Voices};
use crate::engine::span::Span;
use crate::model::tempo::Clock;

/// How long the old sound takes to leave when something changes.
const CHANGE_SECONDS: f32 = 0.005;
/// The same when a loop returns to its start. The new round enters at full
/// volume, so its first hit keeps its strength.
const LOOP_TAIL_SECONDS: f32 = 0.02;

/// Everything playback needs to know. It is replaced whole on each edit.
pub struct Plan {
    pub mix: Mix,
    pub clock: Clock,
    pub metronome: Option<Metronome>,
    /// Region that repeats, in samples.
    pub loop_region: Option<Range<u64>>,
    /// Keep going after the last clip, until someone stops it.
    pub endless: bool,
}

impl Plan {
    fn render(&self, position: u64, span: Span, voices: &mut Voices, out: &mut [f32]) {
        self.mix.render_span(position, span, voices, out);
        if let Some(metronome) = &self.metronome {
            metronome.render(position, span, out);
        }
    }

    fn seconds(&self, seconds: f32) -> u64 {
        (self.clock.sample_rate as f32 * seconds) as u64
    }
}

/// From `frame` on, what comes out is the song from `position`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Jump {
    /// Counted from the first frame produced, count-in included.
    pub frame: u64,
    pub position: u64,
}

pub struct Sequencer {
    plan: Arc<Plan>,
    position: u64,
    /// Where the current round began.
    since: u64,
    count_in: Option<CountIn>,
    /// Frames since the last change, while its ramp lasts.
    entering: Option<u64>,
    leaving: Vec<Leaving>,
    voices: Voices,
    produced: u64,
    jumps: Vec<Jump>,
    scratch: Vec<f32>,
}

#[derive(Clone, Copy)]
struct CountIn {
    metronome: Metronome,
    frames: u64,
}

/// Sound that no longer belongs to the song and fades out.
struct Leaving {
    plan: Arc<Plan>,
    position: u64,
    span: Span,
    voices: Voices,
    elapsed: u64,
    length: u64,
}

impl Sequencer {
    /// `count_in` plays one bar of clicks before the song.
    pub fn new(plan: Plan, position: u64, count_in: Option<Metronome>) -> Self {
        let count_in = count_in.map(|metronome| CountIn {
            metronome,
            frames: count_in_frames(plan.clock),
        });
        Self {
            plan: Arc::new(plan),
            position,
            since: position,
            jumps: vec![Jump {
                frame: count_in.map_or(0, |count_in| count_in.frames),
                position,
            }],
            count_in,
            entering: None,
            leaving: Vec::new(),
            voices: Voices::default(),
            produced: 0,
            scratch: Vec::new(),
        }
    }

    /// Changes what is playing without stopping. The musical place is kept, so
    /// a new tempo continues from the same beat.
    pub fn update(&mut self, plan: Plan) {
        let old = std::mem::replace(&mut self.plan, Arc::new(plan));
        if self.count_in.is_some() {
            return;
        }
        self.leaving.push(Leaving {
            position: self.position,
            span: Span::since(self.since),
            voices: self.voices.clone(),
            elapsed: 0,
            length: old.seconds(CHANGE_SECONDS),
            plan: Arc::clone(&old),
        });
        self.entering = Some(0);
        if old.clock != self.plan.clock {
            let convert = |at| self.plan.clock.samples(old.clock.ticks(at));
            self.since = convert(self.since);
            self.position = convert(self.position);
            self.jump();
        }
    }

    /// Fills interleaved stereo with what follows.
    pub fn render(&mut self, mut out: &mut [f32]) {
        while !out.is_empty() {
            let wanted = (out.len() / 2) as u64;
            let frames = wanted.min(self.frames_until_edge());
            let (block, rest) = out.split_at_mut(frames as usize * 2);
            if self.count_in.is_some() {
                self.render_count_in(block);
            } else {
                self.render_song(block);
            }
            self.produced += frames;
            self.return_to_loop_start();
            out = rest;
        }
    }

    /// Places where the position stopped being continuous, once each.
    pub fn take_jumps(&mut self) -> Vec<Jump> {
        std::mem::take(&mut self.jumps)
    }

    /// Whether the last sound left `ago` frames ago or more.
    pub fn ended(&self, ago: u64) -> bool {
        let margin = u64::from(self.plan.clock.sample_rate) / 8;
        self.count_in.is_none()
            && !self.plan.endless
            && self.loop_ahead().is_none()
            && self.position >= self.plan.mix.length() + margin + ago
    }

    /// The loop, if the playhead has not gone past it.
    fn loop_ahead(&self) -> Option<&Range<u64>> {
        let region = self.plan.loop_region.as_ref();
        region.filter(|region| self.position < region.end)
    }

    fn frames_until_edge(&self) -> u64 {
        match (self.count_in, self.loop_ahead()) {
            (Some(count_in), _) => count_in.frames - self.produced,
            (None, Some(region)) => region.end - self.position,
            (None, None) => u64::MAX,
        }
    }

    fn render_count_in(&mut self, block: &mut [f32]) {
        block.fill(0.0);
        if let Some(count_in) = self.count_in {
            let span = Span {
                since: 0,
                until: count_in.frames,
            };
            count_in.metronome.render(self.produced, span, block);
            if self.produced + (block.len() / 2) as u64 == count_in.frames {
                self.count_in = None;
            }
        }
    }

    fn render_song(&mut self, block: &mut [f32]) {
        let frames = (block.len() / 2) as u64;
        let span = Span::since(self.since);
        self.plan
            .render(self.position, span, &mut self.voices, block);
        self.position += frames;

        if let Some(entered) = self.entering {
            let length = self.plan.seconds(CHANGE_SECONDS);
            ramp(block, entered, length, |progress| progress);
            self.entering = Some(entered + frames).filter(|entered| *entered < length);
        }

        self.scratch.resize(block.len(), 0.0);
        for leaving in &mut self.leaving {
            let scratch = &mut self.scratch;
            leaving
                .plan
                .render(leaving.position, leaving.span, &mut leaving.voices, scratch);
            ramp(scratch, leaving.elapsed, leaving.length, |progress| {
                1.0 - progress
            });
            for (out, sample) in block.iter_mut().zip(scratch) {
                *out += *sample;
            }
            leaving.position += frames;
            leaving.elapsed += frames;
        }
        self.leaving
            .retain(|leaving| leaving.elapsed < leaving.length);
    }

    fn return_to_loop_start(&mut self) {
        let Some(region) = self.plan.loop_region.clone() else {
            return;
        };
        if self.count_in.is_some() || self.position != region.end {
            return;
        }
        self.leaving.push(Leaving {
            plan: Arc::clone(&self.plan),
            position: region.end,
            span: Span {
                since: self.since,
                until: region.end,
            },
            voices: self.voices.clone(),
            elapsed: 0,
            length: self.plan.seconds(LOOP_TAIL_SECONDS),
        });
        self.position = region.start;
        self.since = region.start;
        self.jump();
    }

    fn jump(&mut self) {
        self.jumps.push(Jump {
            frame: self.produced,
            position: self.position,
        });
    }
}

/// One bar at the tempo of the song.
pub fn count_in_frames(clock: Clock) -> u64 {
    clock.samples(clock.tempo.ticks_per_bar())
}

/// Multiplies each frame by a volume that depends on its progress, 0 to 1.
fn ramp(block: &mut [f32], elapsed: u64, length: u64, volume: impl Fn(f32) -> f32) {
    for (frame, at) in block.as_chunks_mut::<2>().0.iter_mut().zip(elapsed..) {
        let gain = volume((at as f32 / length as f32).min(1.0));
        frame[0] *= gain;
        frame[1] *= gain;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::edit::Edit;
    use crate::model::instrument::DrumSound;
    use crate::model::project::Project;
    use crate::model::synth::SynthPreset;
    use crate::model::tempo::{TICKS_PER_QUARTER, TICKS_PER_STEP, Tempo};
    use crate::testing;

    fn plan(project: &Project, loop_ticks: Option<Range<u64>>) -> Plan {
        let clock = project.clock();
        Plan {
            mix: Mix::new(project, &testing::bank()),
            clock,
            metronome: None,
            loop_region: loop_ticks
                .map(|ticks| clock.samples(ticks.start)..clock.samples(ticks.end)),
            endless: false,
        }
    }

    fn play(mut sequencer: Sequencer, frames: usize, size: usize) -> Vec<f32> {
        play_more(&mut sequencer, frames, size)
    }

    /// Left channel, asked for in blocks of `size` frames.
    fn play_more(sequencer: &mut Sequencer, frames: usize, size: usize) -> Vec<f32> {
        let mut out = vec![0.0; frames * 2];
        for block in out.chunks_mut(size * 2) {
            sequencer.render(block);
        }
        out.iter().step_by(2).copied().collect()
    }

    fn with_bpm(centi_bpm: u32, sample_rate: u32) -> Project {
        let mut project = testing::drum_project();
        project.tempo = Tempo::default().with_bpm(centi_bpm);
        project.sample_rate = sample_rate;
        project
    }

    /// Frames where a hit begins. The kick starts from zero, so its second
    /// sample is the first one that is heard.
    fn hits(sound: &[f32], gap: usize) -> Vec<usize> {
        let mut found = Vec::new();
        let mut silent = gap;
        for (index, sample) in sound.iter().enumerate() {
            if *sample == 0.0 {
                silent += 1;
            } else {
                if silent >= gap {
                    found.push(index - 1);
                }
                silent = 0;
            }
        }
        found
    }

    #[test]
    fn a_hit_lands_on_its_sample_in_the_middle_of_a_block() {
        for rate in [44_100, 48_000] {
            // Slow enough for each kick to end before the next one.
            let project = with_bpm(7_331, rate);
            let bank = crate::engine::mix::SoundBank::new(rate);
            let sequencer = Sequencer::new(
                Plan {
                    mix: Mix::new(&project, &bank),
                    ..plan(&project, None)
                },
                0,
                None,
            );
            let sound = play(sequencer, rate as usize * 3, 512);

            let expected: Vec<_> = (0..4)
                .map(|beat| project.clock().samples(beat * TICKS_PER_QUARTER) as usize)
                .filter(|start| *start < sound.len())
                .collect();
            assert!(expected.iter().any(|start| start % 512 != 0));
            assert_eq!(hits(&sound, 1000), expected);
        }
    }

    #[test]
    fn the_size_of_the_blocks_changes_nothing() {
        let mut project = with_bpm(12_777, testing::RATE);
        project.patterns[0].swing = 60;
        for step in 0..16 {
            project.patterns[0].set_step(DrumSound::ClosedHat, step, 90);
        }
        project.patterns[0].set_step(DrumSound::OpenHat, 14, 100);
        let sequencer = || {
            let mut plan = plan(&project, Some(960..3000));
            let metronome = Metronome {
                clock: plan.clock,
                gain: 1.0,
            };
            plan.metronome = Some(metronome);
            Sequencer::new(plan, 700, Some(metronome))
        };

        let whole = play(sequencer(), 300_000, 300_000);
        assert!(whole.iter().any(|sample| sample.abs() > 0.3));
        for size in [64, 256, 1024, 37] {
            assert!(
                play(sequencer(), 300_000, size) == whole,
                "blocks of {size}"
            );
        }
    }

    #[test]
    fn a_synthesizer_does_not_depend_on_the_blocks_either() {
        let project = testing::synth_project(SynthPreset::Pad);
        let mut brighter = project.clone();
        Edit::SetSynthPreset {
            track: 1,
            preset: SynthPreset::Bass,
        }
        .apply(&mut brighter, &testing::sources())
        .unwrap();

        // From the middle of a chord, with a loop that cuts another and a
        // change of sound on the way.
        let play = |size: usize| {
            let mut sequencer = Sequencer::new(plan(&project, Some(1920..5760)), 70_000, None);
            let mut out = play_more(&mut sequencer, 153_600, size);
            sequencer.update(plan(&brighter, Some(1920..5760)));
            out.extend(play_more(&mut sequencer, 153_600, size));
            out
        };
        let whole = play(153_600);
        assert!(whole.iter().any(|sample| sample.abs() > 0.05));
        for size in [64, 512, 1024] {
            assert!(play(size) == whole, "blocks of {size}");
        }
    }

    #[test]
    fn long_notes_enter_and_continue_without_clicks() {
        let project = testing::synth_project(SynthPreset::Pad);
        let mut steady = Sequencer::new(plan(&project, None), 0, None);
        let steepest = |sound: &[f32]| {
            let steps = sound.windows(2).map(|pair| (pair[1] - pair[0]).abs());
            steps.fold(0.0_f32, f32::max)
        };
        let usual = steepest(&play_more(&mut steady, 250_000, 512));

        // Playback begins where the chord already sounds: it is heard at once.
        let mut late = Sequencer::new(plan(&project, None), 90_000, None);
        let mut sound = play_more(&mut late, 9_600, 512);
        assert!(sound[0] == 0.0 && sound[480..].iter().any(|sample| sample.abs() > 0.05));

        // Edits that do not touch the notes are not noticed at all.
        let mut volume = project.clone();
        volume.tracks[0].volume_db = -0.5;
        for _ in 0..20 {
            late.update(plan(&volume, None));
            sound.extend(play_more(&mut late, 700, 512));
        }
        assert!(steepest(&sound) < usual * 1.3);
    }

    #[test]
    fn the_loop_neither_repeats_nor_loses_hits_at_its_edge() {
        // Beats 1 to 3: one kick right at the start and another right at the
        // end, which belongs to the start of the next round.
        let project = with_bpm(7_331, testing::RATE);
        let region = 960..2880;
        let clock = project.clock();
        let (start, end) = (clock.samples(960), clock.samples(2880));
        let rounds = 5;

        let sequencer = Sequencer::new(plan(&project, Some(region)), start, None);
        let sound = play(sequencer, ((end - start) * rounds) as usize, 256);

        let expected: Vec<_> = (0..rounds)
            .flat_map(|round| {
                [start, clock.samples(1920)].map(|at| round * (end - start) + at - start)
            })
            .map(|frame| frame as usize)
            .collect();
        assert_eq!(hits(&sound, 1000), expected);
    }

    #[test]
    fn a_long_loop_does_not_drift() {
        let project = with_bpm(17_499, 44_100);
        let clock = project.clock();
        let mut sequencer = Sequencer::new(plan(&project, Some(0..3840)), 0, None);
        let mut block = vec![0.0; 1024];
        let round = clock.samples(3840);
        for _ in 0..(round * 500 / 512) {
            sequencer.render(&mut block);
        }

        let jumps = sequencer.take_jumps();
        assert!(jumps.len() >= 499);
        for (index, jump) in jumps.iter().enumerate() {
            assert_eq!(jump.frame, index as u64 * round);
            assert_eq!(jump.position, 0);
        }
    }

    /// Largest jump between two consecutive samples.
    fn roughness(sound: &[f32]) -> f32 {
        let steps = sound.windows(2).map(|pair| (pair[1] - pair[0]).abs());
        steps.fold(0.0, f32::max)
    }

    #[test]
    fn looping_seeking_and_editing_do_not_click() {
        // A kick is a smooth wave: any abrupt cut stands out.
        let project = with_bpm(9_000, testing::RATE);
        let smooth = roughness(&play(
            Sequencer::new(plan(&project, None), 0, None),
            90_000,
            512,
        ));

        // The loop cuts the kick while it is still loud.
        let looped = Sequencer::new(plan(&project, Some(0..TICKS_PER_STEP)), 0, None);
        assert!(roughness(&play(looped, 90_000, 512)) <= smooth * 1.2);

        // The track is muted, and the tempo changes, in the middle of a kick.
        let mut muted = project.clone();
        muted.tracks[0].muted = true;
        for changed in [muted, with_bpm(14_000, testing::RATE)] {
            let mut sequencer = Sequencer::new(plan(&project, None), 0, None);
            let mut out = vec![0.0; 2 * 4_000];
            let (before, after) = out.split_at_mut(2 * 1_500);
            sequencer.render(before);
            sequencer.update(plan(&changed, None));
            sequencer.render(after);
            let sound: Vec<_> = out.iter().step_by(2).copied().collect();
            assert!(roughness(&sound) <= smooth * 1.2);
        }
    }

    #[test]
    fn a_new_tempo_continues_from_the_same_beat() {
        let slow = with_bpm(6_000, testing::RATE);
        let fast = with_bpm(12_000, testing::RATE);
        let mut sequencer = Sequencer::new(plan(&slow, None), 0, None);
        sequencer.render(&mut vec![0.0; 2 * 24_000]);
        sequencer.update(plan(&fast, None));

        let jump = sequencer.take_jumps()[1];
        assert_eq!((jump.frame, jump.position), (24_000, 12_000));
    }

    #[test]
    fn the_count_in_lasts_one_bar_and_does_not_touch_the_song() {
        let project = with_bpm(9_000, testing::RATE);
        let clock = project.clock();
        let bar = count_in_frames(clock) as usize;
        let metronome = Metronome { clock, gain: 1.0 };
        let counted = Sequencer::new(plan(&project, None), 0, Some(metronome));
        let direct = Sequencer::new(plan(&project, None), 0, None);

        let counted = play(counted, bar + 20_000, 512);
        assert_eq!(bar, 4 * 32_000);
        assert_eq!(hits(&counted[..bar], 1000), [0, 32_000, 64_000, 96_000]);
        assert_eq!(counted[bar..], play(direct, 20_000, 512));
    }

    #[test]
    fn the_metronome_marks_beats_and_accents_the_first() {
        let mut project = Project::new("Vacío".into(), testing::RATE);
        Edit::SetSignature {
            beats: 3,
            beat_unit: 4,
        }
        .apply(&mut project, &testing::sources())
        .unwrap();
        let mut plan = plan(&project, None);
        plan.metronome = Some(Metronome {
            clock: plan.clock,
            gain: 1.0,
        });
        assert_eq!(plan.mix.length(), 0);

        let sound = play(Sequencer::new(plan, 0, None), 6 * 32_000, 480);
        let beats = hits(&sound, 1000);
        assert_eq!(beats, (0..6).map(|beat| beat * 32_000).collect::<Vec<_>>());
        let loudness: Vec<_> = beats
            .iter()
            .map(|at| {
                sound[*at..at + 1000]
                    .iter()
                    .fold(0.0_f32, |max, s| max.max(*s))
            })
            .collect();
        assert!(loudness[0] > loudness[1] * 1.3);
        assert!(loudness[3] == loudness[0] && loudness[1] == loudness[2]);
    }

    #[test]
    fn it_ends_after_the_last_sound_unless_it_loops() {
        let project = with_bpm(9_000, testing::RATE);
        let end = Mix::new(&project, &testing::bank()).length();
        let at_the_end = |region| Sequencer::new(plan(&project, region), end + 6_000, None);

        assert!(at_the_end(None).ended(0));
        assert!(!at_the_end(None).ended(1));
        assert!(!at_the_end(Some(0..3840 * 9)).ended(0));
    }
}
