//! What can go wrong and what the user has to know. There are no sentences
//! here: the interface has them, in every language, for each `code`.

use std::fmt;

use serde::Serialize;

pub type Result<T> = std::result::Result<T, Error>;

/// Everything that can go wrong in the engine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "code", rename_all = "camelCase")]
pub enum Error {
    /// Something that depends on the disk or the system did not work. `detail`
    /// is what they answered, in their own words.
    Failed {
        action: Action,
        /// The file that had the problem, if it helps to know it.
        file: Option<String>,
        detail: String,
    },
    /// The sound card or its driver refused something.
    Device {
        action: Action,
        reason: DeviceProblem,
    },
    /// Some of the files that were imported together.
    Imports {
        failures: Vec<FailedImport>,
    },

    // Devices.
    MicrophoneMissing,
    NoMicrophone,
    NoOutput,
    UnknownFormat {
        format: String,
    },
    IncompatibleDevices,
    MicrophoneClosed,
    MicrophoneStopped,
    MicrophoneDisconnected,
    OutputDisconnected,
    KeyboardStopped,
    PlaybackStopped,

    // Files.
    NotAudio,
    NothingToExport,
    /// The model that hears notes did not work.
    NotesNotHeard,
    NoNotes,
    /// Music written as text, by a demo or by the assistant. `detail` is for
    /// who wrote it.
    WrongNotation {
        detail: String,
    },
    NotALocalFolder,
    FolderInUse,
    ProjectChanged,
    DamagedProject,
    NewerProject,
    DrumRecordingsMissing,
    GuitarRecordingsMissing,
    UnknownDemo,
    UnknownSource {
        name: String,
    },
    UnknownPeakLevel {
        level: u32,
    },

    // What does not exist, or no longer does.
    NoProject,
    UnknownClip,
    UnknownTrack,
    UnknownPattern,

    // Requests that make no sense right now.
    NothingToPlay,
    RecordingBlocksEditing,
    RecordingBlocksPatterns,
    RecordingBlocksMicrophone,
    RecordingBlocksTracks,
    OnlyMelodiesAreRecorded,
    TrackIsAudio,
    TrackIsInstrument,
    OnlyAudioIsCleaned,
    OnlyAudioIsTuned,
    OnlyAudioChangesVoice,
    OnlyAudioHasChoir,
    PatternNeedsDrums,
    PatternNeedsMelodicTrack,
    PatternNeedsChordTrack,
    NoInstrument,
    NotDrums,
    NotSynth,
    NotPiano,
    NotGuitar,
    NotMelodic,
    StepsNeedDrums,
    NotesNeedMelody,
    ChordsNeedTheirPattern,
    StepOutside,
    NoteOutside,
    TooManyNotes,
    CursorOutsideClip,
    UnknownTake,
    TakeNotThere,
    LoopTooShort,
    EmptyName,
    InvalidBars,
    InvalidTempo,
    InvalidKey,
    InvalidChords,
}

/// What Colibrí was doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Action {
    CreateProject,
    OpenProject,
    ReadProject,
    SaveChanges,
    FindFolder,
    ReadFile,
    WriteFile,
    ConvertRate,
    PrepareDemo,
    SaveDemo,
    ChangeTheme,
    CloseWindow,
    FindMicrophones,
    UseMicrophone,
    OpenMicrophone,
    ListenToMicrophone,
    StartRecording,
    UseOutput,
    OpenOutput,
    StartPlayback,
    Play,
    OpenKeyboard,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum DeviceProblem {
    Busy,
    NotAvailable,
    PermissionDenied,
    UnsupportedFormat,
    NoSoundSystem,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FailedImport {
    pub name: String,
    pub error: Error,
}

impl Error {
    pub fn failed(action: Action, detail: impl fmt::Display) -> Self {
        Error::Failed {
            action,
            file: None,
            detail: detail.to_string(),
        }
    }
}

/// For the developer: the user reads what the interface says.
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for Error {}

/// What the user has to know, although nothing was asked.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "code", rename_all = "camelCase")]
pub enum Notice {
    Problem {
        error: Error,
    },
    /// Changes that were never saved are back.
    ChangesRecovered,
    TakeRecovered,
    TakeNotRecovered {
        error: Error,
    },
    SourceMissing {
        name: String,
    },
    SoundLost,
    TakeTooShort,
    NotesNotKept,
}

impl From<Error> for Notice {
    fn from(error: Error) -> Self {
        Notice::Problem { error }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_interface_receives_codes() {
        let error = Error::Device {
            action: Action::OpenMicrophone,
            reason: DeviceProblem::Busy,
        };
        let import = Error::Imports {
            failures: vec![FailedImport {
                name: "a.mp3".into(),
                error: Error::NotAudio,
            }],
        };
        let expected = serde_json::json!([
            { "code": "problem", "error": {
                "code": "device", "action": "openMicrophone", "reason": "busy",
            }},
            { "code": "problem", "error": {
                "code": "imports", "failures": [{ "name": "a.mp3", "error": { "code": "notAudio" } }],
            }},
        ]);
        let notices = [Notice::from(error), Notice::from(import)];
        assert_eq!(serde_json::to_value(notices).unwrap(), expected);
    }
}
