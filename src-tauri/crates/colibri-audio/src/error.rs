use std::fmt;

pub type Result<T> = std::result::Result<T, Error>;

/// Everything that can go wrong in the engine.
///
/// The `Display` text is shown to the user as is, so it is written in Spanish.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// A file could not be read or written. `action` completes "No se pudo…".
    File {
        action: String,
        detail: String,
    },
    /// The sound card or its driver refused something.
    Device(String),
    /// The request makes no sense right now; the text says why.
    Invalid(&'static str),
    NoProject,
    UnknownClip,
    UnknownTrack,
    UnknownPattern,
    UnknownSource(String),
    UnknownPeakLevel(u32),
}

impl Error {
    pub fn file(action: impl Into<String>, detail: impl fmt::Display) -> Self {
        Error::File {
            action: action.into(),
            detail: detail.to_string(),
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::File { action, detail } => write!(f, "No se pudo {action}. Detalle: {detail}"),
            Error::Device(message) => f.write_str(message),
            Error::Invalid(message) => f.write_str(message),
            Error::NoProject => f.write_str("Primero crea o abre un proyecto."),
            Error::UnknownClip => f.write_str("Ese clip ya no existe."),
            Error::UnknownTrack => f.write_str("Esa pista ya no existe."),
            Error::UnknownPattern => f.write_str("Ese patrón ya no existe."),
            Error::UnknownSource(source) => {
                write!(f, "No se encontró el audio «{source}» en el proyecto.")
            }
            Error::UnknownPeakLevel(level) => {
                write!(f, "No hay una onda calculada cada {level} muestras.")
            }
        }
    }
}

impl std::error::Error for Error {}
