//! The project model. Editing is non-destructive: a clip only points at a
//! region of a source file, and the file itself is never modified.
//!
//! There are two units, and their types never mix:
//! - Recorded sound ([`Clip`]) is measured in samples (frames, when the source
//!   has several channels) at the project's sample rate.
//! - Music ([`PatternClip`], notes, the loop) is measured in ticks, so it
//!   follows the tempo.

use serde::{Deserialize, Serialize};

use crate::model::choir::Choir;
use crate::model::cleaning::Cleaning;
use crate::model::effects::{Mixer, TrackEffects};
use crate::model::instrument::Instrument;
use crate::model::key::Key;
use crate::model::pattern::{Pattern, PatternId, PatternKind};
use crate::model::tempo::{Clock, LoopRegion, Tempo};
use crate::model::tuning::Tuning;
use crate::model::voice::VoiceChange;
use crate::{Error, Result};

const NOT_AN_INSTRUMENT: Error = Error::TrackIsAudio;

pub type ClipId = u64;
pub type TrackId = u64;
/// Only means something inside its track.
pub type TakeId = u64;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    pub name: String,
    pub sample_rate: u32,
    pub tempo: Tempo,
    /// `loop` is a reserved word in Rust.
    #[serde(rename = "loop")]
    pub loop_region: LoopRegion,
    /// Without one, the editor treats every note the same.
    #[serde(default)]
    pub key: Option<Key>,
    /// Shared by every clip that uses them.
    pub patterns: Vec<Pattern>,
    pub tracks: Vec<Track>,
    pub mixer: Mixer,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Track {
    pub id: TrackId,
    pub name: String,
    pub color: TrackColor,
    pub volume_db: f32,
    /// -1.0 is fully left, 0.0 is the center and 1.0 is fully right.
    pub pan: f32,
    pub muted: bool,
    pub soloed: bool,
    pub effects: TrackEffects,
    pub content: TrackContent,
}

/// What a track holds depends on its kind, so an audio clip can never end up
/// in an instrument.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum TrackContent {
    Audio {
        cleaning: Cleaning,
        tuning: Tuning,
        voice: VoiceChange,
        choir: Choir,
        /// Several recordings of the same part. What is heard are the clips.
        takes: Vec<KeptTake>,
        clips: Vec<Clip>,
    },
    Instrument {
        instrument: Instrument,
        clips: Vec<PatternClip>,
    },
}

impl Track {
    pub fn audio_clips(&self) -> &[Clip] {
        match &self.content {
            TrackContent::Audio { clips, .. } => clips,
            TrackContent::Instrument { .. } => &[],
        }
    }

    /// Whether it has no clips.
    pub fn is_empty(&self) -> bool {
        self.audio_clips().is_empty() && self.pattern_clips().is_empty()
    }

    pub fn takes(&self) -> &[KeptTake] {
        match &self.content {
            TrackContent::Audio { takes, .. } => takes,
            TrackContent::Instrument { .. } => &[],
        }
    }

    /// The files of everything that was recorded or imported in it, heard or
    /// not.
    pub fn recordings(&self) -> impl Iterator<Item = &String> {
        let heard = self.audio_clips().iter().map(|clip| &clip.source);
        heard.chain(self.takes().iter().map(|take| &take.source))
    }

    pub fn pattern_clips(&self) -> &[PatternClip] {
        match &self.content {
            TrackContent::Audio { .. } => &[],
            TrackContent::Instrument { clips, .. } => clips,
        }
    }

    pub fn audio_clips_mut(&mut self) -> Result<&mut Vec<Clip>> {
        match &mut self.content {
            TrackContent::Audio { clips, .. } => Ok(clips),
            TrackContent::Instrument { .. } => Err(Error::TrackIsInstrument),
        }
    }

    /// Only an audio track has one.
    pub fn cleaning(&self) -> Option<Cleaning> {
        match &self.content {
            TrackContent::Audio { cleaning, .. } => Some(*cleaning),
            TrackContent::Instrument { .. } => None,
        }
    }

    pub fn is_cleaned(&self) -> bool {
        self.cleaning().is_some_and(Cleaning::is_heard)
    }

