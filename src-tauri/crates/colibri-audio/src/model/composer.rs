//! Writes music in a project with code, measuring everything in bars. The demos
//! and the assistant use it.
//!
//! It only makes edits, as the interface does, so whatever it writes can be
//! changed by hand later.

use crate::files::source::Sources;
use crate::model::edit::{Edit, NewInstrument, Step};
use crate::model::effects::{EffectsPreset, Send};
use crate::model::guitar::Guitar;
use crate::model::instrument::{DrumPreset, DrumSound};
use crate::model::notation;
use crate::model::pattern::{self, PatternId, PatternKind};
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

    /// One character per sixteenth: `X` strong, `x` normal, `o` soft, `g`
    /// almost nothing, and from `2` to `4` a roll of that many hits. Spaces only help to count.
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
                let velocity = match mark {
                    '2'..='4' => 92,
                    'X' => 120,
                    'x' => 92,
                    'o' => 50,
                    'g' => 24,
                    _ => 0,
                };
                steps.push(Step {
                    sound,
                    step,
                    velocity,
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
        self.edit(Edit::AddPattern {
            kind: PatternKind::Chords,
            name: name.into(),
        })?;
        let pattern = last(&self.project.patterns, |pattern| pattern.id)?;
        let mut bars = 0;
        let mut placed = Vec::new();
        for &(root, kind, length) in chords {
            placed.push(PlacedChord {
                start: self.bar(bars + 1),
                chord: Chord { root, kind },
            });
            bars += length;
        }
        let name = name.into();
        self.edit(Edit::RenamePattern { pattern, name })?;
        self.edit(Edit::SetPatternBars {
            pattern,
            bars: bars as u32,
        })?;
        let strumming = Strumming {
            chords: placed,
            strokes: strokes.to_vec(),
            capo: 0,
        };
        self.edit(Edit::SetStrumming { pattern, strumming })?;
        Ok(pattern)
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
