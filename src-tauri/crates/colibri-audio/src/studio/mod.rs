//! What the application can do: it joins the open project with the sound card.
//! The interface only calls these methods.

mod playing;
mod recording;
mod state;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use playing::PlayedTake;
use recording::ActiveTake;
pub use recording::RecordingNames;
pub use state::{LiveTake, PatternStatus, PlayedNotes, State, Status, Transport};

use crate::effects::equalizer;
use crate::engine::desk::Levels;
use crate::engine::input::Input;
use crate::engine::keyboard::Keyboard;
use crate::engine::metronome::Metronome;
use crate::engine::mix::{Mix, db_to_gain};
use crate::engine::player::{Player, Start};
use crate::engine::sequencer::Plan;
pub use crate::engine::tuning::Singing;
use crate::files::peaks;
use crate::files::session::{Imported, Session, write_json};
use crate::files::source::Source;
use crate::hearing::{Heard, hear};
use crate::instruments::{drum_kit, guitar, piano};
use crate::model::composer::Composer;
use crate::model::edit::{Edit, NewInstrument, patterns, takes};
use crate::model::effects::Equalizer;
use crate::model::guitar::GuitarPreset;
use crate::model::key::Key;
use crate::model::pattern::{Note, PatternId};
use crate::model::project::{Clip, ClipId, Project, TrackId};
use crate::model::tempo::{Clock, Tempo};
use crate::settings::{Changes, Settings};
use crate::{Error, Notice, Result};

/// For the notes heard in a recording.
const USUAL_VELOCITY: f32 = 85.0;

pub struct Studio {
    settings_file: PathBuf,
    settings: Settings,
    session: Option<Session>,
    /// How the project was left when a base was added to it.
    with_base: Option<Project>,
    player: Option<Player>,
    /// What the player is playing, instead of the song.
    previewing: Option<Preview>,
    /// The track that can be played live, with its own way to the sound card.
    keyboard: Option<(TrackId, Keyboard)>,
    /// What is being recorded from the keyboard.
    played: Option<PlayedTake>,
    input: Option<Input>,
    armed: Option<TrackId>,
    take: Option<ActiveTake>,
    /// Playhead while nothing sounds, in samples.
    position: u64,
    /// Where the playhead returns when stopping.
    return_to: u64,
    /// Messages the user has not seen yet.
    notices: Vec<Notice>,
    /// Changes whenever the interface has to ask for the state again.
    revision: u64,
    /// How many times the interface has received the state.
    answers: u64,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Preview {
    /// It repeats.
    Pattern(TrackId, PatternId),
    /// A recording, or what was heard in it. When the player is in 0, the
    /// recording would be in `from`.
    Recording { from: i64 },
}

/// See [`Studio::voice_work`].
pub struct VoiceWork {
    recordings: Vec<Arc<Source>>,
    cleaned: bool,
    moved: bool,
}

impl VoiceWork {
    pub fn run(self) {
        for recording in self.recordings {
            recording.prepare(self.cleaned, self.moved);
        }
    }
}

/// A recording whose tempo is wanted. It does not need the studio either.
pub struct Heeded {
    recording: Arc<Source>,
    signature: Tempo,
}

impl Heeded {
    pub fn hear(&self) -> Option<Heard> {
        hear(&self.recording, self.signature)
    }
}

/// A song with only this clip, as it was recorded.
fn alone(project: &Project, clip: Clip) -> Result<Project> {
    let mut alone = Project::new(String::new(), project.sample_rate);
    alone.tempo = project.tempo;
    let track = alone.add_track(String::new());
    alone.track_mut(track)?.audio_clips_mut()?.push(clip);
    Ok(alone)
}

/// A clip whose notes are wanted, to write them. It does not need the studio
/// either.
pub struct Written {
    recording: Arc<Source>,
    clip: Clip,
    clock: Clock,
}

impl Written {
    /// Where each note goes in the song. `amount`, from 0 to 1, is how many of
    /// them, and `grid` corrects their rhythm, in ticks.
    pub fn notes(&self, amount: f32, grid: Option<u64>) -> Result<Vec<Note>> {
        let heard = self.recording.sounding()?.notes(amount);
        let (from, to) = (self.clip.source_start, self.clip.source_end());
        let heard: Vec<_> = heard
            .into_iter()
            .filter(|note| (from..to).contains(&note.start))
            .collect();
        // What the model calls strong depends on the recording.
        let mut strengths: Vec<f32> = heard.iter().map(|note| note.strength).collect();
        strengths.sort_by(f32::total_cmp);
        let usual = strengths
            .get(strengths.len() / 2)
            .map_or(1.0, |usual| *usual);

        let grid = grid.unwrap_or(1).max(1);
        let place = |sample: u64| {
            let tick = self.clock.ticks(self.clip.timeline_start + sample - from);
            (tick + grid / 2) / grid * grid
        };
        let notes = heard.into_iter().map(|note| {
            let start = place(note.start);
            let end = place((note.start + note.length).min(to));
            Note {
                start,
                length: end.saturating_sub(start).max(grid),
                pitch: note.pitch,
                velocity: (USUAL_VELOCITY * note.strength / usual).clamp(35.0, 120.0) as u8,
            }
        });
        let mut notes: Vec<Note> = notes.collect();
        // With a grid, two of them can fall in the same place.
        notes.sort_by_key(|note| (note.start, note.pitch));
        notes.dedup_by_key(|note| (note.start, note.pitch));
        Ok(notes)
    }
}

/// A recording whose notes are wanted. Finding them can be slow, so it does not
/// need the studio.
pub struct Sung {
    recording: Arc<Source>,
    key: Option<Key>,
}

impl Sung {
    pub fn singing(&self) -> Singing {
        Singing::new(self.recording.analysis(), self.key)
    }
}

impl Studio {
    pub fn new(settings_file: PathBuf) -> Self {
        Self {
            settings: Settings::load(&settings_file),
            settings_file,
            session: None,
            with_base: None,
            player: None,
            previewing: None,
            keyboard: None,
            played: None,
            input: None,
            armed: None,
            take: None,
            position: 0,
            return_to: 0,
            notices: Vec::new(),
            revision: 0,
            answers: 0,
        }
    }