    /// Whether its voice is sung again: changed, in tune, or by a choir.
    pub fn is_moved(&self) -> bool {
        self.voice().is_some_and(VoiceChange::is_heard)
            || self.tuning().is_some_and(Tuning::is_heard)
            || self.choir().is_some_and(Choir::is_heard)
    }

    pub fn cleaning_mut(&mut self) -> Result<&mut Cleaning> {
        match &mut self.content {
            TrackContent::Audio { cleaning, .. } => Ok(cleaning),
            TrackContent::Instrument { .. } => Err(Error::OnlyAudioIsCleaned),
        }
    }

    /// Only an audio track has one.
    pub fn tuning(&self) -> Option<Tuning> {
        match &self.content {
            TrackContent::Audio { tuning, .. } => Some(*tuning),
            TrackContent::Instrument { .. } => None,
        }
    }

    pub fn tuning_mut(&mut self) -> Result<&mut Tuning> {
        match &mut self.content {
            TrackContent::Audio { tuning, .. } => Ok(tuning),
            TrackContent::Instrument { .. } => Err(Error::OnlyAudioIsTuned),
        }
    }

    /// Only an audio track has one.
    pub fn voice(&self) -> Option<VoiceChange> {
        match &self.content {
            TrackContent::Audio { voice, .. } => Some(*voice),
            TrackContent::Instrument { .. } => None,
        }
    }

    pub fn voice_mut(&mut self) -> Result<&mut VoiceChange> {
        match &mut self.content {
            TrackContent::Audio { voice, .. } => Ok(voice),
            TrackContent::Instrument { .. } => Err(Error::OnlyAudioChangesVoice),
        }
    }

    /// Only an audio track has one.
    pub fn choir(&self) -> Option<Choir> {
        match &self.content {
            TrackContent::Audio { choir, .. } => Some(*choir),
            TrackContent::Instrument { .. } => None,
        }
    }

    pub fn choir_mut(&mut self) -> Result<&mut Choir> {
        match &mut self.content {
            TrackContent::Audio { choir, .. } => Ok(choir),
            TrackContent::Instrument { .. } => Err(Error::OnlyAudioHasChoir),
        }
    }

    pub fn pattern_clips_mut(&mut self) -> Result<&mut Vec<PatternClip>> {
        match &mut self.content {
            TrackContent::Instrument { clips, .. } => Ok(clips),
            TrackContent::Audio { .. } => Err(NOT_AN_INSTRUMENT),
        }
    }

    /// Refuses drums in a synthesizer, melodies in a drum machine, and both in
    /// an audio track.
    pub fn check_plays(&self, kind: PatternKind) -> Result<()> {
        match (&self.content, kind) {
            (TrackContent::Audio { .. }, _) => Err(NOT_AN_INSTRUMENT),
            (TrackContent::Instrument { instrument, .. }, _) if instrument.plays(kind) => Ok(()),
            (_, PatternKind::Drums) => Err(Error::PatternNeedsDrums),
            (_, PatternKind::Melody) => Err(Error::PatternNeedsMelodicTrack),
            (_, PatternKind::Chords) => Err(Error::PatternNeedsChordTrack),
        }
    }

    pub fn instrument_mut(&mut self) -> Result<&mut Instrument> {
        match &mut self.content {
            TrackContent::Instrument { instrument, .. } => Ok(instrument),
            TrackContent::Audio { .. } => Err(Error::NoInstrument),
        }
    }
}

/// Colors are stored by name; the interface decides the exact shade.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TrackColor {
    Gold,
    Sky,
    Tangerine,
    Leaf,
    Teal,
    Lime,
}

impl TrackColor {
    pub const ALL: [TrackColor; 6] = [
        TrackColor::Gold,
        TrackColor::Sky,
        TrackColor::Tangerine,
        TrackColor::Leaf,
        TrackColor::Teal,
        TrackColor::Lime,
    ];
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Clip {
    pub id: ClipId,
    /// File name of the source inside the project's `audio/` folder.
    pub source: String,
    /// Where the clip starts on the timeline.
    pub timeline_start: u64,
    /// First sample of the source that is heard.
    pub source_start: u64,
    pub length: u64,
    #[serde(default)]
    pub fade_in: Fade,
    #[serde(default)]
    pub fade_out: Fade,
}

/// One of the times that a part was recorded, in its place of the timeline.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KeptTake {
    pub id: TakeId,
    pub source: String,
    pub timeline_start: u64,
    pub source_start: u64,
    pub length: u64,
}

