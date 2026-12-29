//! Notes played right now, with the sound of a track. Nobody knows how long
//! they will last, so this does not belong to the song: it is a small desk with
//! a single track. No sound card here; that is [`crate::engine::keyboard`].

use serde::Deserialize;

use crate::effects::limiter::Limiter;
use crate::engine::desk::{Channel, Desk, Memory};
use crate::engine::strum::voicing;
use crate::instruments::melodic::{Melodic, Tone, Voice};
use crate::instruments::synth::CONTROL_FRAMES;
use crate::model::pattern::{MAX_PITCH, MAX_VELOCITY};
use crate::model::project::{Project, TrackContent, TrackId};
use crate::model::strumming::Chord;
use crate::model::tempo::Clock;
use crate::{Error, Result};

/// How long a tapped note is held.
const TAP_SECONDS: f32 = 0.35;
/// The same for a chord, and what the hand takes from string to string.
const STRUM_SECONDS: f32 = 1.4;
const STRUM_GAP_SECONDS: f32 = 0.012;
const STRUM_VELOCITY: u8 = 96;
/// Beyond this, the oldest note is released. With the pedal down they add up.
const MAX_NOTES: usize = 48;

/// What a person does with a keyboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum KeyEvent {
    Press {
        pitch: u8,
        velocity: u8,
    },
    Release {
        pitch: u8,
    },
    /// Pressed and released a moment later, to hear what is being written.
    Tap {
        pitch: u8,
        velocity: u8,
    },
    /// A whole chord on the strings of a guitar, instead of what was sounding.
    Strum {
        chord: Chord,
        capo: u8,
    },
    /// While it is down, released notes go on.
    Pedal {
        down: bool,
    },
    /// Everything up, as when leaving the piano.
    ReleaseAll,
}

/// The sound of a track, apart from its clips. Mute and solo are for the song:
/// what is played is always heard.
pub struct Sound {
    instrument: Melodic,
    channel: Channel,
    desk: Desk,
    sample_rate: u32,
}

impl Sound {
    /// At the rate of the sound card, so nothing has to be converted.
    pub fn new(project: &Project, track: TrackId, sample_rate: u32) -> Result<Self> {
        let track = project.track(track)?;
        let instrument = match &track.content {
            TrackContent::Instrument { instrument, .. } => Melodic::of(instrument),
            TrackContent::Audio { .. } => None,
        };
        let clock = Clock {
            tempo: project.tempo,
            sample_rate,
        };
        Ok(Self {
            instrument: instrument.ok_or(Error::Invalid("Esa pista no toca melodías."))?,
            channel: Channel::new(track, sample_rate),
            desk: Desk::new(project.mixer, clock),
            sample_rate,
        })
    }

    /// Adds the effects to the notes that are in `block`.
    fn mix(&self, memory: &mut Memory, block: &mut [f32], out: &mut [f32]) {
        self.desk.begin(memory, out);
        self.desk.add(&self.channel, memory, block, out);
        self.desk.finish(memory, out);
    }
}

struct Key {
    pitch: u8,
    /// The finger is still on it.
    down: bool,
    tone: Tone,
    voice: Voice,
    /// Silence before it begins, in samples.
    wait: u64,
    /// `None` until it is known when it ends.
    held: Option<u64>,
}

impl Key {
    /// Like `release`, also for a note that already knew its end.
    fn stop(&mut self) {
        let planned = self.held.take().unwrap_or(u64::MAX);
        self.release();
        self.held = self.held.map(|now| now.min(planned));
    }

    fn release(&mut self) {
        self.down = false;
        if self.held.is_none() {
            // Envelopes only change of idea at these places.
            self.held = Some(self.voice.age().next_multiple_of(CONTROL_FRAMES));
        }
    }
}

pub struct Keys {
    sound: Sound,
    /// The sound before the last change, which leaves in the next block.
    before: Option<Sound>,
    keys: Vec<Key>,
    pedal: bool,
    /// How many times each pitch has been played.
    takes: [usize; MAX_PITCH as usize + 1],
    memory: Memory,
    limiter: Limiter,
    notes: Vec<[f32; 2]>,
}

