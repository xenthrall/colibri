//! Writes music in a project with code, measuring everything in bars. The demos
//! and the assistant use it.
//!
//! It uses the same edits as the interface almost always, so whatever it writes
//! can be changed by hand later.

use crate::files::source::Sources;
use crate::model::edit::{Edit, NewInstrument, Step};
use crate::model::effects::{EffectsPreset, Send};
use crate::model::guitar::Guitar;
use crate::model::instrument::{DrumPreset, DrumSound, Instrument};
use crate::model::notation;
use crate::model::pattern::{self, Pattern, PatternId, PatternKind};
use crate::model::piano::Piano;
use crate::model::project::{Project, TrackId};
use crate::model::strumming::{Chord, ChordKind, PlacedChord, Stroke, Strumming};
use crate::model::synth::Synth;
use crate::model::tempo::{LoopRegion, TICKS_PER_STEP};
use crate::{Error, Result};

/// Until the pattern is written, which gives it its name.
const UNNAMED: &str = "Sin nombre";

pub struct Composer {
    project: Project,
    /// The first pattern that is not from before.
    first_pattern: PatternId,
}

impl Composer {
    /// Adds to a project without touching what it already has.
    pub fn new(project: Project) -> Self {
        Self {
            first_pattern: project.next_pattern_id(),
            project,
        }
    }

    pub fn project(&self) -> &Project {
        &self.project
    }

    pub fn finish(self) -> Project {
        self.project
    }

    pub fn edit(&mut self, edit: Edit) -> Result<()> {
        // Nothing written with code uses recordings.
        edit.apply(&mut self.project, &Sources::new())
    }

    pub fn set_tempo(&mut self, bpm: u32, beats: u32) -> Result<()> {
        self.edit(Edit::SetBpm {
            centi_bpm: bpm.saturating_mul(100),
        })?;
        self.edit(Edit::SetSignature {
            beats,
            beat_unit: 4,
        })
    }

    /// An empty track with the effects of a voice, ready to record.
    pub fn voice_track(&mut self) -> Result<TrackId> {
        self.edit(Edit::AddTrack { name: "Voz".into() })?;
        let track = self.set_up_track("Tu voz", 0.0, 0.0)?;
        self.effects(track, EffectsPreset::Voice, 0.2, 0.3)?;
        Ok(track)
    }

    pub fn drum_track(
        &mut self,
        name: &str,
        preset: DrumPreset,
        humanize: f32,
        db: f32,
    ) -> Result<TrackId> {
        self.add_instrument(NewInstrument::Drums, name)?;
        let track = self.set_up_track(name, db, 0.0)?;
        self.edit(Edit::SetDrumPreset { track, preset })?;
        let amount = humanize;
        self.edit(Edit::SetHumanize { track, amount })?;
        Ok(track)
    }

    pub fn piano_track(&mut self, name: &str, piano: Piano, db: f32, pan: f32) -> Result<TrackId> {
        self.add_instrument(NewInstrument::Piano, name)?;
        let track = self.set_up_track(name, db, pan)?;
        let preset = piano.preset;
        self.edit(Edit::SetPianoPreset { track, preset })?;
        self.edit(Edit::SetPiano { track, piano })?;
        Ok(track)
    }

    pub fn guitar_track(
        &mut self,
        name: &str,
        guitar: Guitar,
        db: f32,
        pan: f32,
    ) -> Result<TrackId> {
        self.add_instrument(NewInstrument::Guitar, name)?;
        let track = self.set_up_track(name, db, pan)?;
        let preset = guitar.preset;
        self.edit(Edit::SetGuitarPreset { track, preset })?;
        self.edit(Edit::SetGuitar { track, guitar })?;
        Ok(track)
    }

    pub fn synth_track(&mut self, name: &str, synth: Synth, db: f32, pan: f32) -> Result<TrackId> {
        self.add_instrument(NewInstrument::Synth, name)?;
        let track = self.set_up_track(name, db, pan)?;
        let preset = synth.preset;
        self.edit(Edit::SetSynthPreset { track, preset })?;
        self.edit(Edit::SetSynth { track, synth })?;
        Ok(track)
    }

    fn add_instrument(&mut self, instrument: NewInstrument, name: &str) -> Result<()> {
        self.edit(Edit::AddInstrumentTrack {
            instrument,
            name: name.into(),
            pattern: UNNAMED.into(),
        })
    }

    fn set_up_track(&mut self, name: &str, db: f32, pan: f32) -> Result<TrackId> {
        let track = last(&self.project.tracks, |track| track.id)?;
        let name = name.into();
        self.edit(Edit::RenameTrack { track, name })?;
        self.edit(Edit::SetVolume { track, db })?;
        self.edit(Edit::SetPan { track, pan })?;
        Ok(track)
    }

