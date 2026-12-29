//! Places of the song that are being read.

use crate::engine::note_part::Voices;
use crate::engine::span::Span;

/// Normally there is one. When a loop returns to its start, what was sounding
/// keeps its own head for a moment while it fades.
#[derive(Clone)]
pub struct Head {
    pub position: u64,
    pub span: Span,
    pub voices: Voices,
    pub fade: Option<Fade>,
}

/// Ramp to silence, in frames.
#[derive(Clone, Copy)]
pub struct Fade {
    pub elapsed: u64,
    pub length: u64,
}

impl Head {
    /// Playback that begins at a place.
    pub fn new(position: u64) -> Self {
        Self {
            position,
            span: Span::since(position),
            voices: Voices::default(),
            fade: None,
        }
    }

    /// Adds to `out` what `play` adds to a block, with the fade of this head.
    pub fn add(
        &mut self,
        out: &mut [f32],
        scratch: &mut Vec<f32>,
        play: impl FnOnce(u64, Span, &mut Voices, &mut [f32]),
    ) {
        let Some(fade) = self.fade else {
            return play(self.position, self.span, &mut self.voices, out);
        };
        scratch.clear();
        scratch.resize(out.len(), 0.0);
        play(self.position, self.span, &mut self.voices, scratch);
        let frames = out.as_chunks_mut::<2>().0.iter_mut();
        for ((frame, leaving), at) in frames
            .zip(scratch.as_chunks::<2>().0)
            .zip(fade.elapsed..fade.length)
        {
            let gain = 1.0 - at as f32 / fade.length as f32;
            frame[0] += leaving[0] * gain;
            frame[1] += leaving[1] * gain;
        }
    }

    pub fn advance(&mut self, frames: u64) {
        self.position += frames;
        if let Some(fade) = &mut self.fade {
            fade.elapsed += frames;
        }
    }

    pub fn has_finished(&self) -> bool {
        self.fade.is_some_and(|fade| fade.elapsed >= fade.length)
    }
}
