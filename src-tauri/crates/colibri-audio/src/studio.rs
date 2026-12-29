//! What the application can do: it joins the open project with the sound card.
//! The interface only calls these methods.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::edit::Edit;
use crate::input::Input;
use crate::mix::Mix;
use crate::peaks::{self, LIVE_LEVEL};
use crate::player::{Player, Start};
use crate::project::{Project, TrackId};
use crate::session::{Imported, Session, Take, write_json};
use crate::settings::Settings;
use crate::{Error, Result};

const COUNT_IN_SECONDS: u32 = 3;

pub struct Studio {
    settings_file: PathBuf,
    settings: Settings,
    session: Option<Session>,
    player: Option<Player>,
    input: Option<Input>,
    armed: Option<TrackId>,
    take: Option<ActiveTake>,
    /// Playhead while nothing sounds, in samples.
    position: u64,
    /// Where the playhead returns when stopping.
    return_to: u64,
    /// Messages the user has not seen yet.
    notices: Vec<String>,
    /// Changes whenever the interface has to ask for the state again.
    revision: u64,
}

struct ActiveTake {
    take: Take,
    /// Whether the exact place in the timeline is already known.
    aligned: bool,
}

/// Everything the interface shows, except what changes many times per second.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct State {
    pub project: Option<Project>,
    pub folder: Option<PathBuf>,
    pub dirty: bool,
    pub can_undo: bool,
    pub can_redo: bool,
    pub armed_track: Option<TrackId>,
    /// Length of each audio file, to limit how far a clip can be extended.
    pub source_lengths: HashMap<String, u64>,
    pub settings: Settings,
    pub notices: Vec<String>,
    pub revision: u64,
}

/// What changes many times per second.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub transport: Transport,
    pub position: u64,
    /// Seconds left before recording begins.
    pub countdown: Option<u32>,
    pub level: f32,
    pub clipped: bool,
    pub take: Option<LiveTake>,
    pub revision: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Transport {
    Stopped,
    Playing,
    CountIn,
    Recording,
}

/// The clip being recorded, in project samples.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveTake {
    pub track: TrackId,
    pub timeline_start: u64,
    pub source_start: u64,
    pub length: u64,
    /// Project samples summarized by each live peak.
    pub samples_per_peak: f64,
}

impl Studio {
    pub fn new(settings_file: PathBuf) -> Self {
        Self {
            settings: Settings::load(&settings_file),
            settings_file,
            session: None,
            player: None,
            input: None,
            armed: None,
            take: None,
            position: 0,
            return_to: 0,
            notices: Vec::new(),
            revision: 0,
        }
    }

    // ----- What the interface shows

    pub fn state(&mut self) -> State {
        let mut notices = std::mem::take(&mut self.notices);
        if let Some(session) = &mut self.session {
            notices.extend(session.take_notices());
        }
        let session = self.session.as_ref();
        State {
            project: session.map(|session| session.project().clone()),
            folder: session.map(|session| session.folder().to_path_buf()),
            dirty: session.is_some_and(Session::has_unsaved_changes),
            can_undo: session.is_some_and(|session| session.history().can_undo()),
            can_redo: session.is_some_and(|session| session.history().can_redo()),
            armed_track: self.armed,
            source_lengths: session.map_or_else(HashMap::new, |session| {
                let sources = session.sources().iter();
                sources
                    .map(|(name, source)| (name.clone(), source.frames()))
                    .collect()
            }),
            settings: self.settings.clone(),
            notices,
            revision: self.revision,
        }
    }

    pub fn status(&mut self) -> Status {
        self.follow_devices();

        let reading = self.input.as_ref().map(Input::read);
        let (level, clipped) = reading
            .as_ref()
            .map_or((0.0, false), |reading| (reading.level, reading.clipped));
        let offset = self.player.as_ref().map_or(0, Player::offset);
        let transport = match (&self.player, &self.take) {
            (None, _) => Transport::Stopped,
            (Some(_), None) => Transport::Playing,
            (Some(_), Some(_)) if offset < 0 => Transport::CountIn,
            (Some(_), Some(_)) => Transport::Recording,
        };
        let countdown = (transport == Transport::CountIn).then(|| {
            offset
                .unsigned_abs()
                .div_ceil(u64::from(self.sample_rate()).max(1)) as u32
        });
        let frames = reading.as_ref().map_or(0, |reading| reading.frames);
        let take = self.live_take(frames);

        if let Some(error) = reading.and_then(|reading| reading.error) {
            self.interrupt(&error);
        }
        Status {
            transport,
            position: self.current_position(),
            countdown,
            level,
            clipped,
            take,
            revision: self.revision,
        }
    }