    // ----- What the interface shows

    pub fn state(&mut self) -> State {
        self.answers += 1;
        let mut notices = std::mem::take(&mut self.notices);
        if let Some(session) = &mut self.session {
            notices.extend(session.take_notices());
        }
        let session = self.session.as_ref();
        State {
            project: session.map(|session| session.project().clone()),
            folder: session.map(|session| session.folder().to_path_buf()),
            dirty: session.is_some_and(Session::has_unsaved_changes),
            can_undo: session.is_some_and(|session| session.history().can_undo()),
            can_redo: session.is_some_and(|session| session.history().can_redo()),
            base_added: self.is_base_last(),
            armed_track: self.armed,
            source_lengths: session.map_or_else(HashMap::new, |session| {
                let sources = session.bank().audio.iter();
                sources
                    .map(|(name, source)| (name.clone(), source.frames()))
                    .collect()
            }),
            settings: self.settings.clone(),
            notices,
            revision: self.revision,
            answer: self.answers,
        }
    }

    pub fn status(&mut self) -> Status {
        self.follow_devices();

        let reading = self.input.as_ref().map(Input::read);
        let (level, clipped) = reading
            .as_ref()
            .map_or((0.0, false), |reading| (reading.level, reading.clipped));
        let offset = self.player.as_ref().map_or(0, Player::offset);
        let transport = match &self.player {
            None => Transport::Stopped,
            Some(_) if self.is_recording() && offset < 0 => Transport::CountIn,
            Some(_) if self.is_recording() => Transport::Recording,
            Some(_) => match self.previewing {
                Some(Preview::Pattern(..)) => Transport::Pattern,
                Some(Preview::Recording { .. }) => Transport::Source,
                None => Transport::Playing,
            },
        };
        let countdown = (transport == Transport::CountIn).then(|| self.beats_in(offset));
        let frames = reading.as_ref().map_or(0, |reading| reading.frames);
        let take = self.live_take(frames);

        if let Some(error) = reading.and_then(|reading| reading.error) {
            self.interrupt(error);
        }
        Status {
            transport,
            position: self.current_position(),
            countdown,
            pattern: self.pattern_status(),
            source_position: self.source_position(),
            level,
            clipped,
            take,
            played: self.played_notes(),
            levels: self
                .player
                .as_ref()
                .map_or_else(Levels::default, Player::take_levels),
            revision: self.revision,
        }
    }

    fn beats_in(&self, offset: i64) -> u32 {
        self.session.as_ref().map_or(0, |session| {
            let clock = session.project().clock();
            let beat = clock.samples(clock.tempo.ticks_per_beat());
            offset.unsigned_abs().div_ceil(beat) as u32
        })
    }

    fn pattern_status(&self) -> Option<PatternStatus> {
        let Some(Preview::Pattern(track, pattern)) = self.previewing else {
            return None;
        };
        let project = self.session.as_ref()?.project();
        let length = project.pattern(pattern).ok()?.length(project.tempo);
        let position = self.player.as_ref()?.position();
        Some(PatternStatus {
            track,
            pattern,
            tick: project.clock().ticks(position) % length,
        })
    }

    fn source_position(&self) -> Option<u64> {
        match (self.previewing, &self.player) {
            (Some(Preview::Recording { from }), Some(player)) => {
                Some(player.position().saturating_add_signed(from))
            }
            _ => None,
        }
    }

