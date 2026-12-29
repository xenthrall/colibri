//! The open microphone: level meter, optional monitoring and recording.
//!
//! ```text
//! microphone -> audio callback -> rtrb -> writer thread -> WAV, meter, peaks
//!                              -> rtrb -> output callback   (only monitoring)
//! ```

use std::fs::File;
use std::io::BufWriter;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, StreamTrait};
use cpal::{
    Device, FromSample, InputCallbackInfo, OutputCallbackInfo, Sample, SizedSample, Stream,
    StreamConfig,
};
use hound::WavWriter;
use rtrb::{Consumer, Producer, RingBuffer};

use crate::engine::devices::{self, device_error, now_ns, with_sample_type};
use crate::engine::player::write_frame;
use crate::files::peaks::{LivePeaks, Peak};
use crate::{Error, Result, files::wav};

/// The disk can be this late before anything is lost.
const BUFFER_SECONDS: usize = 4;
/// How often the WAV on disk becomes a complete, readable file.
const FLUSH_EVERY: Duration = Duration::from_millis(500);
/// From this level the sound is considered distorted.
const CLIP_LEVEL: f32 = 0.99;

pub struct Input {
    shared: Arc<Shared>,
    commands: mpsc::Sender<Command>,
    thread: Option<JoinHandle<()>>,
    pub channels: usize,
    pub sample_rate: u32,
}

/// Shared with the audio callback: only atomics, except `feed`, which the
/// callback never touches.
#[derive(Default)]
struct Shared {
    failed: AtomicBool,
    /// The callback marks the first recorded sample when this becomes true.
    recording: AtomicBool,
    /// Samples pushed to the ring buffer before the recording began.
    record_from: AtomicU64,
    /// Instant when the first recorded sample reached the microphone, or 0.
    first_captured_ns: AtomicU64,
    /// Callbacks lost because the ring buffer was full.
    lost: AtomicU64,
    feed: Mutex<Feed>,
}

/// What the interface asks for many times per second.
#[derive(Default)]
struct Feed {
    level: f32,
    clipped: bool,
    peaks: Vec<Peak>,
    /// Frames already written to the WAV.
    frames: u64,
    error: Option<Error>,
}

/// Values accumulated since the previous reading.
pub struct Reading {
    pub level: f32,
    pub clipped: bool,
    pub frames: u64,
    pub error: Option<Error>,
}

enum Command {
    Record(PathBuf, mpsc::Sender<Result<()>>),
    Finish(mpsc::Sender<Result<()>>),
    Close,
}

impl Input {
    pub fn open(device_id: Option<&str>, wanted_rate: u32, monitoring: bool) -> Result<Self> {
        let device = devices::input(device_id)?;
        let config = devices::input_config(&device, wanted_rate)?;
        let sample_rate = config.sample_rate();
        // More than two channels are studio interfaces; the first two are kept.
        let channels = usize::from(config.channels()).clamp(1, 2);

        let shared = Arc::new(Shared::default());
        let (producer, consumer) =
            RingBuffer::new(sample_rate as usize * channels * BUFFER_SECONDS);
        let (monitor_stream, monitor) = if monitoring {
            let (stream, producer) = open_monitor(sample_rate, channels)?;
            (Some(stream), Some(producer))
        } else {
            (None, None)
        };
        let stream = with_sample_type!(
            config.sample_format(),
            open_input(
                &device,
                config.config(),
                channels,
                producer,
                monitor,
                Arc::clone(&shared)
            )
        )?;
        stream
            .play()
            .map_err(|error| device_error("abrir el micrófono", &error))?;

        let (commands, received) = mpsc::channel();
        let thread = std::thread::Builder::new()
            .name("colibri-writer".into())
            .spawn({
                let shared = Arc::clone(&shared);
                move || {
                    // The streams live here and close when the thread ends.
                    let _streams = (stream, monitor_stream);
                    Writer::new(consumer, shared, channels, sample_rate).run(&received);
                }
            })
            .map_err(|error| Error::file("iniciar la grabación", error))?;

        Ok(Self {
            shared,
            commands,
            thread: Some(thread),
            channels,
            sample_rate,
        })
    }

    /// Starts writing to a new WAV file.
    pub fn record(&self, path: PathBuf) -> Result<()> {
        self.ask(|reply| Command::Record(path, reply))
    }

    /// Completes the WAV file.
    pub fn finish(&self) -> Result<()> {
        self.ask(Command::Finish)
    }

    pub fn first_captured_ns(&self) -> Option<u64> {
        match self.shared.first_captured_ns.load(Ordering::Acquire) {
            0 => None,
            captured => Some(captured),
        }
    }

    /// Level since the last reading. The meter starts again from zero.
    pub fn read(&self) -> Reading {
        let mut feed = lock(&self.shared.feed);
        Reading {
            level: std::mem::take(&mut feed.level),
            clipped: std::mem::take(&mut feed.clipped),
            frames: feed.frames,
            error: feed.error.take(),
        }
    }

    /// Peaks of the recording that have not been drawn yet.
    pub fn take_peaks(&self) -> Vec<Peak> {
        std::mem::take(&mut lock(&self.shared.feed).peaks)
    }

