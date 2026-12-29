//! Every change the user can make to a project. Edits only touch the model:
//! no edit reads or writes audio.

use serde::Deserialize;

use crate::project::{Clip, ClipId, Fade, Project, TrackColor, TrackId};
use crate::source::Sources;
use crate::{Error, Result};

/// A clip can never be trimmed to less than this.
pub const MIN_CLIP_LENGTH: u64 = 64;
pub const MIN_VOLUME_DB: f32 = -60.0;
pub const MAX_VOLUME_DB: f32 = 6.0;

#[derive(Debug, Clone, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Edit {
    RenameProject {
        name: String,
    },

    AddTrack,
    DeleteTrack {
        track: TrackId,
    },
    RenameTrack {
        track: TrackId,
        name: String,
    },
    /// Moves the track to a position in the list, counted from 0.
    MoveTrack {
        track: TrackId,
        index: usize,
    },
    SetColor {
        track: TrackId,
        color: TrackColor,
    },
    SetVolume {
        track: TrackId,
        db: f32,
    },
    SetPan {
        track: TrackId,
        pan: f32,
    },
    SetMuted {
        track: TrackId,
        muted: bool,
    },
    SetSoloed {
        track: TrackId,
        soloed: bool,
    },

    MoveClip {
        clip: ClipId,
        track: TrackId,
        timeline_start: u64,
    },
    /// Moves the left edge to a timeline position. The sound stays in place.
    TrimStart {
        clip: ClipId,
        to: u64,
    },
    /// Moves the right edge to a timeline position.
    TrimEnd {
        clip: ClipId,
        to: u64,
    },
    SplitClip {
        clip: ClipId,
        at: u64,
    },
    DuplicateClip {
        clip: ClipId,
    },
    DeleteClip {
        clip: ClipId,
    },
    SetFadeIn {
        clip: ClipId,
        length: u64,
    },
    SetFadeOut {
        clip: ClipId,
        length: u64,
    },
}

impl Edit {
    /// Moving a slider sends many edits. Those that share a key and arrive in
    /// quick succession are undone together.
    pub fn merge_key(&self) -> Option<String> {
        match self {
            Edit::SetVolume { track, .. } => Some(format!("volume {track}")),
            Edit::SetPan { track, .. } => Some(format!("pan {track}")),
            _ => None,
        }
    }

    /// Mixer edits are safe while recording; the rest would move the ground
    /// under the clip that is being recorded.
    pub fn allowed_while_recording(&self) -> bool {
        matches!(
            self,
            Edit::SetVolume { .. }
                | Edit::SetPan { .. }
                | Edit::SetMuted { .. }
                | Edit::SetSoloed { .. }
        )
    }

    pub fn apply(&self, project: &mut Project, sources: &Sources) -> Result<()> {
        match *self {
            Edit::RenameProject { ref name } => project.name = clean_name(name)?,

            Edit::AddTrack => {
                project.add_track(None);
            }
            Edit::DeleteTrack { track } => {
                project.track_mut(track)?;
                project.tracks.retain(|other| other.id != track);
            }
            Edit::RenameTrack { track, ref name } => {
                project.track_mut(track)?.name = clean_name(name)?;
            }
            Edit::MoveTrack { track, index } => {
                let from = project
                    .tracks
                    .iter()
                    .position(|other| other.id == track)
                    .ok_or(Error::UnknownTrack)?;
                let moved = project.tracks.remove(from);
                let index = index.min(project.tracks.len());
                project.tracks.insert(index, moved);
            }
            Edit::SetColor { track, color } => project.track_mut(track)?.color = color,
            Edit::SetVolume { track, db } => {
                project.track_mut(track)?.volume_db = db.clamp(MIN_VOLUME_DB, MAX_VOLUME_DB);
            }
            Edit::SetPan { track, pan } => project.track_mut(track)?.pan = pan.clamp(-1.0, 1.0),
            Edit::SetMuted { track, muted } => project.track_mut(track)?.muted = muted,
            Edit::SetSoloed { track, soloed } => project.track_mut(track)?.soloed = soloed,

            Edit::MoveClip {
                clip,
                track,
                timeline_start,
            } => {
                project.track_mut(track)?;
                let mut moved = take_clip(project, clip)?;
                moved.timeline_start = timeline_start;
                project.track_mut(track)?.clips.push(moved);
            }
            Edit::TrimStart { clip, to } => trim_start(project.clip_mut(clip)?, to),
            Edit::TrimEnd { clip, to } => {
                let clip = project.clip_mut(clip)?;
                let source = sources
                    .get(&clip.source)
                    .ok_or_else(|| Error::UnknownSource(clip.source.clone()))?;
                trim_end(clip, to, source.frames());
            }
            Edit::SplitClip { clip, at } => split(project, clip, at)?,
            Edit::DuplicateClip { clip } => {
                let id = project.next_clip_id();
                let original = project.clip_mut(clip)?.clone();
                let copy = Clip {
                    id,
                    timeline_start: original.timeline_end(),
                    ..original
                };
                clips_with(project, clip)?.push(copy);
            }
            Edit::DeleteClip { clip } => {
                take_clip(project, clip)?;
            }
            Edit::SetFadeIn { clip, length } => {
                let clip = project.clip_mut(clip)?;
                clip.fade_in = Fade::new(length.min(clip.length));
            }
            Edit::SetFadeOut { clip, length } => {
                let clip = project.clip_mut(clip)?;
                clip.fade_out = Fade::new(length.min(clip.length));
            }
        }
        Ok(())
    }
}

