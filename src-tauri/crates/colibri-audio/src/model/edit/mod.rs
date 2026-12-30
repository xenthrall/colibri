//! Every change the user can make to a project. Edits only touch the model:
//! no edit reads or writes audio.
//!
//! This file says which edits exist; the work is in the file of each subject.

mod audio_clips;
mod clips;
pub mod patterns;
pub(crate) mod takes;
mod tracks;

pub use patterns::NewInstrument;

use serde::Deserialize;

use crate::files::source::Sources;
use crate::model::choir::{Choir, ChoirPreset};
use crate::model::cleaning::Cleaning;
use crate::model::effects::{Compressor, Echo, EffectsPreset, Equalizer, Reverb, Send, Space};
use crate::model::guitar::{Guitar, GuitarPreset};
use crate::model::instrument::{DrumPreset, DrumSound, Instrument};
use crate::model::key::Key;
use crate::model::pattern::{ExamplePattern, MAX_SWING, Note, Pattern, PatternId, PatternKind};
use crate::model::piano::{Piano, PianoPreset};
use crate::model::project::{ClipId, Fade, Project, TakeId, TrackColor, TrackId};
use crate::model::strumming::Strumming;
use crate::model::synth::{Synth, SynthPreset};
use crate::model::tempo::LoopRegion;
use crate::model::tuning::{Tuning, TuningPreset};
use crate::model::voice::{VoiceChange, VoicePreset};
use crate::{Error, Result};

/// A clip can never be trimmed to less than this.
pub const MIN_CLIP_LENGTH: u64 = 64;
pub const MIN_VOLUME_DB: f32 = -60.0;
pub const MAX_VOLUME_DB: f32 = 6.0;