    /// Bytes of the peaks recorded since the last call.
    pub fn take_live_peaks(&self) -> Vec<u8> {
        self.input
            .as_ref()
            .map_or_else(Vec::new, |input| peaks::to_bytes(&input.take_peaks()))
    }

    pub fn source_peaks(&self, source: &str, samples_per_peak: u32) -> Result<Vec<u8>> {
        let session = self.session.as_ref().ok_or(Error::NoProject)?;
        let source = session
            .sources()
            .get(source)
            .ok_or_else(|| Error::UnknownSource(source.into()))?;
        Ok(peaks::to_bytes(source.peaks().level(samples_per_peak)?))
    }

    // ----- Projects

    /// Starts working with another project. Pending changes of the previous
    /// one are kept in its autosave.
    pub fn use_session(&mut self, session: Session) -> Result<()> {
        self.close_project()?;
        self.settings.remember_project(session.folder());
        self.write_settings();
        self.session = Some(session);
        Ok(())
    }

    pub fn close_project(&mut self) -> Result<()> {
        self.stop()?;
        self.disarm();
        if let Some(session) = &mut self.session {
            session.autosave()?;
        }
        self.session = None;
        self.position = 0;
        self.return_to = 0;
        self.revision += 1;
        Ok(())
    }

    pub fn save(&mut self) -> Result<()> {
        self.session_mut()?.save()
    }

    pub fn autosave(&mut self) -> Result<()> {
        match &mut self.session {
            Some(session) => session.autosave(),
            None => Ok(()),
        }
    }

    pub fn audio_folder(&self) -> Result<PathBuf> {
        Ok(self.session()?.audio_folder())
    }

    pub fn sample_rate(&self) -> u32 {
        self.session
            .as_ref()
            .map_or(0, |session| session.project().sample_rate)
    }

    /// Everything needed to export, so it can be done without blocking.
    pub fn mix(&self) -> Result<Mix> {
        let session = self.session()?;
        Ok(Mix::new(session.project(), session.sources()))
    }

    pub fn add_import(
        &mut self,
        folder: &Path,
        imported: Imported,
        track: Option<TrackId>,
        at: u64,
    ) -> Result<()> {
        let session = self.session_mut()?;
        if session.audio_folder() != folder {
            return Err(Error::Invalid(
                "Se cambió de proyecto antes de terminar de importar.",
            ));
        }
        session.add_import(imported, track, at)?;
        self.refresh_mix();
        Ok(())
    }

    // ----- Editing

    pub fn edit(&mut self, edit: &Edit) -> Result<()> {
        if self.take.is_some() && !edit.allowed_while_recording() {
            return Err(Error::Invalid("Termina la grabación antes de editar."));
        }
        self.session_mut()?.edit(edit)?;
        self.after_edit();
        Ok(())
    }

    pub fn undo(&mut self) -> Result<()> {
        self.travel(Session::undo)
    }

    pub fn redo(&mut self) -> Result<()> {
        self.travel(Session::redo)
    }

    fn travel(&mut self, step: fn(&mut Session) -> bool) -> Result<()> {
        if self.take.is_some() {
            return Err(Error::Invalid("Termina la grabación antes de editar."));
        }
        step(self.session_mut()?);
        self.after_edit();
        Ok(())
    }

    fn after_edit(&mut self) {
        let armed_exists = self.session.as_ref().is_some_and(|session| {
            let tracks = &session.project().tracks;
            tracks.iter().any(|track| Some(track.id) == self.armed)
        });
        if !armed_exists {
            self.disarm();
        }
        self.refresh_mix();
    }

    fn refresh_mix(&mut self) {
        if let (Some(player), Ok(mix)) = (&self.player, self.mix()) {
            player.update(mix);
        }
    }

    // ----- Transport

    pub fn play(&mut self) -> Result<()> {
        if self.player.is_some() {
            return Ok(());
        }
        let mix = self.mix()?;
        if mix.length() == 0 {
            return Err(Error::Invalid(
                "Todavía no hay nada que escuchar. Graba o importa un audio.",
            ));
        }
        if self.position >= mix.length() {
            self.position = 0;
        }
        self.return_to = self.position;
        self.start_player(mix)
    }

