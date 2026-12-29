//! Playing a track live, and writing in a pattern what was played.

use std::time::Duration;

use super::Studio;
use super::state::PlayedNotes;
use crate::engine::keyboard::Keyboard;
use crate::engine::keys::{KeyEvent, Sound};
use crate::model::edit::Edit;
use crate::model::pattern::{Note, PatternId, PatternKind};
use crate::model::project::{Project, TrackContent, TrackId};
use crate::model::tempo::{TICKS_PER_QUARTER, TICKS_PER_STEP};
use crate::{Error, Result};

/// Without playing for this long, the sound card is released.
const FORGOTTEN: Duration = Duration::from_secs(120);
/// A note shorter than this is a slip of the finger, but it is still a note.
const SHORTEST: u64 = TICKS_PER_STEP / 4;
/// The first beat is often played a little early, during the count-in.
const EARLY: u64 = TICKS_PER_QUARTER / 2;

/// Notes played over a pattern, or over the song where that pattern sounds.
pub(super) struct PlayedTake {
    track: TrackId,
    pattern: PatternId,
    /// Places notes on these lines, in ticks.
    grid: Option<u64>,
    /// Ticks after which the pattern begins again.
    length: u64,
    pedal: bool,
    /// Notes that are still sounding, with the moment when they began.
    held: Vec<Held>,
    /// Finished notes, with the moment when they ended. They join what is
    /// heard later, so they are not heard twice.
    fresh: Vec<(Note, u64)>,
    heard: Vec<Note>,
    /// Something was played where the pattern does not sound.
    lost: bool,
}

struct Held {
    pitch: u8,
    velocity: u8,
    /// Tick of the pattern.
    start: u64,
    /// Ticks since playback began.
    since: u64,
    down: bool,
}

impl PlayedTake {
    fn new(track: TrackId, pattern: PatternId, length: u64, grid: Option<u64>) -> Self {
        Self {
            track,
            pattern,
            grid: grid.map(|grid| grid.clamp(1, length)),
            length,
            pedal: false,
            held: Vec::new(),
            fresh: Vec::new(),
            heard: Vec::new(),
            lost: false,
        }
    }

    /// `now` counts ticks since playback began, and `place` is the tick of the
    /// pattern, if it is sounding.
    fn play(&mut self, event: KeyEvent, now: u64, place: Option<u64>) {
        match event {
            KeyEvent::Press { pitch, velocity } => {
                self.finish(now, |held| held.pitch == pitch);
                match place {
                    Some(start) => self.held.push(Held {
                        pitch,
                        velocity,
                        start,
                        since: now,
                        down: true,
                    }),
                    None => self.lost = true,
                }
            }
            KeyEvent::Release { pitch } => {
                let same = self.held.iter_mut().filter(|held| held.pitch == pitch);
                same.for_each(|held| held.down = false);
                self.finish_released(now);
            }
            KeyEvent::Pedal { down } => {
                self.pedal = down;
                self.finish_released(now);
            }
            KeyEvent::ReleaseAll => {
                self.pedal = false;
                self.finish(now, |_| true);
            }
            // The editor trying a sound.
            KeyEvent::Tap { .. } | KeyEvent::Strum { .. } => {}
        }
    }

    /// The pedal makes a note longer, as it is heard.
    fn finish_released(&mut self, now: u64) {
        if !self.pedal {
            self.finish(now, |held| !held.down);
        }
    }

    fn finish(&mut self, now: u64, which: impl Fn(&Held) -> bool) {
        let ended: Vec<_> = self.held.extract_if(.., |held| which(held)).collect();
        for held in ended {
            self.fresh.push((self.note(&held, now), now));
        }
    }

