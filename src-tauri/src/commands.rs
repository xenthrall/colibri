//! Thin layer between the interface and `colibri-audio`. No audio logic here.
//!
//! Every command is `async`, so it runs outside the window's thread and the
//! interface never freezes. Slow work (reading and writing audio) happens
//! without holding the lock, so the playhead keeps moving meanwhile.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use crate::window;
use colibri_audio::engine::devices::{self, InputDevice};
use colibri_audio::engine::keys::KeyEvent;
use colibri_audio::files::decode;
use colibri_audio::files::export::{self, Format};
use colibri_audio::files::session::{self, Session};
use colibri_audio::hearing::Heard;
use colibri_audio::instruments::piano;
use colibri_audio::model::edit::Edit;
use colibri_audio::model::effects::Equalizer;
use colibri_audio::model::pattern::{Note, PatternId};
use colibri_audio::model::presets::Presets;
use colibri_audio::model::project::{ClipId, TrackId};
use colibri_audio::settings::Changes;
use colibri_audio::studio::{RecordingNames, Singing, State as StudioState, Status, Studio};
use colibri_audio::{Action, Error, FailedImport, Result};
use colibri_demos::Listed;
use serde::{Deserialize, Serialize};
use tauri::ipc::Response;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::{DialogExt, FilePath};

/// The only state of the application.
pub struct App(pub Mutex<Studio>);

impl App {
    /// If another command panicked, its data is still usable.
    pub fn studio(&self) -> MutexGuard<'_, Studio> {
        self.0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Runs an action and returns everything the interface has to show.
    pub fn change(&self, action: impl FnOnce(&mut Studio) -> Result<()>) -> Result<StudioState> {
        let mut studio = self.studio();
        action(&mut studio)?;
        Ok(studio.state())
    }

    fn open(&self, folder: &Path) -> Result<StudioState> {
        // This leaves the autosave ready if it is the same project. The current
        // one is only closed when the other could be opened.
        self.studio().prepare_to_close()?;
        let session = Session::open(folder)?;
        self.change(|studio| studio.use_session(session))
    }
}

fn chosen_path(path: FilePath) -> Result<PathBuf> {
    path.into_path().map_err(|_| Error::NotALocalFolder)
}

// ----- State

#[tauri::command(async)]
pub fn state(app: State<'_, App>) -> StudioState {
    app.studio().state()
}

#[tauri::command(async)]
pub fn status(app: State<'_, App>) -> Status {
    app.studio().status()
}

/// Returns `min, max` pairs of 16 bits, without going through JSON.
#[tauri::command(async)]
pub fn source_peaks(
    app: State<'_, App>,
    source: String,
    samples_per_peak: u32,
) -> Result<Response> {
    app.studio()
        .source_peaks(&source, samples_per_peak)
        .map(Response::new)
}

#[tauri::command(async)]
pub fn live_peaks(app: State<'_, App>) -> Response {
    Response::new(app.studio().take_live_peaks())
}

/// The notes that were sung in a recording.
#[tauri::command(async)]
pub fn singing(app: State<'_, App>, source: String) -> Result<Singing> {
    // The studio is free again before the slow part.
    let sung = app.studio().sung(&source)?;
    Ok(sung.singing())
}

/// The tempo, the first bar and the key of a recording, if it has a rhythm.
#[tauri::command(async)]
pub fn hear(app: State<'_, App>, source: String) -> Result<Option<Heard>> {
    // The studio is free again before the slow part.
    let heeded = app.studio().heeded(&source)?;
    Ok(heeded.hear())
}

/// The notes of a clip, in ticks of the song. See [`Written::notes`].
///
/// [`Written::notes`]: colibri_audio::studio::Written::notes
#[tauri::command(async)]
pub fn heard_notes(
    app: State<'_, App>,
    clip: ClipId,
    amount: f32,
    grid: Option<u64>,
) -> Result<Vec<Note>> {
    // The studio is free again before the slow part.
    let written = app.studio().written(clip)?;
    written.notes(amount, grid)
}

#[tauri::command]
pub fn presets() -> Presets {
    Presets::all()
}

#[tauri::command(async)]
pub fn equalizer_curve(
    app: State<'_, App>,
    equalizer: Equalizer,
    points: usize,
) -> Result<Vec<f32>> {
    app.studio().equalizer_curve(equalizer, points)
}

// ----- Projects. They return `None` when the user closes the dialog.

#[tauri::command(async)]
pub fn new_project(
    handle: AppHandle,
    app: State<'_, App>,
    title: String,
    name: String,
    track: String,
) -> Result<Option<StudioState>> {
    let music = handle.path().audio_dir().unwrap_or_default();
    let chosen = handle
        .dialog()
        .file()
        .set_title(title)
        .set_directory(music)
        .set_file_name(name)
        .blocking_save_file();
    let Some(folder) = chosen else {
        return Ok(None);
    };
    let folder = chosen_path(folder)?;
    let session = Session::create(&folder, devices::natural_sample_rate(), &track)?;
    app.change(|studio| studio.use_session(session)).map(Some)
}

