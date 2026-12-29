//! Playing live. It has its own output, apart from the song, because it needs
//! the opposite: the song prefers to be prepared well in advance and a key has
//! to be heard at once.
//!
//! ```text
//! KeyEvent -> thread with Keys -> short queue -> audio callback
//! ```

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, StreamTrait};
use cpal::{
    BufferSize, Device, FromSample, OutputCallbackInfo, SizedSample, Stream, StreamConfig,
    SupportedBufferSize,
};
use rtrb::{Consumer, Producer, RingBuffer};

use crate::engine::devices::{self, device_error, with_sample_type};
use crate::engine::keys::{KeyEvent, Keys, Sound};
use crate::engine::player::write_frame;
use crate::{Error, Result};

const BLOCK_FRAMES: usize = 64;
/// What is asked to the sound card each time, if it accepts it. With this and
/// the margin, a key is heard some 25 ms later on a laptop.
const PERIOD_FRAMES: u32 = 128;
/// Sound ready beyond what the card asks for. It grows if it is ever short.
const FIRST_MARGIN: usize = 192;
const MAX_MARGIN: usize = 2_048;
const QUEUE_FRAMES: usize = 16_384;
/// Ramp to silence when closing.
const STOP_SECONDS: f32 = 0.01;
const STOP_PATIENCE: Duration = Duration::from_millis(300);

pub struct Keyboard {
    shared: Arc<Shared>,
    messages: mpsc::Sender<Message>,
    thread: Option<JoinHandle<()>>,
    sample_rate: u32,
    /// Last time someone played.
    used: Instant,
}

enum Message {
    Play(KeyEvent),
    Change(Box<Sound>),
}

/// Written by the audio callback. Only atomics: it can never wait.
#[derive(Default)]
struct Shared {
    stop: AtomicBool,
    failed: AtomicBool,
    /// Frames that the card asks for each time.
    period: AtomicUsize,
    /// Times that the queue was short.
    short: AtomicUsize,
    delay_ns: AtomicU64,
    idle: AtomicBool,
}

impl Keyboard {
    /// Opens the sound card. `sound` receives its sample rate.
    pub fn open(sound: impl FnOnce(u32) -> Result<Sound> + Send + 'static) -> Result<Self> {
        let shared = Arc::new(Shared::default());
        let (messages, received) = mpsc::channel();
        let (ready, is_ready) = mpsc::channel();
        let thread = std::thread::Builder::new()
            .name("colibri-keyboard".into())
            .spawn({
                let shared = Arc::clone(&shared);
                move || {
                    match prepare(sound, &shared) {
                        Ok((live, _stream, sample_rate)) => {
                            let _ = ready.send(Ok(sample_rate));
                            live.run(&shared, &received);
                        }
                        Err(error) => {
                            let _ = ready.send(Err(error));
                        }
                    };
                }
            })
            .map_err(|error| Error::file("abrir el teclado", error))?;
        let sample_rate = is_ready
            .recv()
            .map_err(|_| Error::Device("El teclado se detuvo al empezar.".into()))??;
        Ok(Self {
            shared,
            messages,
            thread: Some(thread),
            sample_rate,
            used: Instant::now(),
        })
    }

    pub fn play(&mut self, event: KeyEvent) {
        self.used = Instant::now();
        let _ = self.messages.send(Message::Play(event));
    }