impl Keys {
    pub fn new(sound: Sound) -> Self {
        Self {
            limiter: Limiter::new(sound.sample_rate),
            sound,
            before: None,
            keys: Vec::new(),
            pedal: false,
            takes: [0; MAX_PITCH as usize + 1],
            memory: Memory::default(),
            notes: Vec::new(),
        }
    }

    /// The notes that are sounding keep their instrument until they end.
    pub fn change(&mut self, sound: Sound) {
        let before = std::mem::replace(&mut self.sound, sound);
        self.before.get_or_insert(before);
    }

    pub fn play(&mut self, event: KeyEvent) {
        match event {
            KeyEvent::Press { pitch, velocity } => self.press(pitch, velocity, None),
            KeyEvent::Tap { pitch, velocity } => {
                let held = (self.sound.sample_rate as f32 * TAP_SECONDS) as u64;
                self.press(pitch, velocity, Some(held));
            }
            KeyEvent::Strum { chord, capo } => {
                self.keys.retain(|key| key.wait == 0);
                self.keys.iter_mut().for_each(Key::stop);
                let samples = |seconds: f32| (self.sound.sample_rate as f32 * seconds) as u64;
                let (gap, held) = (samples(STRUM_GAP_SECONDS), samples(STRUM_SECONDS));
                let pitches = voicing(chord, capo).into_iter().flatten();
                for (order, pitch) in (0..).zip(pitches) {
                    self.press(pitch, STRUM_VELOCITY, Some(held));
                    if let Some(key) = self.keys.last_mut() {
                        key.wait = order * gap;
                    }
                }
            }
            KeyEvent::Release { pitch } => {
                for key in self.keys.iter_mut().filter(|key| key.pitch == pitch) {
                    key.down = false;
                }
                self.drop_dampers();
            }
            KeyEvent::Pedal { down } => {
                self.pedal = down;
                self.drop_dampers();
            }
            KeyEvent::ReleaseAll => {
                self.pedal = false;
                self.keys.iter_mut().for_each(Key::release);
            }
        }
    }

    fn press(&mut self, pitch: u8, velocity: u8, held: Option<u64>) {
        let pitch = pitch.min(MAX_PITCH);
        let velocity = f32::from(velocity.clamp(1, MAX_VELOCITY)) / f32::from(MAX_VELOCITY);
        let Sound {
            instrument,
            sample_rate,
            ..
        } = self.sound;
        let take = &mut self.takes[usize::from(pitch)];
        let mut tone = instrument.tone(pitch, velocity, sample_rate).taken(*take);
        *take += 1;
        if tone.glides() {
            // One note at a time, and each one comes from the previous.
            if let Some(last) = self.keys.iter().rfind(|key| key.held.is_none()) {
                tone = tone.coming_from(f32::from(last.pitch) - f32::from(pitch));
            }
            self.keys.iter_mut().for_each(Key::release);
        }
        // To play a string again it has to stop first.
        let same = self.keys.iter_mut().filter(|key| key.pitch == pitch);
        same.for_each(Key::release);
        let sounding = self.keys.iter_mut().filter(|key| key.held.is_none());
        let sounding: Vec<_> = sounding.collect();
        if sounding.len() >= MAX_NOTES
            && let Some(oldest) = sounding.into_iter().next()
        {
            oldest.release();
        }
        self.keys.push(Key {
            pitch,
            down: held.is_none(),
            tone,
            voice: Voice::at(&tone, 0, 0),
            wait: 0,
            held,
        });
    }

    /// Stops what neither a finger nor the pedal is holding.
    fn drop_dampers(&mut self) {
        if !self.pedal {
            let free = self.keys.iter_mut().filter(|key| !key.down);
            free.for_each(Key::release);
        }
    }