/// Opens a known folder, or asks for one.
#[tauri::command(async)]
pub fn open_project(
    handle: AppHandle,
    app: State<'_, App>,
    folder: Option<PathBuf>,
    title: String,
) -> Result<Option<StudioState>> {
    let folder = match folder {
        Some(folder) => folder,
        None => {
            let chosen = handle
                .dialog()
                .file()
                .set_title(title)
                .blocking_pick_folder();
            match chosen {
                Some(folder) => chosen_path(folder)?,
                None => return Ok(None),
            }
        }
    };
    app.open(&folder).map(Some)
}

#[tauri::command]
pub fn demos(handle: AppHandle) -> Result<Vec<Listed>> {
    Ok(colibri_demos::list(&demos_folder(&handle)?))
}

fn demos_folder(handle: &AppHandle) -> Result<PathBuf> {
    let data = handle.path().app_data_dir();
    Ok(data
        .map_err(|error| Error::failed(Action::FindFolder, error))?
        .join("demos"))
}

/// The first time it also composes the song, which takes a moment.
#[tauri::command(async)]
pub fn open_demo(handle: AppHandle, app: State<'_, App>, name: String) -> Result<StudioState> {
    let folder = colibri_demos::prepare(&name, &demos_folder(&handle)?)?;
    app.open(&folder)
}

#[tauri::command(async)]
pub fn save(app: State<'_, App>) -> Result<StudioState> {
    app.change(Studio::save)
}

