//! The assistant: asks a language model for music and turns the answer into
//! tracks. It does not know Tauri.
//!
//! - [`keys`]: the key of each provider, in the keyring of the system.
//! - [`provider`]: how to talk to each one.
//! - [`base`]: a song as the model writes it.
//!
//! The model never touches the project. What it writes is checked here, and it
//! waits until the user adds it.

// For the description of a song that the model receives.
#![recursion_limit = "256"]

pub mod base;
mod error;
pub mod keys;
pub mod provider;
mod tidy;

use std::sync::{Mutex, MutexGuard, PoisonError};

use colibri_audio::model::project::Project;
use colibri_audio::settings::Settings;
use genai::chat::{ChatMessage, ChatRequest, Tool, ToolResponse};
use serde::Serialize;
use serde_json::{Value, json};
use tokio::sync::Notify;

use base::{Base, Summary};
pub use error::Error;
use provider::{Care, Connection};

const ATTEMPTS: u32 = 4;
const WRITE: &str = "write_song";
const FIX: &str = "fix_tracks";

/// How a request goes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "stage", rename_all = "camelCase")]
pub enum Progress {
    Composing,
    /// The model is correcting its mistakes, for this time.
    Correcting {
        time: u32,
        /// For who tries the assistant without the application.
        #[serde(skip)]
        problems: Vec<String>,
    },
    /// It is written, and Colibrí decides its volume.
    Finishing,
}

#[derive(Default)]
pub struct Assistant {
    working: Mutex<bool>,
    cancelled: Notify,
    /// Written, and waiting for the user.
    ready: Mutex<Option<Base>>,
}

impl Assistant {
    /// Asks for a base for `song`. `None` if it was cancelled.
    pub async fn compose(
        &self,
        connection: &Connection,
        model: &str,
        request: &str,
        care: Care,
        song: &Project,
        progress: impl Fn(Progress),
    ) -> Result<Option<Summary>, Error> {
        let _working = Working::start(&self.working)?;
        let written = tokio::select! {
            written = write_base(connection, model, request, care, song, progress) => written?,
            () = self.cancelled.notified() => return Ok(None),
        };
        let summary = written.summary();
        *open(&self.ready) = Some(written);
        Ok(Some(summary))
    }

    pub fn cancel(&self) {
        // Without anybody waiting, nothing is remembered.
        self.cancelled.notify_waiters();
    }

    /// The base that waits, which stays here in case it cannot be added.
    pub fn ready(&self) -> Option<Base> {
        open(&self.ready).clone()
    }

    pub fn forget(&self) {
        *open(&self.ready) = None;
    }
}

/// One request at a time: each one costs money.
struct Working<'a>(&'a Mutex<bool>);

impl<'a> Working<'a> {
    fn start(working: &'a Mutex<bool>) -> Result<Self, Error> {
        match std::mem::replace(&mut *open(working), true) {
            true => Err(Error::AlreadyComposing),
            false => Ok(Self(working)),
        }
    }
}

impl Drop for Working<'_> {
    fn drop(&mut self) {
        *open(self.0) = false;
    }
}

fn open<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The key and the model that the user chose.
pub fn connect(settings: &Settings) -> Result<(Connection, String), Error> {
    if !settings.assistant {
        return Err(Error::AssistantOff);
    }
    let provider = settings.assistant_provider;
    let key = keys::read(provider)?.ok_or(Error::NoKey)?;
    Ok((
        Connection::new(provider, key)?,
        provider::chosen_model(settings),
    ))
}

async fn write_base(
    connection: &Connection,
    model: &str,
    request: &str,
    care: Care,
    song: &Project,
    progress: impl Fn(Progress),
) -> Result<Base, Error> {
    let schema = base::schema();
    let fixed = json!({
        "type": "object",
        "required": ["tracks"],
        "properties": {"tracks": schema["properties"]["tracks"]},
    });
    let write = Tool::new(WRITE)
        .with_description("Writes the complete song in the studio and says what is wrong with it")
        .with_schema(schema);
    let fix = Tool::new(FIX)
        .with_description(
            "After write_song: replaces the tracks that have the same name, or adds them",
        )
        .with_schema(fixed);
    let mut chat = ChatRequest::from_user(format!("{request}{}", base::context(song)))
        .with_system(include_str!("prompt.md"))
        .with_tools([write, fix]);

    progress(Progress::Composing);
    let mut draft = Value::Null;
    for time in 1..=ATTEMPTS {
        let answer = connection.ask(model, chat.clone(), care).await?;
        let calls: Vec<_> = answer.tool_calls().into_iter().cloned().collect();
        let Some(message) = answer.into_assistant_message_for_tool_use() else {
            chat = chat.append_message(ChatMessage::user("Use the tools."));
            continue;
        };
        chat = chat.append_message(message);
        for call in calls {
            match call.fn_name.as_str() {
                FIX => base::replace_tracks(&mut draft, &call.fn_arguments),
                _ => draft = call.fn_arguments.clone(),
            }
            let problems = match Base::read(&draft, song) {
                Ok(mut base) => {
                    progress(Progress::Finishing);
                    let song = song.clone();
                    let levelled = tokio::task::spawn_blocking(move || {
                        base.level(&song)?;
                        Ok(base)
                    });
                    return levelled.await.map_err(|_| Error::NotUnderstood)?;
                }
                Err(problems) => problems,
            };
            let reply = format!(
                "Not written yet. Problems:\n{}\nCorrect them with fix_tracks, sending complete \
                 only the tracks that change.",
                problems.join("\n")
            );
            chat = chat.append_message(ToolResponse::from_tool_call(&call, reply));
            progress(Progress::Correcting { time, problems });
        }
    }
    Err(Error::NotUnderstood)
}