    /// Bytes of the peaks recorded since the last call.
    pub fn take_live_peaks(&self) -> Vec<u8> {
        self.input
            .as_ref()
            .map_or_else(Vec::new, |input| peaks::to_bytes(&input.take_peaks()))
    }

    pub fn source_peaks(&self, source: &str, samples_per_peak: u32) -> Result<Vec<u8>> {
        let source = self.source(source)?;
        Ok(peaks::to_bytes(source.peaks().level(samples_per_peak)?))
    }

    pub fn sung(&self, source: &str) -> Result<Sung> {
        let project = self.session.as_ref().ok_or(Error::NoProject)?.project();
        Ok(Sung {
            recording: Arc::clone(self.source(source)?),
            key: project.key,
        })
    }

    pub fn written(&self, clip: ClipId) -> Result<Written> {
        let clip = self.audio_clip(clip)?.clone();
        Ok(Written {
            recording: Arc::clone(self.source(&clip.source)?),
            clip,
            clock: self.session()?.project().clock(),
        })
    }

    pub fn heeded(&self, source: &str) -> Result<Heeded> {
        Ok(Heeded {
            recording: Arc::clone(self.source(source)?),
            signature: self.session()?.project().tempo,
        })
    }

    fn source(&self, name: &str) -> Result<&Arc<Source>> {
        let session = self.session.as_ref().ok_or(Error::NoProject)?;
        let source = session.bank().audio.get(name);
        source.ok_or_else(|| Error::UnknownSource { name: name.into() })
    }

    /// The drawing of an equalizer: decibels at `points` frequencies.
    pub fn equalizer_curve(&self, equalizer: Equalizer, points: usize) -> Result<Vec<f32>> {
        const MAX_POINTS: usize = 1_000;
        let rate = self.session()?.project().sample_rate;
        Ok(equalizer::curve(equalizer, rate, points.min(MAX_POINTS)))
    }

    // ----- Projects

    /// Starts working with another project. Pending changes of the previous
    /// one are kept in its autosave.
    pub fn use_session(&mut self, session: Session) -> Result<()> {
        self.close_project()?;
        self.settings.remember_project(session.folder());
        self.write_settings();
        self.session = Some(session);
        Ok(())
    }

    /// Finishes what is in progress and keeps the pending changes. The project
    /// stays open, in case the next one cannot be.
    pub fn prepare_to_close(&mut self) -> Result<()> {
        self.stop()?;
        self.autosave()
    }

    pub fn close_project(&mut self) -> Result<()> {
        self.prepare_to_close()?;
        self.disarm();
        self.close_keyboard();
        self.session = None;
        self.with_base = None;
        self.position = 0;
        self.return_to = 0;
        self.revision += 1;
        Ok(())
    }

    pub fn save(&mut self) -> Result<()> {
        self.session_mut()?.save()
    }

    pub fn autosave(&mut self) -> Result<()> {
        match &mut self.session {
            Some(session) => session.autosave(),
            None => Ok(()),
        }
    }

    pub fn project(&self) -> Result<&Project> {
        Ok(self.session()?.project())
    }

    pub fn audio_folder(&self) -> Result<PathBuf> {
        Ok(self.session()?.audio_folder())
    }

    pub fn sample_rate(&self) -> u32 {
        self.session
            .as_ref()
            .map_or(0, |session| session.project().sample_rate)
    }

    /// Everything needed to export, so it can be done without blocking.
    pub fn song(&self) -> Result<Plan> {
        let session = self.session()?;
        Ok(Plan::song(session.project(), session.bank()))
    }

    /// The same for one track, although it is muted.
    pub fn track_alone(&self, track: TrackId) -> Result<Plan> {
        let session = self.session()?;
        let project = session.project().with_only(track)?;
        Ok(Plan::song(&project, session.bank()))
    }

    /// The same for each track that is not muted and has something, with its
    /// name. Together they are the song.
    pub fn tracks_apart(&self) -> Result<Vec<(String, Plan)>> {
        let tracks = self.session()?.project().tracks.iter();
        tracks
            .filter(|track| !track.muted && !track.is_empty())
            .map(|track| Ok((track.name.clone(), self.track_alone(track.id)?)))
            .collect()
    }

    pub fn add_import(
        &mut self,
        folder: &Path,
        imported: Imported,
        track: Option<TrackId>,
        at: u64,
    ) -> Result<()> {
        let session = self.session_mut()?;
        if session.audio_folder() != folder {
            return Err(Error::ProjectChanged);
        }
        session.add_import(imported, track, at)?;
        self.refresh_plan();
        Ok(())
    }

    // ----- Editing