/// Imports the given files, or asks for them. One file goes to `track`;
/// several files get a new track each, so they can sound together.
#[tauri::command(async)]
pub fn import_audio(
    handle: AppHandle,
    app: State<'_, App>,
    paths: Option<Vec<PathBuf>>,
    track: Option<TrackId>,
    at: u64,
    title: String,
) -> Result<Option<StudioState>> {
    let (folder, sample_rate) = {
        let studio = app.studio();
        (studio.audio_folder()?, studio.sample_rate())
    };
    let paths = match paths {
        Some(paths) => paths,
        None => {
            let chosen = handle
                .dialog()
                .file()
                .set_title(title)
                .add_filter("Audio", &decode::EXTENSIONS)
                .blocking_pick_files();
            match chosen {
                Some(files) => files.into_iter().map(chosen_path).collect::<Result<_>>()?,
                None => return Ok(None),
            }
        }
    };

    let track = track.filter(|_| paths.len() == 1);
    let mut failures = Vec::new();
    for path in &paths {
        let result = session::import_file(path, &folder, sample_rate)
            .and_then(|imported| app.studio().add_import(&folder, imported, track, at));
        if let Err(error) = result {
            let name = file_name(path);
            failures.push(FailedImport { name, error });
        }
    }
    if failures.is_empty() {
        Ok(Some(app.studio().state()))
    } else {
        Err(Error::Imports { failures })
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Exported {
    name: String,
    /// How much the limiter had to lower the loudest instant, in decibels.
    reduction: f32,
}

/// What goes into a file.
#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Part {
    Song,
    Track {
        track: TrackId,
    },
    /// Each one in its own file.
    Tracks,
}

/// `name` is the one that the file, or the folder of the tracks, will have
/// unless the user changes it.
#[tauri::command(async)]
pub fn export(
    handle: AppHandle,
    app: State<'_, App>,
    part: Part,
    format: Format,
    title: String,
    name: String,
) -> Result<Option<Exported>> {
    let name = export::safe_name(&name);
    let dialog = handle.dialog().file().set_title(title);
    let plan = match part {
        Part::Song => app.studio().song()?,
        Part::Track { track } => app.studio().track_alone(track)?,
        Part::Tracks => {
            let tracks = app.studio().tracks_apart()?;
            if tracks.is_empty() {
                return Err(Error::NothingToExport);
            }
            let Some(place) = dialog.blocking_pick_folder() else {
                return Ok(None);
            };
            let folder = export::free_path(chosen_path(place)?.join(name));
            let reduction = export::export_tracks(tracks, format, &folder)?;
            let name = file_name(&folder);
            return Ok(Some(Exported { name, reduction }));
        }
    };
    if plan.mix.length() == 0 {
        return Err(Error::NothingToExport);
    }

    let extension = format.extension();
    let chosen = dialog
        .add_filter(extension.to_uppercase(), &[extension])
        .set_file_name(format!("{name}.{extension}"))
        .blocking_save_file();
    let Some(path) = chosen else {
        return Ok(None);
    };
    let mut path = chosen_path(path)?;
    if !path
        .extension()
        .is_some_and(|written| written.eq_ignore_ascii_case(extension))
    {
        // Nobody asked to replace what has the complete name.
        path = export::free_path(path.with_file_name(format!("{}.{extension}", file_name(&path))));
    }
    let reduction = export::export(plan, format, &path)?;
    let name = file_name(&path);
    Ok(Some(Exported { name, reduction }))
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}

// ----- Editing

#[tauri::command(async)]
pub fn edit(app: State<'_, App>, edit: Edit) -> Result<StudioState> {
    Studio::prepare(&edit)?;
    // The studio is free again before the slow part.
    let work = app.studio().voice_work(&edit);
    if let Some(work) = work {
        work.run();
    }
    app.change(|studio| studio.edit(&edit))
}

#[tauri::command(async)]
pub fn undo(app: State<'_, App>) -> Result<StudioState> {
    app.change(Studio::undo)
}

#[tauri::command(async)]
pub fn redo(app: State<'_, App>) -> Result<StudioState> {
    app.change(Studio::redo)
}

// ----- Transport and recording

#[tauri::command(async)]
pub fn play(app: State<'_, App>) -> Result<StudioState> {
    app.change(Studio::play)
}

#[tauri::command(async)]
pub fn pause(app: State<'_, App>) -> Result<StudioState> {
    app.change(Studio::pause)
}

#[tauri::command(async)]
pub fn stop(app: State<'_, App>) -> Result<StudioState> {
    app.change(Studio::stop)
}

#[tauri::command(async)]
pub fn seek(app: State<'_, App>, position: u64) -> Result<()> {
    app.studio().seek(position)
}

/// Repeats one pattern alone, or stops it.
#[tauri::command(async)]
pub fn play_pattern(
    app: State<'_, App>,
    track: TrackId,
    pattern: PatternId,
) -> Result<StudioState> {
    app.change(|studio| studio.play_pattern(track, pattern))
}

/// Plays the source of a clip from a sample, with the clicks of a tempo.
#[tauri::command(async)]
pub fn play_with_clicks(
    app: State<'_, App>,
    clip: ClipId,
    centi_bpm: u32,
    first_bar: u64,
    from: u64,
) -> Result<StudioState> {
    app.change(|studio| studio.play_with_clicks(clip, centi_bpm, first_bar, from))
}

/// Plays a clip alone from a place of the song or, instead, some notes heard in
/// it.
#[tauri::command(async)]
pub fn play_heard(
    app: State<'_, App>,
    clip: ClipId,
    notes: Option<Vec<Note>>,
    from: u64,
) -> Result<StudioState> {
    if notes.is_some() {
        piano::prepare();
    }
    app.change(|studio| studio.play_heard(clip, notes, from))
}

/// Everything that happened on the keyboard since the last call, in order.
#[tauri::command(async)]
pub fn play_keys(app: State<'_, App>, track: TrackId, events: Vec<KeyEvent>) -> Result<()> {
    app.studio().play_keys(track, &events)
}

/// Records what is played in a pattern. `grid` corrects its rhythm, in ticks.
#[tauri::command(async)]
pub fn record_keys(
    app: State<'_, App>,
    track: TrackId,
    pattern: PatternId,
    grid: Option<u64>,
) -> Result<StudioState> {
    app.change(|studio| studio.record_keys(track, pattern, grid))
}

/// Starts recording, or finishes the current recording.
#[tauri::command(async)]
pub fn record(app: State<'_, App>, names: RecordingNames) -> Result<StudioState> {
    app.change(|studio| studio.record(&names))
}

#[tauri::command(async)]
pub fn arm(app: State<'_, App>, track: Option<TrackId>) -> Result<StudioState> {
    app.change(|studio| studio.arm(track))
}

// ----- Preferences

#[tauri::command(async)]
pub fn input_devices() -> Result<Vec<InputDevice>> {
    devices::input_devices()
}

#[tauri::command(async)]
pub fn change_settings(
    handle: AppHandle,
    app: State<'_, App>,
    changes: Changes,
) -> Result<StudioState> {
    let before = app.studio().settings().theme;
    let state = app.change(|studio| studio.change_settings(changes))?;
    let theme = state.settings.theme;
    if theme != before {
        window::set_theme(&handle, theme)
            .map_err(|error| Error::failed(Action::ChangeTheme, error))?;
    }
    Ok(state)
}

/// Closes the window of a panel, which the interface has already emptied.
#[tauri::command(async)]
pub fn close_panel(handle: AppHandle, panel: String) -> Result<()> {
    window::close_panel(&handle, &panel).map_err(|error| Error::failed(Action::CloseWindow, error))
}
