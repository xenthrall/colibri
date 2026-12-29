//! Playback. A thread mixes ahead of time into a ring buffer and the audio
//! callback only copies from it:
//!
//! ```text
//! Mix -> render thread -> rtrb -> audio callback -> speakers
//! ```

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc;
use std::thread::JoinHandle;
use std::time::Duration;

use cpal::traits::{DeviceTrait, StreamTrait};
use cpal::{Device, FromSample, OutputCallbackInfo, SizedSample, Stream, StreamConfig};
use rtrb::{Consumer, Producer, RingBuffer};

use crate::devices::{self, device_error, now_ns, with_sample_type};
use crate::mix::Mix;
use crate::resample::StreamResampler;
use crate::{Error, Result};

const BLOCK_FRAMES: usize = 512;
/// Sound prepared in advance. More is safer; less makes the mixer respond
/// sooner.
const BUFFER_SECONDS: f32 = 0.12;

pub struct Player {
    shared: Arc<Shared>,
    mixes: mpsc::Sender<Mix>,
    thread: Option<JoinHandle<()>>,
    start: Start,
    device_rate: u32,
}

/// Where and how playback begins.
#[derive(Debug, Clone, Copy)]
pub struct Start {
    pub position: u64,
    /// Seconds of clicks before `position`.
    pub count_in: u32,
    pub sample_rate: u32,
    /// Keep going in silence after the last clip.
    pub endless: bool,
}

/// Written by the audio callback, read by everyone else. Only atomics: the
/// callback can never wait for anybody.
#[derive(Default)]
struct Shared {
    stop: AtomicBool,
    failed: AtomicBool,
    ended: AtomicBool,
    /// Frames delivered to the device, at the device's rate.
    played: AtomicU64,
    /// How long the device takes to make a delivered frame audible.
    delay_ns: AtomicU64,
    /// Instant when the first frame was heard, or 0.
    first_heard_ns: AtomicU64,
}

impl Player {
    pub fn start(mix: Mix, start: Start) -> Result<Self> {
        let shared = Arc::new(Shared::default());
        let (mixes, new_mixes) = mpsc::channel();
        let (ready, is_ready) = mpsc::channel();

        let thread = std::thread::Builder::new()
            .name("colibri-playback".into())
            .spawn({
                let shared = Arc::clone(&shared);
                move || playback_thread(mix, start, &shared, &new_mixes, &ready)
            })
            .map_err(|error| Error::file("iniciar la reproducción", error))?;

        let device_rate = is_ready
            .recv()
            .map_err(|_| Error::Device("La reproducción se detuvo al empezar.".into()))??;
        Ok(Self {
            shared,
            mixes,
            thread: Some(thread),
            start,
            device_rate,
        })
    }

    /// Replaces what is playing without interrupting it.
    pub fn update(&self, mix: Mix) {
        // If the thread already ended there is nothing left to update.
        let _ = self.mixes.send(mix);
    }

    /// What is being heard, in timeline samples. Negative during the count-in,
    /// counted backwards from the starting position.
    pub fn offset(&self) -> i64 {
        let played =
            self.shared.played.load(Ordering::Relaxed) as f64 / f64::from(self.device_rate);
        let delay = self.shared.delay_ns.load(Ordering::Relaxed) as f64 / 1e9;
        let heard = (played - delay).max(0.0) - f64::from(self.start.count_in);
        (heard * f64::from(self.start.sample_rate)).round() as i64
    }

    pub fn position(&self) -> u64 {
        self.start.position + self.offset().max(0) as u64
    }

    /// Instant when the starting position was (or will be) heard.
    pub fn heard_at_ns(&self) -> Option<u64> {
        match self.shared.first_heard_ns.load(Ordering::Acquire) {
            0 => None,
            first => Some(first + u64::from(self.start.count_in) * 1_000_000_000),
        }
    }

    pub fn has_ended(&self) -> bool {
        self.shared.ended.load(Ordering::Relaxed)
    }