#[derive(Debug, Clone, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Edit {
    RenameProject {
        name: String,
    },

    SetBpm {
        centi_bpm: u32,
    },
    SetSignature {
        beats: u32,
        beat_unit: u32,
    },
    SetKey {
        key: Option<Key>,
    },
    /// Gives the song the tempo and the key of a recording, and puts a bar where
    /// one begins in it. Every recording moves the same, so what was recorded
    /// over it stays with it.
    FitTempo {
        clip: ClipId,
        centi_bpm: u32,
        /// Sample of the source of the clip where a bar begins.
        first_bar: u64,
        key: Option<Key>,
    },
    SetLoop {
        #[serde(rename = "loop")]
        region: LoopRegion,
    },

    AddTrack {
        name: String,
    },
    /// With a first pattern of its kind. Only a drum machine shares the ones
    /// that already exist: writing a melody must not change another track.
    AddInstrumentTrack {
        instrument: NewInstrument,
        name: String,
        /// Name of the pattern.
        pattern: String,
    },
    /// A piano that plays these notes, whose places are ticks of the song. They
    /// are written in as many patterns as they need.
    AddPianoNotes {
        name: String,
        /// Name of the patterns. Each one also gets its number.
        pattern: String,
        notes: Vec<Note>,
    },
    DeleteTrack {
        track: TrackId,
    },
    RenameTrack {
        track: TrackId,
        name: String,
    },
    /// Moves the track to a position in the list, counted from 0.
    MoveTrack {
        track: TrackId,
        index: usize,
    },
    SetColor {
        track: TrackId,
        color: TrackColor,
    },
    SetVolume {
        track: TrackId,
        db: f32,
    },
    SetPan {
        track: TrackId,
        pan: f32,
    },
    SetMuted {
        track: TrackId,
        muted: bool,
    },
    SetSoloed {
        track: TrackId,
        soloed: bool,
    },

    /// The clips that work in samples: audio.
    MoveClip {
        clip: ClipId,
        track: TrackId,
        timeline_start: u64,
    },
    /// Moves the left edge to a timeline position. The sound stays in place.
    TrimStart {
        clip: ClipId,
        to: u64,
    },
    /// Moves the right edge to a timeline position.
    TrimEnd {
        clip: ClipId,
        to: u64,
    },
    SetFadeIn {
        clip: ClipId,
        length: u64,
    },
    SetFadeOut {
        clip: ClipId,
        length: u64,
    },
    /// Makes a take be what is heard between two places of the timeline.
    UseTake {
        track: TrackId,
        take: TakeId,
        from: u64,
        to: u64,
    },
    DeleteTake {
        track: TrackId,
        take: TakeId,
    },

    /// The clips that work in ticks: patterns. The first one placed lasts as
    /// long as its pattern.
    AddPatternClip {
        track: TrackId,
        pattern: PatternId,
        start: u64,
    },
    MovePatternClip {
        clip: ClipId,
        track: TrackId,
        start: u64,
    },
    TrimPatternStart {
        clip: ClipId,
        to: u64,
    },
    TrimPatternEnd {
        clip: ClipId,
        to: u64,
    },

    /// Both kinds of clip. `at` is a sample of the timeline.
    SplitClip {
        clip: ClipId,
        at: u64,
    },
    DuplicateClip {
        clip: ClipId,
    },
    DeleteClip {
        clip: ClipId,
    },

    AddPattern {
        kind: PatternKind,
        name: String,
    },
    AddExamplePattern {
        example: ExamplePattern,
        name: String,
    },
    DuplicatePattern {
        pattern: PatternId,
        /// Name of the copy.
        name: String,
    },
    RenamePattern {
        pattern: PatternId,
        name: String,
    },
    /// Its clips disappear with it.
    DeletePattern {
        pattern: PatternId,
    },
    SetPatternBars {
        pattern: PatternId,
        bars: u32,
    },
    SetSwing {
        pattern: PatternId,
        swing: u8,
    },
    /// Every note of a melody at once.
    SetNotes {
        pattern: PatternId,
        notes: Vec<Note>,
        /// Part of a movement that is undone as a whole, such as holding an
        /// arrow key.
        #[serde(default)]
        continuous: bool,
    },
    /// Chords, strokes and capo at once.
    SetStrumming {
        pattern: PatternId,
        strumming: Strumming,
    },
    /// All the steps of one brush stroke, so they are undone together.
    SetSteps {
        pattern: PatternId,
        steps: Vec<Step>,
    },

    /// Another sound for the same rhythm.
    SetDrumPreset {
        track: TrackId,
        preset: DrumPreset,
    },
    /// From 0 to 1.
    SetHumanize {
        track: TrackId,
        amount: f32,
    },
    SetPadVolume {
        track: TrackId,
        sound: DrumSound,
        db: f32,
    },
    SetPadMuted {
        track: TrackId,
        sound: DrumSound,
        muted: bool,
    },
    SetPadSoloed {
        track: TrackId,
        sound: DrumSound,
        soloed: bool,
    },

    /// Every setting at once: the interface changes one and sends them all.
    SetSynth {
        track: TrackId,
        synth: Synth,
    },
    /// Any melodic instrument can become another one: the notes stay.
    SetSynthPreset {
        track: TrackId,
        preset: SynthPreset,
    },
    SetPiano {
        track: TrackId,
        piano: Piano,
    },
    SetPianoPreset {
        track: TrackId,
        preset: PianoPreset,
    },
    SetGuitar {
        track: TrackId,
        guitar: Guitar,
    },
    SetGuitarPreset {
        track: TrackId,
        preset: GuitarPreset,
    },

    /// Every setting at once, as with the instruments.
    SetCleaning {
        track: TrackId,
        cleaning: Cleaning,
    },
    /// Cleans it with settings that suit almost any voice.
    ImproveVoice {
        track: TrackId,
    },
    SetTuning {
        track: TrackId,
        tuning: Tuning,
    },
    SetTuningPreset {
        track: TrackId,
        preset: TuningPreset,
    },
    SetVoice {
        track: TrackId,
        voice: VoiceChange,
    },
    SetVoicePreset {
        track: TrackId,
        preset: VoicePreset,
    },
    SetChoir {
        track: TrackId,
        choir: Choir,
    },
    SetChoirPreset {
        track: TrackId,
        preset: ChoirPreset,
    },
    SetEqualizer {
        track: TrackId,
        equalizer: Equalizer,
    },
    SetCompressor {
        track: TrackId,
        compressor: Compressor,
    },
    SetEffectsPreset {
        track: TrackId,
        preset: EffectsPreset,
    },
    /// How much of a track goes to a shared effect, from 0 to 1.
    SetSend {
        track: TrackId,
        send: Send,
        amount: f32,
    },
    SetMasterVolume {
        db: f32,
    },
    SetEcho {
        echo: Echo,
    },
    SetReverb {
        reverb: Reverb,
    },
    /// Another place, with its usual duration and brightness.
    SetSpace {
        space: Space,
    },
}

