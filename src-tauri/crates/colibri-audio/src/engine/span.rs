//! Which part of the song a stretch of sound is allowed to use.

/// Playing rarely starts at the beginning of everything: it starts in the
/// middle of a clip, or returns to the start of a loop. A `Span` says what
/// happens with the sounds that cross those edges.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    /// Playback arrived here. Recordings already under way enter with a short
    /// ramp, and drum hits from before are not heard.
    pub since: u64,
    /// Nothing new begins from here on.
    pub until: u64,
}

impl Span {
    pub const WHOLE: Span = Span {
        since: 0,
        until: u64::MAX,
    };

    pub fn since(since: u64) -> Self {
        Self {
            since,
            ..Self::WHOLE
        }
    }

    /// Whether something that begins at `start` is heard from its beginning.
    pub fn includes_start(self, start: u64) -> bool {
        (self.since..self.until).contains(&start)
    }
}