    pub fn lost_sound(&self) -> bool {
        self.shared.lost.load(Ordering::Relaxed) > 0
    }

    pub fn has_failed(&self) -> bool {
        self.shared.failed.load(Ordering::Relaxed)
    }

    fn ask(&self, command: impl FnOnce(mpsc::Sender<Result<()>>) -> Command) -> Result<()> {
        let closed = || Error::Device("El micrófono se cerró de forma inesperada.".into());
        let (reply, answer) = mpsc::channel();
        self.commands.send(command(reply)).map_err(|_| closed())?;
        answer.recv().map_err(|_| closed())?
    }
}

impl Drop for Input {
    fn drop(&mut self) {
        let _ = self.commands.send(Command::Close);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// A panic in another thread must not take the microphone down with it.
fn lock(feed: &Mutex<Feed>) -> std::sync::MutexGuard<'_, Feed> {
    feed.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn open_input<T: SizedSample + 'static>(
    device: &Device,
    config: StreamConfig,
    channels: usize,
    mut producer: Producer<f32>,
    mut monitor: Option<Producer<f32>>,
    shared: Arc<Shared>,
) -> Result<Stream>
where
    f32: FromSample<T>,
{
    let device_channels = usize::from(config.channels);
    let on_error = Arc::clone(&shared);
    let mut pushed: u64 = 0;
    let mut was_recording = false;

    // This closure is the audio callback: no memory, no locks, no disk, no logs.
    let callback = move |input: &[T], info: &InputCallbackInfo| {
        let recording = shared.recording.load(Ordering::Acquire);
        if recording && !was_recording {
            let timestamp = info.timestamp();
            let age = timestamp
                .callback
                .saturating_duration_since(timestamp.capture)
                .as_nanos() as u64;
            shared.record_from.store(pushed, Ordering::Relaxed);
            let captured = now_ns().saturating_sub(age).max(1);
            shared.first_captured_ns.store(captured, Ordering::Release);
        }
        was_recording = recording;

        let samples = input.len() / device_channels * channels;
        if producer.slots() < samples {
            shared.lost.fetch_add(1, Ordering::Relaxed);
            return;
        }
        for frame in input.chunks_exact(device_channels) {
            for &sample in &frame[..channels] {
                let sample = f32::from_sample(sample);
                let _ = producer.push(sample);
                if let Some(monitor) = &mut monitor {
                    let _ = monitor.push(sample);
                }
            }
        }
        pushed += samples as u64;
    };

    device
        .build_input_stream(
            config,
            callback,
            move |error| {
                if !devices::is_harmless(&error) {
                    on_error.failed.store(true, Ordering::Relaxed);
                }
            },
            None,
        )
        .map_err(|error| device_error("abrir el micrófono", &error))
}

/// A direct path from the microphone to the headphones, as short as possible.
fn open_monitor(sample_rate: u32, channels: usize) -> Result<(Stream, Producer<f32>)> {
    let device = devices::output()?;
    let config = devices::output_config(&device, sample_rate)?;
    if config.sample_rate() != sample_rate {
        return Err(Error::Device(
            "Este micrófono y la salida de sonido no pueden trabajar juntos. Apaga «Escucharme»."
                .into(),
        ));
    }
    let (producer, consumer) = RingBuffer::new(sample_rate as usize / 5 * channels);
    let stream = with_sample_type!(
        config.sample_format(),
        open_monitor_output(&device, config.config(), consumer, channels)
    )?;
    stream
        .play()
        .map_err(|error| device_error("escuchar el micrófono", &error))?;
    Ok((stream, producer))
}

fn open_monitor_output<T: SizedSample + FromSample<f32> + 'static>(
    device: &Device,
    config: StreamConfig,
    mut consumer: Consumer<f32>,
    channels: usize,
) -> Result<Stream> {
    let device_channels = usize::from(config.channels);
    let callback = move |output: &mut [T], _: &OutputCallbackInfo| {
        let needed = output.len() / device_channels * channels;
        // Old sound is dropped, so the delay never accumulates.
        let excess = consumer.slots().saturating_sub(needed * 3) / channels * channels;
        for _ in 0..excess {
            let _ = consumer.pop();
        }
        for frame in output.chunks_mut(device_channels) {
            let left = consumer.pop().unwrap_or(0.0);
            let right = if channels == 2 {
                consumer.pop().unwrap_or(0.0)
            } else {
                left
            };
            write_frame(frame, left, right);
        }
    };
    device
        .build_output_stream(config, callback, |_| {}, None)
        .map_err(|error| device_error("escuchar el micrófono", &error))
}

/// Empties the ring buffer, away from the audio callback.
struct Writer {
    consumer: Consumer<f32>,
    shared: Arc<Shared>,
    channels: usize,
    sample_rate: u32,
    block: Vec<f32>,
    /// Samples taken from the ring buffer since the microphone was opened.
    popped: u64,
    recording: Option<Recording>,
}

struct Recording {
    path: PathBuf,
    wav: WavWriter<BufWriter<File>>,
    peaks: LivePeaks,
    samples: u64,
    last_flush: Instant,
}

