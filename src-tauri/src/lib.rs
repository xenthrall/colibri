mod assistant;
mod commands;
mod window;

use std::sync::Mutex;
use std::time::Duration;

use colibri_assistant::Assistant;
use colibri_audio::instruments::recording;
use colibri_audio::studio::Studio;
use commands::App;
use tauri::{Manager, RunEvent};

const AUTOSAVE_EVERY: Duration = Duration::from_secs(5);

pub fn run() -> tauri::Result<()> {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            recording::set_folder(app.path().resource_dir()?);
            let folder = app.path().app_config_dir()?;
            std::fs::create_dir_all(&folder)?;
            let studio = Studio::new(folder.join("settings.json"));
            let theme = studio.settings().theme;
            app.manage(App(Mutex::new(studio)));
            app.manage(Assistant::default());
            window::open(app.handle(), theme)?;
            autosave_forever(app.handle().clone());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::state,
            commands::status,
            commands::source_peaks,
            commands::live_peaks,
            commands::singing,
            commands::hear,
            commands::play_with_clicks,
            commands::heard_notes,
            commands::play_heard,
            commands::presets,
            commands::equalizer_curve,
            commands::new_project,
            commands::open_project,
            commands::demos,
            commands::open_demo,
            commands::save,
            commands::import_audio,
            commands::export,
            commands::edit,
            commands::undo,
            commands::redo,
            commands::play,
            commands::play_pattern,
            commands::play_keys,
            commands::record_keys,
            commands::pause,
            commands::stop,
            commands::seek,
            commands::record,
            commands::arm,
            commands::input_devices,
            commands::change_settings,
            commands::close_panel,
            assistant::assistant_providers,
            assistant::save_assistant_key,
            assistant::assistant_models,
            assistant::compose_base,
            assistant::change_song,
            assistant::cancel_base,
            assistant::add_base,
            assistant::remove_base,
            assistant::forget_base,
        ])
        .build(tauri::generate_context!())?;

    app.run(|handle, event| {
        // Finishes a recording in progress and keeps the pending changes.
        if let RunEvent::Exit = event
            && let Err(error) = handle.state::<App>().studio().close_project()
        {
            eprintln!("Al cerrar: {error}");
        }
    });
    Ok(())
}

fn autosave_forever(handle: tauri::AppHandle) {
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(AUTOSAVE_EVERY);
            if let Err(error) = handle.state::<App>().studio().autosave() {
                eprintln!("Autoguardado: {error}");
            }
        }
    });
}