    /// Where the equalizer and the compressor start from, and how much goes to
    /// the shared echo and reverb, from 0 to 1.
    pub fn effects(
        &mut self,
        track: TrackId,
        preset: EffectsPreset,
        echo: f32,
        reverb: f32,
    ) -> Result<()> {
        self.edit(Edit::SetEffectsPreset { track, preset })?;
        for (send, amount) in [(Send::Echo, echo), (Send::Reverb, reverb)] {
            self.edit(Edit::SetSend {
                track,
                send,
                amount,
            })?;
        }
        Ok(())
    }

    /// One character per sixteenth (see [`notation::velocity`]). Spaces only
    /// help to count.
    pub fn pattern(
        &mut self,
        name: &str,
        bars: u32,
        swing: u8,
        rows: &[(DrumSound, &str)],
    ) -> Result<PatternId> {
        let pattern = self.empty_pattern(PatternKind::Drums)?;
        let mut steps = Vec::new();
        for &(sound, row) in rows {
            let marks: Vec<_> = row.chars().filter(|mark| *mark != ' ').collect();
            let expected = u64::from(bars) * self.steps_per_bar();
            if marks.len() as u64 != expected {
                let written = marks.len();
                return Err(wrong(format!(
                    "{sound:?} has {written} steps and must have {expected}"
                )));
            }
            for (step, mark) in (0..).zip(marks) {
                steps.push(Step {
                    sound,
                    step,
                    velocity: notation::velocity(mark),
                    hits: mark.to_digit(10).unwrap_or(1) as u8,
                });
            }
        }
        let name = name.into();
        self.edit(Edit::RenamePattern { pattern, name })?;
        self.edit(Edit::SetPatternBars { pattern, bars })?;
        self.edit(Edit::SetSwing { pattern, swing })?;
        self.edit(Edit::SetSteps { pattern, steps })?;
        Ok(pattern)
    }

    /// A melody written as text (see [`notation`]). `velocity` is the one of
    /// the notes on the beat: the rest are a little softer, and no two in a row
    /// are the same.
    pub fn melody(&mut self, name: &str, velocity: u8, melody: &str) -> Result<PatternId> {
        let pattern = self.empty_pattern(PatternKind::Melody)?;
        let (written, length) = notation::parse(melody)?;
        let bar = self.steps_per_bar();
        notation::check_bars(melody, bar)?;
        let notes = written.iter().map(|note| pattern::Note {
            start: note.start * TICKS_PER_STEP,
            length: note.length * TICKS_PER_STEP,
            pitch: note.pitch,
            velocity: {
                let accent = if note.start.is_multiple_of(4) { 0 } else { 14 };
                velocity - accent - (note.start * 5 + u64::from(note.pitch) * 3) as u8 % 9
            },
        });
        let notes = notes.collect();
        let (name, bars) = (name.into(), (length / bar) as u32);
        self.edit(Edit::RenamePattern { pattern, name })?;
        self.edit(Edit::SetPatternBars { pattern, bars })?;
        self.edit(Edit::SetNotes {
            pattern,
            notes,
            continuous: false,
        })?;
        Ok(pattern)
    }

    /// Chords, each one with its bars, and what the right hand does in a bar.
    pub fn strums(
        &mut self,
        name: &str,
        chords: &[(u8, ChordKind, u64)],
        strokes: [Stroke; 16],
    ) -> Result<PatternId> {
        let mut bars = 0;
        let mut placed = Vec::new();
        for &(root, kind, length) in chords {
            placed.push(PlacedChord {
                start: self.bar(bars + 1),
                chord: Chord { root, kind },
            });
            bars += length;
        }
        let strumming = Strumming {
            chords: placed,
            strokes: strokes.to_vec(),
            capo: 0,
        };
        self.chords(name, bars as u32, strumming)
    }

    pub fn chords(&mut self, name: &str, bars: u32, strumming: Strumming) -> Result<PatternId> {
        self.edit(Edit::AddPattern {
            kind: PatternKind::Chords,
            name: name.into(),
        })?;
        let pattern = last(&self.project.patterns, |pattern| pattern.id)?;
        self.edit(Edit::SetPatternBars { pattern, bars })?;
        self.edit(Edit::SetStrumming { pattern, strumming })?;
        Ok(pattern)
    }