    pub fn has_failed(&self) -> bool {
        self.shared.failed.load(Ordering::Relaxed)
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn playback_thread(
    mut mix: Mix,
    start: Start,
    shared: &Arc<Shared>,
    new_mixes: &mpsc::Receiver<Mix>,
    ready: &mpsc::Sender<Result<u32>>,
) {
    let prepared = prepare(&mix, start, shared);
    let (mut renderer, _stream) = match prepared {
        Ok((renderer, stream, device_rate)) => {
            let _ = ready.send(Ok(device_rate));
            (renderer, stream)
        }
        Err(error) => {
            let _ = ready.send(Err(error));
            return;
        }
    };

    while !shared.stop.load(Ordering::Relaxed) {
        while let Ok(newer) = new_mixes.try_recv() {
            mix = newer;
        }
        if renderer.fill(&mix).is_err() {
            shared.failed.store(true, Ordering::Relaxed);
            return;
        }
        if renderer.has_ended(&mix) {
            shared.ended.store(true, Ordering::Relaxed);
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn prepare(mix: &Mix, start: Start, shared: &Arc<Shared>) -> Result<(Renderer, Stream, u32)> {
    let device = devices::output()?;
    let config = devices::output_config(&device, start.sample_rate)?;
    let rate = config.sample_rate();

    let capacity = (rate as f32 * BUFFER_SECONDS) as usize * 2;
    let (producer, consumer) = RingBuffer::new(capacity.max(BLOCK_FRAMES * 16));
    let mut renderer = Renderer::new(producer, start, rate)?;
    renderer.fill(mix)?;

    let stream = with_sample_type!(
        config.sample_format(),
        open_output(&device, config.config(), consumer, Arc::clone(shared))
    )?;
    stream
        .play()
        .map_err(|error| device_error("reproducir", &error))?;
    Ok((renderer, stream, rate))
}

fn open_output<T: SizedSample + FromSample<f32> + 'static>(
    device: &Device,
    config: StreamConfig,
    mut consumer: Consumer<f32>,
    shared: Arc<Shared>,
) -> Result<Stream> {
    let channels = usize::from(config.channels);
    let on_error = Arc::clone(&shared);

    // This closure is the audio callback: no memory, no locks, no disk, no logs.
    let callback = move |output: &mut [T], info: &OutputCallbackInfo| {
        let timestamp = info.timestamp();
        let delay = timestamp
            .playback
            .saturating_duration_since(timestamp.callback)
            .as_nanos() as u64;

        let mut frames = 0;
        for frame in output.chunks_mut(channels) {
            let (left, right) = if consumer.slots() >= 2 {
                frames += 1;
                (consumer.pop().unwrap_or(0.0), consumer.pop().unwrap_or(0.0))
            } else {
                (0.0, 0.0)
            };
            write_frame(frame, left, right);
        }

        if frames > 0 {
            shared.delay_ns.store(delay, Ordering::Relaxed);
            if shared.first_heard_ns.load(Ordering::Relaxed) == 0 {
                let heard = now_ns() + delay;
                shared.first_heard_ns.store(heard, Ordering::Release);
            }
            shared.played.fetch_add(frames, Ordering::Relaxed);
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

/// Puts a stereo frame in a device with any number of channels.
pub(crate) fn write_frame<T: SizedSample + FromSample<f32>>(
    frame: &mut [T],
    left: f32,
    right: f32,
) {
    let to_device = |sample: f32| T::from_sample(sample.clamp(-1.0, 1.0));
    match frame {
        [mono] => *mono = to_device((left + right) * 0.5),
        [first, second, rest @ ..] => {
            *first = to_device(left);
            *second = to_device(right);
            rest.fill(T::EQUILIBRIUM);
        }
        [] => {}
    }
}

/// Produces the sound of the timeline at the rate of the device.
struct Renderer {
    producer: Producer<f32>,
    resampler: Option<StreamResampler>,
    start: Start,
    device_rate: u32,
    /// Next frame to render, counted from the beginning of the count-in.
    next: u64,
    block: Vec<f32>,
}

impl Renderer {
    fn new(producer: Producer<f32>, start: Start, device_rate: u32) -> Result<Self> {
        let resampler = if device_rate == start.sample_rate {
            None
        } else {
            Some(StreamResampler::new(start.sample_rate, device_rate)?)
        };
        Ok(Self {
            producer,
            resampler,
            start,
            device_rate,
            next: 0,
            block: Vec::new(),
        })
    }

    /// Renders as many blocks as fit in the ring buffer.
    fn fill(&mut self, mix: &Mix) -> Result<()> {
        loop {
            let (frames, needed) = match &self.resampler {
                Some(resampler) => (resampler.input_frames(), resampler.max_output_samples()),
                None => (BLOCK_FRAMES, BLOCK_FRAMES * 2),
            };
            if self.producer.slots() < needed {
                return Ok(());
            }

            self.block.resize(frames * 2, 0.0);
            render_block(mix, self.start, self.next, &mut self.block);
            self.next += frames as u64;

            let ready = match &mut self.resampler {
                Some(resampler) => resampler.process(&self.block)?,
                None => &self.block,
            };
            let _ = self.producer.push_entire_slice(ready);
        }
    }

    /// True once everything, including what waits in the buffer, was heard.
    fn has_ended(&self, mix: &Mix) -> bool {
        if self.start.endless {
            return false;
        }
        let waiting = (self.producer.buffer().capacity() - self.producer.slots()) / 2;
        let rate = u64::from(self.start.sample_rate);
        let waiting = waiting as u64 * rate / u64::from(self.device_rate);
        let played =
            (self.start.position + self.next).saturating_sub(count_in_frames(self.start) + waiting);
        // A little silence, so the device can finish with the last samples.
        played >= mix.length() + rate / 8
    }
}

fn count_in_frames(start: Start) -> u64 {
    u64::from(start.count_in) * u64::from(start.sample_rate)
}

fn render_block(mix: &Mix, start: Start, next: u64, block: &mut [f32]) {
    let count_in = count_in_frames(start);
    let clicks = (count_in.saturating_sub(next) as usize * 2).min(block.len());
    let (before, after) = block.split_at_mut(clicks);
    for (index, frame) in before.as_chunks_mut::<2>().0.iter_mut().enumerate() {
        frame.fill(click(next + index as u64, start.sample_rate));
    }
    if !after.is_empty() {
        let played = (next + (clicks / 2) as u64) - count_in;
        mix.render(start.position + played, after);
    }
}

/// A short beep at the beginning of every second.
fn click(frame: u64, sample_rate: u32) -> f32 {
    let seconds = (frame % u64::from(sample_rate)) as f32 / sample_rate as f32;
    let envelope = (-60.0 * seconds).exp();
    0.35 * envelope * (std::f32::consts::TAU * 1000.0 * seconds).sin()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing;

    fn start(position: u64, count_in: u32) -> Start {
        Start {
            position,
            count_in,
            sample_rate: 1000,
            endless: false,
        }
    }

    #[test]
    fn the_count_in_ends_exactly_where_the_song_begins() {
        let mix = Mix::new(&testing::project(), &testing::sources());
        let mut expected = vec![0.0; 2 * 100];
        mix.render(20, &mut expected);

        // The block starts 30 frames before the end of a 2 second count-in.
        let mut block = vec![0.0; 2 * 130];
        render_block(&mix, start(20, 2), 1970, &mut block);
        assert_eq!(block[2 * 30..], expected[..]);
    }

    #[test]
    fn without_count_in_the_song_starts_right_away() {
        let mix = Mix::new(&testing::project(), &testing::sources());
        let mut expected = vec![0.0; 2 * 64];
        mix.render(120, &mut expected);

        let mut block = vec![0.0; 2 * 64];
        render_block(&mix, start(100, 0), 20, &mut block);
        assert_eq!(block, expected);
    }

    #[test]
    fn frames_adapt_to_the_channels_of_the_device() {
        let mut mono = [0.0_f32; 1];
        write_frame(&mut mono, 0.2, 0.6);
        assert!((mono[0] - 0.4).abs() < 1e-6);

        let mut surround = [9_i16; 4];
        write_frame(&mut surround, 2.0, 0.0);
        assert_eq!(surround, [i16::MAX, 0, 0, 0]);
    }
}
