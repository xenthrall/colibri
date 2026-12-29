//! Recording a take: opening the microphone, placing what was played on the
//! right instant and turning it into a clip.

use std::path::PathBuf;

use serde::Deserialize;

use super::Studio;
use super::state::LiveTake;
use crate::engine::input::Input;
use crate::engine::player::{Player, Start};
use crate::files::peaks::LIVE_LEVEL;
use crate::files::session::Take;
use crate::model::project::TrackId;
use crate::{Error, Notice, Result};

pub(super) struct ActiveTake {
    take: Take,
    /// Whether the exact place in the timeline is already known.
    aligned: bool,
}

/// The names of what a recording creates, in the language of the user.
#[derive(Debug, Clone, Deserialize)]
pub struct RecordingNames {
    pub track: String,
    pub file: String,
}

impl Studio {
    /// Prepares a track to record and opens the microphone, or closes it.
    pub fn arm(&mut self, track: Option<TrackId>) -> Result<()> {
        if self.is_recording() {
            return Err(Error::RecordingBlocksTracks);
        }
        let session = self.session_mut()?;
        match track {
            Some(track) => {
                session.check_can_record(track)?;
                self.open_input()?;
                self.armed = Some(track);
            }
            None => self.disarm(),
        }
        Ok(())
    }

    /// Records from the playhead in the armed track. If there is none, a new
    /// track is created. `names` are for that track and for the file.
    pub fn record(&mut self, names: &RecordingNames) -> Result<()> {
        if self.take.is_some() {
            return self.finish_take();
        }
        if self.played.is_some() {
            return self.pause();
        }
        self.pause()?;
        self.session()?;
        self.open_input()?;

        let armed = self.armed;
        let session = self.session_mut()?;
        let track = match armed {
            Some(track) => session.check_can_record(track).map(|()| track)?,
            None => session.add_track(&names.track),
        };
        self.armed = Some(track);
        let session = self.session()?;
        let take = Take {
            file: session.free_audio_name(&names.file),
            track,
            timeline_start: self.position,
            source_start: 0,
        };
        let path = session.audio_folder().join(&take.file);
        self.return_to = take.timeline_start;
        let session = self.session()?;
        session.write_take(&take)?;

        if let Err(error) = self.start_take(path) {
            if let Some(input) = &self.input {
                let _ = input.finish();
            }
            self.session()?.discard_take(&take);
            return Err(error);
        }
        self.take = Some(ActiveTake {
            take,
            aligned: false,
        });
        Ok(())
    }

    /// The microphone starts first, so nothing played by the musician is lost.
    fn start_take(&mut self, path: PathBuf) -> Result<()> {
        let input = self.input.as_ref().ok_or_else(no_microphone)?;
        input.record(path)?;
        let count_in = self.settings.count_in.then(|| self.metronome());
        self.player = Some(Player::start(
            self.song_plan(true)?,
            Start {
                position: self.position,
                count_in: count_in.transpose()?,
            },
        )?);
        Ok(())
    }

    pub(super) fn finish_take(&mut self) -> Result<()> {
        self.align_take();
        let Some(ActiveTake { take, .. }) = self.take.take() else {
            return Ok(());
        };
        self.player = None;
        self.position = self.return_to;
        self.revision += 1;

        let finished = self.input.as_ref().map_or(Ok(()), Input::finish);
        if self.input.as_ref().is_some_and(Input::lost_sound) {
            self.notices.push(Notice::SoundLost);
        }
        // Even if closing the file failed, what was flushed can be used.
        if !self.session_mut()?.add_take(&take)? {
            self.notices.push(Notice::TakeTooShort);
        }
        finished
    }

    /// Once both devices are running, finds out where the recording belongs.
    pub(super) fn align_take(&mut self) {
        let (Some(active), Some(player), Some(input), Some(session)) =
            (&mut self.take, &self.player, &self.input, &self.session)
        else {
            return;
        };
        let (false, Some(heard), Some(captured)) = (
            active.aligned,
            player.heard_at_ns(),
            input.first_captured_ns(),
        ) else {
            return;
        };

        let (timeline_start, source_start) = align(
            active.take.timeline_start,
            heard,
            captured,
            self.settings.latency_ms,
            session.project().sample_rate,
        );
        active.take.timeline_start = timeline_start;
        active.take.source_start = source_start;
        active.aligned = true;
        if let Err(error) = session.write_take(&active.take) {
            self.notices.push(error.into());
            self.revision += 1;
        }
    }

    pub(super) fn live_take(&self, frames: u64) -> Option<LiveTake> {
        let (active, input) = (self.take.as_ref()?, self.input.as_ref()?);
        let ratio = f64::from(self.sample_rate()) / f64::from(input.sample_rate);
        let recorded = (frames as f64 * ratio) as u64;
        Some(LiveTake {
            track: active.take.track,
            timeline_start: active.take.timeline_start,
            source_start: active.take.source_start,
            length: if active.aligned {
                recorded.saturating_sub(active.take.source_start)
            } else {
                0
            },
            samples_per_peak: f64::from(LIVE_LEVEL) * ratio,
        })
    }

    pub(super) fn open_input(&mut self) -> Result<()> {
        if self.input.is_none() {
            self.input = Some(Input::open(
                self.settings.input_device.as_deref(),
                self.sample_rate(),
                self.settings.monitoring,
            )?);
        }
        Ok(())
    }

    pub(super) fn disarm(&mut self) {
        self.armed = None;
        self.input = None;
    }
}

fn no_microphone() -> Error {
    Error::MicrophoneClosed
}

/// Places a recording so that what the musician played over a beat lands on
/// that beat.
///
/// `heard` is when the starting position reached the ears and `captured` when
/// the first sample entered the microphone. The microphone opens earlier, so
/// that head start is hidden at the beginning of the clip, not deleted.
fn align(
    position: u64,
    heard: u64,
    captured: u64,
    latency_ms: i32,
    sample_rate: u32,
) -> (u64, u64) {
    let head_start = i128::from(heard) - i128::from(captured) + i128::from(latency_ms) * 1_000_000;
    let samples = head_start * i128::from(sample_rate) / 1_000_000_000;
    let distance = samples.unsigned_abs() as u64;
    if samples >= 0 {
        (position, distance)
    } else {
        (position + distance, 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MS: u64 = 1_000_000;

    #[test]
    fn the_head_start_of_the_microphone_is_hidden() {
        assert_eq!(align(1_000, 250 * MS, 50 * MS, 0, 48_000), (1_000, 9_600));
    }

    #[test]
    fn a_late_microphone_moves_the_clip_forward() {
        assert_eq!(align(1_000, 50 * MS, 60 * MS, 0, 48_000), (1_480, 0));
    }

    #[test]
    fn manual_latency_moves_the_recording_earlier() {
        let (_, without) = align(0, 100 * MS, 0, 0, 44_100);
        let (_, with) = align(0, 100 * MS, 0, 20, 44_100);

        assert_eq!(with - without, 882);
    }
}
