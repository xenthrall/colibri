//! Builds a project measuring everything in bars.

use std::path::Path;

use colibri_audio::files::session::{Session, import_file};
use colibri_audio::files::wav;
use colibri_audio::model::edit::{Edit, Step};
use colibri_audio::model::effects::{EffectsPreset, Send};
use colibri_audio::model::instrument::DrumSound;
use colibri_audio::model::pattern::{self, PatternId, PatternKind};
use colibri_audio::model::project::TrackId;
use colibri_audio::model::synth::SynthPreset;
use colibri_audio::model::tempo::{Clock, LoopRegion, TICKS_PER_STEP};
use colibri_audio::{Error, Result};

use crate::notes::{self, Note};
use crate::synth::{TAIL_SECONDS, Voice};

const SAMPLE_RATE: u32 = 48_000;
/// Every phrase is saved with this peak; the balance is made in the tracks.
const PHRASE_PEAK: f32 = 0.7;

pub struct Song {
    session: Session,
}

impl Song {
    pub fn new(folder: &Path, bpm: u32, beats: u32) -> Result<Self> {
        let session = Session::create(folder, SAMPLE_RATE)?;
        let mut song = Self { session };
        song.edit(Edit::SetBpm {
            centi_bpm: bpm * 100,
        })?;
        song.edit(Edit::SetSignature {
            beats,
            beat_unit: 4,
        })?;
        // The empty track of every new project is not needed.
        song.edit(Edit::DeleteTrack { track: 1 })?;
        Ok(song)
    }

    pub fn edit(&mut self, edit: Edit) -> Result<()> {
        self.session.edit(&edit)
    }

    pub fn audio_track(&mut self, name: &str, db: f32, pan: f32) -> Result<TrackId> {
        self.edit(Edit::AddTrack)?;
        self.set_up_track(name, db, pan)
    }

    pub fn drum_track(&mut self, db: f32) -> Result<TrackId> {
        self.edit(Edit::AddDrumTrack)?;
        self.set_up_track("Batería", db, 0.0)
    }

    pub fn synth_track(
        &mut self,
        name: &str,
        preset: SynthPreset,
        db: f32,
        pan: f32,
    ) -> Result<TrackId> {
        self.edit(Edit::AddSynthTrack)?;
        let track = self.set_up_track(name, db, pan)?;
        self.edit(Edit::SetSynthPreset { track, preset })?;
        Ok(track)
    }

