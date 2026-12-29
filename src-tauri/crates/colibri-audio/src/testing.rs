//! Small project shared by the tests of several modules.

use std::collections::HashMap;
use std::sync::Arc;

use crate::engine::desk::Memory;
use crate::engine::head::Head;
use crate::engine::mix::{Mix, SoundBank};
use crate::engine::note_part::Voices;
use crate::engine::span::Span;
use crate::files::source::{Source, Sources};
use crate::model::edit::{Edit, NewInstrument};
use crate::model::instrument::{DrumKit, DrumSound, Instrument};
use crate::model::pattern::{Note, Pattern, PatternKind};
use crate::model::project::{Clip, Fade, PatternClip, Project};
use crate::model::synth::SynthPreset;

pub const RATE: u32 = 48_000;

/// Two tracks: clip 1 plays `a.wav` from 0 to 200 and clip 2 plays `b.wav`
/// from 100 to 300.
pub fn project() -> Project {
    let mut project = Project::new("Prueba".into(), RATE);
    for (id, source, start) in [(1, "a.wav", 0), (2, "b.wav", 100)] {
        project.add_track("Voz".into());
        let track = &mut project.tracks[id - 1];
        track.audio_clips_mut().unwrap().push(Clip {
            id: id as u64,
            source: source.into(),
            timeline_start: start,
            source_start: 50,
            length: 200,
            fade_in: Fade::default(),
            fade_out: Fade::default(),
        });
    }
    project
}

/// Sources of 1000 frames whose samples are all different.
pub fn sources() -> Sources {
    let ramp = |scale: f32| (0..1000).map(|i| i as f32 * scale).collect::<Vec<_>>();
    HashMap::from([
        ("a.wav".into(), Arc::new(Source::new(ramp(0.0005), 1, RATE))),
        (
            "b.wav".into(),
            Arc::new(Source::new(ramp(-0.0003), 1, RATE)),
        ),
    ])
}

/// A vowel as simple as possible: pulses with one resonance.
pub fn spoken(pitch: f32, resonance: f32, frames: usize) -> Vec<f32> {
    let rate = RATE as f32;
    let (mut one, mut two) = (0.0, 0.0);
    let fading = (-std::f32::consts::PI * 120.0 / rate).exp();
    let turn = 2.0 * fading * (2.0 * std::f32::consts::PI * resonance / rate).cos();
    let mut phase = 0.0;
    (0..frames)
        .map(|_| {
            phase += pitch / rate;
            let pulse = if phase >= 1.0 { 0.05 } else { 0.0 };
            phase = phase.fract();
            let sample = pulse + turn * one - fading * fading * two;
            (two, one) = (one, sample);
            sample
        })
        .collect()
}

/// One drum track with clip 1, a bar long, that plays pattern 1: a kick on
/// each quarter note.
pub fn drum_project() -> Project {
    let mut project = Project::new("Ritmo".into(), RATE);
    let mut pattern = Pattern::new(1, "Prueba".into(), PatternKind::Drums);
    for step in [0, 4, 8, 12] {
        pattern.set_step(DrumSound::Kick, step, 127);
    }
    let length = pattern.length(project.tempo);
    project.patterns.push(pattern);
    project.add_instrument_track("Batería".into(), Instrument::Drums(DrumKit::default()));
    let clips = project.tracks[0].pattern_clips_mut().unwrap();
    clips.push(PatternClip {
        id: 1,
        pattern: 1,
        start: 0,
        offset: 0,
        length,
    });
    project
}

/// One synthesizer track with clip 1, two bars long, that plays pattern 1: two
/// long chords, and a high note repeated before it ends.
pub fn synth_project(preset: SynthPreset) -> Project {
    let mut project = Project::new("Melodía".into(), RATE);
    let mut pattern = Pattern::new(1, "Prueba".into(), PatternKind::Melody);
    pattern.bars = 2;
    let chords = [
        (0, 3840, 57),
        (0, 3840, 64),
        (3840, 3840, 53),
        (3840, 3840, 60),
    ];
    let repeated = [(480, 960, 81), (960, 480, 81)];
    for (start, length, pitch) in chords.into_iter().chain(repeated) {
        pattern.notes.push(Note {
            start,
            length,
            pitch,
            velocity: 100,
        });
    }
    let length = pattern.length(project.tempo);
    project.patterns.push(pattern);
    project.add_instrument_track("Sintetizador".into(), Instrument::Synth(preset.synth()));
    let clips = project.tracks[0].pattern_clips_mut().unwrap();
    clips.push(PatternClip {
        id: 1,
        pattern: 1,
        start: 0,
        offset: 0,
        length,
    });
    project
}

pub fn bank() -> SoundBank {
    SoundBank {
        audio: sources(),
        ..SoundBank::new(RATE)
    }
}

/// Any place of a mix, with effects that remember nothing.
pub fn render(mix: &Mix, position: u64, voices: &mut Voices, out: &mut [f32]) {
    let mut heads = [Head {
        span: Span::WHOLE,
        voices: std::mem::take(voices),
        ..Head::new(position)
    }];
    mix.render(&mut heads, &mut Memory::default(), out);
    let [head] = heads;
    *voices = head.voices;
}

pub fn new_track(instrument: NewInstrument) -> Edit {
    Edit::AddInstrumentTrack {
        instrument,
        name: "Instrumento".into(),
        pattern: "Patrón".into(),
    }
}
