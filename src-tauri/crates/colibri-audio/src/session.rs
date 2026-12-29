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

use crate::edit::Edit;
use crate::history::History;
use crate::project::{Clip, Fade, Project, TrackId};
use crate::resample::resample;
use crate::source::{Source, Sources};
use crate::{Error, Result, decode, wav};

/// Increase it when `project.json` changes in an incompatible way.
const FORMAT_VERSION: u32 = 1;

const PROJECT_FILE: &str = "project.json";
const AUTOSAVE_FILE: &str = "autosave.json";
const RECORDING_FILE: &str = "recording.json";
const AUDIO_FOLDER: &str = "audio";

pub struct Session {
    folder: PathBuf,
    project: Project,
    sources: Sources,
    history: History,
    saved: Project,
    autosaved: Project,
    /// Something the user should know about how the project was opened.
    notices: Vec<String>,
}

#[derive(Serialize)]
struct ProjectFileOut<'a> {
    version: u32,
    #[serde(flatten)]
    project: &'a Project,
}

#[derive(Deserialize)]
struct ProjectFileVersion {
    version: u32,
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
    pub fn create(folder: &Path, sample_rate: u32) -> Result<Self> {
        let occupied = std::fs::read_dir(folder).is_ok_and(|mut entries| entries.next().is_some());
        if occupied {
            return Err(Error::Invalid(
                "Esa carpeta ya tiene archivos. Elige un nombre nuevo para el proyecto.",
            ));
        }
        std::fs::create_dir_all(folder.join(AUDIO_FOLDER))
            .map_err(|error| Error::file("crear la carpeta del proyecto", error))?;

        let name = folder.file_name().map_or_else(
            || "Proyecto".into(),
            |name| name.to_string_lossy().into_owned(),
        );
        let mut project = Project {
            name,
            sample_rate,
            tracks: Vec::new(),
        };
        project.add_track(None);

        let mut session = Self {
            folder: folder.to_path_buf(),
            saved: project.clone(),
            autosaved: project.clone(),
            project,
            sources: Sources::new(),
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
            saved,
            sources: Sources::new(),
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
            session
                .notices
                .push("Se recuperaron cambios que no habías guardado.".into());
        }

        session.load_sources();
        session.recover_recording();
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

    pub fn sources(&self) -> &Sources {
        &self.sources
    }

    pub fn history(&self) -> &History {
        &self.history
    }

    pub fn has_unsaved_changes(&self) -> bool {
        self.project != self.saved
    }

    pub fn take_notices(&mut self) -> Vec<String> {
        std::mem::take(&mut self.notices)
    }

    pub fn edit(&mut self, edit: &Edit) -> Result<()> {
        self.change(edit.merge_key(), |project, sources| {
            edit.apply(project, sources)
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

    pub fn track_for_recording(&mut self, wanted: Option<TrackId>) -> Result<TrackId> {
        match wanted {
            Some(track) => Ok(self.project.track_mut(track)?.id),
            None => {
                self.history.record(self.project.clone(), None);
                Ok(self.project.add_track(None))
            }
        }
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

        self.sources.insert(take.file.clone(), Arc::new(source));
        self.change(None, |project, _| {
            let clip = Clip {
                id: project.next_clip_id(),
                source: take.file.clone(),
                timeline_start: take.timeline_start,
                source_start: take.source_start,
                length,
                fade_in: Fade::default(),
                fade_out: Fade::default(),
            };
            let track = match project.track_mut(take.track) {
                Ok(track) => track.id,
                Err(_) => project.add_track(Some("Grabación recuperada".into())),
            };
            project.track_mut(track)?.clips.push(clip);
            Ok(())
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
        self.sources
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
            let track = track.unwrap_or_else(|| project.add_track(Some(imported.name)));
            project.track_mut(track)?.clips.push(clip);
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
        change(&mut project, &self.sources)?;
        if project != self.project {
            let before = std::mem::replace(&mut self.project, project);
            self.history.record(before, merge_key);
        }
        Ok(())
    }

    fn load_sources(&mut self) {
        // The saved version is also included, because it can be undone to.
        let mut names: Vec<String> = self
            .project
            .clips()
            .chain(self.saved.clips())
            .map(|clip| clip.source.clone())
            .collect();
        names.sort();
        names.dedup();

        for name in names {
            // A project file from someone else must not read outside its folder.
            let is_plain_name = Path::new(&name).file_name() == Some(name.as_ref());
            let loaded = if is_plain_name {
                Source::load(&self.audio_folder().join(&name), self.project.sample_rate)
            } else {
                Err(Error::UnknownSource(name.clone()))
            };
            match loaded {
                Ok(source) => {
                    self.sources.insert(name, Arc::new(source));
                }
                Err(_) => self.notices.push(format!(
                    "Falta el audio «{name}». Sus clips quedarán en silencio."
                )),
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
            Ok(true) => "Se recuperó la grabación que quedó a medias.".into(),
            Ok(false) => return,
            Err(error) => {
                // Kept with another name: the WAV may still be rescued by hand.
                let _ = std::fs::rename(&path, self.folder.join("recording-failed.json"));
                format!("No se pudo recuperar la última grabación. {error}")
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
    let name = path.file_stem().map_or_else(
        || "Importado".into(),
        |stem| stem.to_string_lossy().into_owned(),
    );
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
        source: Source::new(samples, audio.channels),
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
    let bytes = std::fs::read(path)
        .map_err(|error| Error::file("abrir el proyecto en esa carpeta", error))?;
    let damaged = |error| Error::file("entender el archivo del proyecto", error);

    let ProjectFileVersion { version } = serde_json::from_slice(&bytes).map_err(damaged)?;
    if version > FORMAT_VERSION {
        return Err(Error::Invalid(
            "Este proyecto se creó con una versión más nueva de Colibrí.",
        ));
    }
    let project: Project = serde_json::from_slice(&bytes).map_err(damaged)?;
    if project.sample_rate == 0 {
        return Err(damaged_rate());
    }
    Ok(project)
}

fn damaged_rate() -> Error {
    Error::Invalid("El archivo del proyecto está dañado: no indica una frecuencia válida.")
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
    let failed = |error: std::io::Error| Error::file("guardar los cambios", error);
    let json = serde_json::to_vec_pretty(value).map_err(|error| failed(error.into()))?;
    let temporary = path.with_extension("json.tmp");
    std::fs::write(&temporary, json).map_err(failed)?;
    std::fs::rename(&temporary, path).map_err(failed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::RATE;
    use crate::wav::Audio;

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
        let mut session = Session::create(&root.join("Canción"), RATE).unwrap();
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
        assert_eq!(opened.sources().len(), 1);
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
        let mut session = Session::create(&root.path().join("p"), RATE).unwrap();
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
        assert_eq!(opened.project().clips().count(), 0);
        assert!(opened.has_unsaved_changes());
        assert_eq!(opened.take_notices().len(), 1);

        assert!(opened.undo());
        assert_eq!(opened.project().clips().count(), 1);
        assert_eq!(opened.sources().len(), 1);
    }

    #[test]
    fn a_recording_cut_by_a_crash_is_recovered() {
        let root = tempfile::tempdir().unwrap();
        let session = Session::create(&root.path().join("p"), RATE).unwrap();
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
        let clip = opened.project().clips().next().unwrap().clone();
        assert_eq!((clip.timeline_start, clip.source_start), (300, 100));
        assert_eq!(clip.length, 1_900);
        assert_eq!(opened.take_notices().len(), 1);

        // It happens only once.
        let mut again = Session::open(session.folder()).unwrap();
        assert_eq!(again.project().clips().count(), 1);
        again.save().unwrap();
    }

    #[test]
    fn a_take_shorter_than_its_alignment_is_discarded() {
        let root = tempfile::tempdir().unwrap();
        let mut session = Session::create(&root.path().join("p"), RATE).unwrap();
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
        let mut session = Session::create(&root.path().join("p"), 48_000).unwrap();
        let imported = import_file(&external, &session.audio_folder(), 48_000).unwrap();
        session.add_import(imported, None, 0).unwrap();

        let track = &session.project().tracks[1];
        assert_eq!(track.name, "voz");
        assert!(track.clips[0].length.abs_diff(48_000) <= 1);
        let length = track.clips[0].length;

        session.save().unwrap();
        let opened = Session::open(session.folder()).unwrap();
        let source = &opened.sources()["voz-001.wav"];
        assert_eq!(source.frames(), length);
    }

    #[test]
    fn missing_audio_does_not_prevent_opening() {
        let root = tempfile::tempdir().unwrap();
        let mut original = session(root.path());
        original.save().unwrap();
        std::fs::remove_file(original.audio_folder().join("guitarra-001.wav")).unwrap();

        let mut opened = Session::open(original.folder()).unwrap();
        assert_eq!(opened.project().clips().count(), 1);
        assert_eq!(opened.take_notices().len(), 1);
    }

    #[test]
    fn unusable_folders_and_versions_are_refused() {
        let root = tempfile::tempdir().unwrap();
        assert!(Session::open(root.path()).is_err());

        std::fs::write(root.path().join("notas.txt"), "hola").unwrap();
        assert!(Session::create(root.path(), RATE).is_err());

        std::fs::write(root.path().join(PROJECT_FILE), r#"{"version":99}"#).unwrap();
        let error = Session::open(root.path()).err().unwrap();
        assert!(error.to_string().contains("más nueva"));
    }
}