    /// The notes that were already in `from` are played as they were: text says
    /// neither how strong each one was nor how far from its sixteenth. Without
    /// `strengths`, how strong they are is new.
    pub fn keep_feel(&mut self, pattern: PatternId, from: &Pattern, strengths: bool) -> Result<()> {
        let pattern = self.project.pattern_mut(pattern)?;
        let rhythm = pattern.kind == PatternKind::Drums;
        if !rhythm {
            pattern.swing = from.swing;
        }
        if let (Some(new), Some(old)) = (&mut pattern.strumming, &from.strumming) {
            new.capo = old.capo;
        }
        for note in &mut pattern.notes {
            let away = |old: &pattern::Note| old.start.abs_diff(note.start);
            let same = from.notes.iter().filter(|old| old.pitch == note.pitch);
            let Some(old) = same.min_by_key(|old| away(old)) else {
                continue;
            };
            // Of a hit that is not in a roll, the text does say how strong it is.
            let another_strength = rhythm
                && note.length == TICKS_PER_STEP
                && notation::mark(old.velocity) != notation::mark(note.velocity);
            if notation::steps(old.start) != notation::steps(note.start) || another_strength {
                continue;
            }
            note.start = old.start;
            if strengths {
                note.velocity = old.velocity;
            }
            if notation::steps(old.length).max(1) == notation::steps(note.length).max(1) {
                note.length = old.length;
            }
        }
        pattern.notes.sort_by_key(|note| (note.start, note.pitch));
        Ok(())
    }

    /// Puts what is in `new` where the track played `old`. The other tracks
    /// that share it go on as they were.
    pub fn replace_pattern(
        &mut self,
        track: TrackId,
        old: PatternId,
        new: PatternId,
    ) -> Result<()> {
        let mut others = self.project.tracks.iter().filter(|other| other.id != track);
        let shared = others.any(|other| other.pattern_clips().iter().any(|c| c.pattern == old));
        if shared {
            let clips = self.project.track_mut(track)?.pattern_clips_mut()?;
            for clip in clips.iter_mut().filter(|clip| clip.pattern == old) {
                clip.pattern = new;
            }
            return Ok(());
        }
        let written = self.project.pattern(new)?.clone();
        *self.project.pattern_mut(old)? = Pattern { id: old, ..written };
        self.edit(Edit::DeletePattern { pattern: new })
    }

    /// Another sound for what the track plays, which has to be of the same kind.
    pub fn set_instrument(&mut self, track: TrackId, instrument: Instrument) -> Result<()> {
        let current = self.project.track_mut(track)?.instrument_mut()?;
        match (
            instrument.plays(PatternKind::Drums),
            current.plays(PatternKind::Drums),
        ) {
            (true, false) => return Err(Error::PatternNeedsMelodicTrack),
            (false, true) => return Err(Error::PatternNeedsDrums),
            _ => *current = instrument,
        }
        Ok(())
    }

    /// Every note, every chord and the key go up or down together. Rhythms stay.
    pub fn transpose(&mut self, semitones: i8) -> Result<()> {
        let root = |root: u8| (i16::from(root) + i16::from(semitones)).rem_euclid(12) as u8;
        for pattern in &mut self.project.patterns {
            if pattern.kind == PatternKind::Drums {
                continue;
            }
            for note in &mut pattern.notes {
                let pitch = note.pitch.checked_add_signed(semitones);
                let pitch = pitch.filter(|pitch| *pitch <= pattern::MAX_PITCH);
                note.pitch = pitch.ok_or(Error::NoteOutside)?;
            }
            for placed in pattern.strumming.iter_mut().flat_map(|s| &mut s.chords) {
                placed.chord.root = root(placed.chord.root);
            }
        }
        if let Some(key) = &mut self.project.key {
            key.root = root(key.root);
        }
        Ok(())
    }

    /// Leaves some bars of a track in silence. What is before and after sounds
    /// the same.
    pub fn clear(&mut self, track: TrackId, bar: u64, bars: u64) -> Result<()> {
        let (from, to) = (self.bar(bar), self.bar(bar + bars));
        for edge in [from, to] {
            let clips = self.project.track(track)?.pattern_clips();
            let crossing = clips.iter().filter(|c| c.start < edge && edge < c.end());
            let crossing: Vec<_> = crossing.map(|clip| clip.id).collect();
            let at = self.project.clock().samples(edge);
            for clip in crossing {
                self.edit(Edit::SplitClip { clip, at })?;
            }
        }
        let clips = self.project.track_mut(track)?.pattern_clips_mut()?;
        clips.retain(|clip| clip.end() <= from || to <= clip.start);
        Ok(())
    }

    /// The one that a new instrument brings, or another if it is in use.
    fn empty_pattern(&mut self, kind: PatternKind) -> Result<PatternId> {
        let patterns = &self.project.patterns;
        let unused = patterns.iter().find(|pattern| {
            pattern.id >= self.first_pattern && pattern.kind == kind && pattern.notes.is_empty()
        });
        if let Some(pattern) = unused {
            return Ok(pattern.id);
        }
        self.edit(Edit::AddPattern {
            kind,
            name: UNNAMED.into(),
        })?;
        last(&self.project.patterns, |pattern| pattern.id)
    }