    /// Stops the sound and leaves the playhead where it is.
    pub fn pause(&mut self) -> Result<()> {
        if self.take.is_some() {
            return self.finish_take();
        }
        self.position = self.current_position();
        self.player = None;
        Ok(())
    }

    /// Stops the sound and returns to where playback began.
    pub fn stop(&mut self) -> Result<()> {
        if self.take.is_some() {
            return self.finish_take();
        }
        if self.player.take().is_some() {
            self.position = self.return_to;
        }
        Ok(())
    }

    pub fn seek(&mut self, position: u64) -> Result<()> {
        if self.take.is_some() {
            return Ok(());
        }
        self.position = position;
        self.return_to = position;
        if self.player.take().is_some() {
            let mix = self.mix()?;
            if position < mix.length() {
                self.start_player(mix)?;
            }
        }
        Ok(())
    }

    fn start_player(&mut self, mix: Mix) -> Result<()> {
        self.player = Some(Player::start(
            mix,
            Start {
                position: self.position,
                count_in: 0,
                sample_rate: self.sample_rate(),
                endless: false,
            },
        )?);
        Ok(())
    }

    fn current_position(&self) -> u64 {
        match (&self.player, &self.session) {
            // The silent tail after the last clip is not part of the song.
            (Some(player), Some(session)) if self.take.is_none() => {
                player.position().min(session.project().length())
            }
            (Some(player), _) => player.position(),
            (None, _) => self.position,
        }
    }

    // ----- Recording

    /// Prepares a track to record and opens the microphone, or closes it.
    pub fn arm(&mut self, track: Option<TrackId>) -> Result<()> {
        if self.take.is_some() {
            return Err(Error::Invalid(
                "Termina la grabación antes de cambiar de pista.",
            ));
        }
        self.session()?;
        match track {
            Some(track) => {
                self.open_input()?;
                self.armed = Some(track);
            }
            None => self.disarm(),
        }
        Ok(())
    }

    /// Records from the playhead in the armed track. If there is none, a new
    /// track is created.
    pub fn record(&mut self) -> Result<()> {
        if self.take.is_some() {
            return self.finish_take();
        }
        self.pause()?;
        self.session()?;
        self.open_input()?;

        let armed = self.armed;
        let track = self.session_mut()?.track_for_recording(armed)?;
        self.armed = Some(track);
        let session = self.session()?;
        let take = Take {
            file: session.free_audio_name("grabacion"),
            track,
            timeline_start: self.position,
            source_start: 0,
        };
        let path = session.audio_folder().join(&take.file);
        session.write_take(&take)?;

        if let Err(error) = self.start_take(path) {
            if let Some(input) = &self.input {
                let _ = input.finish();
            }
            self.session()?.discard_take(&take);
            return Err(error);
        }
        self.return_to = self.position;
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
        self.player = Some(Player::start(
            self.mix()?,
            Start {
                position: self.position,
                count_in: if self.settings.count_in {
                    COUNT_IN_SECONDS
                } else {
                    0
                },
                sample_rate: self.sample_rate(),
                endless: true,
            },
        )?);
        Ok(())
    }

    fn finish_take(&mut self) -> Result<()> {
        self.align_take();
        let Some(ActiveTake { take, .. }) = self.take.take() else {
            return Ok(());
        };
        self.player = None;
        self.position = self.return_to;
        self.revision += 1;

        let finished = self.input.as_ref().map_or(Ok(()), Input::finish);
        if self.input.as_ref().is_some_and(Input::lost_sound) {
            self.notices.push(
                "El equipo no alcanzó a seguir el micrófono y se perdió un trozo. Revisa la toma."
                    .into(),
            );
        }
        // Even if closing the file failed, what was flushed can be used.
        if !self.session_mut()?.add_take(&take)? {
            self.notices
                .push("La grabación fue tan corta que no quedó nada.".into());
        }
        finished
    }

