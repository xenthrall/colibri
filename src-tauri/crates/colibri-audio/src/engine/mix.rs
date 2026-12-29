//! What every track plays, on its exact sample, on its way to the desk. This is
//! the only place where clips, fades, mute and solo become sound, both to
//! listen and to export.

use std::sync::Arc;

use crate::engine::desk::{Channel, Desk, Memory};
use crate::engine::drum_part::DrumPart;
use crate::engine::head::Head;
use crate::engine::note_part::NotePart;
use crate::engine::span::Span;
use crate::files::source::{Source, Sources};
use crate::instruments::drums::DrumSounds;
use crate::model::instrument::Instrument;
use crate::model::pattern::{Note, PatternId};
use crate::model::project::{Clip, Project, Track, TrackContent, TrackId};
use crate::{Error, Result};

/// Entry ramp of a recording when playback begins in the middle of it.
const ENTRY_SECONDS: f32 = 0.005;

/// Everything that sounds and is not in the project file. New kinds of sound
/// (sampled instruments, for example) are added here.
#[derive(Clone)]
pub struct SoundBank {
    pub audio: Sources,
    pub drums: Arc<DrumSounds>,
}

impl SoundBank {
    pub fn new(sample_rate: u32) -> Self {
        Self {
            audio: Sources::new(),
            drums: Arc::new(DrumSounds::new(sample_rate)),
        }
    }
}

/// A frozen copy of what must sound. The playback thread owns its own `Mix`,
/// so editing never blocks the sound.
pub struct Mix {
    tracks: Vec<MixTrack>,
    desk: Desk,
    length: u64,
    entry_frames: f32,
}

struct MixTrack {
    channel: Channel,
    part: Part,
}

/// What a track plays.
enum Part {
    Audio(Vec<(Clip, Arc<Source>)>),
    Drums(DrumPart),
    Notes(NotePart),
}

impl Mix {
    pub fn new(project: &Project, bank: &SoundBank) -> Self {
        let any_solo = project.tracks.iter().any(|track| track.soloed);
        let tracks = project
            .tracks
            .iter()
            .filter(|track| !track.muted && (track.soloed || !any_solo))
            .map(|track| (track, Part::new(project, track, bank)));
        Self::with_tracks(project, project.length(), tracks)
    }

    /// Only one pattern, repeated forever with the sound of a track.
    pub fn of_pattern(
        project: &Project,
        track: TrackId,
        pattern: PatternId,
        bank: &SoundBank,
    ) -> Result<Self> {
        let track = project.track(track)?;
        let TrackContent::Instrument { instrument, .. } = &track.content else {
            return Err(Error::Invalid("Esa pista no tiene instrumento."));
        };
        let pattern = project.pattern(pattern)?;
        let part = match instrument {
            Instrument::Drums(kit) => Part::Drums(DrumPart::repeating(
                project,
                pattern,
                kit,
                Arc::clone(&bank.drums),
            )),
            Instrument::Synth(synth) => Part::Notes(NotePart::repeating(project, pattern, *synth)),
        };
        Ok(Self::with_tracks(
            project,
            project.length(),
            [(track, part)],
        ))
    }

    /// A single note with the sound of a track, to hear what is being written.
    pub fn of_note(project: &Project, track: TrackId, note: Note) -> Result<Self> {
        let track = project.track(track)?;
        let TrackContent::Instrument {
            instrument: Instrument::Synth(synth),
            ..
        } = &track.content
        else {
            return Err(Error::Invalid("Esa pista no es un sintetizador."));
        };
        let part = Part::Notes(NotePart::single(project, note, *synth));
        Ok(Self::with_tracks(project, 0, [(track, part)]))
    }