/// A cell of the drum machine. Velocity 0 turns it off.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub struct Step {
    pub sound: DrumSound,
    pub step: u32,
    pub velocity: u8,
    /// From 1 to 4. More than one is a roll.
    pub hits: u8,
}

impl Edit {
    /// Moving a slider sends many edits. Those that share a key and arrive in
    /// quick succession are undone together.
    pub fn merge_key(&self) -> Option<String> {
        match self {
            Edit::SetVolume { track, .. } => Some(format!("volume {track}")),
            Edit::SetPan { track, .. } => Some(format!("pan {track}")),
            Edit::SetHumanize { track, .. } => Some(format!("humanize {track}")),
            Edit::SetPadVolume { track, sound, .. } => Some(format!("pad {track} {sound:?}")),
            Edit::SetSynth { track, .. } => Some(format!("synth {track}")),
            Edit::SetPiano { track, .. } => Some(format!("piano {track}")),
            Edit::SetGuitar { track, .. } => Some(format!("guitar {track}")),
            Edit::SetCleaning { track, .. } => Some(format!("cleaning {track}")),
            Edit::SetTuning { track, .. } => Some(format!("tuning {track}")),
            Edit::SetVoice { track, .. } => Some(format!("voice {track}")),
            Edit::SetChoir { track, .. } => Some(format!("choir {track}")),
            Edit::SetEqualizer { track, .. } => Some(format!("equalizer {track}")),
            Edit::SetCompressor { track, .. } => Some(format!("compressor {track}")),
            Edit::SetSend { track, send, .. } => Some(format!("send {track} {send:?}")),
            Edit::SetMasterVolume { .. } => Some("master".into()),
            Edit::SetEcho { .. } => Some("echo".into()),
            Edit::SetReverb { .. } => Some("reverb".into()),
            Edit::SetNotes {
                pattern,
                continuous: true,
                ..
            } => Some(format!("notes {pattern}")),
            Edit::SetSwing { pattern, .. } => Some(format!("swing {pattern}")),
            Edit::SetBpm { .. } => Some("bpm".into()),
            _ => None,
        }
    }

    /// Mixer edits are safe while recording; the rest would move the ground
    /// under the clip that is being recorded.
    pub fn allowed_while_recording(&self) -> bool {
        matches!(
            self,
            Edit::SetVolume { .. }
                | Edit::SetPan { .. }
                | Edit::SetMuted { .. }
                | Edit::SetSoloed { .. }
                | Edit::SetDrumPreset { .. }
                | Edit::SetHumanize { .. }
                | Edit::SetPadVolume { .. }
                | Edit::SetPadMuted { .. }
                | Edit::SetPadSoloed { .. }
                | Edit::SetSynth { .. }
                | Edit::SetSynthPreset { .. }
                | Edit::SetPiano { .. }
                | Edit::SetPianoPreset { .. }
                | Edit::SetGuitar { .. }
                | Edit::SetGuitarPreset { .. }
                | Edit::SetCleaning { .. }
                | Edit::ImproveVoice { .. }
                | Edit::SetTuning { .. }
                | Edit::SetTuningPreset { .. }
                | Edit::SetVoice { .. }
                | Edit::SetVoicePreset { .. }
                | Edit::SetChoir { .. }
                | Edit::SetChoirPreset { .. }
                | Edit::SetEqualizer { .. }
                | Edit::SetCompressor { .. }
                | Edit::SetEffectsPreset { .. }
                | Edit::SetSend { .. }
                | Edit::SetMasterVolume { .. }
                | Edit::SetEcho { .. }
                | Edit::SetReverb { .. }
                | Edit::SetSpace { .. }
        )
    }

