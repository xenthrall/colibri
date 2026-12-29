//! Finding the sound card and agreeing on a format with it.

use std::sync::OnceLock;
use std::time::Instant;

use cpal::traits::{DeviceTrait, HostTrait};
use cpal::{Device, ErrorKind, SupportedStreamConfig, SupportedStreamConfigRange};
use serde::Serialize;

use crate::{Action, DeviceProblem, Error, Result};

#[derive(Debug, Clone, Serialize)]
pub struct InputDevice {
    pub id: String,
    pub name: String,
    /// Which one of its inputs, when the system says it.
    pub input: Option<String>,
}

/// Microphones the user can choose, besides the system's default.
pub fn input_devices() -> Result<Vec<InputDevice>> {
    let devices = cpal::default_host()
        .input_devices()
        .map_err(|error| device_error(Action::FindMicrophones, &error))?;

    let mut found: Vec<InputDevice> = Vec::new();
    for device in devices {
        let (Ok(id), Ok(description)) = (device.id(), device.description()) else {
            continue;
        };
        let id = id.to_string();
        if !is_real_device(&id) {
            continue;
        }
        let name = description.name().trim_end_matches([',', ' ']).to_string();
        let input = id.rsplit_once("DEV=").map(|(_, number)| number.to_string());
        found.push(InputDevice { id, name, input });
    }
    Ok(found)
}

/// ALSA lists dozens of virtual devices and aliases. Only `plughw` ones are
/// physical inputs that accept any format; cards by number are repeated.
fn is_real_device(id: &str) -> bool {
    match id.strip_prefix("alsa:") {
        Some(alsa) => alsa
            .strip_prefix("plughw:CARD=")
            .is_some_and(|card| !card.starts_with(|c: char| c.is_ascii_digit())),
        None => true,
    }
}

pub fn input(id: Option<&str>) -> Result<Device> {
    let host = cpal::default_host();
    match id {
        Some(id) => id
            .parse()
            .ok()
            .and_then(|id| host.device_by_id(&id))
            .ok_or(Error::MicrophoneMissing),
        None => host.default_input_device().ok_or(Error::NoMicrophone),
    }
}

pub fn output() -> Result<Device> {
    cpal::default_host()
        .default_output_device()
        .ok_or(Error::NoOutput)
}

/// Rate for new projects: the one this computer already works with.
pub fn natural_sample_rate() -> u32 {
    output()
        .ok()
        .and_then(|device| device.default_output_config().ok())
        .or_else(|| input(None).ok()?.default_input_config().ok())
        .map_or(48_000, |config| config.sample_rate())
}

pub fn input_config(device: &Device, wanted_rate: u32) -> Result<SupportedStreamConfig> {
    let action = Action::UseMicrophone;
    let default = device
        .default_input_config()
        .map_err(|error| device_error(action, &error))?;
    let ranges = device
        .supported_input_configs()
        .map_err(|error| device_error(action, &error))?;
    Ok(with_rate(default, ranges, wanted_rate))
}

pub fn output_config(device: &Device, wanted_rate: u32) -> Result<SupportedStreamConfig> {
    let action = Action::UseOutput;
    let default = device
        .default_output_config()
        .map_err(|error| device_error(action, &error))?;
    let ranges = device
        .supported_output_configs()
        .map_err(|error| device_error(action, &error))?;
    Ok(with_rate(default, ranges, wanted_rate))
}

/// The device's own configuration, with the wanted rate only if it accepts it.
fn with_rate(
    default: SupportedStreamConfig,
    mut ranges: impl Iterator<Item = SupportedStreamConfigRange>,
    rate: u32,
) -> SupportedStreamConfig {
    ranges
        .find(|range| {
            range.channels() == default.channels()
                && range.sample_format() == default.sample_format()
                && range.contains_rate(rate)
        })
        .and_then(|range| range.try_with_sample_rate(rate))
        .unwrap_or(default)
}

pub fn device_error(action: Action, error: &cpal::Error) -> Error {
    let reason = match error.kind() {
        ErrorKind::DeviceBusy => DeviceProblem::Busy,
        ErrorKind::DeviceNotAvailable | ErrorKind::StreamInvalidated => DeviceProblem::NotAvailable,
        ErrorKind::PermissionDenied => DeviceProblem::PermissionDenied,
        ErrorKind::UnsupportedConfig => DeviceProblem::UnsupportedFormat,
        ErrorKind::HostUnavailable => DeviceProblem::NoSoundSystem,
        _ => return Error::failed(action, error),
    };
    Error::Device { action, reason }
}

/// Problems the stream recovers from by itself.
pub fn is_harmless(error: &cpal::Error) -> bool {
    matches!(
        error.kind(),
        ErrorKind::Xrun | ErrorKind::RealtimeDenied | ErrorKind::DeviceChanged
    )
}

/// Nanoseconds of a clock shared by the input and the output. Never 0, which
/// means "not yet" wherever it is stored.
pub fn now_ns() -> u64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_nanos() as u64 + 1
}

/// Runs a generic function with the sample type that the device uses.
macro_rules! with_sample_type {
    ($format:expr, $function:ident($($argument:expr),* $(,)?)) => {
        match $format {
            cpal::SampleFormat::F32 => $function::<f32>($($argument),*),
            cpal::SampleFormat::F64 => $function::<f64>($($argument),*),
            cpal::SampleFormat::I8 => $function::<i8>($($argument),*),
            cpal::SampleFormat::I16 => $function::<i16>($($argument),*),
            cpal::SampleFormat::I24 => $function::<cpal::I24>($($argument),*),
            cpal::SampleFormat::I32 => $function::<i32>($($argument),*),
            cpal::SampleFormat::U8 => $function::<u8>($($argument),*),
            cpal::SampleFormat::U16 => $function::<u16>($($argument),*),
            other => Err($crate::Error::UnknownFormat {
                format: other.to_string(),
            }),
        }
    };
}
pub(crate) use with_sample_type;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alsa_aliases_are_hidden() {
        assert!(is_real_device("alsa:plughw:CARD=sofhdadsp,DEV=6"));
        assert!(!is_real_device("alsa:plughw:CARD=0,DEV=6"));
        assert!(!is_real_device("alsa:null"));
        assert!(!is_real_device("alsa:hw:CARD=sofhdadsp,DEV=0"));
        assert!(is_real_device("coreaudio:BuiltInMicrophone"));
    }
}