impl KeptTake {
    /// Without a number yet.
    pub fn of(clip: &Clip) -> Self {
        Self {
            id: 0,
            source: clip.source.clone(),
            timeline_start: clip.timeline_start,
            source_start: clip.source_start,
            length: clip.length,
        }
    }

    pub fn clip(self, id: ClipId) -> Clip {
        Clip {
            id,
            source: self.source,
            timeline_start: self.timeline_start,
            source_start: self.source_start,
            length: self.length,
            fade_in: Fade::default(),
            fade_out: Fade::default(),
        }
    }

    pub fn timeline_end(&self) -> u64 {
        self.timeline_start + self.length
    }

    /// Where its source would begin in the timeline.
    pub fn shift(&self) -> i128 {
        i128::from(self.timeline_start) - i128::from(self.source_start)
    }
}

/// A pattern placed on the timeline, repeated until the clip is full.
/// Everything in ticks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PatternClip {
    pub id: ClipId,
    pub pattern: PatternId,
    pub start: u64,
    /// Point of the pattern where the clip begins.
    pub offset: u64,
    pub length: u64,
}

impl PatternClip {
    pub fn end(&self) -> u64 {
        self.start + self.length
    }
}

/// A straight ramp between silence and full volume.
///
/// When a clip is divided in the middle of a fade, each half keeps its part of
/// the same ramp. `skipped` is the piece of the ramp that fell outside.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Fade {
    pub length: u64,
    #[serde(default)]
    pub skipped: u64,
}

impl Fade {
    pub fn new(length: u64) -> Self {
        Self { length, skipped: 0 }
    }

    /// Volume at `distance` samples from the edge of the clip.
    pub fn gain(self, distance: u64) -> f32 {
        let position = distance + self.skipped;
        if position >= self.length {
            1.0
        } else {
            position as f32 / self.length as f32
        }
    }

    /// What is left of the fade after removing `samples` from its edge.
    pub fn cut(self, samples: u64) -> Self {
        let skipped = self.skipped + samples;
        if skipped < self.length {
            Self { skipped, ..self }
        } else {
            Self::default()
        }
    }

    /// The same visible fade starting from silence, never longer than `max`.
    pub fn restart(self, max: u64) -> Self {
        Self::new((self.length - self.skipped.min(self.length)).min(max))
    }
}

impl Clip {
    /// First timeline position after the clip.
    pub fn timeline_end(&self) -> u64 {
        self.timeline_start + self.length
    }

    /// Where its source would begin in the timeline.
    pub fn shift(&self) -> i128 {
        i128::from(self.timeline_start) - i128::from(self.source_start)
    }

    /// First source position after the region used by the clip.
    pub fn source_end(&self) -> u64 {
        self.source_start + self.length
    }

    /// Volume of the fades at a position counted from the clip's start.
    pub fn fade_gain(&self, position: u64) -> f32 {
        self.fade_in.gain(position) * self.fade_out.gain(self.length - position)
    }
}

impl Project {
    pub fn new(name: String, sample_rate: u32) -> Self {
        Self {
            name,
            sample_rate,
            tempo: Tempo::default(),
            loop_region: LoopRegion::default(),
            key: None,
            patterns: Vec::new(),
            tracks: Vec::new(),
            mixer: Mixer::default(),
        }
    }

    /// Refuses values that the rest of the engine takes for granted.
    pub fn check(&self) -> Result<()> {
        if self.sample_rate == 0 {
            return Err(Error::DamagedProject);
        }
        self.tempo.check()?;
        self.key.map_or(Ok(()), Key::check)?;
        self.patterns.iter().try_for_each(Pattern::check)
    }

    /// Whether there is nothing to hear yet.
    pub fn is_empty(&self) -> bool {
        self.tracks.iter().all(Track::is_empty)
    }

    pub fn clock(&self) -> Clock {
        Clock {
            tempo: self.tempo,
            sample_rate: self.sample_rate,
        }
    }

    /// Position where the last clip ends, or 0 in an empty project.
    pub fn length(&self) -> u64 {
        let audio = self.audio_clips().map(Clip::timeline_end);
        let patterns = self
            .pattern_clips()
            .map(|clip| self.clock().samples(clip.end()));
        audio.chain(patterns).max().unwrap_or(0)
    }