    /// Fills interleaved stereo with what follows.
    pub fn render(&mut self, out: &mut [f32]) {
        let mut block = vec![0.0; out.len()];
        for key in &mut self.keys {
            let held = key.held.unwrap_or(u64::MAX);
            self.notes.resize(out.len() / 2, [0.0; 2]);
            let left = key.tone.length(held).saturating_sub(key.voice.age());
            let frames = left.min(self.notes.len() as u64) as usize;
            let silent = key.wait.min(self.notes.len() as u64) as usize;
            key.wait -= silent as u64;
            let frames = frames.min(self.notes.len() - silent);
            let notes = &mut self.notes[..frames];
            key.voice.render(&key.tone, held, notes);
            let places = block.as_chunks_mut::<2>().0.iter_mut().skip(silent);
            for (frame, note) in places.zip(notes) {
                frame[0] += note[0];
                frame[1] += note[1];
            }
        }
        self.keys.retain(|key| {
            let held = key.held.unwrap_or(u64::MAX);
            key.voice.age() < key.tone.length(held)
        });

        let before = self.before.take().map(|sound| {
            let (mut block, mut old) = (block.clone(), vec![0.0; out.len()]);
            sound.mix(&mut self.memory.clone(), &mut block, &mut old);
            old
        });
        self.sound.mix(&mut self.memory, &mut block, out);
        // The meters show the song.
        self.memory.take_levels();
        if let Some(old) = before {
            let frames = out.len() / 2;
            for (index, (new, old)) in out.iter_mut().zip(old).enumerate() {
                let progress = (index / 2) as f32 / frames as f32;
                *new = old + (*new - old) * progress;
            }
        }
        self.limiter.process(out);
    }