    /// Reads the recordings that an edit needs, which takes a moment. It does
    /// not need the studio, so nothing else waits.
    pub fn prepare(edit: &Edit) -> Result<()> {
        match *edit {
            Edit::AddInstrumentTrack {
                instrument: NewInstrument::Piano,
                ..
            }
            | Edit::AddPianoNotes { .. }
            | Edit::SetPianoPreset { .. } => piano::prepare(),
            Edit::AddInstrumentTrack {
                instrument: NewInstrument::Guitar | NewInstrument::Chords,
                ..
            } => guitar::prepare(GuitarPreset::Steel)?,
            Edit::SetGuitarPreset { preset, .. } => guitar::prepare(preset)?,
            Edit::SetDrumPreset { preset, .. } => drum_kit::prepare(preset)?,
            _ => {}
        }
        Ok(())
    }

    /// What an edit of a voice needs from its recordings. It is slow, so it is
    /// done apart: everything else does not have to wait.
    pub fn voice_work(&self, edit: &Edit) -> Option<VoiceWork> {
        let (track, cleaned, moved) = match *edit {
            Edit::SetCleaning { track, cleaning } => (track, cleaning.is_heard(), false),
            Edit::ImproveVoice { track } => (track, true, false),
            Edit::SetTuning { track, tuning } => (track, false, tuning.is_heard()),
            Edit::SetVoice { track, voice } => (track, false, voice.is_heard()),
            Edit::SetChoir { track, choir } => (track, false, choir.is_heard()),
            Edit::SetTuningPreset { track, .. }
            | Edit::SetVoicePreset { track, .. }
            | Edit::SetChoirPreset { track, .. } => (track, false, true),
            _ => return None,
        };
        let session = self.session.as_ref()?;
        let track = session.project().track(track).ok()?;
        Some(VoiceWork {
            recordings: session.sources_of(track).cloned().collect(),
            cleaned,
            moved,
        })
    }

    pub fn edit(&mut self, edit: &Edit) -> Result<()> {
        if self.is_recording() && !edit.allowed_while_recording() {
            return Err(Error::RecordingBlocksEditing);
        }
        self.change_project(|session| session.edit(edit))
    }

    /// Adds music written with code, which is undone at once.
    pub fn add_base<E: From<Error>>(
        &mut self,
        write: impl FnOnce(&mut Composer) -> std::result::Result<(), E>,
    ) -> std::result::Result<(), E> {
        if self.is_recording() {
            return Err(Error::RecordingBlocksEditing.into());
        }
        // Apart from the project, so that nothing changes if it fails.
        let mut composer = Composer::new(self.session()?.project().clone());
        write(&mut composer)?;
        let project = composer.finish();
        self.change_project(|session| session.replace(project))?;
        self.with_base = Some(self.session()?.project().clone());
        Ok(())
    }

    /// Only while nothing else has changed: undoing would take that instead.
    pub fn remove_base(&mut self) -> Result<()> {
        if self.is_base_last() {
            self.undo()?;
        }
        Ok(())
    }

    /// It stays as one more part of the song. Undoing still takes it away.
    pub fn keep_base(&mut self) {
        self.with_base = None;
    }

    fn is_base_last(&self) -> bool {
        let project = self.session.as_ref().map(Session::project);
        project.is_some() && project == self.with_base.as_ref()
    }

    pub fn undo(&mut self) -> Result<()> {
        self.travel(Session::undo)
    }

    pub fn redo(&mut self) -> Result<()> {
        self.travel(Session::redo)
    }

    fn travel(&mut self, step: fn(&mut Session) -> bool) -> Result<()> {
        if self.is_recording() {
            return Err(Error::RecordingBlocksEditing);
        }
        self.change_project(|session| {
            step(session);
            Ok(())
        })
    }

    fn change_project(&mut self, change: impl FnOnce(&mut Session) -> Result<()>) -> Result<()> {
        let session = self.session_mut()?;
        let before = session.project().clock();
        change(session)?;
        let after = session.project().clock();
        if before != after {
            // The playhead stays on the same beat, not on the same second.
            let convert = |at| after.samples(before.ticks(at));
            self.position = convert(self.position);
            self.return_to = convert(self.return_to);
        }
        self.after_edit();
        Ok(())
    }

    fn after_edit(&mut self) {
        let armed_exists = self.session.as_ref().is_some_and(|session| {
            let tracks = &session.project().tracks;
            tracks.iter().any(|track| Some(track.id) == self.armed)
        });
        if !armed_exists {
            self.disarm();
        }
        self.refresh_keyboard();
        self.refresh_plan();
    }

    /// Whether a take is under way, of the microphone or of the keyboard.
    fn is_recording(&self) -> bool {
        self.take.is_some() || self.played.is_some()
    }