    pub fn audio_clips(&self) -> impl Iterator<Item = &Clip> {
        self.tracks.iter().flat_map(Track::audio_clips)
    }

    pub fn pattern_clips(&self) -> impl Iterator<Item = &PatternClip> {
        self.tracks.iter().flat_map(Track::pattern_clips)
    }

    /// The same song with a single track, which is heard.
    pub fn with_only(&self, id: TrackId) -> Result<Self> {
        let track = Track {
            muted: false,
            soloed: false,
            ..self.track(id)?.clone()
        };
        Ok(Self {
            tracks: vec![track],
            ..self.clone()
        })
    }

    pub fn track(&self, id: TrackId) -> Result<&Track> {
        self.tracks
            .iter()
            .find(|track| track.id == id)
            .ok_or(Error::UnknownTrack)
    }

    pub fn track_mut(&mut self, id: TrackId) -> Result<&mut Track> {
        self.tracks
            .iter_mut()
            .find(|track| track.id == id)
            .ok_or(Error::UnknownTrack)
    }

    pub fn instruments(&self) -> impl Iterator<Item = &Instrument> {
        self.tracks.iter().filter_map(|track| match &track.content {
            TrackContent::Instrument { instrument, .. } => Some(instrument),
            TrackContent::Audio { .. } => None,
        })
    }

    pub fn pattern(&self, id: PatternId) -> Result<&Pattern> {
        self.patterns
            .iter()
            .find(|pattern| pattern.id == id)
            .ok_or(Error::UnknownPattern)
    }

    pub fn pattern_mut(&mut self, id: PatternId) -> Result<&mut Pattern> {
        self.patterns
            .iter_mut()
            .find(|pattern| pattern.id == id)
            .ok_or(Error::UnknownPattern)
    }

    /// Clips of both kinds share their numbers, so an id is never ambiguous.
    pub fn next_clip_id(&self) -> ClipId {
        let audio = self.audio_clips().map(|clip| clip.id);
        let patterns = self.pattern_clips().map(|clip| clip.id);
        audio.chain(patterns).max().unwrap_or(0) + 1
    }

    pub fn next_pattern_id(&self) -> PatternId {
        self.patterns
            .iter()
            .map(|pattern| pattern.id)
            .max()
            .unwrap_or(0)
            + 1
    }

    /// Adds an empty audio track with the next color and returns its id.
    pub fn add_track(&mut self, name: String) -> TrackId {
        self.insert_track(
            name,
            TrackContent::Audio {
                cleaning: Cleaning::default(),
                tuning: Tuning::default(),
                voice: VoiceChange::default(),
                choir: Choir::default(),
                takes: Vec::new(),
                clips: Vec::new(),
            },
        )
    }

    pub fn add_instrument_track(&mut self, name: String, instrument: Instrument) -> TrackId {
        let content = TrackContent::Instrument {
            instrument,
            clips: Vec::new(),
        };
        self.insert_track(name, content)
    }

    fn insert_track(&mut self, name: String, content: TrackContent) -> TrackId {
        let id = self.tracks.iter().map(|track| track.id).max().unwrap_or(0) + 1;
        self.tracks.push(Track {
            id,
            name,
            color: TrackColor::ALL[(id as usize - 1) % TrackColor::ALL.len()],
            volume_db: 0.0,
            pan: 0.0,
            muted: false,
            soloed: false,
            effects: TrackEffects::default(),
            content,
        });
        id
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing;

    #[test]
    fn length_is_the_end_of_the_last_clip() {
        assert_eq!(testing::project().length(), 300);
    }

    #[test]
    fn empty_project_has_no_length() {
        let project = Project {
            tracks: Vec::new(),
            ..testing::project()
        };

        assert_eq!(project.length(), 0);
    }

    #[test]
    fn a_cut_fade_continues_the_same_ramp() {
        let fade = Fade::new(100);

        assert_eq!(fade.cut(30).gain(10), fade.gain(40));
        assert_eq!(fade.cut(100), Fade::default());
        assert_eq!(fade.cut(30).restart(500), Fade::new(70));
        assert_eq!(fade.restart(20), Fade::new(20));
    }
}
