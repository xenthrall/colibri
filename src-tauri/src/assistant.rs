//! Between the interface and `colibri-assistant`.

use colibri_assistant::base::Summary;
use colibri_assistant::provider::{self, Care, Connection};
use colibri_assistant::{Assistant, Error, Progress, keys};
use colibri_audio::settings::Provider;
use colibri_audio::studio::{State as StudioState, Studio};
use serde::Serialize;
use tauri::State;
use tauri::ipc::Channel;

use crate::commands::App;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderState {
    provider: Provider,
    /// The key itself never goes back to the interface.
    has_key: bool,
    /// The usual ones, the first one being the one used if none is chosen.
    models: &'static [&'static str],
}

#[tauri::command(async)]
pub fn assistant_providers() -> Result<Vec<ProviderState>, Error> {
    let all = Provider::ALL.into_iter();
    all.map(|provider| {
        Ok(ProviderState {
            provider,
            has_key: keys::read(provider)?.is_some(),
            models: provider::known_models(provider),
        })
    })
    .collect()
}

/// An empty key takes away the one there was.
#[tauri::command(async)]
pub fn save_assistant_key(provider: Provider, key: String) -> Result<(), Error> {
    keys::save(provider, &key)
}

/// Also tells whether the key works.
#[tauri::command]
pub async fn assistant_models(provider: Provider) -> Result<Vec<String>, Error> {
    let key = apart(move || keys::read(provider)).await?;
    Connection::new(provider, key.ok_or(Error::NoKey)?)?
        .models()
        .await
}

/// It takes minutes, and everything else can be used meanwhile. `None` if it
/// was cancelled.
#[tauri::command]
pub async fn compose_base(
    app: State<'_, App>,
    assistant: State<'_, Assistant>,
    request: String,
    care: Care,
    progress: Channel<Progress>,
) -> Result<Option<Summary>, Error> {
    let (settings, song) = {
        let studio = app.studio();
        (studio.settings().clone(), studio.project()?.clone())
    };
    let (connection, model) = apart(move || colibri_assistant::connect(&settings)).await?;
    let tell = |step| {
        // Without a window there is nobody to tell.
        let _ = progress.send(step);
    };
    assistant
        .compose(&connection, &model, &request, care, &song, tell)
        .await
}

#[tauri::command]
pub fn cancel_base(assistant: State<'_, Assistant>) {
    assistant.cancel();
}

/// Puts in the song the base that was waiting.
#[tauri::command(async)]
pub fn add_base(
    app: State<'_, App>,
    assistant: State<'_, Assistant>,
) -> Result<StudioState, Error> {
    let mut studio = app.studio();
    if let Some(base) = assistant.ready() {
        studio.add_base(|song| base.write(song))?;
    }
    Ok(studio.state())
}

#[tauri::command(async)]
pub fn remove_base(app: State<'_, App>) -> Result<StudioState, Error> {
    Ok(app.change(Studio::remove_base)?)
}

#[tauri::command]
pub fn forget_base(assistant: State<'_, Assistant>) {
    assistant.forget();
}

/// The keyring can wait for the user, so it is read in its own thread.
async fn apart<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, Error> + Send + 'static,
) -> Result<T, Error> {
    let done = tauri::async_runtime::spawn_blocking(work).await;
    done.map_err(|error| Error::KeysUnavailable {
        detail: error.to_string(),
    })?
}