    /// How a held note will be written if it ends now.
    fn note(&self, held: &Held, now: u64) -> Note {
        let lasted = now.saturating_sub(held.since).max(SHORTEST);
        let (mut start, mut length) = (held.start, lasted);
        if let Some(grid) = self.grid {
            let closest = |tick: u64| (tick + grid / 2) / grid * grid;
            start = closest(start);
            length = closest(length).max(grid);
        }
        // Played just before the pattern begins again: it is its first beat.
        if start >= self.length {
            start = 0;
        }
        Note {
            start,
            length: length.min(self.length - start),
            pitch: held.pitch,
            velocity: held.velocity,
        }
    }

    /// Moves to what is heard the notes that ended `ago` ticks ago. Returns
    /// whether there were any.
    fn settle(&mut self, now: u64, ago: u64) -> bool {
        let before = self.heard.len();
        let settled = self
            .fresh
            .extract_if(.., |(_, ended)| *ended + ago <= now)
            .map(|(note, _)| note);
        self.heard.extend(settled);
        self.heard.len() > before
    }

    pub(super) fn add_to(&self, project: &mut Project) -> Result<()> {
        let pattern = project.pattern_mut(self.pattern)?;
        let notes = [pattern.notes.as_slice(), &self.heard].concat();
        pattern.set_notes(&notes)
    }

    fn shown(&self, now: u64) -> PlayedNotes {
        let held = self.held.iter().map(|held| self.note(held, now));
        let fresh = self.fresh.iter().map(|(note, _)| *note);
        PlayedNotes {
            pattern: self.pattern,
            notes: self
                .heard
                .iter()
                .copied()
                .chain(fresh)
                .chain(held)
                .collect(),
        }
    }
}

impl Studio {
    /// Plays a track, with or without the song. No events only open the
    /// keyboard, so the first note is not late.
    pub fn play_keys(&mut self, track: TrackId, events: &[KeyEvent]) -> Result<()> {
        if self
            .keyboard
            .as_ref()
            .is_none_or(|(open, _)| *open != track)
        {
            self.open_keyboard(track)?;
        }
        if let Some((_, keyboard)) = &mut self.keyboard {
            events.iter().for_each(|event| keyboard.play(*event));
        }
        if self.played.as_ref().is_some_and(|take| take.track == track) {
            let (now, place) = (self.ticks_played(), self.place_in_pattern());
            if let Some(take) = &mut self.played {
                events
                    .iter()
                    .for_each(|event| take.play(*event, now, place));
            }
        }
        Ok(())
    }

    fn open_keyboard(&mut self, track: TrackId) -> Result<()> {
        let project = self.session()?.project().clone();
        match &mut self.keyboard {
            // The same keyboard with the sound of another track.
            Some((open, keyboard)) => {
                keyboard.change(Sound::new(&project, track, keyboard.sample_rate())?);
                keyboard.play(KeyEvent::ReleaseAll);
                *open = track;
            }
            None => {
                let sound = move |rate| Sound::new(&project, track, rate);
                self.keyboard = Some((track, Keyboard::open(sound)?));
            }
        }
        Ok(())
    }

    /// Closing the sound card takes a moment, and nobody has to wait for it.
    pub(super) fn close_keyboard(&mut self) {
        if let Some((_, keyboard)) = self.keyboard.take() {
            std::thread::spawn(move || drop(keyboard));
        }
    }

    /// Takes the last edits to what is played live.
    pub(super) fn refresh_keyboard(&mut self) {
        let (Some((track, keyboard)), Some(session)) = (&self.keyboard, &self.session) else {
            return;
        };
        match Sound::new(session.project(), *track, keyboard.sample_rate()) {
            Ok(sound) => keyboard.change(sound),
            // Its track was deleted.
            Err(_) => self.close_keyboard(),
        }
    }

    pub(super) fn follow_keyboard(&mut self) {
        if let Some((_, keyboard)) = &self.keyboard
            && (keyboard.has_failed() || keyboard.is_forgotten(FORGOTTEN))
        {
            // If the card failed, the next note tries again and explains why.
            self.close_keyboard();
        }
        let now = self.ticks_played();
        let second = self.session.as_ref().map_or(0, |session| {
            let clock = session.project().clock();
            clock.ticks(u64::from(clock.sample_rate))
        });
        if let Some(take) = &mut self.played
            && take.settle(now, second)
        {
            self.refresh_plan();
        }
    }

