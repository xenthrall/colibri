//! An open project: the folder on disk, the model, its audio and its history.
//!
//! ```text
//! Mi canción/
//!   project.json     last save chosen by the user
//!   autosave.json    changes not saved yet; its presence means recovery
//!   recording.json   recording in progress; its presence means recovery
//!   audio/           original WAV files, never modified
//! ```

use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::engine::mix::SoundBank;
use crate::engine::resample::resample;
use crate::files::migrate::{self, FORMAT_VERSION};
use crate::files::source::{Source, Sources};
use crate::instruments::drum_kit;
use crate::instruments::melodic::Melodic;
use crate::model::edit::Edit;
use crate::model::edit::takes;
use crate::model::history::History;
use crate::model::instrument::Instrument;
use crate::model::project::{Clip, Fade, KeptTake, Project, Track, TrackId};
use crate::{Action, Error, Notice, Result, files::decode, files::wav};

const PROJECT_FILE: &str = "project.json";
const AUTOSAVE_FILE: &str = "autosave.json";
const RECORDING_FILE: &str = "recording.json";
const AUDIO_FOLDER: &str = "audio";

pub struct Session {
    folder: PathBuf,
    project: Project,
    bank: SoundBank,
    history: History,
    saved: Project,
    autosaved: Project,
    /// Something the user should know about how the project was opened.
    notices: Vec<Notice>,
}

/// Reads the recordings that an instrument needs, only the first time.
pub fn prepare_instrument(instrument: &Instrument) -> Result<()> {
    match instrument {
        Instrument::Drums(kit) => drum_kit::prepare(kit.preset),
        other => Melodic::of(other).map_or(Ok(()), Melodic::prepare),
    }
}

#[derive(Serialize)]
struct ProjectFileOut<'a> {
    version: u64,
    #[serde(flatten)]
    project: &'a Project,
}

/// Where a recording belongs. It is written to disk while recording, so the
/// clip can be rebuilt if the app is closed abruptly.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Take {
    pub file: String,
    pub track: TrackId,
    pub timeline_start: u64,
    pub source_start: u64,
}

/// An external file, already copied to the project's `audio/` folder.
pub struct Imported {
    file: String,
    name: String,
    source: Source,
}

impl Session {
    /// `track` is the name of its first track, which is empty.
    pub fn create(folder: &Path, sample_rate: u32, track: &str) -> Result<Self> {
        let name = folder.file_name().unwrap_or(folder.as_os_str());
        let mut project = Project::new(name.to_string_lossy().into_owned(), sample_rate);
        project.add_track(track.into());
        Self::keep(folder, project)
    }

    /// Gives its own folder to a project without recordings.
    pub fn keep(folder: &Path, project: Project) -> Result<Self> {
        let occupied = std::fs::read_dir(folder).is_ok_and(|mut entries| entries.next().is_some());
        if occupied {
            return Err(Error::FolderInUse);
        }
        std::fs::create_dir_all(folder.join(AUDIO_FOLDER))
            .map_err(|error| Error::failed(Action::CreateProject, error))?;

        let mut session = Self {
            folder: folder.to_path_buf(),
            bank: SoundBank::new(project.sample_rate),
            saved: project.clone(),
            autosaved: project.clone(),
            project,
            history: History::default(),
            notices: Vec::new(),
        };
        session.save()?;
        Ok(session)
    }