    /// May leave the project half changed when it fails: apply it to a copy.
    pub fn apply(&self, project: &mut Project, sources: &Sources) -> Result<()> {
        match *self {
            Edit::RenameProject { ref name } => project.name = clean_name(name)?,
            Edit::SetBpm { centi_bpm } => project.tempo = project.tempo.with_bpm(centi_bpm),
            Edit::SetSignature { beats, beat_unit } => {
                project.tempo = project.tempo.with_signature(beats, beat_unit)?;
            }
            Edit::SetKey { key } => {
                key.map_or(Ok(()), Key::check)?;
                project.key = key;
            }
            Edit::FitTempo {
                clip,
                centi_bpm,
                first_bar,
                key,
            } => {
                key.map_or(Ok(()), Key::check)?;
                project.key = key;
                project.tempo = project.tempo.with_bpm(centi_bpm);
                audio_clips::put_on_a_bar(project, clip, first_bar)?;
            }
            Edit::SetLoop { region } => {
                if region.end < region.start + LoopRegion::MIN_LENGTH {
                    return Err(Error::LoopTooShort);
                }
                project.loop_region = region;
            }

            Edit::AddTrack { ref name } => {
                project.add_track(clean_name(name)?);
            }
            Edit::AddInstrumentTrack {
                instrument,
                ref name,
                ref pattern,
            } => {
                let (name, pattern) = (clean_name(name)?, clean_name(pattern)?);
                patterns::add_track(project, instrument, name, pattern);
            }
            Edit::AddPianoNotes {
                ref name,
                ref pattern,
                ref notes,
            } => {
                let (name, pattern) = (clean_name(name)?, clean_name(pattern)?);
                patterns::add_piano_notes(project, name, &pattern, notes)?;
            }
            Edit::DeleteTrack { track } => {
                project.track(track)?;
                project.tracks.retain(|other| other.id != track);
            }
            Edit::RenameTrack { track, ref name } => {
                project.track_mut(track)?.name = clean_name(name)?;
            }
            Edit::MoveTrack { track, index } => tracks::reorder(project, track, index)?,
            Edit::SetColor { track, color } => project.track_mut(track)?.color = color,
            Edit::SetVolume { track, db } => project.track_mut(track)?.volume_db = volume(db),
            Edit::SetPan { track, pan } => project.track_mut(track)?.pan = pan.clamp(-1.0, 1.0),
            Edit::SetMuted { track, muted } => project.track_mut(track)?.muted = muted,
            Edit::SetSoloed { track, soloed } => project.track_mut(track)?.soloed = soloed,

            Edit::MoveClip {
                clip,
                track,
                timeline_start,
            } => audio_clips::relocate(project, clip, track, timeline_start)?,
            Edit::TrimStart { clip, to } => {
                audio_clips::trim_start(audio_clips::find(project, clip)?, to);
            }
            Edit::TrimEnd { clip, to } => audio_clips::trim_end(project, sources, clip, to)?,
            Edit::SetFadeIn { clip, length } => {
                let clip = audio_clips::find(project, clip)?;
                clip.fade_in = Fade::new(length.min(clip.length));
            }
            Edit::SetFadeOut { clip, length } => {
                let clip = audio_clips::find(project, clip)?;
                clip.fade_out = Fade::new(length.min(clip.length));
            }
            Edit::UseTake {
                track,
                take,
                from,
                to,
            } => takes::choose(project, sources, track, take, from, to)?,
            Edit::DeleteTake { track, take } => takes::delete(project, track, take)?,

            Edit::AddPatternClip {
                track,
                pattern,
                start,
            } => patterns::place(project, track, pattern, start)?,
            Edit::MovePatternClip { clip, track, start } => {
                patterns::relocate(project, clip, track, start)?;
            }
            Edit::TrimPatternStart { clip, to } => patterns::trim_start(project, clip, to)?,
            Edit::TrimPatternEnd { clip, to } => patterns::trim_end(project, clip, to)?,

            Edit::SplitClip { clip, at } => clips::split(project, clip, at)?,
            Edit::DuplicateClip { clip } => clips::duplicate(project, clip)?,
            Edit::DeleteClip { clip } => clips::delete(project, clip)?,

            Edit::AddPattern { kind, ref name } => patterns::add(project, kind, clean_name(name)?),
            Edit::AddExamplePattern { example, ref name } => {
                patterns::add_example(project, example, clean_name(name)?);
            }
            Edit::DuplicatePattern { pattern, ref name } => {
                patterns::duplicate(project, pattern, clean_name(name)?)?;
            }
            Edit::RenamePattern { pattern, ref name } => {
                project.pattern_mut(pattern)?.name = clean_name(name)?;
            }
            Edit::DeletePattern { pattern } => patterns::delete(project, pattern)?,
            Edit::SetPatternBars { pattern, bars } => {
                Pattern::check_bars(bars)?;
                project.pattern_mut(pattern)?.bars = bars;
            }
            Edit::SetSwing { pattern, swing } => {
                project.pattern_mut(pattern)?.swing = swing.min(MAX_SWING);
            }
            Edit::SetNotes {
                pattern, ref notes, ..
            } => patterns::set_notes(project, pattern, notes)?,
            Edit::SetStrumming {
                pattern,
                ref strumming,
            } => patterns::set_strumming(project, pattern, strumming.clone())?,
            Edit::SetSteps { pattern, ref steps } => {
                patterns::set_steps(project, pattern, steps)?;
            }

            Edit::SetDrumPreset { track, preset } => {
                patterns::kit(project, track)?.preset = preset;
            }
            Edit::SetHumanize { track, amount } => {
                patterns::kit(project, track)?.humanize = amount.clamp(0.0, 1.0);
            }
            Edit::SetPadVolume { track, sound, db } => {
                patterns::kit(project, track)?.pad_mut(sound).volume_db = volume(db);
            }
            Edit::SetPadMuted {
                track,
                sound,
                muted,
            } => patterns::kit(project, track)?.pad_mut(sound).muted = muted,
            Edit::SetPadSoloed {
                track,
                sound,
                soloed,
            } => patterns::kit(project, track)?.pad_mut(sound).soloed = soloed,

            Edit::SetSynth { track, synth } => {
                *patterns::synth(project, track)? = synth.limited();
            }
            Edit::SetSynthPreset { track, preset } => {
                *patterns::melodic(project, track)? = Instrument::Synth(preset.synth());
            }
            Edit::SetPiano { track, piano } => {
                *patterns::piano(project, track)? = piano.limited();
            }
            Edit::SetPianoPreset { track, preset } => {
                *patterns::melodic(project, track)? = Instrument::Piano(preset.piano());
            }
            Edit::SetGuitar { track, guitar } => {
                *patterns::guitar(project, track)? = guitar.limited();
            }
            Edit::SetGuitarPreset { track, preset } => {
                *patterns::melodic(project, track)? = Instrument::Guitar(preset.guitar());
            }

            Edit::SetCleaning { track, cleaning } => {
                *project.track_mut(track)?.cleaning_mut()? = cleaning.limited();
            }
            Edit::ImproveVoice { track } => {
                *project.track_mut(track)?.cleaning_mut()? = Cleaning::IMPROVED;
            }
            Edit::SetTuning { track, tuning } => {
                *project.track_mut(track)?.tuning_mut()? = tuning.limited();
            }
            Edit::SetTuningPreset { track, preset } => {
                *project.track_mut(track)?.tuning_mut()? = preset.tuning();
            }
            Edit::SetVoice { track, voice } => {
                *project.track_mut(track)?.voice_mut()? = voice.limited();
            }
            Edit::SetVoicePreset { track, preset } => {
                *project.track_mut(track)?.voice_mut()? = preset.voice();
            }
            Edit::SetChoir { track, choir } => {
                *project.track_mut(track)?.choir_mut()? = choir.limited();
            }
            Edit::SetChoirPreset { track, preset } => {
                *project.track_mut(track)?.choir_mut()? = preset.choir();
            }
            Edit::SetEqualizer { track, equalizer } => {
                project.track_mut(track)?.effects.equalizer = equalizer.limited();
            }
            Edit::SetCompressor { track, compressor } => {
                project.track_mut(track)?.effects.compressor = compressor.limited();
            }
            Edit::SetEffectsPreset { track, preset } => {
                project.track_mut(track)?.effects.start_from(preset);
            }
            Edit::SetSend {
                track,
                send,
                amount,
            } => {
                let effects = &mut project.track_mut(track)?.effects;
                *match send {
                    Send::Echo => &mut effects.echo,
                    Send::Reverb => &mut effects.reverb,
                } = amount.clamp(0.0, 1.0);
            }
            Edit::SetMasterVolume { db } => project.mixer.volume_db = volume(db),
            Edit::SetEcho { echo } => project.mixer.echo = echo.limited(),
            Edit::SetReverb { reverb } => project.mixer.reverb = reverb.limited(),
            Edit::SetSpace { space } => {
                project.mixer.reverb = space.reverb(project.mixer.reverb.volume_db);
            }
        }
        Ok(())
    }
}

