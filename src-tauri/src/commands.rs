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
use colibri_audio::files::session::{self, Session};
use colibri_audio::model::edit::Edit;
use colibri_audio::model::effects::Equalizer;
use colibri_audio::model::pattern::PatternId;
use colibri_audio::model::presets::Presets;
use colibri_audio::model::project::TrackId;
use colibri_audio::settings::Settings;
use colibri_audio::studio::{Singing, State as StudioState, Status, Studio};
use colibri_audio::{files::decode, files::export};
use colibri_demos::Listed;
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
    fn change(
        &self,
        action: impl FnOnce(&mut Studio) -> colibri_audio::Result<()>,
    ) -> Result<StudioState> {
        let mut studio = self.studio();
        action(&mut studio).map_err(text)?;
        Ok(studio.state())
    }

    fn open(&self, folder: &Path) -> Result<StudioState> {
        // Closing first leaves the autosave ready if it is the same project.
        self.studio().close_project().map_err(text)?;
        let session = Session::open(folder).map_err(text)?;
        self.change(|studio| studio.use_session(session))
    }
}

/// Errors reach the interface as text in Spanish.
type Result<T> = std::result::Result<T, String>;

fn text(error: colibri_audio::Error) -> String {
    error.to_string()
}

fn chosen_path(path: FilePath) -> Result<PathBuf> {
    path.into_path()
        .map_err(|_| "Esa ubicación no es una carpeta de este equipo.".into())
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
        .map_err(text)
}

#[tauri::command(async)]
pub fn live_peaks(app: State<'_, App>) -> Response {
    Response::new(app.studio().take_live_peaks())
}

/// The notes that were sung in a recording.
#[tauri::command(async)]
pub fn singing(app: State<'_, App>, source: String) -> Result<Singing> {
    // The studio is free again before the slow part.
    let sung = app.studio().sung(&source).map_err(text)?;
    Ok(sung.singing())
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
    app.studio()
        .equalizer_curve(equalizer, points)
        .map_err(text)
}

// ----- Projects. They return `None` when the user closes the dialog.

#[tauri::command(async)]
pub fn new_project(handle: AppHandle, app: State<'_, App>) -> Result<Option<StudioState>> {
    let music = handle.path().audio_dir().unwrap_or_default();
    let chosen = handle
        .dialog()
        .file()
        .set_title("Nombre y lugar del proyecto nuevo")
        .set_directory(music)
        .set_file_name("Canción nueva")
        .blocking_save_file();
    let Some(folder) = chosen else {
        return Ok(None);
    };
    let folder = chosen_path(folder)?;
    let session = Session::create(&folder, devices::natural_sample_rate()).map_err(text)?;
    app.change(|studio| studio.use_session(session)).map(Some)
}

/// Opens a known folder, or asks for one.
#[tauri::command(async)]
pub fn open_project(
    handle: AppHandle,
    app: State<'_, App>,
    folder: Option<PathBuf>,
) -> Result<Option<StudioState>> {
    let folder = match folder {
        Some(folder) => folder,
        None => {
            let chosen = handle
                .dialog()
                .file()
                .set_title("Abrir la carpeta de un proyecto")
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
    Ok(data.map_err(|error| error.to_string())?.join("demos"))
}

/// The first time it also composes the song, which takes a moment.
#[tauri::command(async)]
pub fn open_demo(handle: AppHandle, app: State<'_, App>, name: String) -> Result<StudioState> {
    let folder = colibri_demos::prepare(&name, &demos_folder(&handle)?).map_err(text)?;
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
) -> Result<Option<StudioState>> {
    let (folder, sample_rate) = {
        let studio = app.studio();
        (studio.audio_folder().map_err(text)?, studio.sample_rate())
    };
    let paths = match paths {
        Some(paths) => paths,
        None => {
            let chosen = handle
                .dialog()
                .file()
                .set_title("Importar audio")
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
            failures.push(format!("{}: {error}", file_name(path)));
        }
    }
    if failures.is_empty() {
        Ok(Some(app.studio().state()))
    } else {
        Err(failures.join("\n"))
    }
}

/// Returns a message about the exported file.
#[tauri::command(async)]
pub fn export_mix(handle: AppHandle, app: State<'_, App>) -> Result<Option<String>> {
    let (song, name) = {
        let mut studio = app.studio();
        let song = studio.song().map_err(text)?;
        let name = studio.state().project.map_or_else(
            || "mezcla".into(),
            |project| project.name.replace(['/', '\\'], "-"),
        );
        (song, name)
    };
    if song.mix.length() == 0 {
        return Err(
            "Todavía no hay nada que exportar. Graba, importa un audio o crea un ritmo.".into(),
        );
    }

    let chosen = handle
        .dialog()
        .file()
        .set_title("Exportar la mezcla")
        .add_filter("Audio WAV", &["wav"])
        .set_file_name(format!("{name}.wav"))
        .blocking_save_file();
    let Some(path) = chosen else {
        return Ok(None);
    };
    let mut path = chosen_path(path)?;
    if path.extension().is_none() {
        path.set_extension("wav");
    }

    /// Beyond this, the limiter can be noticed.
    const TOO_MUCH_DB: f32 = 4.0;
    let reduction = export::export_wav(song, &path).map_err(text)?;
    let name = file_name(&path);
    Ok(Some(if reduction > TOO_MUCH_DB {
        format!(
            "Se exportó «{name}». Estaba tan fuerte que el limitador bajó hasta {reduction:.0} dB. Si suena aplastada, baja el volumen general y exporta otra vez."
        )
    } else {
        format!("Se exportó «{name}».")
    }))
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
    Studio::prepare(&edit).map_err(text)?;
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
    app.studio().seek(position).map_err(text)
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

/// Everything that happened on the keyboard since the last call, in order.
#[tauri::command(async)]
pub fn play_keys(app: State<'_, App>, track: TrackId, events: Vec<KeyEvent>) -> Result<()> {
    app.studio().play_keys(track, &events).map_err(text)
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
pub fn record(app: State<'_, App>) -> Result<StudioState> {
    app.change(Studio::record)
}

#[tauri::command(async)]
pub fn arm(app: State<'_, App>, track: Option<TrackId>) -> Result<StudioState> {
    app.change(|studio| studio.arm(track))
}

// ----- Preferences

#[tauri::command(async)]
pub fn input_devices() -> Result<Vec<InputDevice>> {
    devices::input_devices().map_err(text)
}

#[tauri::command(async)]
pub fn change_settings(
    handle: AppHandle,
    app: State<'_, App>,
    settings: Settings,
) -> Result<StudioState> {
    let theme = settings.theme;
    let theme_changed = app.studio().settings().theme != theme;
    let state = app.change(|studio| studio.change_settings(settings))?;
    if theme_changed {
        window::set_theme(&handle, theme).map_err(|error| error.to_string())?;
    }
    Ok(state)
}