    /// Takes the last changes to what is sounding.
    fn refresh_plan(&mut self) {
        if self.player.is_none() {
            return;
        }
        let plan = match self.previewing {
            Some(Preview::Pattern(track, pattern)) => self.pattern_plan(track, pattern),
            // It is asked for again with each change.
            Some(Preview::Recording { .. }) => return self.silence(),
            None => self.song_plan(self.take.is_some()),
        };
        match (plan, &mut self.player) {
            (Ok(plan), Some(player)) => player.update(plan),
            // The pattern being heard was deleted.
            _ => self.silence(),
        }
    }

    fn song_plan(&self, recording: bool) -> Result<Plan> {
        let region = self.session()?.project().loop_region;
        let metronome = self.settings.metronome.then(|| self.metronome());
        let mut project = self.sounding_project()?;
        if let (true, Some(track)) = (recording, self.armed) {
            // What was there would be heard under what is sung now.
            takes::silence_from(&mut project, track, self.return_to)?;
        }
        let song = Plan::song(&project, self.session()?.bank());
        let clock = song.clock;
        Ok(Plan {
            // With an empty song, the metronome can be used to practice.
            endless: recording || song.mix.length() == 0,
            metronome: metronome.transpose()?,
            // A take is a single pass.
            loop_region: (region.enabled && !recording)
                .then(|| clock.samples(region.start)..clock.samples(region.end)),
            ..song
        })
    }

    fn pattern_plan(&self, track: TrackId, pattern: PatternId) -> Result<Plan> {
        let project = self.sounding_project()?;
        // Whoever records needs to hear the beat, although the pattern is empty.
        let metronome = self.played.is_some().then(|| self.metronome());
        Ok(Plan {
            mix: Mix::of_pattern(&project, track, pattern, self.session()?.bank())?,
            clock: project.clock(),
            metronome: metronome.transpose()?,
            loop_region: None,
            endless: true,
        })
    }

    /// The project with what was just played, which is not an edit until the
    /// take ends.
    fn sounding_project(&self) -> Result<Project> {
        let mut project = self.session()?.project().clone();
        if let Some(played) = &self.played {
            played.add_to(&mut project)?;
        }
        Ok(project)
    }

    /// Without the echo and the reverb that remain at the end.
    fn song_length(&self) -> u64 {
        let session = self.session.as_ref();
        session.map_or(0, |session| session.project().length())
    }

    fn metronome(&self) -> Result<Metronome> {
        Ok(Metronome {
            clock: self.session()?.project().clock(),
            gain: db_to_gain(self.settings.metronome_db),
        })
    }

    // ----- Transport

    pub fn play(&mut self) -> Result<()> {
        if self.played.is_some() {
            return self.pause();
        }
        if self.previewing.is_some() {
            self.silence();
        }
        if self.player.is_some() {
            return Ok(());
        }
        let plan = self.song_plan(false)?;
        if plan.mix.length() == 0 && plan.metronome.is_none() {
            return Err(Error::NothingToPlay);
        }
        match &plan.loop_region {
            Some(region) if self.position >= region.end => self.position = region.start,
            None if !plan.endless && self.position >= self.song_length() => self.position = 0,
            _ => {}
        }
        self.return_to = self.position;
        self.start_player(plan, self.position)
    }

    /// Repeats one pattern alone, or stops it if it was already sounding.
    pub fn play_pattern(&mut self, track: TrackId, pattern: PatternId) -> Result<()> {
        if self.take.is_some() {
            return Err(Error::RecordingBlocksPatterns);
        }
        let was_playing = self.previewing == Some(Preview::Pattern(track, pattern));
        self.pause()?;
        if !was_playing {
            let plan = self.pattern_plan(track, pattern)?;
            self.start_player(plan, 0)?;
            self.previewing = Some(Preview::Pattern(track, pattern));
        }
        Ok(())
    }

    /// Plays the source of a clip from one of its samples, with clicks as if its
    /// tempo were this one and a bar began in `first_bar`.
    pub fn play_with_clicks(
        &mut self,
        clip: ClipId,
        centi_bpm: u32,
        first_bar: u64,
        from: u64,
    ) -> Result<()> {
        if self.is_recording() {
            return Err(Error::RecordingBlocksEditing);
        }
        let (plan, start) = self.clicks_plan(clip, centi_bpm, first_bar)?;
        self.pause()?;
        self.start_player(plan, from.saturating_sub(start))?;
        self.previewing = Some(Preview::Recording {
            from: start.cast_signed(),
        });
        Ok(())
    }