fn volume(db: f32) -> f32 {
    db.clamp(MIN_VOLUME_DB, MAX_VOLUME_DB)
}

fn clean_name(name: &str) -> Result<String> {
    match name.trim() {
        "" => Err(Error::EmptyName),
        name => Ok(name.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::mix::Mix;
    use crate::engine::note_part::Voices;
    use crate::model::key::Scale;
    use crate::model::tempo::TICKS_PER_QUARTER;
    use crate::testing;

    fn render(project: &Project) -> Vec<f32> {
        let mut out = vec![0.0; 2 * 1200];
        testing::render(
            &Mix::new(project, &testing::bank()),
            0,
            &mut Voices::default(),
            &mut out,
        );
        out
    }

    fn edited(edits: &[Edit]) -> Project {
        let mut project = testing::project();
        for edit in edits {
            edit.apply(&mut project, &testing::sources()).unwrap();
        }
        project
    }

    #[test]
    fn a_split_clip_sounds_identical_at_any_point() {
        let mut original = testing::project();
        original.tracks[0].audio_clips_mut().unwrap()[0].fade_in = Fade::new(150);
        original.tracks[0].audio_clips_mut().unwrap()[0].fade_out = Fade::new(120);
        let expected = render(&original);

        for at in [1, 40, 100, 149, 150, 199] {
            let mut project = original.clone();
            Edit::SplitClip { clip: 1, at }
                .apply(&mut project, &testing::sources())
                .unwrap();

            assert_eq!(project.tracks[0].audio_clips().len(), 2);
            assert_eq!(render(&project), expected, "cut at {at}");
        }
    }

    #[test]
    fn splitting_twice_inside_a_fade_sounds_identical() {
        let mut original = testing::project();
        original.tracks[0].audio_clips_mut().unwrap()[0].fade_in = Fade::new(200);
        let mut project = original.clone();
        for edit in [
            Edit::SplitClip { clip: 1, at: 50 },
            Edit::SplitClip { clip: 3, at: 120 },
        ] {
            edit.apply(&mut project, &testing::sources()).unwrap();
        }

        assert_eq!(render(&project), render(&original));
    }

    #[test]
    fn splitting_outside_the_clip_is_refused() {
        let mut project = testing::project();
        for at in [0, 200, 900] {
            assert!(
                Edit::SplitClip { clip: 1, at }
                    .apply(&mut project, &testing::sources())
                    .is_err()
            );
        }
        assert_eq!(project, testing::project());
    }

    #[test]
    fn trimming_the_start_stops_at_the_source_and_the_timeline() {
        // Clip 2 starts at 100 and has 50 hidden samples before it.
        let project = edited(&[Edit::TrimStart { clip: 2, to: 0 }]);
        let clip = &project.tracks[1].audio_clips()[0];
        assert_eq!(
            (clip.timeline_start, clip.source_start, clip.length),
            (50, 0, 250)
        );

        // Clip 1 also has hidden samples, but the timeline starts at 0.
        let project = edited(&[Edit::TrimStart { clip: 1, to: 0 }]);
        assert_eq!(project, testing::project());
    }

    #[test]
    fn trimming_the_end_stops_where_the_source_ends() {
        let project = edited(&[Edit::TrimEnd {
            clip: 1,
            to: 99_999,
        }]);
        let clip = &project.tracks[0].audio_clips()[0];

        assert_eq!(clip.source_end(), 1000);
    }

    #[test]
    fn trimming_never_empties_a_clip() {
        let project = edited(&[
            Edit::TrimStart {
                clip: 1,
                to: 99_999,
            },
            Edit::TrimEnd { clip: 2, to: 0 },
        ]);

        for clip in project.audio_clips() {
            assert_eq!(clip.length, MIN_CLIP_LENGTH);
        }
        assert_eq!(project.tracks[0].audio_clips()[0].timeline_end(), 200);
    }

    #[test]
    fn trimming_keeps_the_remaining_sound_in_place() {
        let before = render(&testing::project());
        let after = render(&edited(&[Edit::TrimStart { clip: 1, to: 80 }]));

        assert_eq!(after[2 * 80..], before[2 * 80..]);
    }

    #[test]
    fn fades_are_refitted_when_trimming() {
        let project = edited(&[
            Edit::SetFadeIn {
                clip: 1,
                length: 180,
            },
            Edit::TrimEnd { clip: 1, to: 100 },
        ]);

        assert_eq!(project.tracks[0].audio_clips()[0].fade_in, Fade::new(100));
    }

    #[test]
    fn clips_move_between_tracks_and_duplicate_after_themselves() {
        let project = edited(&[
            Edit::MoveClip {
                clip: 1,
                track: 2,
                timeline_start: 500,
            },
            Edit::DuplicateClip { clip: 1 },
        ]);

        assert!(project.tracks[0].audio_clips().is_empty());
        let starts: Vec<_> = project.tracks[1]
            .audio_clips()
            .iter()
            .map(|clip| (clip.id, clip.timeline_start))
            .collect();
        assert_eq!(starts, [(2, 100), (1, 500), (3, 700)]);
    }

    #[test]
    fn moving_to_a_missing_track_loses_nothing() {
        let mut project = testing::project();
        let result = Edit::MoveClip {
            clip: 1,
            track: 9,
            timeline_start: 0,
        }
        .apply(&mut project, &testing::sources());

        assert_eq!(result, Err(Error::UnknownTrack));
        assert_eq!(project, testing::project());
    }

    #[test]
    fn a_recording_is_put_on_the_bars_with_what_was_recorded_over_it() {
        let key = Some(Key {
            root: 9,
            scale: Scale::Minor,
        });
        let fit = |first_bar| Edit::FitTempo {
            clip: 2,
            centi_bpm: 12_000,
            first_bar,
            key,
        };
        // A bar lasts 2 seconds. Clip 2 begins at 100, 50 samples inside its
        // source, so this first bar is a little after a line, or before it.
        let bar = 2 * u64::from(testing::RATE);
        for (first_bar, moved) in [(150, bar - 200), (bar - 60, 10), (bar - 40, bar - 10)] {
            let project = edited(&[fit(first_bar)]);
            assert_eq!((project.tempo.centi_bpm, project.key), (12_000, key));
            let starts: Vec<_> = project
                .audio_clips()
                .map(|clip| clip.timeline_start)
                .collect();
            assert_eq!(starts, [moved, 100 + moved], "{first_bar}");
            assert_eq!((starts[1] + first_bar - 50) % bar, 0);
        }

        let missing = Edit::FitTempo {
            clip: 9,
            centi_bpm: 12_000,
            first_bar: 0,
            key,
        };
        let result = missing.apply(&mut testing::project(), &testing::sources());
        assert_eq!(result, Err(Error::UnknownClip));
    }

    #[test]
    fn the_notes_of_a_recording_are_written_where_they_sound() {
        let bar = 4 * TICKS_PER_QUARTER;
        let note = |start, length, pitch| Note {
            start,
            length,
            pitch,
            velocity: 90,
        };
        let add = |notes| Edit::AddPianoNotes {
            name: "Piano".into(),
            pattern: "Oído".into(),
            notes,
        };
        // From the third bar to the eleventh, and one much later: eight
        // bars without notes get no pattern.
        let notes = vec![
            note(2 * bar + 100, 500, 60),
            note(10 * bar - 50, 900, 64),
            note(10 * bar + 7, 300, 67),
            note(30 * bar, 960, 72),
        ];
        let project = edited(&[add(notes)]);
        let track = project.tracks.last().unwrap();
        let clips: Vec<_> = project
            .pattern_clips()
            .map(|clip| (clip.start / bar, clip.length / bar))
            .collect();
        assert_eq!(clips, [(2, 8), (10, 1), (26, 8)]);

        let mut written = Vec::new();
        for (clip, name) in project.pattern_clips().zip(["Oído 1", "Oído 2", "Oído 3"]) {
            let pattern = project.pattern(clip.pattern).unwrap();
            assert_eq!(pattern.name, name);
            track.check_plays(pattern.kind).unwrap();
            let notes = pattern.notes.iter();
            written.extend(notes.map(|note| (clip.start + note.start, note.length, note.pitch)));
        }
        // The second one ends with its pattern.
        let expected = [
            (2 * bar + 100, 500, 60),
            (10 * bar - 50, 50, 64),
            (10 * bar + 7, 300, 67),
            (30 * bar, 960, 72),
        ];
        assert_eq!(written, expected);

        let empty = add(Vec::new()).apply(&mut testing::project(), &testing::sources());
        assert_eq!(empty, Err(Error::NoNotes));
    }

    #[test]
    fn tracks_are_reordered_and_limited() {
        let project = edited(&[
            Edit::AddTrack {
                name: "Otra".into(),
            },
            Edit::MoveTrack { track: 3, index: 0 },
            Edit::SetVolume {
                track: 1,
                db: 100.0,
            },
            Edit::SetPan {
                track: 1,
                pan: -9.0,
            },
        ]);

        let ids: Vec<_> = project.tracks.iter().map(|track| track.id).collect();
        assert_eq!(ids, [3, 1, 2]);
        assert_eq!(project.tracks[1].volume_db, MAX_VOLUME_DB);
        assert_eq!(project.tracks[1].pan, -1.0);
    }

    #[test]
    fn the_mixer_is_edited_from_the_interface_and_stays_within_limits() {
        let mut project = Project::new("x".into(), 48_000);
        let mut edit = |json: &str| {
            let edit: Edit = serde_json::from_str(json).unwrap();
            edit.apply(&mut project, &Sources::default())
        };
        edit(r#"{"type":"addInstrumentTrack","instrument":"synth","name":"Synth","pattern":"A"}"#)
            .unwrap();
        edit(r#"{"type":"setSend","track":1,"send":"echo","amount":7}"#).unwrap();
        edit(r#"{"type":"setEffectsPreset","track":1,"preset":"voice"}"#).unwrap();
        edit(r#"{"type":"setMasterVolume","db":40}"#).unwrap();
        edit(r#"{"type":"setEcho","echo":{"time":"half","feedback":3,"tone":2000,"volumeDb":0}}"#)
            .unwrap();
        edit(r#"{"type":"setSpace","space":"cathedral"}"#).unwrap();
        assert!(edit(r#"{"type":"setSend","track":9,"send":"reverb","amount":0.5}"#).is_err());

        let effects = project.tracks[0].effects;
        assert_eq!(effects.echo, 1.0, "a starting point keeps the sends");
        assert!(effects.equalizer.enabled && effects.compressor.enabled);
        assert_eq!(project.mixer.volume_db, 6.0);
        assert_eq!(project.mixer.echo.feedback, 0.85);
        assert_eq!(project.mixer.reverb.seconds, 5.5);
    }

    #[test]
    fn the_voice_is_cleaned_and_changed_only_in_audio_tracks() {
        let mut project = Project::new("x".into(), 48_000);
        let mut edit = |json: &str| {
            let edit: Edit = serde_json::from_str(json).unwrap();
            edit.apply(&mut project, &Sources::default())
        };
        edit(r#"{"type":"addInstrumentTrack","instrument":"synth","name":"Synth","pattern":"A"}"#)
            .unwrap();
        assert!(edit(r#"{"type":"improveVoice","track":1}"#).is_err());
        assert!(edit(r#"{"type":"setVoicePreset","track":1,"preset":"deep"}"#).is_err());

        edit(r#"{"type":"addTrack","name":"Voice"}"#).unwrap();
        edit(r#"{"type":"improveVoice","track":2}"#).unwrap();
        edit(
            r#"{"type":"setCleaning","track":2,"cleaning":
            {"enabled":true,"noise":7,"gaps":-1,"hiss":0.5,"evenness":0.2}}"#,
        )
        .unwrap();
        edit(r#"{"type":"setTuningPreset","track":2,"preset":"robot"}"#).unwrap();
        edit(r#"{"type":"setTuning","track":2,"tuning":{"enabled":true,"amount":5,"quickness":0.5}}"#)
            .unwrap();
        assert!(edit(r#"{"type":"setTuningPreset","track":1,"preset":"natural"}"#).is_err());
        edit(
            r#"{"type":"setChoir","track":2,"choir":
            {"enabled":true,"doubles":3,"above":0.5,"below":-1,"octave":0,"width":1}}"#,
        )
        .unwrap();
        assert!(edit(r#"{"type":"setChoirPreset","track":1,"preset":"full"}"#).is_err());

        let cleaning = project.track(2).unwrap().cleaning().unwrap();
        assert_eq!((cleaning.noise, cleaning.gaps), (1.0, 0.0));
        assert_eq!((cleaning.hiss, cleaning.evenness), (0.5, 0.2));
        let tuning = project.track(2).unwrap().tuning().unwrap();
        assert_eq!((tuning.amount, tuning.quickness), (1.0, 0.5));
        let choir = project.track(2).unwrap().choir().unwrap();
        assert_eq!((choir.doubles, choir.above, choir.below), (1.0, 0.5, 0.0));
    }

    #[test]
    fn edits_arrive_as_json_from_the_interface() {
        let edit: Edit =
            serde_json::from_str(r#"{"type":"moveClip","clip":1,"track":2,"timelineStart":7}"#)
                .unwrap();

        assert!(matches!(
            edit,
            Edit::MoveClip {
                timeline_start: 7,
                ..
            }
        ));
    }
}