    /// Repeats a pattern from a bar, during a number of bars.
    pub fn repeat(
        &mut self,
        track: TrackId,
        pattern: PatternId,
        bar: u64,
        bars: u64,
    ) -> Result<()> {
        self.edit(Edit::AddPatternClip {
            track,
            pattern,
            start: self.bar(bar),
        })?;
        let clip = last(self.project.track(track)?.pattern_clips(), |c| c.id)?;
        self.edit(Edit::TrimPatternEnd {
            clip,
            to: self.bar(bar + bars),
        })
    }

    /// Leaves the loop marked over the best part, but turned off.
    pub fn mark_loop(&mut self, bar: u64, bars: u64) -> Result<()> {
        let region = LoopRegion {
            enabled: false,
            start: self.bar(bar),
            end: self.bar(bar + bars),
        };
        self.edit(Edit::SetLoop { region })
    }

    pub fn steps_per_bar(&self) -> u64 {
        self.project.tempo.ticks_per_bar() / TICKS_PER_STEP
    }

    /// First tick of a bar, counted from 1.
    fn bar(&self, bar: u64) -> u64 {
        (bar - 1) * self.project.tempo.ticks_per_bar()
    }
}

fn wrong(detail: String) -> Error {
    Error::WrongNotation { detail }
}

fn last<T, Id>(items: &[T], id: impl Fn(&T) -> Id) -> Result<Id> {
    items.last().map(id).ok_or(Error::UnknownClip)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::synth::SynthPreset;
    use crate::testing;

    const BAR: u64 = 3_840;

    /// A track with a pattern of a bar, during eight.
    fn song() -> (Composer, TrackId, PatternId) {
        let mut song = Composer::new(Project::new("Prueba".into(), 48_000));
        let bass = SynthPreset::Bass.synth();
        let track = song.synth_track("Bajo", bass, 0.0, 0.0).unwrap();
        let pattern = song.melody("a", 100, "A1:8 E2:8").unwrap();
        song.repeat(track, pattern, 1, 8).unwrap();
        (song, track, pattern)
    }

    #[test]
    fn some_bars_change_and_the_rest_stay() {
        let (mut song, track, _) = song();
        song.clear(track, 3, 2).unwrap();
        let clips = song.project().track(track).unwrap().pattern_clips();
        let places: Vec<_> = clips
            .iter()
            .map(|c| (c.start / BAR, c.end() / BAR))
            .collect();
        assert_eq!(places, [(0, 2), (4, 8)]);
        song.clear(track, 1, 400).unwrap();
        assert!(song.project().track(track).unwrap().is_empty());
    }

    #[test]
    fn a_pattern_is_replaced_only_in_its_track() {
        let (mut song, track, old) = song();
        let new = song.melody("b", 100, "C2:16").unwrap();
        song.replace_pattern(track, old, new).unwrap();
        assert_eq!(song.project().pattern(old).unwrap().name, "b");
        assert!(song.project().pattern(new).is_err());

        let synth = SynthPreset::Pad.synth();
        let other = song.synth_track("Otra", synth, 0.0, 0.0).unwrap();
        song.repeat(other, old, 1, 1).unwrap();
        let new = song.melody("c", 100, "D2:16").unwrap();
        song.replace_pattern(track, old, new).unwrap();
        let plays = |id| song.project().track(id).unwrap().pattern_clips()[0].pattern;
        assert_eq!((plays(track), plays(other)), (new, old));
    }

    #[test]
    fn the_notes_that_stay_are_played_as_before() {
        let (mut song, _, old) = song();
        let mut from = song.project().pattern(old).unwrap().clone();
        from.notes[0].velocity = 33;
        from.notes[0].start = 20;
        let new = song.melody("b", 100, "A1:8 F2:8").unwrap();
        let before = song.project().pattern(new).unwrap().notes[1];
        song.keep_feel(new, &from, true).unwrap();
        let notes = &song.project().pattern(new).unwrap().notes;
        assert_eq!((notes[0].start, notes[0].velocity), (20, 33));
        assert_eq!(notes[1], before);
    }

    #[test]
    fn a_melody_never_ends_in_a_drum_machine() {
        let mut song = Composer::new(testing::drum_project());
        let track = song.project().tracks[0].id;
        let synth = Instrument::Synth(SynthPreset::Pad.synth());
        assert!(song.set_instrument(track, synth).is_err());
    }
}