    /// Once both devices are running, finds out where the recording belongs.
    fn align_take(&mut self) {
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
            self.notices.push(error.to_string());
            self.revision += 1;
        }
    }

    fn live_take(&self, frames: u64) -> Option<LiveTake> {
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

    fn open_input(&mut self) -> Result<()> {
        if self.input.is_none() {
            self.input = Some(Input::open(
                self.settings.input_device.as_deref(),
                self.sample_rate(),
                self.settings.monitoring,
            )?);
        }
        Ok(())
    }

    fn disarm(&mut self) {
        self.armed = None;
        self.input = None;
    }

    /// Notices what the devices did on their own: ending or disconnecting.
    fn follow_devices(&mut self) {
        self.align_take();
        if self.input.as_ref().is_some_and(Input::has_failed) {
            self.interrupt(&Error::Device("El micrófono se desconectó.".into()));
            self.disarm();
        }
        if self.player.as_ref().is_some_and(Player::has_failed) {
            self.interrupt(&Error::Device("La salida de sonido se desconectó.".into()));
        }
        if self.player.as_ref().is_some_and(Player::has_ended) {
            self.player = None;
            self.position = self.return_to;
        }
    }

    /// Stops everything because of a problem, keeping what was recorded.
    fn interrupt(&mut self, error: &Error) {
        self.notices.push(error.to_string());
        if let Err(error) = self.pause() {
            self.notices.push(error.to_string());
        }
        self.revision += 1;
    }

    // ----- Preferences

    pub fn change_settings(&mut self, settings: Settings) -> Result<()> {
        let input_changed = settings.input_device != self.settings.input_device
            || settings.monitoring != self.settings.monitoring;
        if input_changed && self.take.is_some() {
            return Err(Error::Invalid(
                "Termina la grabación antes de cambiar el micrófono.",
            ));
        }

        // The list of recent projects is not edited by the interface.
        self.settings = Settings {
            recent: std::mem::take(&mut self.settings.recent),
            ..settings.cleaned()
        };
        self.write_settings();
        if input_changed && self.input.take().is_some() {
            let reopened = self.open_input();
            if reopened.is_err() {
                self.disarm();
            }
            return reopened;
        }
        Ok(())
    }

    fn write_settings(&mut self) {
        if let Err(error) = write_json(&self.settings_file, &self.settings) {
            self.notices.push(error.to_string());
        }
    }

    fn session(&self) -> Result<&Session> {
        self.session.as_ref().ok_or(Error::NoProject)
    }

    fn session_mut(&mut self) -> Result<&mut Session> {
        self.session.as_mut().ok_or(Error::NoProject)
    }
}

fn no_microphone() -> Error {
    Error::Device("El micrófono no está abierto.".into())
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

    fn studio(root: &Path) -> Studio {
        let mut studio = Studio::new(root.join("settings.json"));
        let session = Session::create(&root.join("Canción"), 48_000).unwrap();
        studio.use_session(session).unwrap();
        studio
    }

    #[test]
    fn without_a_project_nothing_breaks() {
        let root = tempfile::tempdir().unwrap();
        let mut studio = Studio::new(root.path().join("settings.json"));

        assert_eq!(studio.play(), Err(Error::NoProject));
        assert_eq!(studio.record(), Err(Error::NoProject));
        assert_eq!(studio.undo(), Err(Error::NoProject));
        assert_eq!(studio.status().transport, Transport::Stopped);
        assert!(studio.state().project.is_none());
    }

    #[test]
    fn opening_a_project_remembers_it() {
        let root = tempfile::tempdir().unwrap();
        let mut studio = studio(root.path());
        let folder = studio.state().folder.unwrap();
        studio
            .change_settings(Settings {
                latency_ms: 9_000,
                recent: Vec::new(),
                ..Settings::default()
            })
            .unwrap();

        let reopened = Studio::new(root.path().join("settings.json"));
        assert_eq!(reopened.settings.recent, [folder]);
        assert_eq!(reopened.settings.latency_ms, 500);
    }

    #[test]
    fn closing_keeps_pending_changes() {
        let root = tempfile::tempdir().unwrap();
        let mut studio = studio(root.path());
        let folder = studio.state().folder.unwrap();
        studio.edit(&Edit::AddTrack).unwrap();
        studio.close_project().unwrap();

        let session = Session::open(&folder).unwrap();
        assert_eq!(session.project().tracks.len(), 2);
    }

    #[test]
    fn an_empty_project_has_nothing_to_play() {
        let root = tempfile::tempdir().unwrap();
        assert!(studio(root.path()).play().is_err());
    }
}