impl Writer {
    fn new(
        consumer: Consumer<f32>,
        shared: Arc<Shared>,
        channels: usize,
        sample_rate: u32,
    ) -> Self {
        Self {
            block: vec![0.0; consumer.buffer().capacity()],
            consumer,
            shared,
            channels,
            sample_rate,
            popped: 0,
            recording: None,
        }
    }

    fn run(&mut self, commands: &mpsc::Receiver<Command>) {
        loop {
            match commands.recv_timeout(Duration::from_millis(10)) {
                Ok(Command::Record(path, reply)) => {
                    let _ = reply.send(self.start(path));
                }
                Ok(Command::Finish(reply)) => {
                    let _ = reply.send(self.finish());
                }
                Ok(Command::Close) | Err(mpsc::RecvTimeoutError::Disconnected) => {
                    let _ = self.finish();
                    return;
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {}
            }
            self.drain();
        }
    }

    fn start(&mut self, path: PathBuf) -> Result<()> {
        let wav = wav::create(&path, self.channels, self.sample_rate)?;
        self.recording = Some(Recording {
            path,
            wav,
            peaks: LivePeaks::new(self.channels),
            samples: 0,
            last_flush: Instant::now(),
        });
        *lock(&self.shared.feed) = Feed::default();
        self.shared.lost.store(0, Ordering::Relaxed);
        self.shared.first_captured_ns.store(0, Ordering::Relaxed);
        self.shared.recording.store(true, Ordering::Release);
        Ok(())
    }

    fn finish(&mut self) -> Result<()> {
        self.shared.recording.store(false, Ordering::Release);
        self.drain();
        match self.recording.take() {
            Some(recording) => recording
                .wav
                .finalize()
                .map_err(|error| wav::write_error(&recording.path, error)),
            None => Ok(()),
        }
    }

    fn drain(&mut self) {
        let (read, _) = self.consumer.pop_partial_slice(&mut self.block);
        let read = read.len();
        let samples = &self.block[..read];
        let loudest = samples.iter().fold(0.0_f32, |max, s| max.max(s.abs()));

        // Samples captured before pressing the button are not recorded.
        let mut result = Ok(());
        if let Some(recording) = &mut self.recording
            && self.shared.first_captured_ns.load(Ordering::Acquire) != 0
        {
            let from = self.shared.record_from.load(Ordering::Relaxed);
            let skip = (from.saturating_sub(self.popped) as usize).min(read);
            result = recording.write(&samples[skip..]);
        }
        self.popped += read as u64;

        let mut feed = lock(&self.shared.feed);
        feed.level = feed.level.max(loudest);
        feed.clipped |= loudest >= CLIP_LEVEL;
        if let Some(recording) = &mut self.recording {
            feed.peaks.extend(recording.peaks.take());
            feed.frames = recording.samples / self.channels as u64;
        }
        if let Err(error) = result {
            // What was written so far is still valid; stop adding to it.
            feed.error = Some(error);
            self.recording = None;
            self.shared.recording.store(false, Ordering::Release);
        }
    }
}

impl Recording {
    fn write(&mut self, samples: &[f32]) -> Result<()> {
        let failed = |error| wav::write_error(&self.path, error);
        for &sample in samples {
            self.wav.write_sample(sample).map_err(failed)?;
            self.peaks.push(sample);
        }
        self.samples += samples.len() as u64;
        if self.last_flush.elapsed() >= FLUSH_EVERY {
            self.wav.flush().map_err(failed)?;
            self.last_flush = Instant::now();
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Plays the role of the audio callback.
    fn writer(channels: usize) -> (Producer<f32>, Writer) {
        let (producer, consumer) = RingBuffer::new(4096);
        let shared = Arc::new(Shared::default());
        (producer, Writer::new(consumer, shared, channels, 48_000))
    }

    #[test]
    fn only_what_comes_after_the_button_is_recorded() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("toma.wav");
        let (mut producer, mut writer) = writer(1);

        let _ = producer.push_entire_slice(&[0.9; 100]);
        writer.start(path.clone()).unwrap();
        // The callback notices the button after 30 more samples.
        let _ = producer.push_entire_slice(&[0.8; 30]);
        writer.drain();
        writer.shared.record_from.store(130, Ordering::Relaxed);
        writer.shared.first_captured_ns.store(7, Ordering::Release);
        let _ = producer.push_entire_slice(&[0.1, 0.2, 0.3]);
        writer.drain();
        let _ = producer.push_entire_slice(&[0.4]);
        writer.finish().unwrap();

        assert_eq!(wav::read(&path).unwrap().samples, [0.1, 0.2, 0.3, 0.4]);
    }

    #[test]
    fn the_meter_keeps_the_loudest_sample_and_warns_about_clipping() {
        let (mut producer, mut writer) = writer(1);
        let _ = producer.push_entire_slice(&[0.1, -1.0, 0.2]);
        writer.drain();
        let _ = producer.push_entire_slice(&[0.3]);
        writer.drain();

        let feed = lock(&writer.shared.feed);
        assert_eq!(feed.level, 1.0);
        assert!(feed.clipped);
    }
}
