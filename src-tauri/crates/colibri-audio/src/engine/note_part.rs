//! The notes of a melodic track, each one on its exact sample.
//!
//! A sounding note has memory, so it lives outside the mix, in [`Voices`]. It
//! is only a shortcut: a note without its voice starts over and catches up in
//! silence, and the result is the same. That is why the position still decides
//! the sound, whatever the size of the blocks.

use std::ops::Range;

use crate::engine::span::Span;
use crate::engine::strum::{Pluck, plucks};
use crate::instruments::melodic::{Melodic, Tone, Voice};
use crate::model::pattern::{MAX_PITCH, MAX_VELOCITY, Pattern};
use crate::model::project::{PatternClip, Project};
use crate::model::tempo::{Clock, Tempo};

/// Entry ramp of a note when playback begins in the middle of it.
const ENTRY_SECONDS: f32 = 0.005;

pub struct NotePart {
    clock: Clock,
    /// In order of start.
    notes: Vec<Note>,
    /// Ticks after which everything repeats, forever.
    cycle: Option<u64>,
    /// The longest a note can sound, in samples.
    longest: u64,
}

struct Note {
    ticks: Range<u64>,
    pitch: u8,
    tone: Tone,
}

/// Notes that are sounding, from one block to the next.
#[derive(Clone, Default)]
pub struct Voices {
    list: Vec<Sounding>,
    scratch: Vec<[f32; 2]>,
}

#[derive(Clone)]
struct Sounding {
    tone: Tone,
    start: u64,
    held: u64,
    voice: Voice,
    /// Used by the current block. The others are forgotten when it ends.
    used: bool,
}

impl Voices {
    pub fn begin_block(&mut self) {
        for sounding in &mut self.list {
            sounding.used = false;
        }
    }

    pub fn end_block(&mut self) {
        self.list.retain(|sounding| sounding.used);
    }

    /// The voice of a note, exactly at `age`. Notes that did not change with an
    /// edit find the one they had.
    fn at(&mut self, tone: &Tone, start: u64, held: u64, age: u64) -> &mut Sounding {
        let known = self.list.iter().position(|sounding| {
            !sounding.used
                && (sounding.start, sounding.held) == (start, held)
                && sounding.voice.age() == age
                && sounding.tone == *tone
        });
        let index = known.unwrap_or_else(|| {
            self.list.push(Sounding {
                tone: *tone,
                start,
                held,
                voice: Voice::at(tone, held, age),
                used: true,
            });
            self.list.len() - 1
        });
        let sounding = &mut self.list[index];
        sounding.used = true;
        sounding
    }
}

impl NotePart {
    /// The clips of a track.
    pub fn from_clips(project: &Project, clips: &[PatternClip], instrument: Melodic) -> Self {
        let mut notes = Vec::new();
        for clip in clips {
            if let Ok(pattern) = project.pattern(clip.pattern) {
                add_clip(&mut notes, clip, pattern, project, instrument);
            }
        }
        Self::new(notes, None, project.clock())
    }

    /// One pattern that never stops repeating.
    pub fn repeating(project: &Project, pattern: &Pattern, instrument: Melodic) -> Self {
        let cycle = pattern.length(project.tempo);
        let clip = PatternClip {
            id: 0,
            pattern: pattern.id,
            start: 0,
            offset: 0,
            length: cycle,
        };
        let mut notes = Vec::new();
        add_clip(&mut notes, &clip, pattern, project, instrument);
        Self::new(notes, Some(cycle), project.clock())
    }

    fn new(mut notes: Vec<Note>, cycle: Option<u64>, clock: Clock) -> Self {
        notes.sort_by_key(|note| note.ticks.start);
        release_repeated(&mut notes, cycle);
        glide(&mut notes, cycle);
        // Counted from the beginning, so a note is always the same take.
        let mut takes = [0; MAX_PITCH as usize + 1];
        for note in &mut notes {
            if let Some(take) = takes.get_mut(usize::from(note.pitch)) {
                note.tone = note.tone.taken(*take);
                *take += 1;
            }
        }
        let longest = notes.iter().map(|note| {
            // One more on each side, for the rounding of a repetition.
            let held = clock.samples(note.ticks.end - note.ticks.start) + 2;
            note.tone.length(held)
        });
        Self {
            longest: longest.max().unwrap_or(0),
            clock,
            notes,
            cycle,
        }
    }

    /// First sample where everything is silent again.
    pub fn end(&self) -> u64 {
        let ends = self.notes.iter().map(|note| {
            let (start, held) = self.samples(note, 0);
            start + note.tone.length(held)
        });
        ends.max().unwrap_or(0)
    }