    /// Also says in which sample of the source it begins.
    fn clicks_plan(&self, clip: ClipId, centi_bpm: u32, first_bar: u64) -> Result<(Plan, u64)> {
        let mut project = self.session()?.project().clone();
        project.tempo = project.tempo.with_bpm(centi_bpm);
        let mut clip = self.audio_clip(clip)?.clone();
        let frames = self.source(&clip.source)?.frames();

        // The song begins in the first bar that fits in the recording.
        let clock = project.clock();
        let first_bar = first_bar.min(frames);
        let bars = clock.ticks(first_bar) / clock.tempo.ticks_per_bar();
        let start = first_bar.saturating_sub(clock.samples(bars * clock.tempo.ticks_per_bar()));
        clip.timeline_start = 0;
        clip.source_start = start;
        clip.length = frames.saturating_sub(start);
        (clip.fade_in, clip.fade_out) = Default::default();
        // Alone and as it was recorded.
        let alone = alone(&project, clip)?;

        let metronome = Metronome {
            clock,
            gain: db_to_gain(self.settings.metronome_db),
        };
        let plan = Plan {
            metronome: Some(metronome),
            ..Plan::song(&alone, self.session()?.bank())
        };
        Ok((plan, start))
    }

    /// Plays a clip alone from a place of the song or, instead, the notes that
    /// were heard in it.
    pub fn play_heard(&mut self, clip: ClipId, notes: Option<Vec<Note>>, from: u64) -> Result<()> {
        if self.is_recording() {
            return Err(Error::RecordingBlocksEditing);
        }
        let project = self.session()?.project();
        let clip = self.audio_clip(clip)?.clone();
        let ahead = clip.source_start.cast_signed() - clip.timeline_start.cast_signed();
        let alone = match notes {
            None => alone(project, clip)?,
            Some(notes) => {
                let mut piano = Project::new(String::new(), project.sample_rate);
                piano.tempo = project.tempo;
                patterns::add_piano_notes(&mut piano, String::new(), "", &notes)?;
                piano
            }
        };
        let plan = Plan::song(&alone, self.session()?.bank());
        self.pause()?;
        self.start_player(plan, from)?;
        self.previewing = Some(Preview::Recording { from: ahead });
        Ok(())
    }

    fn audio_clip(&self, id: ClipId) -> Result<&Clip> {
        let mut clips = self.session()?.project().audio_clips();
        clips.find(|clip| clip.id == id).ok_or(Error::UnknownClip)
    }

    fn silence(&mut self) {
        self.player = None;
        self.previewing = None;
    }

    /// Stops the sound and leaves the playhead where it is.
    pub fn pause(&mut self) -> Result<()> {
        self.finish_played()?;
        if self.take.is_some() {
            return self.finish_take();
        }
        self.position = self.current_position();
        self.silence();
        Ok(())
    }

    /// Stops the sound and returns to where playback began.
    pub fn stop(&mut self) -> Result<()> {
        self.finish_played()?;
        if self.take.is_some() {
            return self.finish_take();
        }
        if self.previewing.is_some() {
            self.silence();
        }
        if self.player.take().is_some() {
            self.position = self.return_to;
        }
        Ok(())
    }

    pub fn seek(&mut self, position: u64) -> Result<()> {
        if self.is_recording() {
            return Ok(());
        }
        self.position = position;
        self.return_to = position;
        if self.previewing.is_none() && self.player.take().is_some() {
            let plan = self.song_plan(false)?;
            if plan.endless || position < self.song_length() {
                self.start_player(plan, position)?;
            }
        }
        Ok(())
    }

    fn start_player(&mut self, plan: Plan, position: u64) -> Result<()> {
        self.start_player_after(plan, position, None)
    }

    fn start_player_after(
        &mut self,
        plan: Plan,
        position: u64,
        count_in: Option<Metronome>,
    ) -> Result<()> {
        let start = Start { position, count_in };
        self.player = Some(Player::start(plan, start)?);
        Ok(())
    }

    fn current_position(&self) -> u64 {
        match (&self.player, &self.session) {
            (Some(_), _) if self.previewing.is_some() => self.position,
            // The silent tail after the last clip is not part of the song.
            (Some(player), Some(session)) if self.take.is_none() => {
                match session.project().length() {
                    0 => player.position(),
                    length => player.position().min(length.max(self.position)),
                }
            }
            (Some(player), _) => player.position(),
            (None, _) => self.position,
        }
    }

    /// Notices what the devices did on their own: ending or disconnecting.
    fn follow_devices(&mut self) {
        self.align_take();
        self.follow_keyboard();
        if self.input.as_ref().is_some_and(Input::has_failed) {
            self.interrupt(Error::MicrophoneDisconnected);
            self.disarm();
        }
        if self.player.as_ref().is_some_and(Player::has_failed) {
            self.interrupt(Error::OutputDisconnected);
        }
        if self.player.as_ref().is_some_and(Player::has_ended) {
            if let Err(error) = self.finish_played() {
                self.notices.push(error.into());
            }
            // The song did not move while something else was heard.
            if self.previewing.is_none() {
                self.position = self.return_to;
            }
            self.silence();
        }
    }

    /// Stops everything because of a problem, keeping what was recorded.
    fn interrupt(&mut self, error: Error) {
        self.notices.push(error.into());
        if let Err(error) = self.pause() {
            self.notices.push(error.into());
        }
        self.revision += 1;
    }