    /// Lasts `length`, or more if something is still ringing.
    fn with_tracks<'a>(
        project: &Project,
        length: u64,
        tracks: impl IntoIterator<Item = (&'a Track, Part)>,
    ) -> Self {
        let tracks: Vec<_> = tracks
            .into_iter()
            .map(|(track, part)| MixTrack {
                channel: Channel::new(track, project.sample_rate),
                part,
            })
            .collect();
        let desk = Desk::new(project.mixer, project.clock());
        // The last note may ring after the end of its clip.
        let ringing = tracks.iter().map(|track| match &track.part {
            Part::Audio(_) => 0,
            Part::Drums(part) => part.end(),
            Part::Notes(part) => part.end(),
        });
        let silent = ringing.max().unwrap_or(0).max(length);
        let tail = match silent {
            0 => 0,
            _ => desk.tail(tracks.iter().map(|track| &track.channel)),
        };
        Self {
            length: silent + tail,
            tracks,
            desk,
            entry_frames: project.sample_rate as f32 * ENTRY_SECONDS,
        }
    }

    /// Until everything is silent, in samples.
    pub fn length(&self) -> u64 {
        self.length
    }

    /// Fills `out` with interleaved stereo: what every head finds in its place.
    /// The effects continue from what they remember.
    pub fn render(&self, heads: &mut [Head], memory: &mut Memory, out: &mut [f32]) {
        let mut block = vec![0.0; out.len()];
        let mut scratch = Vec::new();
        self.desk.begin(memory, out);
        for head in &mut *heads {
            head.voices.begin_block();
        }
        for track in &self.tracks {
            block.fill(0.0);
            for head in &mut *heads {
                head.add(
                    &mut block,
                    &mut scratch,
                    |position, span, voices, out| match &track.part {
                        Part::Audio(clips) => self.render_audio(clips, position, span, out),
                        Part::Drums(part) => part.render(position, span, out),
                        Part::Notes(part) => part.render(position, span, voices, out),
                    },
                );
            }
            self.desk.add(&track.channel, memory, &mut block, out);
        }
        for head in heads {
            head.voices.end_block();
        }
        self.desk.finish(memory, out);
    }

    fn render_audio(
        &self,
        clips: &[(Clip, Arc<Source>)],
        position: u64,
        span: Span,
        out: &mut [f32],
    ) {
        let end = position + (out.len() / 2) as u64;
        for (clip, source) in clips {
            if clip.timeline_start >= span.until {
                continue;
            }
            let interrupted = clip.timeline_start < span.since;
            let from = clip.timeline_start.max(position);
            let to = clip.timeline_end().min(end);
            for at in from..to {
                let in_clip = at - clip.timeline_start;
                let (left, right) = source.frame(clip.source_start + in_clip);
                let mut fade = clip.fade_gain(in_clip);
                if interrupted {
                    let entered = at.saturating_sub(span.since) as f32;
                    fade *= (entered / self.entry_frames).min(1.0);
                }
                let index = (at - position) as usize * 2;
                out[index] += left * fade;
                out[index + 1] += right * fade;
            }
        }
    }
}

impl Part {
    fn new(project: &Project, track: &Track, bank: &SoundBank) -> Self {
        match &track.content {
            TrackContent::Audio { clips } => Part::Audio(
                clips
                    .iter()
                    .filter_map(|clip| {
                        Some((clip.clone(), Arc::clone(bank.audio.get(&clip.source)?)))
                    })
                    .collect(),
            ),
            TrackContent::Instrument { instrument, clips } => match instrument {
                Instrument::Drums(kit) => Part::Drums(DrumPart::from_clips(
                    project,
                    clips,
                    kit,
                    Arc::clone(&bank.drums),
                )),
                Instrument::Synth(synth) => {
                    Part::Notes(NotePart::from_clips(project, clips, *synth))
                }
            },
        }
    }
}