fn clean_name(name: &str) -> Result<String> {
    match name.trim() {
        "" => Err(Error::Invalid("El nombre no puede quedar vacío.")),
        name => Ok(name.to_string()),
    }
}

fn clips_with(project: &mut Project, id: ClipId) -> Result<&mut Vec<Clip>> {
    project
        .tracks
        .iter_mut()
        .map(|track| &mut track.clips)
        .find(|clips| clips.iter().any(|clip| clip.id == id))
        .ok_or(Error::UnknownClip)
}

fn take_clip(project: &mut Project, id: ClipId) -> Result<Clip> {
    let clips = clips_with(project, id)?;
    let index = clips
        .iter()
        .position(|clip| clip.id == id)
        .ok_or(Error::UnknownClip)?;
    Ok(clips.remove(index))
}

fn trim_start(clip: &mut Clip, to: u64) {
    // The edge can go left until the source or the timeline begins.
    let earliest = clip.timeline_start - clip.source_start.min(clip.timeline_start);
    let latest = clip.timeline_end().saturating_sub(MIN_CLIP_LENGTH);
    let to = to.min(latest).max(earliest);

    let end = clip.timeline_end();
    clip.source_start = clip.source_start + to - clip.timeline_start;
    clip.timeline_start = to;
    clip.length = end - to;
    refit_fades(clip);
}

fn trim_end(clip: &mut Clip, to: u64, source_length: u64) {
    let earliest = clip.timeline_start + MIN_CLIP_LENGTH;
    let latest = clip.timeline_start + source_length.saturating_sub(clip.source_start);
    clip.length = to.max(earliest).min(latest) - clip.timeline_start;
    refit_fades(clip);
}

fn refit_fades(clip: &mut Clip) {
    clip.fade_in = clip.fade_in.restart(clip.length);
    clip.fade_out = clip.fade_out.restart(clip.length);
}

