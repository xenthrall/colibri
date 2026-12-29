//! Playback. A thread mixes ahead of time into a ring buffer and the audio
//! callback only copies from it:
//!
//! ```text
//! Plan -> render thread -> rtrb -> audio callback -> speakers
//! ```

use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, mpsc};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, StreamTrait};
use cpal::{Device, FromSample, OutputCallbackInfo, SizedSample, Stream, StreamConfig};
use rtrb::{Consumer, Producer, PushError, RingBuffer};

use crate::engine::desk::Levels;
use crate::engine::devices::{self, device_error, now_ns, with_sample_type};
use crate::engine::metronome::Metronome;
use crate::engine::resample::StreamResampler;
use crate::engine::sequencer::{Jump, Plan, Sequencer, count_in_frames};
use crate::{Error, Result};

const BLOCK_FRAMES: usize = 512;
/// Sound prepared in advance. More is safer; less makes the mixer respond
/// sooner.
const BUFFER_SECONDS: f32 = 0.12;

/// Edits waiting for the render thread, which empties the queue every few
/// milliseconds.
const PENDING_PLANS: usize = 32;
/// Ramp of the volume when stopping.
const STOP_SECONDS: f32 = 0.008;
/// If the device does not answer, stopping does not wait longer than this.
const STOP_PATIENCE: Duration = Duration::from_millis(300);

pub struct Player {
    shared: Arc<Shared>,
    plans: Producer<Plan>,
    thread: Option<JoinHandle<()>>,
    start: Start,
    sample_rate: u32,
    device_rate: u32,
    count_in_frames: u64,
}

/// Where and how playback begins.
#[derive(Debug, Clone, Copy)]
pub struct Start {
    pub position: u64,
    /// One bar of clicks before the song.
    pub count_in: Option<Metronome>,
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
    /// The callback finished the ramp to silence.
    silent: AtomicBool,
    /// The callback never touches this lock: it is between the render thread and
    /// the interface.
    coming: Mutex<Coming>,
}

/// What the render thread already knows about frames that will be heard later.
#[derive(Default)]
struct Coming {
    /// Jumps of the playhead.
    jumps: VecDeque<Jump>,
    /// How loud each block is, with the frame where it begins.
    levels: VecDeque<(u64, Levels)>,
}

impl Player {
    pub fn start(plan: Plan, start: Start) -> Result<Self> {
        let shared = Arc::new(Shared::default());
        let sample_rate = plan.clock.sample_rate;
        let count_in_frames = start.count_in.map_or(0, |_| count_in_frames(plan.clock));
        let (plans, new_plans) = RingBuffer::new(PENDING_PLANS);
        let (ready, is_ready) = mpsc::channel();

        let thread = std::thread::Builder::new()
            .name("colibri-playback".into())
            .spawn({
                let shared = Arc::clone(&shared);
                move || playback_thread(plan, start, &shared, new_plans, &ready)
            })
            .map_err(|error| Error::file("iniciar la reproducción", error))?;

        let device_rate = is_ready
            .recv()
            .map_err(|_| Error::Device("La reproducción se detuvo al empezar.".into()))??;
        Ok(Self {
            shared,
            plans,
            thread: Some(thread),
            start,
            sample_rate,
            device_rate,
            count_in_frames,
        })
    }