    /// Start and held length of a note.
    fn samples(&self, note: &Note, shift: u64) -> (u64, u64) {
        let start = self.clock.samples(note.ticks.start + shift);
        let end = self.clock.samples(note.ticks.end + shift);
        (start, end - start)
    }

    /// Adds the part to interleaved stereo.
    pub fn render(&self, position: u64, span: Span, voices: &mut Voices, out: &mut [f32]) {
        let end = position + (out.len() / 2) as u64;
        let entry = self.clock.sample_rate as f32 * ENTRY_SECONDS;
        let mut scratch = std::mem::take(&mut voices.scratch);
        for repeat in self.repeats(position, end) {
            let shift = repeat * self.cycle.unwrap_or(0);
            // Only what may still be sounding, or begins, inside the block. One
            // extra tick on each side forgives the rounding.
            let from = self.clock.ticks(position.saturating_sub(self.longest));
            let from = from.saturating_sub(shift + 1);
            let first = self.notes.partition_point(|note| note.ticks.start < from);

            for note in &self.notes[first..] {
                let (start, held) = self.samples(note, shift);
                if start >= end || start >= span.until {
                    break;
                }
                let last = (start + note.tone.length(held)).min(end);
                // A held note enters with playback; its last echo does not.
                let interrupted = start < span.since;
                if last <= position || (interrupted && start + held <= span.since) {
                    continue;
                }
                let from = start.max(position);
                scratch.resize((last - from) as usize, [0.0; 2]);
                let sounding = voices.at(&note.tone, start, held, from - start);
                sounding.voice.render(&note.tone, held, &mut scratch);

                let frames = &mut out[(from - position) as usize * 2..];
                for (at, (frame, sample)) in (from..).zip(frames.chunks_mut(2).zip(&scratch)) {
                    let gain = if interrupted {
                        (at.saturating_sub(span.since) as f32 / entry).min(1.0)
                    } else {
                        1.0
                    };
                    frame[0] += sample[0] * gain;
                    frame[1] += sample[1] * gain;
                }
            }
        }
        voices.scratch = scratch;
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

/// Repeats the pattern until the clip is full. The clip decides which notes
/// begin; each one keeps its length, so dividing a clip changes nothing.
fn add_clip(
    notes: &mut Vec<Note>,
    clip: &PatternClip,
    pattern: &Pattern,
    project: &Project,
    instrument: Melodic,
) {
    let tempo: Tempo = project.tempo;
    let cycle = pattern.length(tempo);
    let window = clip.offset..clip.offset + clip.length;
    let written = pattern.notes.iter().map(|note| Pluck {
        start: note.start,
        end: note.start + note.length,
        pitch: note.pitch,
        velocity: f32::from(note.velocity) / f32::from(MAX_VELOCITY),
        muted: false,
    });
    let written: Vec<_> = written.chain(plucks(pattern, project.clock())).collect();
    for repeat in window.start / cycle..window.end.div_ceil(cycle) {
        for note in &written {
            let begin = repeat * cycle;
            let start = begin + pattern.swung(note.start);
            // Notes beyond the end wait there, hidden, in case the pattern or
            // the bar gets longer again.
            if note.start >= cycle || !window.contains(&start) {
                continue;
            }
            let end = begin + pattern.swung(note.end);
            let at = |tick: u64| clip.start + tick - clip.offset;
            let instrument = if note.muted {
                instrument.muted()
            } else {
                instrument
            };
            notes.push(Note {
                ticks: at(start)..at(end.max(start + 1)),
                pitch: note.pitch,
                tone: instrument.tone(note.pitch, note.velocity, project.sample_rate),
            });
        }
    }
}

/// Like the key of a piano: to play a note again it has to be released first.
fn release_repeated(notes: &mut [Note], cycle: Option<u64>) {
    for index in 0..notes.len() {
        let Note { ticks, pitch, .. } = &notes[index];
        let (start, pitch) = (ticks.start, *pitch);
        let same = |other: &&Note| other.pitch == pitch;
        let later = notes[index + 1..].iter().filter(same);
        let next = later.map(|note| note.ticks.start).find(|at| *at > start);
        // When everything repeats, the first ones come after the last ones.
        let next = next.or_else(|| {
            let first = notes.iter().find(same)?;
            Some(first.ticks.start + cycle?)
        });
        if let Some(next) = next {
            let ticks = &mut notes[index].ticks;
            ticks.end = ticks.end.min(next);
        }
    }
}

/// In an instrument that glides, a note that touches the next one becomes it.
fn glide(notes: &mut [Note], cycle: Option<u64>) {
    if !notes.first().is_some_and(|note| note.tone.glides()) {
        return;
    }
    let mut previous: Option<Range<usize>> = None;
    // The first ones come after the last ones when everything repeats.
    if let (Some(cycle), Some(last)) = (cycle, notes.last()) {
        let touches = last.ticks.end >= cycle + notes[0].ticks.start;
        if touches && last.ticks.start > notes[0].ticks.start {
            let origin = f32::from(last.pitch) - f32::from(notes[0].pitch);
            notes[0].tone = notes[0].tone.coming_from(origin);
        }
    }
    let mut index = 0;
    while index < notes.len() {
        // Those that begin together do not come from each other.
        let start = notes[index].ticks.start;
        let count = notes[index..]
            .iter()
            .take_while(|note| note.ticks.start == start)
            .count();
        let group = index..index + count;
        for before in previous.into_iter().flatten() {
            if notes[before].ticks.end < start {
                continue;
            }
            notes[before].ticks.end = start;
            let from = f32::from(notes[before].pitch);
            for note in &mut notes[group.clone()] {
                note.tone = note.tone.coming_from(from - f32::from(note.pitch));
            }
        }
        index = group.end;
        previous = Some(group);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::mix::Mix;
    use crate::model::edit::Edit;
    use crate::model::edit::NewInstrument;
    use crate::model::guitar::GuitarPreset;
    use crate::model::strumming::{Chord, ChordKind, PlacedChord, Stroke, Strumming};
    use crate::model::synth::SynthPreset;
    use crate::studio::Studio;
    use crate::testing;

    /// Two bars at 90 BPM and what rings afterwards.
    const FRAMES: usize = 256_000 + 72_000;

    fn render(project: &Project, size: usize) -> Vec<f32> {
        let mix = Mix::new(project, &testing::bank());
        let mut voices = Voices::default();
        let mut out = vec![0.0; FRAMES * 2];
        for (index, block) in out.chunks_mut(size * 2).enumerate() {
            testing::render(&mix, (index * size) as u64, &mut voices, block);
        }
        out
    }

    #[test]
    fn asking_for_any_place_gives_the_same_sound() {
        let project = testing::synth_project(SynthPreset::Pad);
        let whole = render(&project, 512);
        let mix = Mix::new(&project, &testing::bank());
        assert!(whole.iter().any(|sample| sample.abs() > 0.05));

        // Without voices, as when the playhead jumps.
        for position in [0, 7_001, 127_900, 200_000, 300_000] {
            let mut out = vec![0.0; 2 * 300];
            testing::render(&mix, position as u64, &mut Voices::default(), &mut out);
            assert!(out == whole[position * 2..][..600], "at {position}");
        }
    }

    #[test]
    fn dividing_a_clip_inside_a_note_changes_nothing() {
        let project = testing::synth_project(SynthPreset::Pad);
        let whole = render(&project, 512);
        for at in [60_000, 128_000, 190_001] {
            let mut split = project.clone();
            Edit::SplitClip { clip: 1, at }
                .apply(&mut split, &testing::sources())
                .unwrap();
            assert_eq!(split.tracks[0].pattern_clips().len(), 2);
            assert!(render(&split, 512) == whole, "cut at {at}");
        }
    }

    #[test]
    fn a_repeated_guitar_note_is_another_take_wherever_playback_begins() {
        let guitar = Melodic::Guitar(GuitarPreset::Steel.guitar());
        guitar.prepare().unwrap();
        let mut project = testing::synth_project(SynthPreset::Organ);
        Edit::SetGuitarPreset {
            track: 1,
            preset: GuitarPreset::Steel,
        }
        .apply(&mut project, &testing::sources())
        .unwrap();
        let part = NotePart::from_clips(&project, project.tracks[0].pattern_clips(), guitar);
        let high: Vec<_> = part.notes.iter().filter(|note| note.pitch == 81).collect();
        assert!(high[1].tone == high[0].tone.taken(1));

        let whole = render(&project, 512);
        assert!(whole.iter().any(|sample| sample.abs() > 0.05));
        assert!(render(&project, 64) == whole);
        let mut split = project.clone();
        Edit::SplitClip {
            clip: 1,
            at: 60_000,
        }
        .apply(&mut split, &testing::sources())
        .unwrap();
        assert!(render(&split, 512) == whole);
    }

    #[test]
    fn chords_sound_the_same_whatever_the_blocks_and_the_cuts() {
        let mut project = testing::synth_project(SynthPreset::Organ);
        let sources = testing::sources();
        let chord = |start, root| PlacedChord {
            start,
            chord: Chord {
                root,
                kind: ChordKind::Major,
            },
        };
        let mut strumming = Strumming {
            chords: vec![chord(0, 0), chord(3_840, 7)],
            ..Strumming::default()
        };
        strumming.strokes[10] = Stroke::Muted;
        Studio::prepare(&testing::new_track(NewInstrument::Chords)).unwrap();
        for edit in [
            testing::new_track(NewInstrument::Chords),
            Edit::DeleteTrack { track: 1 },
            Edit::SetStrumming {
                pattern: 2,
                strumming,
            },
            Edit::SetSwing {
                pattern: 2,
                swing: 40,
            },
            Edit::AddPatternClip {
                track: 2,
                pattern: 2,
                start: 0,
            },
        ] {
            edit.apply(&mut project, &sources).unwrap();
        }
        let whole = render(&project, 512);
        assert!(whole.iter().any(|sample| sample.abs() > 0.05));
        assert!(render(&project, 64) == whole);
        assert!(render(&project, 1_024) == whole);
        // In the middle of a strum, when only some strings have sounded.
        let clip = project.tracks[0].pattern_clips()[0].id;
        let at = project.clock().samples(3_840 + 20);
        Edit::SplitClip { clip, at }
            .apply(&mut project, &sources)
            .unwrap();
        assert!(render(&project, 512) == whole);
    }

    #[test]
    fn the_same_key_is_released_before_playing_it_again() {
        let project = testing::synth_project(SynthPreset::Organ);
        let clips = project.tracks[0].pattern_clips();
        let part =
            NotePart::from_clips(&project, clips, Melodic::Synth(SynthPreset::Organ.synth()));
        let high = |note: &&Note| note.pitch == 81;
        let ticks: Vec<_> = part
            .notes
            .iter()
            .filter(high)
            .map(|n| n.ticks.clone())
            .collect();
        assert_eq!(ticks, [480..960, 960..1440]);
    }

    #[test]
    fn notes_that_touch_become_the_next_one() {
        let mut project = testing::synth_project(SynthPreset::Voice);
        let note = |start, length, pitch| crate::model::pattern::Note {
            start,
            length,
            pitch,
            velocity: 100,
        };
        // The second begins inside the first; the third, after a silence.
        project.patterns[0].notes =
            vec![note(0, 960, 59), note(480, 480, 66), note(1_440, 480, 61)];
        let part = |preset: SynthPreset| {
            let clips = project.tracks[0].pattern_clips();
            NotePart::from_clips(&project, clips, Melodic::Synth(preset.synth()))
        };

        let voice = Melodic::Synth(SynthPreset::Voice.synth());
        let tone = |pitch| voice.tone(pitch, 100.0 / 127.0, 48_000);
        let voice = part(SynthPreset::Voice);
        assert_eq!(voice.notes[0].ticks, 0..480);
        assert!(voice.notes[0].tone == tone(59));
        assert!(voice.notes[1].tone == tone(66).coming_from(-7.0));
        assert!(voice.notes[2].tone == tone(61));

        // Without it, notes can sound together.
        let organ = part(SynthPreset::Organ);
        assert_eq!(organ.notes[0].ticks, 0..960);
    }

    #[test]
    fn a_repeated_pattern_sounds_like_a_long_clip() {
        let mut project = testing::synth_project(SynthPreset::Pad);
        // A note that is still held when the pattern begins again.
        project.patterns[0].notes[3].length = 4_800;
        let bank = testing::bank();
        let forever = Mix::of_pattern(&project, 1, 1, &bank).unwrap();
        project.tracks[0].pattern_clips_mut().unwrap()[0].length = 100 * 3840;
        let long = Mix::new(&project, &bank);

        for position in [0, 255_990, 256_000 * 30 + 77] {
            let (mut a, mut b) = (vec![0.0; 2_000], vec![0.0; 2_000]);
            testing::render(&forever, position, &mut Voices::default(), &mut a);
            testing::render(&long, position, &mut Voices::default(), &mut b);
            assert!(a.iter().any(|sample| *sample != 0.0));
            assert!(a == b, "at {position}");
        }
    }

    #[test]
    fn finished_voices_are_forgotten() {
        let project = testing::synth_project(SynthPreset::Organ);
        let mix = Mix::new(&project, &testing::bank());
        let mut voices = Voices::default();
        let mut out = vec![0.0; 512];
        testing::render(&mix, 200_000, &mut voices, &mut out);
        assert_eq!(voices.list.len(), 2);
        testing::render(&mix, mix.length(), &mut voices, &mut out);
        assert!(voices.list.is_empty());
        assert!(out.iter().all(|sample| *sample == 0.0));
    }
}
