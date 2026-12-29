//! Adds every track into a stereo signal. This is the only place where volume,
//! pan, mute, solo and fades become sound, both to listen and to export.

use std::sync::Arc;

use crate::project::{Clip, Project, Track};
use crate::source::{Source, Sources};

/// A frozen copy of what must sound. The playback thread owns its own `Mix`,
/// so editing never blocks the sound.
pub struct Mix {
    tracks: Vec<MixTrack>,
    length: u64,
}

struct MixTrack {
    left: f32,
    right: f32,
    clips: Vec<(Clip, Arc<Source>)>,
}

impl Mix {
    pub fn new(project: &Project, sources: &Sources) -> Self {
        let any_solo = project.tracks.iter().any(|track| track.soloed);
        let tracks = project
            .tracks
            .iter()
            .filter(|track| !track.muted && (track.soloed || !any_solo))
            .map(|track| MixTrack::new(track, sources))
            .collect();
        Self {
            tracks,
            length: project.length(),
        }
    }

    pub fn length(&self) -> u64 {
        self.length
    }

    /// Fills `out` with interleaved stereo starting at a timeline position.
    pub fn render(&self, position: u64, out: &mut [f32]) {
        out.fill(0.0);
        let end = position + (out.len() / 2) as u64;

        for track in &self.tracks {
            for (clip, source) in &track.clips {
                let from = clip.timeline_start.max(position);
                let to = clip.timeline_end().min(end);
                for at in from..to {
                    let in_clip = at - clip.timeline_start;
                    let (left, right) = source.frame(clip.source_start + in_clip);
                    let fade = clip.fade_gain(in_clip);
                    let index = (at - position) as usize * 2;
                    out[index] += left * fade * track.left;
                    out[index + 1] += right * fade * track.right;
                }
            }
        }
    }
}

impl MixTrack {
    fn new(track: &Track, sources: &Sources) -> Self {
        let volume = db_to_gain(track.volume_db);
        // Pan lowers the opposite side; in the center nothing changes.
        Self {
            left: volume * (1.0 - track.pan.max(0.0)),
            right: volume * (1.0 + track.pan.min(0.0)),
            clips: track
                .clips
                .iter()
                .filter_map(|clip| Some((clip.clone(), Arc::clone(sources.get(&clip.source)?))))
                .collect(),
        }
    }
}

/// The lowest volume of the fader is complete silence.
pub fn db_to_gain(db: f32) -> f32 {
    if db <= crate::edit::MIN_VOLUME_DB {
        0.0
    } else {
        10.0_f32.powf(db / 20.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::Fade;
    use crate::testing;

    fn at(project: &Project, position: u64) -> (f32, f32) {
        let mut out = [0.0; 2];
        Mix::new(project, &testing::sources()).render(position, &mut out);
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
        project.tracks[0].clips[0].fade_in = Fade::new(100);

        assert_eq!(at(&project, 0).0, 0.0);
        assert!((at(&project, 50).0 - a(100) * 0.5).abs() < 1e-6);
        assert_eq!(at(&project, 60 + 40).0, a(150) + b(50));
    }

    #[test]
    fn rendering_in_blocks_gives_the_same_result() {
        let mix = Mix::new(&testing::project(), &testing::sources());
        let mut whole = vec![0.0; 2 * 400];
        mix.render(0, &mut whole);

        let mut blocks = vec![0.0; 2 * 400];
        for (index, block) in blocks.chunks_mut(2 * 37).enumerate() {
            mix.render(index as u64 * 37, block);
        }
        assert_eq!(blocks, whole);
    }
}