    /// Whether there are no notes left. An echo may still be heard.
    pub fn is_idle(&self) -> bool {
        self.keys.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::edit::Edit;
    use crate::model::piano::PianoPreset;
    use crate::model::strumming::ChordKind;
    use crate::model::synth::SynthPreset;
    use crate::testing;

    const RATE: u32 = 48_000;

    fn sound(preset: SynthPreset) -> Sound {
        Sound::new(&testing::synth_project(preset), 1, RATE).unwrap()
    }

    fn press(pitch: u8) -> KeyEvent {
        KeyEvent::Press {
            pitch,
            velocity: 100,
        }
    }

    #[test]
    fn a_chord_enters_string_by_string_and_silences_the_previous_one() {
        let chord = |root| KeyEvent::Strum {
            chord: Chord {
                root,
                kind: ChordKind::Major,
            },
            capo: 0,
        };
        let mut keys = Keys::new(sound(SynthPreset::Organ));
        keys.play(chord(0));
        let waits: Vec<_> = keys.keys.iter().map(|key| (key.pitch, key.wait)).collect();
        assert_eq!(waits[..2], [(48, 0), (52, 576)]);
        // The size of the blocks does not move the strings.
        let whole = render(&mut keys, 0.2);
        let mut again = Keys::new(sound(SynthPreset::Organ));
        again.play(chord(0));
        let mut out = vec![0.0; whole.len()];
        out.chunks_mut(2 * 96).for_each(|block| again.render(block));
        let close = |(a, b): (&f32, &f32)| (a - b).abs() < 1e-5;
        assert!(loudest(&whole) > 0.05 && whole.iter().zip(&out).all(close));

        keys.play(chord(7));
        render(&mut keys, 0.4);
        assert_eq!(keys.keys.len(), 6);
        render(&mut keys, 2.0);
        assert!(keys.is_idle());
    }

    fn render(keys: &mut Keys, seconds: f32) -> Vec<f32> {
        let mut out = vec![0.0; (RATE as f32 * seconds) as usize * 2];
        out.chunks_mut(256).for_each(|block| keys.render(block));
        out
    }

    fn loudest(sound: &[f32]) -> f32 {
        sound.iter().fold(0.0, |max, sample| max.max(sample.abs()))
    }

    #[test]
    fn a_note_lasts_as_long_as_its_key() {
        let mut keys = Keys::new(sound(SynthPreset::Organ));
        keys.play(press(60));
        assert!(loudest(&render(&mut keys, 0.2)) > 0.05);
        // Three seconds later it is still there.
        render(&mut keys, 3.0);
        assert!(loudest(&render(&mut keys, 0.1)) > 0.05);

        keys.play(KeyEvent::Release { pitch: 60 });
        render(&mut keys, 0.2);
        assert!(keys.is_idle());
        assert_eq!(loudest(&render(&mut keys, 0.1)), 0.0);
    }

    #[test]
    fn a_live_note_is_identical_to_a_written_one() {
        let project = testing::synth_project(SynthPreset::Pad);
        let written = Melodic::Synth(SynthPreset::Pad.synth()).tone(60, 100.0 / 127.0, RATE);
        let held = 24_064;
        let mut expected = vec![[0.0; 2]; written.length(held) as usize];
        Voice::at(&written, held, 0).render(&written, held, &mut expected);

        let mut keys = Keys::new(Sound::new(&project, 1, RATE).unwrap());
        keys.play(press(60));
        let mut played = vec![0.0; held as usize * 2];
        played.chunks_mut(256).for_each(|block| keys.render(block));
        keys.play(KeyEvent::Release { pitch: 60 });
        played.extend(render(&mut keys, 2.0));

        // The limiter delays everything a little.
        let ahead = Limiter::new(RATE).ahead();
        for (played, expected) in played.as_chunks::<2>().0[ahead..].iter().zip(&expected) {
            assert!((played[0] - expected[0]).abs() < 1e-6);
        }
    }

    #[test]
    fn the_pedal_holds_the_notes() {
        let mut keys = Keys::new(sound(SynthPreset::Organ));
        keys.play(KeyEvent::Pedal { down: true });
        keys.play(press(60));
        keys.play(KeyEvent::Release { pitch: 60 });
        render(&mut keys, 1.0);
        assert!(loudest(&render(&mut keys, 0.1)) > 0.05);
        keys.play(KeyEvent::Pedal { down: false });
        render(&mut keys, 0.2);
        assert!(keys.is_idle());

        // A finger on the key matters more than the pedal.
        keys.play(KeyEvent::Pedal { down: true });
        keys.play(press(64));
        keys.play(KeyEvent::Pedal { down: false });
        render(&mut keys, 1.0);
        assert!(!keys.is_idle());
        keys.play(KeyEvent::ReleaseAll);
        render(&mut keys, 0.2);
        assert!(keys.is_idle());
    }

    #[test]
    fn a_tap_ends_by_itself() {
        let mut keys = Keys::new(sound(SynthPreset::Organ));
        keys.play(KeyEvent::Tap {
            pitch: 60,
            velocity: 90,
        });
        render(&mut keys, 0.3);
        assert!(!keys.is_idle());
        render(&mut keys, 0.2);
        assert!(keys.is_idle());
    }

    #[test]
    fn an_instrument_that_glides_plays_one_note_at_a_time() {
        let mut keys = Keys::new(sound(SynthPreset::Voice));
        keys.play(press(60));
        render(&mut keys, 0.1);
        keys.play(press(64));
        let held = keys.keys.iter().filter(|key| key.held.is_none()).count();
        assert_eq!(held, 1);
        let expected = Melodic::Synth(SynthPreset::Voice.synth())
            .tone(64, 100.0 / 127.0, RATE)
            .coming_from(-4.0);
        assert!(keys.keys[1].tone == expected);
    }

    #[test]
    fn the_piano_does_not_grow_without_limit() {
        let mut project = testing::synth_project(SynthPreset::Pad);
        Edit::SetPianoPreset {
            track: 1,
            preset: PianoPreset::Concert,
        }
        .apply(&mut project, &testing::sources())
        .unwrap();
        let mut keys = Keys::new(Sound::new(&project, 1, RATE).unwrap());
        keys.play(KeyEvent::Pedal { down: true });
        for pitch in 21..108 {
            keys.play(press(pitch));
        }
        let loud = loudest(&render(&mut keys, 0.5));
        assert!(loud > 0.3 && loud <= 1.0, "{loud}");
        assert!(keys.keys.len() <= MAX_NOTES);
    }

    #[test]
    fn changing_the_sound_does_not_click() {
        let mut project = testing::synth_project(SynthPreset::SubBass);
        let mut keys = Keys::new(Sound::new(&project, 1, RATE).unwrap());
        keys.play(press(45));
        let before = render(&mut keys, 0.5);
        project.tracks[0].volume_db = -20.0;
        keys.change(Sound::new(&project, 1, RATE).unwrap());
        let after = render(&mut keys, 0.1);

        let jump = |sound: &[f32]| {
            let sides = sound.iter().zip(&sound[2..]);
            sides.fold(0.0_f32, |max, (a, b)| max.max((a - b).abs()))
        };
        let joined = [&before[before.len() - 200..], &after[..2_000]].concat();
        assert!(jump(&joined) < jump(&before) * 1.5);
        assert!(loudest(&after[4_000..]) < loudest(&before) * 0.2);
    }

    #[test]
    fn drums_are_not_a_keyboard() {
        assert!(Sound::new(&testing::drum_project(), 1, RATE).is_err());
    }
}