    fn set_up_track(&mut self, name: &str, db: f32, pan: f32) -> Result<TrackId> {
        let track = last(&self.session.project().tracks, |track| track.id)?;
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

    /// Plays a melody and places it at the start of each bar, counted from 1.
    pub fn phrase(
        &mut self,
        track: TrackId,
        name: &str,
        voice: Voice,
        melody: &str,
        bars: &[u64],
    ) -> Result<()> {
        let clock = self.clock();
        let (notes, length) = notes::parse(melody);
        assert!(
            length.is_multiple_of(self.steps_per_bar()),
            "«{name}» no completa sus compases: dura {length} semicorcheas"
        );
        let samples = play(voice, &notes, length, clock);
        let rough = std::env::temp_dir().join(format!("colibri-demo-{}", std::process::id()));
        std::fs::create_dir_all(&rough).map_err(|error| Error::file("crear el audio", error))?;
        let file = rough.join(format!("{name}.wav"));
        let audio = wav::Audio {
            samples,
            channels: 2,
            sample_rate: SAMPLE_RATE,
        };
        wav::write(&file, &audio)?;
        let imported = import_file(&file, &self.session.audio_folder(), SAMPLE_RATE);
        let _ = std::fs::remove_dir_all(&rough);

        let starts: Vec<_> = bars
            .iter()
            .map(|bar| clock.samples(self.bar(*bar)))
            .collect();
        let (&first, others) = starts
            .split_first()
            .ok_or(Error::Invalid("Una frase necesita al menos un compás."))?;
        self.session.add_import(imported?, Some(track), first)?;
        let original = last(self.session.project().track(track)?.audio_clips(), |clip| {
            clip.id
        })?;
        // The other clips share the same audio file.
        for &timeline_start in others {
            self.edit(Edit::DuplicateClip { clip: original })?;
            let clips = self.session.project().track(track)?.audio_clips();
            let clip = last(clips, |clip| clip.id)?;
            self.edit(Edit::MoveClip {
                clip,
                track,
                timeline_start,
            })?;
        }
        Ok(())
    }

    /// One character per sixteenth: `X` strong, `x` normal, `o` soft, and from
    /// `2` to `4` a roll of that many hits. Spaces only help to count.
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
            assert_eq!(
                marks.len() as u32,
                bars * self.steps_per_bar(),
                "pasos de {sound:?} en «{name}»"
            );
            for (step, mark) in (0..).zip(marks) {
                let velocity = match mark {
                    '2'..='4' => 92,
                    'X' => 120,
                    'x' => 92,
                    'o' => 50,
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

    /// A melody for the synthesizer, written like the ones of `phrase`. The
    /// notes on the beat are a little stronger.
    pub fn melody(&mut self, name: &str, melody: &str) -> Result<PatternId> {
        let pattern = self.empty_pattern(PatternKind::Melody)?;
        let (written, length) = notes::parse(melody);
        assert!(
            length.is_multiple_of(self.steps_per_bar()),
            "«{name}» no completa sus compases: dura {length} semicorcheas"
        );
        let notes = written.iter().map(|note| pattern::Note {
            start: u64::from(note.start) * TICKS_PER_STEP,
            length: u64::from(note.length) * TICKS_PER_STEP,
            pitch: note.pitch,
            velocity: if note.start.is_multiple_of(4) {
                104
            } else {
                84
            },
        });
        let notes = notes.collect();
        let (name, bars) = (name.into(), length / self.steps_per_bar());
        self.edit(Edit::RenamePattern { pattern, name })?;
        self.edit(Edit::SetPatternBars { pattern, bars })?;
        self.edit(Edit::SetNotes {
            pattern,
            notes,
            continuous: false,
        })?;
        Ok(pattern)
    }

    /// The one that a new instrument brings, or another if it is in use.
    fn empty_pattern(&mut self, kind: PatternKind) -> Result<PatternId> {
        let patterns = &self.session.project().patterns;
        let unused = patterns
            .iter()
            .find(|pattern| pattern.kind == kind && pattern.notes.is_empty());
        if let Some(pattern) = unused {
            return Ok(pattern.id);
        }
        self.edit(Edit::AddPattern { kind })?;
        last(&self.session.project().patterns, |pattern| pattern.id)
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
        let clip = last(self.session.project().track(track)?.pattern_clips(), |c| {
            c.id
        })?;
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

    pub fn save(mut self) -> Result<()> {
        self.session.save()
    }

    fn clock(&self) -> Clock {
        self.session.project().clock()
    }

    fn steps_per_bar(&self) -> u32 {
        (self.session.project().tempo.ticks_per_bar() / TICKS_PER_STEP) as u32
    }

    /// First tick of a bar, counted from 1.
    fn bar(&self, bar: u64) -> u64 {
        (bar - 1) * self.session.project().tempo.ticks_per_bar()
    }
}

fn last<T, Id>(items: &[T], id: impl Fn(&T) -> Id) -> Result<Id> {
    items.last().map(id).ok_or(Error::UnknownClip)
}

fn play(voice: Voice, notes: &[Note], length: u32, clock: Clock) -> Vec<f32> {
    let at = |step: u32| clock.samples(u64::from(step) * TICKS_PER_STEP) as usize;
    let rate = clock.sample_rate as f32;
    let tail = (TAIL_SECONDS * rate) as usize;
    let mut out = vec![0.0; (at(length) + tail) * 2];

    for note in notes {
        let (start, end) = (at(note.start), at(note.start + note.length));
        let seconds = (end - start) as f32 / rate;
        let frames = out[start * 2..(end + tail) * 2].as_chunks_mut::<2>().0;
        for (index, frame) in frames.iter_mut().enumerate() {
            let (left, right) = voice(index as f32 / rate, seconds, note.frequency());
            frame[0] += left;
            frame[1] += right;
        }
    }

    let peak = out
        .iter()
        .fold(0.0_f32, |peak, sample| peak.max(sample.abs()));
    if peak > 0.0 {
        out.iter_mut()
            .for_each(|sample| *sample *= PHRASE_PEAK / peak);
    }
    out
}
