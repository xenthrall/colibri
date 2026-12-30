//! Between the interface and `colibri-assistant`.

use colibri_assistant::provider::{self, Care, Connection};
use colibri_assistant::{Assistant, Error, Model, Progress, base, change, keys};
use colibri_audio::model::project::{Project, TrackId};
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
) -> Result<Option<base::Summary>, Error> {
    let (model, song) = prepare(&app, care).await?;
    let base = assistant.compose(&model, &request, &song, tell(progress));
    base.await
}

/// The same, for a change to the song or to one of its tracks.
#[tauri::command]
pub async fn change_song(
    app: State<'_, App>,
    assistant: State<'_, Assistant>,
    request: String,
    care: Care,
    track: Option<TrackId>,
    progress: Channel<Progress>,
) -> Result<Option<change::Summary>, Error> {
    let (model, song) = prepare(&app, care).await?;
    let change = assistant.change(&model, &request, &song, track, tell(progress));
    change.await
}

/// The song as it is now, so the studio is free while the model works.
async fn prepare(app: &App, care: Care) -> Result<(Model, Project), Error> {
    let (settings, song) = {
        let studio = app.studio();
        (studio.settings().clone(), studio.project()?.clone())
    };
    let model = apart(move || colibri_assistant::connect(&settings, care)).await?;
    Ok((model, song))
}

fn tell(progress: Channel<Progress>) -> impl Fn(Progress) {
    move |step| {
        // Without a window there is nobody to tell.
        let _ = progress.send(step);
    }
}

#[tauri::command]
pub fn cancel_base(assistant: State<'_, Assistant>) {
    assistant.cancel();
}

/// Puts in the song what was waiting: a base or a change.
#[tauri::command(async)]
pub fn add_base(
    app: State<'_, App>,
    assistant: State<'_, Assistant>,
) -> Result<StudioState, Error> {
    let mut studio = app.studio();
    if let Some(written) = assistant.ready() {
        studio.add_base(|song| written.write(song))?;
    }
    Ok(studio.state())
}

#[tauri::command(async)]
pub fn remove_base(app: State<'_, App>) -> Result<StudioState, Error> {
    Ok(app.change(Studio::remove_base)?)
}

/// Nothing waits any more. If it was in the song, it stays there.
#[tauri::command]
pub fn forget_base(app: State<'_, App>, assistant: State<'_, Assistant>) -> StudioState {
    assistant.forget();
    let mut studio = app.studio();
    studio.keep_base();
    studio.state()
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