    // ----- Preferences

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// Changes only the preferences that `changes` contains: two changes that
    /// arrive together do not undo each other.
    pub fn change_settings(&mut self, mut changes: Changes) -> Result<()> {
        // The list of recent projects is not edited by the interface.
        changes.remove("recent");
        let settings = self.settings.clone().with(changes);
        let input_changed = settings.input_device != self.settings.input_device
            || settings.monitoring != self.settings.monitoring;
        if input_changed && self.take.is_some() {
            return Err(Error::RecordingBlocksMicrophone);
        }

        self.settings = settings;
        self.write_settings();
        self.refresh_plan();
        if input_changed && self.input.take().is_some() {
            let reopened = self.open_input();
            if reopened.is_err() {
                self.disarm();
            }
            return reopened;
        }
        Ok(())
    }

    fn write_settings(&mut self) {
        if let Err(error) = write_json(&self.settings_file, &self.settings) {
            self.notices.push(error.into());
        }
    }

    fn session(&self) -> Result<&Session> {
        self.session.as_ref().ok_or(Error::NoProject)
    }

    fn session_mut(&mut self) -> Result<&mut Session> {
        self.session.as_mut().ok_or(Error::NoProject)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::session;
    use crate::files::wav::{self, Audio};
    use crate::model::edit::NewInstrument;
    use crate::model::piano::PianoPreset;
    use crate::model::tempo::LoopRegion;
    use crate::testing;

    fn studio(root: &Path) -> Studio {
        let mut studio = Studio::new(root.join("settings.json"));
        let session = Session::create(&root.join("Canción"), 48_000, "Voz").unwrap();
        studio.use_session(session).unwrap();
        studio
    }

    #[test]
    fn without_a_project_nothing_breaks() {
        let root = tempfile::tempdir().unwrap();
        let mut studio = Studio::new(root.path().join("settings.json"));

        assert_eq!(studio.play(), Err(Error::NoProject));
        let names = RecordingNames {
            track: "Voz".into(),
            file: "toma".into(),
        };
        assert_eq!(studio.record(&names), Err(Error::NoProject));
        assert_eq!(studio.undo(), Err(Error::NoProject));
        assert_eq!(studio.status().transport, Transport::Stopped);
        assert!(studio.state().project.is_none());
    }

    #[test]
    fn a_recording_is_heard_with_its_first_bar_on_a_click() {
        let root = tempfile::tempdir().unwrap();
        let mut studio = studio(root.path());
        let file = root.path().join("base.wav");
        let audio = Audio {
            samples: vec![0.1; 480_000],
            channels: 1,
            sample_rate: 48_000,
        };
        wav::write(&file, &audio).unwrap();
        let folder = studio.audio_folder().unwrap();
        let imported = session::import_file(&file, &folder, 48_000).unwrap();
        studio.add_import(&folder, imported, None, 0).unwrap();
        let before = studio.project().unwrap().clone();
        let clip = before.audio_clips().next().unwrap().id;

        // A bar lasts 2 seconds: this one begins 1000 samples after the third.
        let (plan, start) = studio.clicks_plan(clip, 12_000, 289_000).unwrap();
        assert_eq!(start, 1_000);
        assert_eq!(plan.mix.length(), 479_000);
        assert!(plan.metronome.is_some());
        assert_eq!(studio.project().unwrap(), &before);
        let missing = studio.clicks_plan(99, 12_000, 0);
        assert_eq!(missing.err(), Some(Error::UnknownClip));
    }

    #[test]
    fn heard_notes_are_written_where_the_clip_plays_them() {
        let source = {
            let mut samples = vec![0.0; 240_000];
            for (start, pitch) in [(48_000_u64, 60), (120_000, 67)] {
                let tone = piano::Tone::new(PianoPreset::Concert.piano(), pitch, 0.7, 48_000);
                for age in 0..tone.length(40_000).min(240_000 - start) {
                    samples[(start + age) as usize] += tone.at(age, 40_000)[0];
                }
            }
            Source::new(samples, 1, 48_000)
        };
        // It begins one second and a half inside the source, after the first
        // note, and two seconds inside the song.
        let clip = Clip {
            id: 1,
            source: "a.wav".into(),
            timeline_start: 96_000,
            source_start: 72_000,
            length: 168_000,
            fade_in: Default::default(),
            fade_out: Default::default(),
        };
        let clock = Clock {
            tempo: Tempo::default().with_bpm(12_000),
            sample_rate: 48_000,
        };
        let written = Written {
            recording: Arc::new(source),
            clip,
            clock,
        };
        // The second note sounds at 3 s of the song: 6 quarters.
        let notes = written.notes(0.5, Some(240)).unwrap();
        let places: Vec<_> = notes.iter().map(|note| (note.start, note.pitch)).collect();
        assert_eq!(places, [(6 * 960, 67)]);
        assert_eq!(notes[0].length % 240, 0);
        let free = written.notes(0.5, None).unwrap();
        assert!(free[0].start.abs_diff(6 * 960) < 100, "{free:?}");
    }

    #[test]
    fn opening_a_project_remembers_it() {
        let root = tempfile::tempdir().unwrap();
        let mut studio = studio(root.path());
        let folder = studio.state().folder.unwrap();
        studio
            .change_settings(
                serde_json::from_str(r#"{ "latencyMs": 9000, "recent": [] }"#).unwrap(),
            )
            .unwrap();

        let reopened = Studio::new(root.path().join("settings.json"));
        assert_eq!(reopened.settings.recent, [folder]);
        assert_eq!(reopened.settings.latency_ms, 500);
    }

    #[test]
    fn a_project_that_cannot_be_opened_does_not_close_the_current_one() {
        let root = tempfile::tempdir().unwrap();
        let mut studio = studio(root.path());
        let folder = studio.state().folder.unwrap();
        studio
            .edit(&Edit::AddTrack {
                name: "Otra".into(),
            })
            .unwrap();

        studio.prepare_to_close().unwrap();
        assert!(Session::open(&root.path().join("missing")).is_err());
        assert_eq!(studio.state().project.unwrap().tracks.len(), 2);

        // The same project can be opened again, with its pending changes.
        studio.use_session(Session::open(&folder).unwrap()).unwrap();
        assert_eq!(studio.state().project.unwrap().tracks.len(), 2);
    }

    #[test]
    fn closing_keeps_pending_changes() {
        let root = tempfile::tempdir().unwrap();
        let mut studio = studio(root.path());
        let folder = studio.state().folder.unwrap();
        studio
            .edit(&Edit::AddTrack {
                name: "Otra".into(),
            })
            .unwrap();
        studio.close_project().unwrap();

        let session = Session::open(&folder).unwrap();
        assert_eq!(session.project().tracks.len(), 2);
    }

    #[test]
    fn the_playhead_stays_on_its_beat_when_the_tempo_changes() {
        let root = tempfile::tempdir().unwrap();
        let mut studio = studio(root.path());
        // Third beat at 90 BPM.
        studio.seek(64_000).unwrap();
        studio.edit(&Edit::SetBpm { centi_bpm: 18_000 }).unwrap();
        assert_eq!(studio.status().position, 32_000);

        studio.undo().unwrap();
        assert_eq!(studio.status().position, 64_000);
    }

    #[test]
    fn only_audio_tracks_can_be_armed() {
        let root = tempfile::tempdir().unwrap();
        let mut studio = studio(root.path());
        studio
            .edit(&testing::new_track(NewInstrument::Drums))
            .unwrap();

        assert!(matches!(studio.arm(Some(2)), Err(Error::TrackIsInstrument)));
    }

    #[test]
    fn a_take_ignores_the_loop() {
        let root = tempfile::tempdir().unwrap();
        let mut studio = studio(root.path());
        let region = LoopRegion {
            enabled: true,
            start: 0,
            end: 3840,
        };
        studio.edit(&Edit::SetLoop { region }).unwrap();

        assert_eq!(
            studio.song_plan(false).unwrap().loop_region,
            Some(0..128_000)
        );
        let take = studio.song_plan(true).unwrap();
        assert!(take.loop_region.is_none() && take.endless);
    }

    #[test]
    fn an_empty_project_has_nothing_to_play() {
        let root = tempfile::tempdir().unwrap();
        assert!(studio(root.path()).play().is_err());
    }

    #[test]
    fn a_base_is_removed_only_while_it_is_the_last_change() {
        let root = tempfile::tempdir().unwrap();
        let mut studio = studio(root.path());
        let write = |song: &mut Composer| song.voice_track().map(|_| ());
        let tracks = |studio: &Studio| studio.project().unwrap().tracks.len();
        let before = tracks(&studio);

        let wrong = studio.add_base(|song| {
            song.voice_track()?;
            Err(Error::InvalidBars)
        });
        assert_eq!((wrong, tracks(&studio)), (Err(Error::InvalidBars), before));

        studio.add_base(write).unwrap();
        assert!(studio.state().base_added);
        studio.remove_base().unwrap();
        assert_eq!(tracks(&studio), before);
        assert!(!studio.state().base_added);

        studio.add_base(write).unwrap();
        studio.edit(&Edit::SetMasterVolume { db: -3.0 }).unwrap();
        studio.remove_base().unwrap();
        assert_eq!(tracks(&studio), before + 1);
        studio.undo().unwrap();
        assert!(studio.state().base_added);

        studio.keep_base();
        assert!(!studio.state().base_added);
        studio.remove_base().unwrap();
        assert_eq!(tracks(&studio), before + 1);
    }
}
