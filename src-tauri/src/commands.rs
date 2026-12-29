//! Thin layer between the interface and `colibri-audio`. No audio logic here.

use std::collections::HashMap;
use std::sync::Mutex;

use colibri_audio::demo;
use colibri_audio::peaks::{self, PeakPyramid};
use colibri_audio::project::Project;
use tauri::State;
use tauri::ipc::Response;

/// Waveforms already calculated, by source name.
#[derive(Default)]
pub struct PeakCache(Mutex<HashMap<String, PeakPyramid>>);

/// SAMPLE DATA until projects can be recorded and saved.
#[tauri::command]
pub fn demo_project() -> Project {
    demo::project()
}

/// Returns `min, max` pairs of 16 bits, without going through JSON.
/// `async` runs it outside the window's thread, so the interface never freezes.
#[tauri::command(async)]
pub fn source_peaks(
    cache: State<'_, PeakCache>,
    source: String,
    samples_per_peak: u32,
) -> Result<Response, String> {
    let mut cache = cache
        .0
        .lock()
        .map_err(|_| "No se pudo leer la onda. Reinicia Colibrí.".to_string())?;

    if !cache.contains_key(&source) {
        let samples = demo::samples(&source).map_err(|error| error.to_string())?;
        cache.insert(source.clone(), PeakPyramid::new(&samples, 1));
    }

    let level = cache
        .get(&source)
        .ok_or_else(|| colibri_audio::Error::UnknownSource(source.clone()))
        .and_then(|pyramid| pyramid.level(samples_per_peak))
        .map_err(|error| error.to_string())?;
    Ok(Response::new(peaks::to_bytes(level)))
}