    // ----- Recording what is played

    /// Records in a pattern. If the song is playing, over it; if not, the
    /// pattern repeats alone with the metronome.
    pub fn record_keys(
        &mut self,
        track: TrackId,
        pattern: PatternId,
        grid: Option<u64>,
    ) -> Result<()> {
        if self.is_recording() {
            return self.pause();
        }
        let project = self.session()?.project();
        let content = project.pattern(pattern)?;
        let is_melodic = content.kind == PatternKind::Melody;
        project.track(track)?.check_plays(content.kind)?;
        if !is_melodic {
            return Err(Error::Invalid(
                "Lo que tocas se graba en una melodía. Crea una en esta pista o elige otra.",
            ));
        }
        let length = content.length(project.tempo);
        let take = PlayedTake::new(track, pattern, length, grid);
        self.play_keys(track, &[])?;

        if self.player.is_some() && self.previewing.is_none() {
            self.played = Some(take);
            return Ok(());
        }
        self.pause()?;
        self.played = Some(take);
        let started = self.start_pattern_take(track, pattern);
        if started.is_err() {
            self.played = None;
        }
        started
    }

    fn start_pattern_take(&mut self, track: TrackId, pattern: PatternId) -> Result<()> {
        let plan = self.pattern_plan(track, pattern)?;
        let count_in = self.settings.count_in.then(|| self.metronome());
        self.start_player_after(plan, 0, count_in.transpose()?)?;
        self.previewing = Some((track, pattern));
        Ok(())
    }

    /// Writes the take in its pattern, as a single edit. It has to be called
    /// before stopping the sound, which says when the last notes ended.
    pub(super) fn finish_played(&mut self) -> Result<()> {
        let now = self.ticks_played();
        let Some(mut take) = self.played.take() else {
            return Ok(());
        };
        take.play(KeyEvent::ReleaseAll, now, None);
        take.settle(now, 0);
        self.revision += 1;
        if take.lost {
            self.notices.push(
                "Algunas notas no se guardaron: ahí la canción no usa la melodía que está abierta."
                    .into(),
            );
        }
        if take.heard.is_empty() {
            return Ok(());
        }
        let mut project = self.session()?.project().clone();
        take.add_to(&mut project)?;
        let notes = project.pattern(take.pattern)?.notes.clone();
        self.edit(&Edit::SetNotes {
            pattern: take.pattern,
            notes,
            continuous: false,
        })
    }

    pub(super) fn played_notes(&self) -> Option<PlayedNotes> {
        let take = self.played.as_ref()?;
        Some(take.shown(self.ticks_played()))
    }

    /// Ticks heard since playback began. It never goes back, not even in a
    /// loop.
    fn ticks_played(&self) -> u64 {
        let (Some(player), Some(session)) = (&self.player, &self.session) else {
            return 0;
        };
        let heard = player.offset().max(0) as u64;
        session.project().clock().ticks(heard)
    }

    /// Where a note played now is written in the pattern of the take.
    fn place_in_pattern(&self) -> Option<u64> {
        let take = self.played.as_ref()?;
        let (player, project) = (self.player.as_ref()?, self.session.as_ref()?.project());
        let clock = project.clock();
        if player.offset() < 0 {
            let early = clock.ticks(player.offset().unsigned_abs()) <= EARLY;
            return early.then_some(0);
        }
        let tick = clock.ticks(player.position());
        let place = if self.previewing.is_some() {
            tick
        } else {
            place_in_clip(project, take.track, take.pattern, tick)?
        };
        let pattern = project.pattern(take.pattern).ok()?;
        Some(pattern.unswung(place % take.length))
    }
}

