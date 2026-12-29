//! The mixing desk: every track goes through its effects, its volume and its
//! pan, and sends a part to the echo and the reverb, which all of them share.
//!
//! It never looks at the position of the song. Its sound is continuous, so an
//! echo goes on when a loop returns to its start or something is edited.

use std::collections::BTreeMap;

use serde::Serialize;

use crate::effects::{compressor, echo, equalizer, reverb};
use crate::engine::mix::db_to_gain;
use crate::model::effects::Mixer;
use crate::model::project::{Track, TrackId};
use crate::model::tempo::Clock;

/// The end of an echo or a reverb is not awaited beyond this volume.
const SILENCE: f32 = 0.000_2;

/// What is the same for the whole song.
pub struct Desk {
    echo: echo::Echo,
    reverb: reverb::Reverb,
    echo_volume: f32,
    reverb_volume: f32,
    volume: f32,
}

/// What belongs to one track.
pub struct Channel {
    track: TrackId,
    equalizer: equalizer::Equalizer,
    compressor: compressor::Compressor,
    /// Volume of each side.
    gains: (f32, f32),
    echo: f32,
    reverb: f32,
}

/// What the effects remember between blocks.
#[derive(Clone, Default)]
pub struct Memory {
    channels: Vec<ChannelMemory>,
    echo: echo::Memory,
    reverb: reverb::Memory,
    to_echo: Vec<f32>,
    to_reverb: Vec<f32>,
    levels: Levels,
}

#[derive(Clone)]
struct ChannelMemory {
    track: TrackId,
    equalizer: equalizer::Memory,
    compressor: compressor::Memory,
    /// The others are forgotten when the block ends.
    used: bool,
}

/// How loud everything was since the last time it was asked.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Levels {
    pub tracks: BTreeMap<TrackId, Level>,
    pub echo: Level,
    pub reverb: Level,
    pub master: Level,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize)]
pub struct Level {
    /// Loudest sample of each side.
    pub left: f32,
    pub right: f32,
    /// Decibels removed by the compressor of a track, or by the limiter.
    pub reduction: f32,
}

impl Level {
    pub fn hear(&mut self, block: &[f32]) {
        for frame in block.as_chunks::<2>().0 {
            self.left = self.left.max(frame[0].abs());
            self.right = self.right.max(frame[1].abs());
        }
    }

    fn join(&mut self, other: Level) {
        self.left = self.left.max(other.left);
        self.right = self.right.max(other.right);
        self.reduction = self.reduction.max(other.reduction);
    }
}

impl Levels {
    pub fn join(&mut self, other: &Levels) {
        for (track, level) in &other.tracks {
            self.tracks.entry(*track).or_default().join(*level);
        }
        self.echo.join(other.echo);
        self.reverb.join(other.reverb);
        self.master.join(other.master);
    }
}

impl Channel {
    pub fn new(track: &Track, sample_rate: u32) -> Self {
        let volume = db_to_gain(track.volume_db);
        let effects = track.effects;
        // Squared, because the ear hears little difference near the maximum.
        let send = |amount: f32| amount.clamp(0.0, 1.0).powi(2);
        Self {
            track: track.id,
            equalizer: equalizer::Equalizer::new(effects.equalizer, sample_rate),
            compressor: compressor::Compressor::new(effects.compressor, sample_rate),
            // Pan lowers the opposite side; in the center nothing changes.
            gains: (
                volume * (1.0 - track.pan.max(0.0)),
                volume * (1.0 + track.pan.min(0.0)),
            ),
            echo: send(effects.echo),
            reverb: send(effects.reverb),
        }
    }

    fn loudest_side(&self) -> f32 {
        self.gains.0.max(self.gains.1)
    }
}

