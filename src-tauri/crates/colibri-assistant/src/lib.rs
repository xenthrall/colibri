//! The assistant: asks a language model for music and turns the answer into
//! tracks. It does not know Tauri.
//!
//! - [`keys`]: the key of each provider, in the keyring of the system.
//! - [`provider`]: how to talk to each one.
//! - [`base`]: a new song, as the model writes it.
//! - [`change`]: what is different in a song that already exists.
//!
//! The model never touches the project. What it writes is checked here, and it
//! waits until the user adds it. A change is also asked for, and waits, like that.

// For the description of a song that the model receives.
#![recursion_limit = "256"]

pub mod base;
pub mod change;
mod error;
pub mod keys;
pub mod provider;
mod score;
mod tidy;
mod written;

use std::sync::{Mutex, MutexGuard, PoisonError};

use colibri_audio::model::composer::Composer;
use colibri_audio::model::project::{Project, TrackId};
use colibri_audio::settings::Settings;
use genai::chat::{ChatMessage, ChatRequest, Tool, ToolCall, ToolResponse};
use serde::Serialize;
use serde_json::{Value, json};
use tokio::sync::Notify;

use base::Base;
use change::Change;
pub use error::Error;
use provider::{Care, Connection};

const ATTEMPTS: u32 = 4;
const WRITE: &str = "write_song";
const FIX: &str = "fix_tracks";
const CHANGE: &str = "change_song";

const NOTATION: &str = include_str!("prompts/notation.md");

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
    /// The model is looking at what its change really does.
    Checking,
    /// It is written, and Colibrí decides its volume.
    Finishing,
}

#[derive(Default)]
pub struct Assistant {
    working: Mutex<bool>,
    cancelled: Notify,
    /// Written, and waiting for the user.
    ready: Mutex<Option<Proposal>>,
}

/// What the model wrote.
#[derive(Clone)]
pub enum Proposal {
    Base(Base),
    Change(Box<Change>),
}

impl Proposal {
    pub fn write(&self, song: &mut Composer) -> Result<(), Error> {
        match self {
            Proposal::Base(base) => base.write(song),
            Proposal::Change(change) => change.write(song),
        }
    }
}

/// Who answers, and how.
pub struct Model {
    pub connection: Connection,
    pub name: String,
    pub care: Care,
}

impl Assistant {
    /// Asks for a base for `song`. `None` if it was cancelled.
    pub async fn compose(
        &self,
        model: &Model,
        request: &str,
        song: &Project,
        progress: impl Fn(Progress),
    ) -> Result<Option<base::Summary>, Error> {
        let base = self
            .work(write_base(model, request, song, progress))
            .await?;
        Ok(base.map(|base| {
            let summary = base.summary();
            *open(&self.ready) = Some(Proposal::Base(base));
            summary
        }))
    }

    /// Asks for a change to `song`, or to one of its tracks.
    pub async fn change(
        &self,
        model: &Model,
        request: &str,
        song: &Project,
        only: Option<TrackId>,
        progress: impl Fn(Progress),
    ) -> Result<Option<change::Summary>, Error> {
        let change = write_change(model, request, song, only, progress);
        Ok(self.work(change).await?.map(|change| {
            let summary = change.summary();
            *open(&self.ready) = Some(Proposal::Change(Box::new(change)));
            summary
        }))
    }

    /// Until it is done or cancelled.
    async fn work<T>(
        &self,
        writing: impl Future<Output = Result<T, Error>>,
    ) -> Result<Option<T>, Error> {
        let _working = Working::start(&self.working)?;
        tokio::select! {
            written = writing => written.map(Some),
            () = self.cancelled.notified() => Ok(None),
        }
    }

    pub fn cancel(&self) {
        // Without anybody waiting, nothing is remembered.
        self.cancelled.notify_waiters();
    }