    /// Replaces what is playing without interrupting it.
    pub fn update(&mut self, mut plan: Plan) {
        while let Err(PushError::Full(returned)) = self.plans.push(plan) {
            // Only if edits arrive faster than they can be heard.
            if self.has_ended() || self.has_failed() {
                return;
            }
            plan = returned;
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// Song samples heard since the start. Negative during the count-in.
    pub fn offset(&self) -> i64 {
        self.heard_frames() as i64 - self.count_in_frames as i64
    }

    /// What is being heard, in timeline samples.
    pub fn position(&self) -> u64 {
        let heard = self.heard_frames();
        let jumps = &mut lock(&self.shared.coming).jumps;
        while jumps.get(1).is_some_and(|next| next.frame <= heard) {
            jumps.pop_front();
        }
        match jumps.front() {
            Some(jump) => jump.position + heard.saturating_sub(jump.frame),
            None => self.start.position,
        }
    }

    /// The loudest of what was heard since the last call.
    pub fn take_levels(&self) -> Levels {
        let heard = self.heard_frames();
        let levels = &mut lock(&self.shared.coming).levels;
        let mut loudest = Levels::default();
        while levels.front().is_some_and(|(frame, _)| *frame <= heard) {
            if let Some((_, block)) = levels.pop_front() {
                loudest.join(&block);
            }
        }
        loudest
    }

    /// Frames already heard, count-in included, at the project's rate.
    fn heard_frames(&self) -> u64 {
        let played = self.shared.played.load(Ordering::Relaxed) as f64;
        let delay = self.shared.delay_ns.load(Ordering::Relaxed) as f64 / 1e9;
        let heard = (played / f64::from(self.device_rate) - delay).max(0.0);
        (heard * f64::from(self.sample_rate)).round() as u64
    }

    /// Instant when the starting position was (or will be) heard.
    pub fn heard_at_ns(&self) -> Option<u64> {
        let count_in = self.count_in_frames * 1_000_000_000 / u64::from(self.sample_rate);
        match self.shared.first_heard_ns.load(Ordering::Acquire) {
            0 => None,
            first => Some(first + count_in),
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

fn lock(coming: &Mutex<Coming>) -> std::sync::MutexGuard<'_, Coming> {
    coming
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn playback_thread(
    plan: Plan,
    start: Start,
    shared: &Arc<Shared>,
    mut new_plans: Consumer<Plan>,
    ready: &mpsc::Sender<Result<u32>>,
) {
    let (mut renderer, _stream) = match prepare(plan, start, shared) {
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
        let mut newest = None;
        while let Ok(plan) = new_plans.pop() {
            newest = Some(plan);
        }
        if let Some(plan) = newest {
            renderer.sequencer.update(plan);
        }
        if renderer.fill(shared).is_err() {
            shared.failed.store(true, Ordering::Relaxed);
            return;
        }
        if renderer.has_ended() {
            shared.ended.store(true, Ordering::Relaxed);
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    wait_for_silence(shared);
}

/// Closing the device drops the sound it still holds. This waits until the
/// ramp to silence was really heard; otherwise there would be a click.
fn wait_for_silence(shared: &Shared) {
    let asked = Instant::now();
    let failed = || shared.failed.load(Ordering::Relaxed);
    while !shared.silent.load(Ordering::Relaxed) && !failed() && asked.elapsed() < STOP_PATIENCE {
        std::thread::sleep(Duration::from_millis(1));
    }
    let delay = Duration::from_nanos(shared.delay_ns.load(Ordering::Relaxed));
    if !failed() {
        std::thread::sleep(delay.min(STOP_PATIENCE));
    }
}

fn prepare(plan: Plan, start: Start, shared: &Arc<Shared>) -> Result<(Renderer, Stream, u32)> {
    let sample_rate = plan.clock.sample_rate;
    let device = devices::output()?;
    let config = devices::output_config(&device, sample_rate)?;
    let rate = config.sample_rate();

    let capacity = (rate as f32 * BUFFER_SECONDS) as usize * 2;
    let (producer, consumer) = RingBuffer::new(capacity.max(BLOCK_FRAMES * 16));
    let sequencer = Sequencer::new(plan, start.position, start.count_in);
    let mut renderer = Renderer::new(producer, sequencer, sample_rate, rate)?;
    renderer.fill(shared)?;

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

    let mut volume = 1.0_f32;
    let ramp = 1.0 / (config.sample_rate as f32 * STOP_SECONDS);

    // This closure is the audio callback: no memory, no locks, no disk, no logs.
    let callback = move |output: &mut [T], info: &OutputCallbackInfo| {
        let timestamp = info.timestamp();
        let delay = timestamp
            .playback
            .saturating_duration_since(timestamp.callback)
            .as_nanos() as u64;

        let stopping = shared.stop.load(Ordering::Relaxed);
        let mut frames = 0;
        for frame in output.chunks_mut(channels) {
            let (left, right) = if consumer.slots() >= 2 {
                frames += 1;
                (consumer.pop().unwrap_or(0.0), consumer.pop().unwrap_or(0.0))
            } else {
                (0.0, 0.0)
            };
            write_frame(frame, left * volume, right * volume);
            if stopping {
                volume = (volume - ramp).max(0.0);
            }
        }

        if volume == 0.0 {
            shared.silent.store(true, Ordering::Relaxed);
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

/// When nobody asks for a while, only the most recent things matter.
fn forget_oldest<T>(queue: &mut VecDeque<T>) {
    const MAX: usize = 256;
    let excess = queue.len().saturating_sub(MAX);
    queue.drain(..excess);
}

/// Takes the song to the ring buffer at the rate of the device.
struct Renderer {
    producer: Producer<f32>,
    sequencer: Sequencer,
    resampler: Option<StreamResampler>,
    sample_rate: u32,
    device_rate: u32,
    block: Vec<f32>,
    /// Frames asked to the sequencer.
    rendered: u64,
}

impl Renderer {
    fn new(
        producer: Producer<f32>,
        sequencer: Sequencer,
        sample_rate: u32,
        device_rate: u32,
    ) -> Result<Self> {
        let resampler = if device_rate == sample_rate {
            None
        } else {
            Some(StreamResampler::new(sample_rate, device_rate)?)
        };
        Ok(Self {
            producer,
            sequencer,
            resampler,
            sample_rate,
            device_rate,
            block: Vec::new(),
            rendered: 0,
        })
    }

    /// Renders as many blocks as fit in the ring buffer.
    fn fill(&mut self, shared: &Shared) -> Result<()> {
        loop {
            let (frames, needed) = match &self.resampler {
                Some(resampler) => (resampler.input_frames(), resampler.max_output_samples()),
                None => (BLOCK_FRAMES, BLOCK_FRAMES * 2),
            };
            if self.producer.slots() < needed {
                return Ok(());
            }

            self.block.resize(frames * 2, 0.0);
            self.sequencer.render(&mut self.block);
            self.publish(shared);
            self.rendered += frames as u64;

            let ready = match &mut self.resampler {
                Some(resampler) => resampler.process(&self.block)?,
                None => &self.block,
            };
            let _ = self.producer.push_entire_slice(ready);
        }
    }

    fn publish(&mut self, shared: &Shared) {
        let jumps = self.sequencer.take_jumps();
        let levels = self.sequencer.take_levels();
        let mut coming = lock(&shared.coming);
        coming.jumps.extend(jumps);
        coming.levels.push_back((self.rendered, levels));
        forget_oldest(&mut coming.jumps);
        forget_oldest(&mut coming.levels);
    }

    /// True once everything, including what waits in the buffer, was heard.
    fn has_ended(&self) -> bool {
        let waiting = (self.producer.buffer().capacity() - self.producer.slots()) / 2;
        let rate = u64::from(self.sample_rate);
        self.sequencer
            .ended(waiting as u64 * rate / u64::from(self.device_rate))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