/// Which part of a pattern sounds in a place of the song.
fn place_in_clip(project: &Project, track: TrackId, pattern: PatternId, tick: u64) -> Option<u64> {
    let TrackContent::Instrument { clips, .. } = &project.track(track).ok()?.content else {
        return None;
    };
    let clip = clips
        .iter()
        .find(|clip| clip.pattern == pattern && (clip.start..clip.end()).contains(&tick))?;
    Some(tick - clip.start + clip.offset)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::synth::SynthPreset;
    use crate::testing;

    const BAR: u64 = 3840;

    fn take(grid: Option<u64>) -> PlayedTake {
        PlayedTake::new(1, 1, BAR, grid)
    }

    fn press(pitch: u8) -> KeyEvent {
        KeyEvent::Press {
            pitch,
            velocity: 90,
        }
    }

    fn written(take: &PlayedTake) -> Vec<(u64, u64, u8)> {
        let notes = take.shown(0).notes;
        notes
            .iter()
            .map(|note| (note.start, note.length, note.pitch))
            .collect()
    }

    #[test]
    fn notes_are_written_as_they_were_played() {
        let mut take = take(None);
        take.play(press(60), 1_010, Some(1_010));
        take.play(press(64), 1_030, Some(1_030));
        take.play(KeyEvent::Release { pitch: 60 }, 1_500, Some(1_500));
        take.play(KeyEvent::Release { pitch: 64 }, 1_900, Some(1_900));
        assert_eq!(written(&take), [(1_010, 490, 60), (1_030, 870, 64)]);
    }

    #[test]
    fn the_grid_corrects_the_hand() {
        let mut take = take(Some(240));
        take.play(press(60), 1_010, Some(1_010));
        take.play(KeyEvent::Release { pitch: 60 }, 1_430, Some(1_430));
        // Barely touched, but it exists.
        take.play(press(62), 1_900, Some(1_900));
        take.play(KeyEvent::Release { pitch: 62 }, 1_905, Some(1_905));
        // An instant before the pattern begins again.
        take.play(press(64), BAR - 50, Some(BAR - 50));
        take.play(KeyEvent::Release { pitch: 64 }, BAR + 400, Some(400));
        assert_eq!(
            written(&take),
            [(960, 480, 60), (1_920, 240, 62), (0, 480, 64)]
        );
    }

    #[test]
    fn the_pedal_makes_notes_longer() {
        let mut take = take(None);
        take.play(KeyEvent::Pedal { down: true }, 0, Some(0));
        take.play(press(60), 0, Some(0));
        take.play(KeyEvent::Release { pitch: 60 }, 200, Some(200));
        take.play(press(64), 500, Some(500));
        take.play(KeyEvent::Pedal { down: false }, 960, Some(960));
        take.play(KeyEvent::Release { pitch: 64 }, 1_200, Some(1_200));
        assert_eq!(written(&take), [(0, 960, 60), (500, 700, 64)]);
    }

    #[test]
    fn a_note_is_not_heard_twice() {
        let mut take = take(None);
        take.play(press(60), 0, Some(0));
        take.play(KeyEvent::Release { pitch: 60 }, 480, Some(480));
        assert!(!take.settle(1_000, 1_440));
        assert!(take.heard.is_empty());
        assert!(take.settle(1_920, 1_440));
        assert!(!take.settle(1_930, 1_440));
        assert_eq!(written(&take).len(), 1);
    }

    #[test]
    fn outside_of_the_pattern_nothing_is_written() {
        let mut take = take(None);
        take.play(press(60), 0, None);
        take.play(KeyEvent::ReleaseAll, 480, None);
        assert!(take.lost && written(&take).is_empty());
    }

    #[test]
    fn a_take_over_the_song_finds_its_place() {
        let mut project = testing::synth_project(SynthPreset::Organ);
        let clip = &mut project.tracks[0].pattern_clips_mut().unwrap()[0];
        (clip.start, clip.offset) = (BAR, 960);
        assert_eq!(place_in_clip(&project, 1, 1, 0), None);
        assert_eq!(place_in_clip(&project, 1, 1, BAR + 100), Some(1_060));
        assert_eq!(place_in_clip(&project, 1, 1, 3 * BAR), None);
    }
}
