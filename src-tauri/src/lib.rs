mod commands;

pub fn run() -> tauri::Result<()> {
    tauri::Builder::default()
        .manage(commands::PeakCache::default())
        .invoke_handler(tauri::generate_handler![
            commands::demo_project,
            commands::source_peaks,
        ])
        .run(tauri::generate_context!())
}