    pub fn change(&self, sound: Sound) {
        let _ = self.messages.send(Message::Change(Box::new(sound)));
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    pub fn has_failed(&self) -> bool {
        self.shared.failed.load(Ordering::Relaxed)
    }

    /// Whether nobody has played for a while and nothing is held.
    pub fn is_forgotten(&self, after: Duration) -> bool {
        self.shared.idle.load(Ordering::Relaxed) && self.used.elapsed() > after
    }
}

impl Drop for Keyboard {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn prepare(
    sound: impl FnOnce(u32) -> Result<Sound>,
    shared: &Arc<Shared>,
) -> Result<(Live, Stream, u32)> {
    let device = devices::output()?;
    let supported = devices::output_config(&device, 48_000)?;
    let sample_rate = supported.sample_rate();
    let keys = Keys::new(sound(sample_rate)?);

    let open = |buffer_size| {
        let (producer, consumer) = RingBuffer::new(QUEUE_FRAMES * 2);
        let config = StreamConfig {
            buffer_size,
            ..supported.config()
        };
        let stream = with_sample_type!(
            supported.sample_format(),
            open_output(&device, config, consumer, Arc::clone(shared))
        )?;
        stream
            .play()
            .map_err(|error| device_error("reproducir", &error))?;
        Ok::<_, Error>((producer, stream))
    };
    let short = match supported.buffer_size() {
        SupportedBufferSize::Range { min, max } => {
            BufferSize::Fixed(PERIOD_FRAMES.clamp(*min, *max))
        }
        SupportedBufferSize::Unknown => BufferSize::Default,
    };
    let (queue, stream) = open(short).or_else(|_| open(BufferSize::Default))?;
    let live = Live {
        keys,
        queue,
        margin: FIRST_MARGIN,
        noticed: 0,
        sample_rate,
    };
    Ok((live, stream, sample_rate))
}

fn open_output<T: SizedSample + FromSample<f32> + 'static>(
    device: &Device,
    config: StreamConfig,
    mut queue: Consumer<f32>,
    shared: Arc<Shared>,
) -> Result<Stream> {
    let channels = usize::from(config.channels);
    let on_error = Arc::clone(&shared);

    // This closure is the audio callback: no memory, no locks, no disk, no logs.
    let callback = move |output: &mut [T], info: &OutputCallbackInfo| {
        let timestamp = info.timestamp();
        let delay = timestamp
            .playback
            .saturating_duration_since(timestamp.callback);
        let nanos = delay.as_nanos() as u64;
        shared.delay_ns.store(nanos, Ordering::Relaxed);
        let mut missing = false;
        for frame in output.chunks_mut(channels) {
            let (left, right) = if queue.slots() >= 2 {
                (queue.pop().unwrap_or(0.0), queue.pop().unwrap_or(0.0))
            } else {
                missing = true;
                (0.0, 0.0)
            };
            write_frame(frame, left, right);
        }
        // The first times, the thread has not had a chance to prepare anything.
        let frames = output.len() / channels;
        let known = shared.period.fetch_max(frames, Ordering::Relaxed);
        if missing && known >= frames {
            shared.short.fetch_add(1, Ordering::Relaxed);
        }
    };

    device
        .build_output_stream(
            config,
            callback,
            move |error| {
                if !devices::is_harmless(&error) {
                    on_error.failed.store(true, Ordering::Relaxed);
                }
            },
            None,
        )
        .map_err(|error| device_error("abrir la salida de sonido", &error))
}

/// What the thread owns.
struct Live {
    keys: Keys,
    queue: Producer<f32>,
    margin: usize,
    /// Shortages already answered with more margin.
    noticed: usize,
    sample_rate: u32,
}

impl Live {
    fn run(mut self, shared: &Shared, received: &mpsc::Receiver<Message>) {
        while !shared.stop.load(Ordering::Relaxed) && !shared.failed.load(Ordering::Relaxed) {
            // A key wakes the thread at once.
            let first = received.recv_timeout(Duration::from_millis(1)).ok();
            for message in first.into_iter().chain(received.try_iter()) {
                match message {
                    Message::Play(event) => self.keys.play(event),
                    Message::Change(sound) => self.keys.change(*sound),
                }
            }
            shared.idle.store(self.keys.is_idle(), Ordering::Relaxed);
            self.fill(shared);
        }
        self.leave(shared);
    }

    fn queued(&self) -> usize {
        QUEUE_FRAMES - self.queue.slots() / 2
    }

    fn fill(&mut self, shared: &Shared) {
        let short = shared.short.load(Ordering::Relaxed);
        if short > self.noticed {
            self.noticed = short;
            self.margin = (self.margin + BLOCK_FRAMES * 2).min(MAX_MARGIN);
        }
        let period = shared.period.load(Ordering::Relaxed);
        let wanted = (period + self.margin).min(QUEUE_FRAMES - BLOCK_FRAMES);
        while self.queued() < wanted {
            let mut block = [0.0; BLOCK_FRAMES * 2];
            self.keys.render(&mut block);
            let _ = self.queue.push_entire_slice(&block);
        }
    }

    /// Fades what is sounding and waits until that was heard.
    fn leave(mut self, shared: &Shared) {
        let frames = (self.sample_rate as f32 * STOP_SECONDS) as usize;
        let mut last = vec![0.0; frames * 2];
        self.keys.render(&mut last);
        for (index, frame) in last.as_chunks_mut::<2>().0.iter_mut().enumerate() {
            let gain = 1.0 - (index + 1) as f32 / frames as f32;
            *frame = frame.map(|sample| sample * gain);
        }
        let _ = self.queue.push_entire_slice(&last);
        let asked = Instant::now();
        let failed = || shared.failed.load(Ordering::Relaxed);
        while self.queued() > 0 && !failed() && asked.elapsed() < STOP_PATIENCE {
            std::thread::sleep(Duration::from_millis(1));
        }
        let delay = Duration::from_nanos(shared.delay_ns.load(Ordering::Relaxed));
        if !failed() {
            std::thread::sleep(delay.min(STOP_PATIENCE));
        }
    }
}