/// Both halves together sound exactly like the original, even when the cut
/// falls inside a fade.
fn split(project: &mut Project, id: ClipId, at: u64) -> Result<()> {
    let new_id = project.next_clip_id();
    let left = project.clip_mut(id)?;
    if at <= left.timeline_start || at >= left.timeline_end() {
        return Err(Error::Invalid(
            "Pon el cursor dentro del clip para dividirlo.",
        ));
    }

    let left_length = at - left.timeline_start;
    let right_length = left.length - left_length;
    let right = Clip {
        id: new_id,
        source: left.source.clone(),
        timeline_start: at,
        source_start: left.source_start + left_length,
        length: right_length,
        fade_in: left.fade_in.cut(left_length),
        fade_out: left.fade_out,
    };
    left.length = left_length;
    left.fade_out = left.fade_out.cut(right_length);

    clips_with(project, id)?.push(right);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mix::Mix;
    use crate::testing;

    fn render(project: &Project) -> Vec<f32> {
        let mut out = vec![0.0; 2 * 1200];
        Mix::new(project, &testing::sources()).render(0, &mut out);
        out
    }

    fn edited(edits: &[Edit]) -> Project {
        let mut project = testing::project();
        for edit in edits {
            edit.apply(&mut project, &testing::sources()).unwrap();
        }
        project
    }

    #[test]
    fn a_split_clip_sounds_identical_at_any_point() {
        let mut original = testing::project();
        original.tracks[0].clips[0].fade_in = Fade::new(150);
        original.tracks[0].clips[0].fade_out = Fade::new(120);
        let expected = render(&original);

        for at in [1, 40, 100, 149, 150, 199] {
            let mut project = original.clone();
            Edit::SplitClip { clip: 1, at }
                .apply(&mut project, &testing::sources())
                .unwrap();

            assert_eq!(project.tracks[0].clips.len(), 2);
            assert_eq!(render(&project), expected, "cut at {at}");
        }
    }

    #[test]
    fn splitting_twice_inside_a_fade_sounds_identical() {
        let mut original = testing::project();
        original.tracks[0].clips[0].fade_in = Fade::new(200);
        let mut project = original.clone();
        for edit in [
            Edit::SplitClip { clip: 1, at: 50 },
            Edit::SplitClip { clip: 3, at: 120 },
        ] {
            edit.apply(&mut project, &testing::sources()).unwrap();
        }

        assert_eq!(render(&project), render(&original));
    }

    #[test]
    fn splitting_outside_the_clip_is_refused() {
        let mut project = testing::project();
        for at in [0, 200, 900] {
            assert!(
                Edit::SplitClip { clip: 1, at }
                    .apply(&mut project, &testing::sources())
                    .is_err()
            );
        }
        assert_eq!(project, testing::project());
    }

    #[test]
    fn trimming_the_start_stops_at_the_source_and_the_timeline() {
        // Clip 2 starts at 100 and has 50 hidden samples before it.
        let project = edited(&[Edit::TrimStart { clip: 2, to: 0 }]);
        let clip = &project.tracks[1].clips[0];
        assert_eq!(
            (clip.timeline_start, clip.source_start, clip.length),
            (50, 0, 250)
        );

        // Clip 1 also has hidden samples, but the timeline starts at 0.
        let project = edited(&[Edit::TrimStart { clip: 1, to: 0 }]);
        assert_eq!(project, testing::project());
    }

    #[test]
    fn trimming_the_end_stops_where_the_source_ends() {
        let project = edited(&[Edit::TrimEnd {
            clip: 1,
            to: 99_999,
        }]);
        let clip = &project.tracks[0].clips[0];

        assert_eq!(clip.source_end(), 1000);
    }

    #[test]
    fn trimming_never_empties_a_clip() {
        let project = edited(&[
            Edit::TrimStart {
                clip: 1,
                to: 99_999,
            },
            Edit::TrimEnd { clip: 2, to: 0 },
        ]);

        for clip in project.clips() {
            assert_eq!(clip.length, MIN_CLIP_LENGTH);
        }
        assert_eq!(project.tracks[0].clips[0].timeline_end(), 200);
    }

    #[test]
    fn trimming_keeps_the_remaining_sound_in_place() {
        let before = render(&testing::project());
        let after = render(&edited(&[Edit::TrimStart { clip: 1, to: 80 }]));

        assert_eq!(after[2 * 80..], before[2 * 80..]);
    }

    #[test]
    fn fades_are_refitted_when_trimming() {
        let project = edited(&[
            Edit::SetFadeIn {
                clip: 1,
                length: 180,
            },
            Edit::TrimEnd { clip: 1, to: 100 },
        ]);

        assert_eq!(project.tracks[0].clips[0].fade_in, Fade::new(100));
    }

    #[test]
    fn clips_move_between_tracks_and_duplicate_after_themselves() {
        let project = edited(&[
            Edit::MoveClip {
                clip: 1,
                track: 2,
                timeline_start: 500,
            },
            Edit::DuplicateClip { clip: 1 },
        ]);

        assert!(project.tracks[0].clips.is_empty());
        let starts: Vec<_> = project.tracks[1]
            .clips
            .iter()
            .map(|clip| (clip.id, clip.timeline_start))
            .collect();
        assert_eq!(starts, [(2, 100), (1, 500), (3, 700)]);
    }

    #[test]
    fn moving_to_a_missing_track_loses_nothing() {
        let mut project = testing::project();
        let result = Edit::MoveClip {
            clip: 1,
            track: 9,
            timeline_start: 0,
        }
        .apply(&mut project, &testing::sources());

        assert_eq!(result, Err(Error::UnknownTrack));
        assert_eq!(project, testing::project());
    }

    #[test]
    fn tracks_are_reordered_and_limited() {
        let project = edited(&[
            Edit::AddTrack,
            Edit::MoveTrack { track: 3, index: 0 },
            Edit::SetVolume {
                track: 1,
                db: 100.0,
            },
            Edit::SetPan {
                track: 1,
                pan: -9.0,
            },
        ]);

        let ids: Vec<_> = project.tracks.iter().map(|track| track.id).collect();
        assert_eq!(ids, [3, 1, 2]);
        assert_eq!(project.tracks[1].volume_db, MAX_VOLUME_DB);
        assert_eq!(project.tracks[1].pan, -1.0);
    }

    #[test]
    fn edits_arrive_as_json_from_the_interface() {
        let edit: Edit =
            serde_json::from_str(r#"{"type":"moveClip","clip":1,"track":2,"timelineStart":7}"#)
                .unwrap();

        assert!(matches!(
            edit,
            Edit::MoveClip {
                timeline_start: 7,
                ..
            }
        ));
    }
}
