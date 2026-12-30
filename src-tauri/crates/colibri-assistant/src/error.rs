use serde::Serialize;

/// What can go wrong with the assistant. As in `colibri-audio`, the interface
/// has the sentences.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "code", rename_all = "camelCase")]
pub enum Error {
    AssistantOff,
    NoKey,
    KeyRefused,
    NoCredit,
    TooManyRequests,
    UnknownModel,
    NoConnection,
    TooSlow,
    /// The model never wrote something that could be used.
    NotUnderstood,
    AlreadyComposing,
    /// What a change was written for is no longer there.
    SongChanged,
    /// The song has other bars than when the base was asked for.
    DoesNotFit,
    /// The system did not keep or return a key.
    KeysUnavailable {
        detail: String,
    },
    /// The provider said something else, in its own words.
    ProviderFailed {
        detail: String,
    },
    #[serde(untagged)]
    Studio(colibri_audio::Error),
}

impl From<colibri_audio::Error> for Error {
    fn from(error: colibri_audio::Error) -> Self {
        Self::Studio(error)
    }
}