    /// What waits, which stays here in case it cannot be added.
    pub fn ready(&self) -> Option<Proposal> {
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
pub fn connect(settings: &Settings, care: Care) -> Result<Model, Error> {
    if !settings.assistant {
        return Err(Error::AssistantOff);
    }
    let provider = settings.assistant_provider;
    let key = keys::read(provider)?.ok_or(Error::NoKey)?;
    Ok(Model {
        connection: Connection::new(provider, key)?,
        name: provider::chosen_model(settings),
        care,
    })
}

async fn write_base(
    model: &Model,
    request: &str,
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
    let chat = ChatRequest::from_user(format!("{request}{}", base::context(song)))
        .with_system(format!("{}\n{NOTATION}", include_str!("prompts/base.md")))
        .with_tools([write, fix]);

    let mut draft = Value::Null;
    let read = |call: &ToolCall| {
        match call.fn_name.as_str() {
            FIX => base::replace_tracks(&mut draft, &call.fn_arguments),
            _ => draft = call.fn_arguments.clone(),
        }
        Base::read(&draft, song).map_or_else(Reading::Wrong, Reading::Done)
    };
    let advice = "Correct them with fix_tracks, sending complete only the tracks that change.";
    let mut base = converse(model, chat, read, advice, &progress).await?;
    progress(Progress::Finishing);
    let song = song.clone();
    let levelled = tokio::task::spawn_blocking(move || {
        base.level(&song)?;
        Ok(base)
    });
    levelled.await.map_err(|_| Error::NotUnderstood)?
}

async fn write_change(
    model: &Model,
    request: &str,
    song: &Project,
    only: Option<TrackId>,
    progress: impl Fn(Progress),
) -> Result<Change, Error> {
    let tool = Tool::new(CHANGE)
        .with_description("Changes the song in the studio and says what is wrong with the change")
        .with_schema(change::schema());
    let names = score::track_names(song).into_iter();
    let only_name = names.filter(|(id, _)| Some(*id) == only).map(|(_, name)| {
        format!("\n\nChange only the track «{name}». The others are there to go with it.")
    });
    let chat = ChatRequest::from_user(format!(
        "The song:\n\n{}\n\nThe request:\n\n{request}{}\n\n\
         Write `summary` in the language of this request, not in that of the names.",
        score::describe(song),
        only_name.collect::<String>()
    ))
    .with_system(format!("{}\n{NOTATION}", include_str!("prompts/change.md")))
    .with_tools([tool]);

    // Whether the first one that could be used had changes. It is seen twice.
    let mut first = None;
    let read = |call: &ToolCall| match Change::read(&call.fn_arguments, song, only) {
        Err(problems) => Reading::Wrong(problems),
        // Some models say that it is right by calling again without changes.
        Ok(change) if first == Some(true) && !change.changes() => Reading::Right,
        Ok(change) if first.is_some() => Reading::Done(change),
        Ok(change) => {
            first = Some(change.changes());
            let effect = change.effect(request);
            Reading::Check(change, effect)
        }
    };
    let advice = "Send the complete change again with change_song, corrected.";
    converse(model, chat, read, advice, &progress).await
}

/// What came in a call.
enum Reading<T> {
    Done(T),
    /// It can be used, but the model has to see this first.
    Check(T, String),
    /// What it saw is right.
    Right,
    Wrong(Vec<String>),
}

/// Until what the model sends to a tool can be used, or it has failed too many
/// times.
async fn converse<T>(
    model: &Model,
    mut chat: ChatRequest,
    mut read: impl FnMut(&ToolCall) -> Reading<T>,
    advice: &str,
    progress: &impl Fn(Progress),
) -> Result<T, Error> {
    progress(Progress::Composing);
    let mut usable = None;
    for time in 1..=ATTEMPTS {
        let answer = model.connection.ask(&model.name, chat.clone(), model.care);
        let answer = match answer.await {
            Ok(answer) => answer,
            // What there is was only going to be checked.
            Err(error) => return usable.ok_or(error),
        };
        let calls: Vec<_> = answer.tool_calls().into_iter().cloned().collect();
        let Some(message) = answer.into_assistant_message_for_tool_use() else {
            if let Some(usable) = usable {
                return Ok(usable);
            }
            chat = chat.append_message(ChatMessage::user("Use the tools."));
            continue;
        };
        chat = chat.append_message(message);
        for call in calls {
            let reply = match read(&call) {
                Reading::Done(written) => return Ok(written),
                Reading::Right => return usable.ok_or(Error::NotUnderstood),
                Reading::Check(written, reply) => {
                    usable = Some(written);
                    progress(Progress::Checking);
                    reply
                }
                // The one before was right, and another try is a long wait.
                Reading::Wrong(_) if usable.is_some() => {
                    return usable.ok_or(Error::NotUnderstood);
                }
                Reading::Wrong(problems) => {
                    let reply = problems.join("\n");
                    progress(Progress::Correcting { time, problems });
                    format!("Not done yet. Problems:\n{reply}\n{advice}")
                }
            };
            chat = chat.append_message(ToolResponse::from_tool_call(&call, reply));
        }
    }
    usable.ok_or(Error::NotUnderstood)
}
