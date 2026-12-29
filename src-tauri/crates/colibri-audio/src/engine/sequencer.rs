//! Decides which part of the song goes in each block: count-in, loop, and
//! changes made while it sounds. It is also the last step of the sound: what
//! comes out of here is what is heard and what is exported.
//!
//! It is a pure calculation. The caller asks for blocks of any size and always
//! gets the same samples.

use std::ops::Range;

use crate::effects::delay::Delay;
use crate::effects::limiter::Limiter;
use crate::engine::desk::{Level, Levels, Memory};
use crate::engine::head::{Fade, Head};
use crate::engine::metronome::Metronome;
use crate::engine::mix::{Mix, SoundBank};
use crate::engine::span::Span;
use crate::model::project::Project;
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
    /// The whole song, once, as it is exported.
    pub fn song(project: &Project, bank: &SoundBank) -> Self {
        Self {
            mix: Mix::new(project, bank),
            clock: project.clock(),
            metronome: None,
            loop_region: None,
            endless: false,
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
    now: Performance,
    /// What sounded before the last changes, the oldest first. Each one gives
    /// way to the next.
    before: Vec<Performance>,
    limiter: Limiter,
    /// The clicks do not go through the limiter, but wait as much as it does.
    clicks: Delay<[f32; 2]>,
    count_in: Option<CountIn>,
    /// Where playback began.
    start: u64,
    /// Frames before the song.
    counted: u64,
    /// Frames of the song already read. They come out a little later, because
    /// the limiter has to hear them first.
    read: u64,
    jumps: Vec<Jump>,
    master: Level,
}

#[derive(Clone, Copy)]
struct CountIn {
    metronome: Metronome,
    frames: u64,
    elapsed: u64,
}

/// A plan being played, with everything that it remembers.
struct Performance {
    plan: Plan,
    head: Head,
    /// What a loop left sounding when it returned to its start.
    leaving: Vec<Head>,
    memory: Memory,
    /// Frames since it replaced the previous one.
    entered: u64,
}

impl Performance {
    fn render(&mut self, out: &mut [f32], clicks: &mut [f32]) {
        let frames = (out.len() / 2) as u64;
        let mut heads = vec![std::mem::replace(&mut self.head, Head::new(0))];
        heads.append(&mut self.leaving);
        self.plan.mix.render(&mut heads, &mut self.memory, out);

        clicks.fill(0.0);
        if let Some(metronome) = &self.plan.metronome {
            let mut scratch = Vec::new();
            for head in &mut heads {
                head.add(clicks, &mut scratch, |position, span, _, out| {
                    metronome.render(position, span, out);
                });
            }
        }
        for head in &mut heads {
            head.advance(frames);
        }
        self.head = heads.remove(0);
        heads.retain(|head| !head.has_finished());
        self.leaving = heads;
        self.entered += frames;
    }

    /// The loop, if the playhead has not gone past it.
    fn loop_ahead(&self) -> Option<&Range<u64>> {
        let region = self.plan.loop_region.as_ref();
        region.filter(|region| self.head.position < region.end)
    }

    /// Whether it returned to the start of the loop. Only the sources jump:
    /// for the effects, the sound is continuous.
    fn return_to_loop_start(&mut self) -> bool {
        let Some(region) = self.plan.loop_region.clone() else {
            return false;
        };
        if self.head.position != region.end {
            return false;
        }
        let mut old = std::mem::replace(&mut self.head, Head::new(region.start));
        old.span.until = region.end;
        old.fade = Some(Fade {
            elapsed: 0,
            length: self.plan.seconds(LOOP_TAIL_SECONDS),
        });
        self.leaving.push(old);
        true
    }
}

impl Sequencer {
    /// `count_in` plays one bar of clicks before the song.
    pub fn new(plan: Plan, position: u64, count_in: Option<Metronome>) -> Self {
        let count_in = count_in.map(|metronome| CountIn {
            metronome,
            frames: count_in_frames(plan.clock),
            elapsed: 0,
        });
        let counted = count_in.map_or(0, |count_in| count_in.frames);
        let limiter = Limiter::new(plan.clock.sample_rate);
        let ahead = limiter.ahead();
        let mut clicks = Delay::default();
        clicks.reserve(ahead);
        let mut sequencer = Self {
            now: Performance {
                plan,
                head: Head::new(position),
                leaving: Vec::new(),
                memory: Memory::default(),
                entered: 0,
            },
            before: Vec::new(),
            limiter,
            clicks,
            count_in,
            start: position,
            counted,
            read: 0,
            jumps: vec![Jump {
                frame: counted,
                position,
            }],
            master: Level::default(),
        };
        // The limiter listens in advance now, so the first sample that comes
        // out is already the first one of the song.
        sequencer.render_song(&mut vec![0.0; ahead * 2]);
        sequencer
    }

    /// Changes what is playing without stopping. The musical place is kept, so
    /// a new tempo continues from the same beat.
    pub fn update(&mut self, plan: Plan) {
        if let Some(count_in) = self.count_in {
            // Nothing of the song was heard yet.
            *self = Self {
                count_in: self.count_in,
                ..Self::new(plan, self.start, Some(count_in.metronome))
            };
            return;
        }
        let (old_clock, new_clock) = (self.now.plan.clock, plan.clock);
        let mut next = Performance {
            plan,
            head: self.now.head.clone(),
            leaving: self.now.leaving.clone(),
            memory: self.now.memory.clone(),
            entered: 0,
        };
        if old_clock != new_clock {
            let convert = |at| new_clock.samples(old_clock.ticks(at));
            next.head.span.since = convert(next.head.span.since);
            next.head.position = convert(next.head.position);
            // They were places of the old tempo.
            next.leaving.clear();
        }
        let old = std::mem::replace(&mut self.now, next);
        if old_clock != new_clock {
            self.jump();
        }
        // Two edits in a row: the first one was never heard.
        if old.entered > 0 {
            self.before.push(old);
        }
    }

    /// Fills interleaved stereo with what follows.
    pub fn render(&mut self, out: &mut [f32]) {
        let wanted = (out.len() / 2) as u64;
        let counting = self.render_count_in(out).min(wanted);
        self.render_song(&mut out[counting as usize * 2..]);
    }

    /// Places where the position stopped being continuous, once each. They may
    /// belong to frames that have not come out yet.
    pub fn take_jumps(&mut self) -> Vec<Jump> {
        std::mem::take(&mut self.jumps)
    }

    /// How loud everything was since the last time.
    pub fn take_levels(&mut self) -> Levels {
        Levels {
            master: std::mem::take(&mut self.master),
            ..self.now.memory.take_levels()
        }
    }

    /// Whether the last sound left `ago` frames ago or more.
    pub fn ended(&self, ago: u64) -> bool {
        let margin = u64::from(self.now.plan.clock.sample_rate) / 8;
        let last = self.now.plan.mix.length() + self.limiter.ahead() as u64;
        self.count_in.is_none()
            && !self.now.plan.endless
            && self.now.loop_ahead().is_none()
            && self.now.head.position >= last + margin + ago
    }

    /// Returns how many frames it used.
    fn render_count_in(&mut self, out: &mut [f32]) -> u64 {
        let Some(count_in) = &mut self.count_in else {
            return 0;
        };
        let frames = ((out.len() / 2) as u64).min(count_in.frames - count_in.elapsed);
        let block = &mut out[..frames as usize * 2];
        block.fill(0.0);
        let span = Span {
            since: 0,
            until: count_in.frames,
        };
        count_in.metronome.render(count_in.elapsed, span, block);
        count_in.elapsed += frames;
        if count_in.elapsed == count_in.frames {
            self.count_in = None;
        }
        frames
    }

    fn render_song(&mut self, mut out: &mut [f32]) {
        while !out.is_empty() {
            let wanted = (out.len() / 2) as u64;
            let edge = self.now.loop_ahead();
            let edge = edge.map_or(u64::MAX, |region| region.end - self.now.head.position);
            let frames = wanted.min(edge);
            let (block, rest) = out.split_at_mut(frames as usize * 2);
            self.render_block(block);
            self.read += frames;
            if self.now.return_to_loop_start() {
                self.jump();
            }
            out = rest;
        }
    }

    fn render_block(&mut self, out: &mut [f32]) {
        let mut clicks = vec![0.0; out.len()];
        let length = self.now.plan.seconds(CHANGE_SECONDS);
        let mut all = self.before.iter_mut().chain([&mut self.now]);
        if let Some(oldest) = all.next() {
            oldest.render(out, &mut clicks);
        }
        let (mut new_out, mut new_clicks) = (vec![0.0; out.len()], vec![0.0; out.len()]);
        for newer in all {
            let entered = newer.entered;
            newer.render(&mut new_out, &mut new_clicks);
            give_way(out, &new_out, entered, length);
            give_way(&mut clicks, &new_clicks, entered, length);
        }
        // Whatever is behind one that entered completely is not heard anymore.
        if self.now.entered >= length {
            self.before.clear();
        } else if let Some(last) = self.before.iter().rposition(|old| old.entered >= length) {
            self.before.drain(..last);
        }

        let volume = self.limiter.process(out);
        self.master.hear(out);
        if volume < 1.0 {
            self.master.reduction = self.master.reduction.max(-20.0 * volume.log10());
        }
        let ahead = self.limiter.ahead();
        for (frame, click) in out
            .as_chunks_mut::<2>()
            .0
            .iter_mut()
            .zip(clicks.as_chunks::<2>().0)
        {
            let waited = self.clicks.read(ahead);
            self.clicks.push(*click);
            frame[0] += waited[0];
            frame[1] += waited[1];
        }
    }

    fn jump(&mut self) {
        self.jumps.push(Jump {
            frame: self.counted + self.read,
            position: self.now.head.position,
        });
    }
}

/// One bar at the tempo of the song.
pub fn count_in_frames(clock: Clock) -> u64 {
    clock.samples(clock.tempo.ticks_per_bar())
}

/// Goes from the old sound to the new one, `elapsed` frames after it began.
fn give_way(old: &mut [f32], new: &[f32], elapsed: u64, length: u64) {
    let frames = old.as_chunks_mut::<2>().0.iter_mut();
    for ((old, new), at) in frames.zip(new.as_chunks::<2>().0).zip(elapsed..) {
        let progress = (at as f32 / length as f32).min(1.0);
        // Written like this, at the end it is exactly the new one.
        old[0] = old[0] * (1.0 - progress) + new[0] * progress;
        old[1] = old[1] * (1.0 - progress) + new[1] * progress;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::edit::Edit;
    use crate::model::effects::{EchoTime, EffectsPreset, Send, Space};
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
        // It was read a moment before being heard.
        let ahead = jump.frame - 24_000;
        assert!(ahead < 200);
        // A tick of the slow song lasts 50 samples.
        assert!(jump.position.abs_diff(12_000 + ahead / 2) <= 25);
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

    /// Drums that go to every effect.
    fn wet_project() -> Project {
        let mut project = with_bpm(9_000, testing::RATE);
        project.patterns[0].set_step(DrumSound::Snare, 6, 110);
        let edits = [
            Edit::SetEffectsPreset {
                track: 1,
                preset: EffectsPreset::Drums,
            },
            Edit::SetSend {
                track: 1,
                send: Send::Echo,
                amount: 0.6,
            },
            Edit::SetSend {
                track: 1,
                send: Send::Reverb,
                amount: 0.7,
            },
            Edit::SetVolume { track: 1, db: 6.0 },
            Edit::SetMasterVolume { db: 6.0 },
        ];
        edited(project, &edits)
    }

    fn edited(mut project: Project, edits: &[Edit]) -> Project {
        for edit in edits {
            edit.apply(&mut project, &testing::sources()).unwrap();
        }
        project
    }

    #[test]
    fn effects_do_not_depend_on_the_blocks_either() {
        let project = wet_project();
        let mut echo = project.mixer.echo;
        echo.time = EchoTime::Half;
        let space = Space::Cathedral;
        let changed = edited(
            project.clone(),
            &[Edit::SetEcho { echo }, Edit::SetSpace { space }],
        );
        let play = |size: usize| {
            let mut sequencer = Sequencer::new(plan(&project, Some(960..2400)), 10_000, None);
            let mut out = play_more(&mut sequencer, 102_400, size);
            sequencer.update(plan(&changed, Some(960..2400)));
            out.extend(play_more(&mut sequencer, 102_400, size));
            out
        };
        let whole = play(102_400);
        for size in [64, 256, 1024] {
            assert!(play(size) == whole, "blocks of {size}");
        }
    }

    #[test]
    fn the_echo_goes_on_over_edits_loops_and_muted_tracks() {
        let level = |sound: &[f32]| sound.iter().fold(0.0_f32, |max, s| max.max(s.abs()));
        // One hit and then silence, except for the reverb.
        let mut project = wet_project();
        project.patterns[0].notes.retain(|note| note.start == 0);
        let mut muted = project.clone();
        muted.tracks[0].muted = true;

        let mut sequencer = Sequencer::new(plan(&project, None), 0, None);
        play_more(&mut sequencer, 24_000, 512);
        sequencer.update(plan(&muted, None));
        let after = play_more(&mut sequencer, 24_000, 512);
        assert!(level(&after[2_000..]) > 0.01);

        // The first round leaves its tail in the second one.
        let region = 0..TICKS_PER_QUARTER * 2;
        let round = project.clock().samples(region.end) as usize;
        let mut looped = Sequencer::new(plan(&project, Some(region)), 0, None);
        let first = play_more(&mut looped, round, 512);
        let second = play_more(&mut looped, round, 512);
        assert!(level(&second[..40]) > level(&first[..40]) + 0.001);

        // Jumping to another place starts clean.
        let mut far = Sequencer::new(plan(&project, None), round as u64 * 2, None);
        assert_eq!(level(&play_more(&mut far, 24_000, 512)), 0.0);
    }

    #[test]
    fn moving_the_controls_of_the_desk_does_not_click() {
        let steepest = |sound: &[f32]| {
            let steps = sound.windows(2).map(|pair| (pair[1] - pair[0]).abs());
            steps.fold(0.0_f32, f32::max)
        };
        let mut project = testing::synth_project(SynthPreset::Organ);
        project.tracks[0].volume_db = -12.0;
        project.tracks[0].effects.reverb = 0.7;
        project.tracks[0].effects.echo = 0.5;
        let mut sequencer = Sequencer::new(plan(&project, None), 0, None);
        let usual = steepest(&play_more(&mut sequencer, 100_000, 512));

        let mut sound = play_more(&mut sequencer, 512, 512);
        for turn in 0..40 {
            let up = turn % 2 == 0;
            let effects = &mut project.tracks[0].effects;
            effects.start_from(if up {
                EffectsPreset::Voice
            } else {
                EffectsPreset::Clean
            });
            project.mixer.echo.time = if up {
                EchoTime::Sixteenth
            } else {
                EchoTime::Quarter
            };
            let space = if up { Space::Room } else { Space::Hall };
            project.mixer.reverb = space.reverb(0.0);
            // Sometimes two edits arrive before anything is heard, and
            // sometimes one arrives in the middle of the previous change.
            sequencer.update(plan(&project, None));
            sequencer.update(plan(&project, None));
            let frames = if turn % 3 == 0 { 100 } else { 700 };
            sound.extend(play_more(&mut sequencer, frames, 64));
        }
        // The equalizer of the voice makes the sound brighter by itself.
        assert!(
            steepest(&sound) < usual * 2.0,
            "{} {usual}",
            steepest(&sound)
        );
    }

    #[test]
    fn it_never_goes_over_the_maximum_and_says_how_loud_it_was() {
        let mut sequencer = Sequencer::new(plan(&wet_project(), None), 0, None);
        let mut out = vec![0.0; 2 * 130_000];
        sequencer.render(&mut out);
        let peak = out.iter().fold(0.0_f32, |max, s| max.max(s.abs()));
        assert!(peak < 0.991 && peak > 0.9, "{peak}");

        let levels = sequencer.take_levels();
        assert_eq!(levels.master.left.max(levels.master.right), peak);
        assert!(levels.master.reduction > 1.0 && levels.tracks[&1].left > 1.0);
        assert!(levels.tracks[&1].reduction > 1.0);
        assert!(levels.echo.left > 0.0 && levels.reverb.right > 0.0);
        assert_eq!(sequencer.take_levels(), Levels::default());
    }

    #[test]
    fn the_end_waits_for_the_echo_and_the_reverb() {
        let dry = with_bpm(9_000, testing::RATE);
        let length = |project: &Project| plan(project, None).mix.length();
        let wet = wet_project();
        assert!(length(&wet) > length(&dry) + 48_000);

        let mut sequencer = Sequencer::new(plan(&wet, None), 0, None);
        play_more(&mut sequencer, length(&wet) as usize, 1024);
        let rest = play_more(&mut sequencer, 48_000, 1024);
        assert!(rest.iter().all(|sample| sample.abs() < 0.001));
    }
}