impl Memory {
    /// Where a track keeps what it remembers.
    fn channel(&mut self, track: TrackId) -> &mut ChannelMemory {
        let known = self.channels.iter().position(|known| known.track == track);
        let index = known.unwrap_or_else(|| {
            self.channels.push(ChannelMemory {
                track,
                equalizer: equalizer::Memory::default(),
                compressor: compressor::Memory::default(),
                used: true,
            });
            self.channels.len() - 1
        });
        let channel = &mut self.channels[index];
        channel.used = true;
        channel
    }

    pub fn take_levels(&mut self) -> Levels {
        std::mem::take(&mut self.levels)
    }
}

impl Desk {
    pub fn new(mixer: Mixer, clock: Clock) -> Self {
        Self {
            echo: echo::Echo::new(mixer.echo, clock),
            reverb: reverb::Reverb::new(mixer.reverb, clock.sample_rate),
            echo_volume: db_to_gain(mixer.echo.volume_db),
            reverb_volume: db_to_gain(mixer.reverb.volume_db),
            volume: db_to_gain(mixer.volume_db),
        }
    }

    pub fn begin(&self, memory: &mut Memory, out: &mut [f32]) {
        out.fill(0.0);
        for bus in [&mut memory.to_echo, &mut memory.to_reverb] {
            bus.clear();
            bus.resize(out.len(), 0.0);
        }
        for channel in &mut memory.channels {
            channel.used = false;
        }
    }

    /// Adds a track to the mix. `block` is only its sound, and is changed.
    pub fn add(&self, channel: &Channel, memory: &mut Memory, block: &mut [f32], out: &mut [f32]) {
        let state = memory.channel(channel.track);
        channel.equalizer.process(&mut state.equalizer, block);
        let reduction = channel.compressor.process(&mut state.compressor, block);
        let (left, right) = channel.gains;
        for frame in block.as_chunks_mut::<2>().0 {
            frame[0] *= left;
            frame[1] *= right;
        }
        let level = memory.levels.tracks.entry(channel.track).or_default();
        level.hear(block);
        level.reduction = level.reduction.max(reduction);

        add(out, block, 1.0);
        add(&mut memory.to_echo, block, channel.echo);
        add(&mut memory.to_reverb, block, channel.reverb);
    }

    pub fn finish(&self, memory: &mut Memory, out: &mut [f32]) {
        memory.channels.retain(|channel| channel.used);
        self.echo.process(&mut memory.echo, &mut memory.to_echo);
        self.reverb
            .process(&mut memory.reverb, &mut memory.to_reverb);
        let returns = [
            (
                &mut memory.to_echo,
                self.echo_volume,
                &mut memory.levels.echo,
            ),
            (
                &mut memory.to_reverb,
                self.reverb_volume,
                &mut memory.levels.reverb,
            ),
        ];
        for (bus, volume, level) in returns {
            bus.iter_mut().for_each(|sample| *sample *= volume);
            level.hear(bus);
            add(out, bus, 1.0);
        }
        out.iter_mut().for_each(|sample| *sample *= self.volume);
    }

    /// How long the echo and the reverb go on after the last sound.
    pub fn tail<'a>(&self, channels: impl Iterator<Item = &'a Channel> + Clone) -> u64 {
        let tail = |send: fn(&Channel) -> f32, volume: f32, last: &dyn Fn(f32) -> u64| {
            let sent = channels
                .clone()
                .map(|channel| send(channel) * channel.loudest_side());
            let loudest = sent.fold(0.0, f32::max) * volume * self.volume;
            if loudest > SILENCE {
                last((SILENCE / loudest).min(1.0))
            } else {
                0
            }
        };
        let echo = tail(|channel| channel.echo, self.echo_volume, &|silence| {
            self.echo.tail(silence)
        });
        let reverb = tail(|channel| channel.reverb, self.reverb_volume, &|silence| {
            self.reverb.tail(silence)
        });
        echo.max(reverb)
    }
}

fn add(out: &mut [f32], block: &[f32], gain: f32) {
    if gain != 0.0 {
        for (out, sample) in out.iter_mut().zip(block) {
            *out += sample * gain;
        }
    }
}
