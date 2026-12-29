use std::fmt;

pub type Result<T> = std::result::Result<T, Error>;

/// Everything that can go wrong in the engine.
///
/// The `Display` text is shown to the user as is, so it is written in Spanish.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    UnknownSource(String),
    UnknownPeakLevel(u32),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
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