    pub fn open(folder: &Path) -> Result<Self> {
        let saved = read_project(&folder.join(PROJECT_FILE))?;
        let mut session = Self {
            folder: folder.to_path_buf(),
            project: saved.clone(),
            autosaved: saved.clone(),
            bank: SoundBank::new(saved.sample_rate),
            saved,
            history: History::default(),
            notices: Vec::new(),
        };

        let autosave = folder.join(AUTOSAVE_FILE);
        if let Ok(recovered) = read_project(&autosave)
            && recovered != session.project
        {
            // The saved version stays one "undo" away.
            session.history.record(session.project.clone(), None);
            session.project = recovered.clone();
            session.autosaved = recovered;
            session.notices.push(Notice::ChangesRecovered);
        }

        session.load_sources();
        session.recover_recording();
        for track in &session.project.tracks {
            for source in session.sources_of(track) {
                source.prepare(track.is_cleaned(), track.is_moved());
            }
        }
        for instrument in session.project.instruments() {
            // Without its recordings the song can still be opened.
            if let Err(error) = prepare_instrument(instrument) {
                let notice = Notice::from(error);
                if !session.notices.contains(&notice) {
                    session.notices.push(notice);
                }
            }
        }
        Ok(session)
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    pub fn audio_folder(&self) -> PathBuf {
        self.folder.join(AUDIO_FOLDER)
    }

    pub fn project(&self) -> &Project {
        &self.project
    }

    pub fn bank(&self) -> &SoundBank {
        &self.bank
    }

    pub fn history(&self) -> &History {
        &self.history
    }

    pub fn has_unsaved_changes(&self) -> bool {
        self.project != self.saved
    }

    pub fn take_notices(&mut self) -> Vec<Notice> {
        std::mem::take(&mut self.notices)
    }

    pub fn edit(&mut self, edit: &Edit) -> Result<()> {
        self.change(edit.merge_key(), |project, sources| {
            edit.apply(project, sources)
        })
    }

    /// Many edits already made to a copy of the project, undone as one.
    pub fn replace(&mut self, edited: Project) -> Result<()> {
        self.change(None, |project, _| {
            *project = edited;
            Ok(())
        })
    }

    pub fn undo(&mut self) -> bool {
        self.history.undo(&mut self.project)
    }

    pub fn redo(&mut self) -> bool {
        self.history.redo(&mut self.project)
    }

    pub fn save(&mut self) -> Result<()> {
        write_project(&self.folder.join(PROJECT_FILE), &self.project)?;
        self.saved = self.project.clone();
        self.remove(AUTOSAVE_FILE);
        self.autosaved = self.project.clone();
        Ok(())
    }

    /// Writes the pending changes apart, without touching the user's save.
    pub fn autosave(&mut self) -> Result<()> {
        if self.project == self.autosaved {
            return Ok(());
        }
        if self.has_unsaved_changes() {
            write_project(&self.folder.join(AUTOSAVE_FILE), &self.project)?;
        } else {
            self.remove(AUTOSAVE_FILE);
        }
        self.autosaved = self.project.clone();
        Ok(())
    }

    /// First free name such as `grabacion-003.wav`.
    pub fn free_audio_name(&self, stem: &str) -> String {
        free_name(&self.audio_folder(), stem)
    }

    /// Refuses a track where a recording cannot go.
    pub fn check_can_record(&mut self, track: TrackId) -> Result<()> {
        self.project.track_mut(track)?.audio_clips_mut()?;
        Ok(())
    }

    /// A new track for a recording.
    pub fn add_track(&mut self, name: &str) -> TrackId {
        self.history.record(self.project.clone(), None);
        self.project.add_track(name.into())
    }

    pub fn write_take(&self, take: &Take) -> Result<()> {
        write_json(&self.folder.join(RECORDING_FILE), take)
    }

    /// Forgets a recording that was never useful, together with its file.
    pub fn discard_take(&self, take: &Take) {
        // The file was created by this app moments ago for this take.
        let _ = std::fs::remove_file(self.audio_folder().join(&take.file));
        self.remove(RECORDING_FILE);
    }

    /// Turns a finished recording into a clip. Returns false if it was so
    /// short that nothing was left after aligning it.
    pub fn add_take(&mut self, take: &Take) -> Result<bool> {
        let source = Source::load(
            &self.audio_folder().join(&take.file),
            self.project.sample_rate,
        )?;
        let length = source.frames().saturating_sub(take.source_start);
        if length == 0 {
            self.discard_take(take);
            return Ok(false);
        }

        let source = Arc::new(source);
        if let Ok(track) = self.project.track(take.track) {
            let (cleaned, moved) = (track.is_cleaned(), track.is_moved());
            // Ahead of time, so that listening to the take does not have to wait.
            let source = Arc::clone(&source);
            std::thread::spawn(move || source.prepare(cleaned, moved));
        }
        self.bank.audio.insert(take.file.clone(), source);
        self.change(None, |project, sources| {
            let recorded = KeptTake {
                id: 0,
                source: take.file.clone(),
                timeline_start: take.timeline_start,
                source_start: take.source_start,
                length,
            };
            let track = match project.track_mut(take.track) {
                Ok(track) => track.id,
                Err(_) => {
                    let name = take.file.trim_end_matches(".wav");
                    project.add_track(name.into())
                }
            };
            takes::record(project, sources, track, recorded)
        })?;
        // The clip has to be on disk before forgetting about the recording.
        self.autosave()?;
        self.remove(RECORDING_FILE);
        Ok(true)
    }

    /// Places an imported file in a track, or in a new one named after it.
    pub fn add_import(
        &mut self,
        imported: Imported,
        track: Option<TrackId>,
        timeline_start: u64,
    ) -> Result<()> {
        let length = imported.source.frames();
        self.bank
            .audio
            .insert(imported.file.clone(), Arc::new(imported.source));
        self.change(None, |project, _| {
            let clip = Clip {
                id: project.next_clip_id(),
                source: imported.file,
                timeline_start,
                source_start: 0,
                length,
                fade_in: Fade::default(),
                fade_out: Fade::default(),
            };
            let track = track.unwrap_or_else(|| project.add_track(imported.name));
            project.track_mut(track)?.audio_clips_mut()?.push(clip);
            Ok(())
        })
    }

    /// Applies a change completely or not at all, and remembers it.
    fn change(
        &mut self,
        merge_key: Option<String>,
        change: impl FnOnce(&mut Project, &Sources) -> Result<()>,
    ) -> Result<()> {
        let mut project = self.project.clone();
        change(&mut project, &self.bank.audio)?;
        if project != self.project {
            let before = std::mem::replace(&mut self.project, project);
            self.history.record(before, merge_key);
        }
        Ok(())
    }

    /// The recordings that a track uses.
    pub fn sources_of(&self, track: &Track) -> impl Iterator<Item = &Arc<Source>> {
        let recordings = track.recordings();
        recordings.filter_map(|name| self.bank.audio.get(name))
    }

    fn load_sources(&mut self) {
        // The saved version is also included, because it can be undone to.
        let mut names: Vec<String> = self
            .project
            .tracks
            .iter()
            .chain(&self.saved.tracks)
            .flat_map(Track::recordings)
            .cloned()
            .collect();
        names.sort();
        names.dedup();

        for name in names {
            // A project file from someone else must not read outside its folder.
            let is_plain_name = Path::new(&name).file_name() == Some(name.as_ref());
            let loaded = if is_plain_name {
                Source::load(&self.audio_folder().join(&name), self.project.sample_rate)
            } else {
                Err(Error::UnknownSource { name: name.clone() })
            };
            match loaded {
                Ok(source) => {
                    self.bank.audio.insert(name, Arc::new(source));
                }
                Err(_) => self.notices.push(Notice::SourceMissing { name }),
            }
        }
    }

    fn recover_recording(&mut self) {
        let path = self.folder.join(RECORDING_FILE);
        let Ok(bytes) = std::fs::read(&path) else {
            return;
        };
        let recovered = serde_json::from_slice::<Take>(&bytes)
            .map_err(|error| wav::read_error(&path, error))
            .and_then(|take| self.add_take(&take));
        self.notices.push(match recovered {
            Ok(true) => Notice::TakeRecovered,
            Ok(false) => return,
            Err(error) => {
                // Kept with another name: the WAV may still be rescued by hand.
                let _ = std::fs::rename(&path, self.folder.join("recording-failed.json"));
                Notice::TakeNotRecovered { error }
            }
        });
    }

    fn remove(&self, file: &str) {
        let _ = std::fs::remove_file(self.folder.join(file));
    }
}

/// Decodes a file and stores a copy in the project's audio folder. It can take
/// a while, so it does not need the session.
pub fn import_file(path: &Path, audio_folder: &Path, sample_rate: u32) -> Result<Imported> {
    let audio = decode::decode(path)?;
    let name = path.file_stem().unwrap_or(path.as_os_str());
    let name = name.to_string_lossy().into_owned();
    let file = free_name(audio_folder, &name);
    wav::write(&audio_folder.join(&file), &audio)?;

    let samples = resample(
        audio.samples,
        audio.channels,
        audio.sample_rate,
        sample_rate,
    )?;
    Ok(Imported {
        file,
        name,
        source: Source::new(samples, audio.channels, sample_rate),
    })
}

fn free_name(folder: &Path, stem: &str) -> String {
    let mut number = 1;
    loop {
        let name = format!("{stem}-{number:03}.wav");
        if !folder.join(&name).exists() {
            return name;
        }
        number += 1;
    }
}

fn read_project(path: &Path) -> Result<Project> {
    let bytes = std::fs::read(path).map_err(|error| Error::failed(Action::OpenProject, error))?;
    let damaged = |error| Error::failed(Action::ReadProject, error);

    let file: Value = serde_json::from_slice(&bytes).map_err(damaged)?;
    let project: Project = serde_json::from_value(migrate::upgrade(file)?).map_err(damaged)?;
    project.check()?;
    Ok(project)
}

fn write_project(path: &Path, project: &Project) -> Result<()> {
    write_json(
        path,
        &ProjectFileOut {
            version: FORMAT_VERSION,
            project,
        },
    )
}

/// Writes a temporary file and renames it: a power cut leaves either the old
/// version or the new one, never half a file.
pub fn write_json(path: &Path, value: &impl Serialize) -> Result<()> {
    let failed = |error: std::io::Error| Error::failed(Action::SaveChanges, error);
    let json = serde_json::to_vec_pretty(value).map_err(|error| failed(error.into()))?;
    let temporary = path.with_extension("json.tmp");
    std::fs::write(&temporary, json).map_err(failed)?;
    std::fs::rename(&temporary, path).map_err(failed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::wav::Audio;
    use crate::model::choir::ChoirPreset;
    use crate::model::cleaning::Cleaning;
    use crate::model::edit::NewInstrument;
    use crate::model::effects::{Mixer, TrackEffects};
    use crate::model::instrument::DrumPreset;
    use crate::model::pattern::{Pattern, PatternKind};
    use crate::model::piano::PianoPreset;
    use crate::model::tuning::TuningPreset;
    use crate::model::voice::VoicePreset;
    use crate::testing::{self, RATE};
    use serde_json::json;

    fn write_tone(path: &Path, frames: usize, sample_rate: u32) {
        let audio = Audio {
            samples: (0..frames).map(|i| (i as f32 * 0.05).sin() * 0.5).collect(),
            channels: 1,
            sample_rate,
        };
        wav::write(path, &audio).unwrap();
    }

    /// A new project with an imported clip of one second.
    fn session(root: &Path) -> Session {
        let external = root.join("guitarra.wav");
        write_tone(&external, RATE as usize, RATE);
        let mut session = Session::create(&root.join("Canción"), RATE, "Voz").unwrap();
        let imported = import_file(&external, &session.audio_folder(), RATE).unwrap();
        session.add_import(imported, Some(1), 500).unwrap();
        session
    }

    #[test]
    fn saving_and_opening_gives_the_same_project() {
        let root = tempfile::tempdir().unwrap();
        let mut original = session(root.path());
        original
            .edit(&Edit::SplitClip {
                clip: 1,
                at: 20_000,
            })
            .unwrap();
        original
            .edit(&Edit::SetFadeIn {
                clip: 2,
                length: 900,
            })
            .unwrap();
        original.save().unwrap();

        let mut opened = Session::open(original.folder()).unwrap();
        assert_eq!(opened.project(), original.project());
        assert_eq!(opened.bank().audio.len(), 1);
        assert!(!opened.has_unsaved_changes());
        assert!(opened.take_notices().is_empty());
        assert_eq!(opened.project().name, "Canción");
    }

    #[test]
    fn undo_and_redo_restore_every_edit() {
        let root = tempfile::tempdir().unwrap();
        let mut session = session(root.path());
        let before = session.project().clone();
        session.edit(&Edit::DuplicateClip { clip: 1 }).unwrap();
        session.edit(&Edit::DeleteClip { clip: 1 }).unwrap();
        let after = session.project().clone();

        assert!(session.undo() && session.undo());
        assert_eq!(session.project(), &before);
        assert!(session.redo() && session.redo());
        assert_eq!(session.project(), &after);
    }

    #[test]
    fn an_edit_without_effect_is_not_a_step() {
        let root = tempfile::tempdir().unwrap();
        let mut session = Session::create(&root.path().join("p"), RATE, "Voz").unwrap();
        session.edit(&Edit::SetPan { track: 1, pan: 0.0 }).unwrap();

        assert!(!session.history().can_undo());
    }

    #[test]
    fn unsaved_changes_come_back_and_can_be_undone() {
        let root = tempfile::tempdir().unwrap();
        let mut original = session(root.path());
        original.save().unwrap();
        original.edit(&Edit::DeleteClip { clip: 1 }).unwrap();
        original.autosave().unwrap();
        let folder = original.folder().to_path_buf();
        drop(original);

        let mut opened = Session::open(&folder).unwrap();
        assert_eq!(opened.project().audio_clips().count(), 0);
        assert!(opened.has_unsaved_changes());
        assert_eq!(opened.take_notices().len(), 1);

        assert!(opened.undo());
        assert_eq!(opened.project().audio_clips().count(), 1);
        assert_eq!(opened.bank().audio.len(), 1);
    }

    #[test]
    fn a_recording_cut_by_a_crash_is_recovered() {
        let root = tempfile::tempdir().unwrap();
        let session = Session::create(&root.path().join("p"), RATE, "Voz").unwrap();
        let take = Take {
            file: session.free_audio_name("grabacion"),
            track: 1,
            timeline_start: 300,
            source_start: 100,
        };
        session.write_take(&take).unwrap();

        // The file is flushed, more samples arrive and the app disappears.
        let mut writer = wav::create(&session.audio_folder().join(&take.file), 1, RATE).unwrap();
        for _ in 0..2_000 {
            writer.write_sample(0.25_f32).unwrap();
        }
        writer.flush().unwrap();
        writer.write_sample(0.25_f32).unwrap();
        std::mem::forget(writer);

        let mut opened = Session::open(session.folder()).unwrap();
        let clip = opened.project().audio_clips().next().unwrap().clone();
        assert_eq!((clip.timeline_start, clip.source_start), (300, 100));
        assert_eq!(clip.length, 1_900);
        assert_eq!(opened.take_notices().len(), 1);

        // It happens only once.
        let mut again = Session::open(session.folder()).unwrap();
        assert_eq!(again.project().audio_clips().count(), 1);
        again.save().unwrap();
    }

    #[test]
    fn takes_that_are_not_heard_are_also_saved_and_loaded() {
        let root = tempfile::tempdir().unwrap();
        let mut session = Session::create(&root.path().join("p"), RATE, "Voz").unwrap();
        let file = |number: u32| format!("grabacion-00{number}.wav");
        for number in [1, 2] {
            let take = Take {
                file: file(number),
                track: 1,
                timeline_start: 0,
                source_start: 0,
            };
            write_tone(
                &session.audio_folder().join(&take.file),
                RATE as usize,
                RATE,
            );
            assert!(session.add_take(&take).unwrap());
        }
        session.save().unwrap();

        let mut opened = Session::open(session.folder()).unwrap();
        assert_eq!(opened.project(), session.project());
        assert_eq!(opened.project().audio_clips().count(), 1);
        assert_eq!(opened.project().tracks[0].takes().len(), 2);
        let (track, take, from, to) = (1, 1, 0, u64::from(RATE));
        opened
            .edit(&Edit::UseTake {
                track,
                take,
                from,
                to,
            })
            .unwrap();
        let heard = opened.project().audio_clips().next().unwrap();
        assert_eq!(heard.source, file(1));
        assert!(opened.bank().audio.contains_key(&heard.source));

        opened.undo();
        assert_eq!(opened.project(), session.project());
    }

    #[test]
    fn a_project_from_before_the_takes_opens_complete() {
        let root = tempfile::tempdir().unwrap();
        let old = include_str!("../../tests/fixtures/project-v14.json");
        std::fs::write(root.path().join(PROJECT_FILE), old).unwrap();

        let session = Session::open(root.path()).unwrap();
        let saved = serde_json::to_string(session.project()).unwrap();
        assert!(serde_json::from_str::<Value>(&saved).unwrap() == as_opened(old));
    }

    #[test]
    fn a_take_shorter_than_its_alignment_is_discarded() {
        let root = tempfile::tempdir().unwrap();
        let mut session = Session::create(&root.path().join("p"), RATE, "Voz").unwrap();
        let take = Take {
            file: "grabacion-001.wav".into(),
            track: 1,
            timeline_start: 0,
            source_start: 5_000,
        };
        let path = session.audio_folder().join(&take.file);
        write_tone(&path, 100, RATE);

        assert!(!session.add_take(&take).unwrap());
        assert!(!path.exists());
    }

    #[test]
    fn imported_audio_adopts_the_rate_of_the_project() {
        let root = tempfile::tempdir().unwrap();
        let external = root.path().join("voz.wav");
        write_tone(&external, 44_100, 44_100);
        let mut session = Session::create(&root.path().join("p"), 48_000, "Voz").unwrap();
        let imported = import_file(&external, &session.audio_folder(), 48_000).unwrap();
        session.add_import(imported, None, 0).unwrap();

        let track = &session.project().tracks[1];
        assert_eq!(track.name, "voz");
        assert!(track.audio_clips()[0].length.abs_diff(48_000) <= 1);
        let length = track.audio_clips()[0].length;

        session.save().unwrap();
        let opened = Session::open(session.folder()).unwrap();
        let source = &opened.bank().audio["voz-001.wav"];
        assert_eq!(source.frames(), length);
    }

    #[test]
    fn missing_audio_does_not_prevent_opening() {
        let root = tempfile::tempdir().unwrap();
        let mut original = session(root.path());
        original.save().unwrap();
        std::fs::remove_file(original.audio_folder().join("guitarra-001.wav")).unwrap();

        let mut opened = Session::open(original.folder()).unwrap();
        assert_eq!(opened.project().audio_clips().count(), 1);
        assert_eq!(opened.take_notices().len(), 1);
    }

    #[test]
    fn a_project_of_the_previous_version_opens_complete() {
        let root = tempfile::tempdir().unwrap();
        let file = root.path().join(PROJECT_FILE);
        let old = include_str!("../../tests/fixtures/project-v1.json");
        std::fs::write(&file, old).unwrap();

        let mut session = Session::open(root.path()).unwrap();
        let project = session.project().clone();
        assert_eq!(project.tempo.centi_bpm, 9_000);
        assert_eq!(project.tempo.ticks_per_bar(), 4 * 960);
        assert!(project.patterns.is_empty() && !project.loop_region.enabled);

        // Every clip of the old file is still there, untouched.
        let old: Value = serde_json::from_str(old).unwrap();
        let old_tracks = old["tracks"].as_array().unwrap();
        assert_eq!(project.tracks.len(), old_tracks.len());
        for (track, old) in project.tracks.iter().zip(old_tracks) {
            assert_eq!(track.name, old["name"].as_str().unwrap());
            let clips = serde_json::to_value(track.audio_clips()).unwrap();
            assert_eq!(clips, old["clips"]);
        }

        // Opening does not rewrite the file; saving does, in the new version.
        let read = || std::fs::read_to_string(&file).unwrap();
        assert!(read().contains("\"version\": 1"));
        session.save().unwrap();
        let version = format!("\"version\": {FORMAT_VERSION}");
        assert!(read().contains(&version));
        assert_eq!(Session::open(root.path()).unwrap().project(), &project);
    }

    #[test]
    fn a_project_from_before_the_synthesizer_opens_complete() {
        let root = tempfile::tempdir().unwrap();
        let old = include_str!("../../tests/fixtures/project-v2.json");
        std::fs::write(root.path().join(PROJECT_FILE), old).unwrap();

        let project = Session::open(root.path()).unwrap().project().clone();
        let drums = |pattern: &Pattern| pattern.kind == PatternKind::Drums;
        assert!(!project.patterns.is_empty() && project.patterns.iter().all(drums));

        // Apart from that, nothing is different.
        let saved = serde_json::to_string(&project).unwrap();
        let mut saved: Value = serde_json::from_str(&saved).unwrap();
        for pattern in saved["patterns"].as_array_mut().unwrap() {
            pattern.as_object_mut().unwrap().remove("kind");
        }
        assert!(
            saved
                .as_object_mut()
                .unwrap()
                .remove("key")
                .unwrap()
                .is_null()
        );
        let old = as_opened(old);
        remove_effects(&mut saved);
        assert!(saved == old);
    }

    /// An old file as it is once open: its drums are the electronic ones,
    /// unless it says otherwise, and play like a machine.
    fn as_opened(old: &str) -> Value {
        let mut old: Value = serde_json::from_str(old).unwrap();
        old.as_object_mut().unwrap().remove("version");
        for track in old["tracks"].as_array_mut().unwrap() {
            if track["content"]["type"] == "audio" {
                let content = track["content"].as_object_mut().unwrap();
                content.entry("voice").or_insert(json!({
                    "enabled": false, "pitch": 0.0, "timbre": 1.0, "air": 0.0,
                }));
                content.entry("cleaning").or_insert(json!({
                    "enabled": false, "noise": 0.0, "gaps": 0.0, "hiss": 0.0, "evenness": 0.0,
                }));
                content.entry("tuning").or_insert(json!({
                    "enabled": false, "amount": 0.8, "quickness": 0.4,
                }));
                content.entry("choir").or_insert(json!({
                    "enabled": false,
                    "doubles": 0.6, "above": 0.0, "below": 0.0, "octave": 0.0, "width": 0.8,
                }));
                content.entry("takes").or_insert(json!([]));
            }
            if let Some(instrument) = track.pointer_mut("/content/instrument")
                && instrument["type"] == "drums"
            {
                let instrument = instrument.as_object_mut().unwrap();
                instrument.entry("preset").or_insert("electronic".into());
                instrument.entry("humanize").or_insert(0.0.into());
            }
        }
        old
    }

    /// Checks that they do nothing, and leaves the project as it was before
    /// they existed.
    fn remove_effects(saved: &mut Value) {
        let default = |value: &str| serde_json::from_str::<Value>(value).unwrap();
        let mixer = saved.as_object_mut().unwrap().remove("mixer").unwrap();
        let nothing = serde_json::to_string(&Mixer::default()).unwrap();
        assert_eq!(mixer, default(&nothing));
        for track in saved["tracks"].as_array_mut().unwrap() {
            let effects = track.as_object_mut().unwrap().remove("effects").unwrap();
            let nothing = serde_json::to_string(&TrackEffects::default()).unwrap();
            assert_eq!(effects, default(&nothing));
        }
    }

    #[test]
    fn a_project_from_before_the_effects_opens_complete() {
        let root = tempfile::tempdir().unwrap();
        let old = include_str!("../../tests/fixtures/project-v3.json");
        std::fs::write(root.path().join(PROJECT_FILE), old).unwrap();

        let project = Session::open(root.path()).unwrap().project().clone();
        let saved = serde_json::to_string(&project).unwrap();
        let mut saved: Value = serde_json::from_str(&saved).unwrap();
        remove_effects(&mut saved);
        let old = as_opened(old);
        assert!(saved == old);
    }

    #[test]
    fn a_project_from_before_the_moving_pitch_opens_complete() {
        let root = tempfile::tempdir().unwrap();
        let old = include_str!("../../tests/fixtures/project-v4.json");
        std::fs::write(root.path().join(PROJECT_FILE), old).unwrap();

        let project = Session::open(root.path()).unwrap().project().clone();
        let saved = serde_json::to_string(&project).unwrap();
        let mut saved: Value = serde_json::from_str(&saved).unwrap();
        let mut synths = 0;
        for track in saved["tracks"].as_array_mut().unwrap() {
            let instrument = track.pointer_mut("/content/instrument").unwrap();
            if instrument["type"] == "synth" {
                synths += 1;
                let instrument = instrument.as_object_mut().unwrap();
                for name in ["punch", "glide", "vibrato", "drive"] {
                    assert_eq!(instrument.remove(name).unwrap(), 0.0);
                }
                assert!(instrument.remove("vowel").unwrap().is_null());
            }
        }
        assert_eq!(synths, 5);
        let old = as_opened(old);
        assert!(saved == old);
    }

    #[test]
    fn a_project_from_before_the_piano_opens_complete() {
        let root = tempfile::tempdir().unwrap();
        let old = include_str!("../../tests/fixtures/project-v5.json");
        std::fs::write(root.path().join(PROJECT_FILE), old).unwrap();

        let mut session = Session::open(root.path()).unwrap();
        let saved = serde_json::to_string(session.project()).unwrap();
        let saved: Value = serde_json::from_str(&saved).unwrap();
        let old = as_opened(old);
        assert!(saved == old);

        // Any melody can move to the piano, and it is still there later.
        let melodic = session.project().tracks.iter().find(|track| {
            let instrument = serde_json::to_value(&track.content).unwrap();
            instrument["instrument"]["type"] == "synth"
        });
        let track = melodic.unwrap().id;
        let preset = PianoPreset::Intimate;
        session
            .edit(&Edit::SetPianoPreset { track, preset })
            .unwrap();
        session.save().unwrap();
        let opened = Session::open(root.path()).unwrap();
        let is_piano = |instrument: &Instrument| matches!(instrument, Instrument::Piano(_));
        assert!(opened.project().instruments().any(is_piano));
        assert_eq!(opened.project(), session.project());
    }

    #[test]
    fn a_project_from_before_the_guitar_opens_complete() {
        let root = tempfile::tempdir().unwrap();
        let old = include_str!("../../tests/fixtures/project-v6.json");
        std::fs::write(root.path().join(PROJECT_FILE), old).unwrap();

        let mut session = Session::open(root.path()).unwrap();
        let old = as_opened(old);
        let saved = serde_json::to_string(session.project()).unwrap();
        assert!(serde_json::from_str::<Value>(&saved).unwrap() == old);

        session
            .edit(&testing::new_track(NewInstrument::Guitar))
            .unwrap();
        session.save().unwrap();
        let opened = Session::open(root.path()).unwrap();
        assert_eq!(opened.project(), session.project());
        let is_guitar = |instrument: &Instrument| matches!(instrument, Instrument::Guitar(_));
        assert!(opened.project().instruments().any(is_guitar));
    }

    #[test]
    fn a_project_from_before_the_chords_opens_complete() {
        let root = tempfile::tempdir().unwrap();
        let old = include_str!("../../tests/fixtures/project-v7.json");
        std::fs::write(root.path().join(PROJECT_FILE), old).unwrap();

        let mut session = Session::open(root.path()).unwrap();
        let old = as_opened(old);
        let saved = serde_json::to_string(session.project()).unwrap();
        assert!(serde_json::from_str::<Value>(&saved).unwrap() == old);

        session
            .edit(&testing::new_track(NewInstrument::Chords))
            .unwrap();
        session.save().unwrap();
        let opened = Session::open(root.path()).unwrap();
        assert_eq!(opened.project(), session.project());
        let last = opened.project().patterns.last().unwrap();
        assert!(last.strumming.is_some());
    }

    #[test]
    fn a_project_from_before_the_real_drums_opens_complete() {
        let root = tempfile::tempdir().unwrap();
        let old = include_str!("../../tests/fixtures/project-v8.json");
        std::fs::write(root.path().join(PROJECT_FILE), old).unwrap();

        let mut session = Session::open(root.path()).unwrap();
        let saved = serde_json::to_string(session.project()).unwrap();
        assert!(serde_json::from_str::<Value>(&saved).unwrap() == as_opened(old));

        session
            .edit(&testing::new_track(NewInstrument::Drums))
            .unwrap();
        let track = session.project().tracks.last().unwrap().id;
        let preset = DrumPreset::Jazz;
        session
            .edit(&Edit::SetDrumPreset { track, preset })
            .unwrap();
        session.save().unwrap();
        let opened = Session::open(root.path()).unwrap();
        assert_eq!(opened.project(), session.project());
        assert!(drum_kit::recordings(preset).is_some());
    }

    #[test]
    fn a_project_from_before_the_human_drums_opens_complete() {
        let root = tempfile::tempdir().unwrap();
        let old = include_str!("../../tests/fixtures/project-v9.json");
        std::fs::write(root.path().join(PROJECT_FILE), old).unwrap();

        let mut session = Session::open(root.path()).unwrap();
        let saved = serde_json::to_string(session.project()).unwrap();
        assert!(serde_json::from_str::<Value>(&saved).unwrap() == as_opened(old));

        let track = session.project().tracks.last().unwrap().id;
        let amount = 0.4;
        session.edit(&Edit::SetHumanize { track, amount }).unwrap();
        session.save().unwrap();
        let opened = Session::open(root.path()).unwrap();
        assert_eq!(opened.project(), session.project());
    }

    #[test]
    fn a_project_from_before_the_choir_opens_complete() {
        let root = tempfile::tempdir().unwrap();
        let old = include_str!("../../tests/fixtures/project-v13.json");
        std::fs::write(root.path().join(PROJECT_FILE), old).unwrap();

        let mut session = Session::open(root.path()).unwrap();
        let saved = serde_json::to_string(session.project()).unwrap();
        assert!(serde_json::from_str::<Value>(&saved).unwrap() == as_opened(old));

        let before = session.project().clone();
        let of_audio = |track: &&Track| track.choir().is_some();
        let track = before.tracks.iter().find(of_audio).unwrap().id;
        let preset = ChoirPreset::Full;
        session
            .edit(&Edit::SetChoirPreset { track, preset })
            .unwrap();
        session.save().unwrap();
        let opened = Session::open(root.path()).unwrap();
        assert_eq!(opened.project(), session.project());
        let choir = opened.project().track(track).unwrap().choir();
        assert_eq!(choir, Some(preset.choir()));

        session.undo();
        assert_eq!(session.project(), &before);
    }

    #[test]
    fn a_project_from_before_the_tuning_opens_complete() {
        let root = tempfile::tempdir().unwrap();
        let old = include_str!("../../tests/fixtures/project-v12.json");
        std::fs::write(root.path().join(PROJECT_FILE), old).unwrap();

        let mut session = Session::open(root.path()).unwrap();
        let saved = serde_json::to_string(session.project()).unwrap();
        assert!(serde_json::from_str::<Value>(&saved).unwrap() == as_opened(old));

        let before = session.project().clone();
        let of_audio = |track: &&Track| track.tuning().is_some();
        let track = before.tracks.iter().find(of_audio).unwrap().id;
        let preset = TuningPreset::Marked;
        session
            .edit(&Edit::SetTuningPreset { track, preset })
            .unwrap();
        session.save().unwrap();
        let opened = Session::open(root.path()).unwrap();
        assert_eq!(opened.project(), session.project());
        let tuning = opened.project().track(track).unwrap().tuning();
        assert_eq!(tuning, Some(preset.tuning()));

        session.undo();
        assert_eq!(session.project(), &before);
    }

    #[test]
    fn a_project_from_before_the_cleaning_opens_complete() {
        let root = tempfile::tempdir().unwrap();
        let old = include_str!("../../tests/fixtures/project-v11.json");
        std::fs::write(root.path().join(PROJECT_FILE), old).unwrap();

        let mut session = Session::open(root.path()).unwrap();
        let saved = serde_json::to_string(session.project()).unwrap();
        assert!(serde_json::from_str::<Value>(&saved).unwrap() == as_opened(old));

        let before = session.project().clone();
        let of_audio = |track: &&Track| track.cleaning().is_some();
        let track = before.tracks.iter().find(of_audio).unwrap().id;
        session.edit(&Edit::ImproveVoice { track }).unwrap();
        session.save().unwrap();
        let opened = Session::open(root.path()).unwrap();
        assert_eq!(opened.project(), session.project());
        let cleaning = opened.project().track(track).unwrap().cleaning();
        assert_eq!(cleaning, Some(Cleaning::IMPROVED));

        session.undo();
        assert_eq!(session.project(), &before);
    }

    #[test]
    fn a_project_from_before_the_voices_opens_complete() {
        let root = tempfile::tempdir().unwrap();
        let old = include_str!("../../tests/fixtures/project-v10.json");
        std::fs::write(root.path().join(PROJECT_FILE), old).unwrap();

        let mut session = Session::open(root.path()).unwrap();
        let saved = serde_json::to_string(session.project()).unwrap();
        assert!(serde_json::from_str::<Value>(&saved).unwrap() == as_opened(old));

        let before = session.project().clone();
        let tracks = &before.tracks;
        let of_audio = |audio| tracks.iter().find(|t| t.voice().is_some() == audio);
        let track = of_audio(true).unwrap().id;
        let preset = VoicePreset::Feminine;
        session
            .edit(&Edit::SetVoicePreset { track, preset })
            .unwrap();
        session.save().unwrap();
        let mut opened = Session::open(root.path()).unwrap();
        assert_eq!(opened.project(), session.project());
        assert_eq!(
            opened.project().track(track).unwrap().voice(),
            Some(preset.voice())
        );

        session.undo();
        assert_eq!(session.project(), &before);
        let track = of_audio(false).unwrap().id;
        assert!(
            opened
                .edit(&Edit::SetVoicePreset { track, preset })
                .is_err()
        );
    }

    #[test]
    fn drums_are_saved_undone_and_opened() {
        let root = tempfile::tempdir().unwrap();
        let mut session = Session::create(&root.path().join("p"), RATE, "Voz").unwrap();
        let before = session.project().clone();
        let steps = serde_json::from_str(
            r#"{"type":"setSteps","pattern":1,"steps":[{"sound":"kick","step":3,"velocity":80,"hits":1}]}"#,
        );
        for edit in [
            testing::new_track(NewInstrument::Drums),
            steps.unwrap(),
            Edit::AddPatternClip {
                track: 2,
                pattern: 1,
                start: 3840,
            },
            Edit::SetBpm { centi_bpm: 12_345 },
        ] {
            session.edit(&edit).unwrap();
        }
        session.save().unwrap();

        let opened = Session::open(session.folder()).unwrap();
        assert_eq!(opened.project(), session.project());
        assert!((0..4).all(|_| session.undo()));
        assert_eq!(session.project(), &before);
    }

    #[test]
    fn unusable_folders_and_versions_are_refused() {
        let root = tempfile::tempdir().unwrap();
        assert!(Session::open(root.path()).is_err());

        std::fs::write(root.path().join("notas.txt"), "hola").unwrap();
        assert!(Session::create(root.path(), RATE, "Voz").is_err());

        std::fs::write(root.path().join(PROJECT_FILE), r#"{"version":99}"#).unwrap();
        let error = Session::open(root.path()).err().unwrap();
        assert!(error == Error::NewerProject);
    }
}
