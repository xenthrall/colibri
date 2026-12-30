//! The key of each provider, in the keyring of the system. They never go to a
//! file, to a project or back to the interface.
//!
//! The keyring can take a moment, or ask the user for a password.

use colibri_audio::settings::Provider;
use keyring::v1::{Entry, Error as KeyringError};

use crate::Error;

const SERVICE: &str = "dev.tequia.colibri";

pub fn read(provider: Provider) -> Result<Option<String>, Error> {
    match entry(provider)?.get_password() {
        Ok(key) => Ok(Some(key)),
        Err(KeyringError::NoEntry) => Ok(None),
        Err(error) => Err(unavailable(&error)),
    }
}

/// An empty key takes away the one there was.
pub fn save(provider: Provider, key: &str) -> Result<(), Error> {
    let entry = entry(provider)?;
    let done = match key.trim() {
        "" => entry.delete_credential(),
        key => entry.set_password(key),
    };
    match done {
        Ok(()) | Err(KeyringError::NoEntry) => Ok(()),
        Err(error) => Err(unavailable(&error)),
    }
}

fn entry(provider: Provider) -> Result<Entry, Error> {
    if let Err(error) = Entry::store_status() {
        return Err(unavailable(error));
    }
    let name = match provider {
        Provider::Xiaomi => "xiaomi",
        Provider::Anthropic => "anthropic",
        Provider::OpenAi => "openai",
        Provider::Gemini => "gemini",
    };
    Entry::new(SERVICE, name).map_err(|error| unavailable(&error))
}

fn unavailable(error: &KeyringError) -> Error {
    Error::KeysUnavailable {
        detail: error.to_string(),
    }
}