/// The lowest volume of the fader is complete silence.
pub fn db_to_gain(db: f32) -> f32 {
    if db <= crate::model::edit::MIN_VOLUME_DB {
        0.0
    } else {
        10.0_f32.powf(db / 20.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::note_part::Voices;
    use crate::model::project::Fade;
    use crate::model::synth::SynthPreset;
    use crate::testing;

    fn at(project: &Project, position: u64) -> (f32, f32) {
        let mut out = [0.0; 2];
        testing::render(
            &Mix::new(project, &testing::bank()),
            position,
            &mut Voices::default(),
            &mut out,
        );
        (out[0], out[1])
    }

    fn a(frame: u64) -> f32 {
        testing::sources()["a.wav"].frame(frame).0
    }

    fn b(frame: u64) -> f32 {
        testing::sources()["b.wav"].frame(frame).0
    }

    #[test]
    fn overlapping_tracks_are_added() {
        let project = testing::project();

        assert_eq!(at(&project, 10).0, a(60));
        assert_eq!(at(&project, 150).0, a(200) + b(100));
        assert_eq!(at(&project, 250).0, b(200));
        assert_eq!(at(&project, 300), (0.0, 0.0));
    }

    #[test]
    fn muted_tracks_are_silent() {
        let mut project = testing::project();
        project.tracks[0].muted = true;

        assert_eq!(at(&project, 150).0, b(100));
    }

    #[test]
    fn solo_silences_the_rest_but_mute_wins() {
        let mut project = testing::project();
        project.tracks[0].soloed = true;
        assert_eq!(at(&project, 150).0, a(200));

        project.tracks[0].muted = true;
        assert_eq!(at(&project, 150).0, 0.0);
    }

    #[test]
    fn volume_and_pan_change_each_side() {
        let mut project = testing::project();
        project.tracks[0].volume_db = 20.0 * 0.5_f32.log10();
        project.tracks[0].pan = 1.0;

        let (left, right) = at(&project, 10);
        assert_eq!(left, 0.0);
        assert!((right - a(60) * 0.5).abs() < 1e-6);

        project.tracks[0].volume_db = -60.0;
        assert_eq!(at(&project, 10), (0.0, 0.0));
    }

    #[test]
    fn fades_go_from_silence_to_full_volume() {
        let mut project = testing::project();
        project.tracks[0].audio_clips_mut().unwrap()[0].fade_in = Fade::new(100);

        assert_eq!(at(&project, 0).0, 0.0);
        assert!((at(&project, 50).0 - a(100) * 0.5).abs() < 1e-6);
        assert_eq!(at(&project, 60 + 40).0, a(150) + b(50));
    }

    #[test]
    fn rendering_in_blocks_gives_the_same_result() {
        let mix = Mix::new(&testing::project(), &testing::bank());
        let mut whole = vec![0.0; 2 * 400];
        testing::render(&mix, 0, &mut Voices::default(), &mut whole);

        let mut blocks = vec![0.0; 2 * 400];
        for (index, block) in blocks.chunks_mut(2 * 37).enumerate() {
            testing::render(&mix, index as u64 * 37, &mut Voices::default(), block);
        }
        assert_eq!(blocks, whole);
    }

    #[test]
    fn a_single_note_sounds_alone_and_ends_in_silence() {
        let mut project = testing::synth_project(SynthPreset::Organ);
        project.tracks[0].muted = true; // What is being written is always heard.
        let track = project.tracks[0].id;
        let note = Note {
            start: 0,
            length: 480,
            pitch: 60,
            velocity: 100,
        };
        let mix = Mix::of_note(&project, track, note).unwrap();
        assert!(mix.length() > project.clock().samples(480));

        let mut out = vec![0.0; mix.length() as usize * 2];
        testing::render(&mix, 0, &mut Voices::default(), &mut out);
        assert!(out.iter().any(|sample| sample.abs() > 0.01));
        assert!(out[out.len() - 64..].iter().all(|s| s.abs() < 1e-3));

        let drums = testing::drum_project();
        assert!(Mix::of_note(&drums, drums.tracks[0].id, note).is_err());
    }
}
