//! Small project shared by the tests of several modules.

use std::collections::HashMap;
use std::sync::Arc;

use crate::project::{Clip, Fade, Project};
use crate::source::{Source, Sources};

pub const RATE: u32 = 48_000;

/// Two tracks: clip 1 plays `a.wav` from 0 to 200 and clip 2 plays `b.wav`
/// from 100 to 300.
pub fn project() -> Project {
    let mut project = Project {
        name: "Prueba".into(),
        sample_rate: RATE,
        tracks: Vec::new(),
    };
    for (id, source, start) in [(1, "a.wav", 0), (2, "b.wav", 100)] {
        project.add_track(None);
        project.tracks[id - 1].clips.push(Clip {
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
        ("a.wav".into(), Arc::new(Source::new(ramp(0.0005), 1))),
        ("b.wav".into(), Arc::new(Source::new(ramp(-0.0003), 1))),
    ])
}
