//! Clips of recorded sound, in samples.

use super::MIN_CLIP_LENGTH;
use crate::files::source::Sources;
use crate::model::project::{Clip, ClipId, Project, TrackContent, TrackId};
use crate::{Error, Result};

pub fn find(project: &mut Project, id: ClipId) -> Result<&mut Clip> {
    list_with(project, id)?
        .iter_mut()
        .find(|clip| clip.id == id)
        .ok_or(Error::UnknownClip)
}

/// The clips of the track where a clip lives.
pub fn list_with(project: &mut Project, id: ClipId) -> Result<&mut Vec<Clip>> {
    project
        .tracks
        .iter_mut()
        .filter_map(|track| track.audio_clips_mut().ok())
        .find(|clips| clips.iter().any(|clip| clip.id == id))
        .ok_or(Error::UnknownClip)
}

pub fn relocate(
    project: &mut Project,
    id: ClipId,
    track: TrackId,
    timeline_start: u64,
) -> Result<()> {
    let mut moved = find(project, id)?.clone();
    moved.timeline_start = timeline_start;
    // The destination is checked before taking the clip out of its track.
    project.track_mut(track)?.audio_clips_mut()?;
    list_with(project, id)?.retain(|clip| clip.id != id);
    project.track_mut(track)?.audio_clips_mut()?.push(moved);
    Ok(())
}

/// Moves every recording the same, so that a sample of the source of a clip is
/// where a bar begins: the closest one that leaves nothing before the song.
pub fn put_on_a_bar(project: &mut Project, clip: ClipId, sample: u64) -> Result<()> {
    let clock = project.clock();
    let clip = find(project, clip)?;
    // It can be in a part of the source that the clip does not show.
    let place = (clip.timeline_start + sample).cast_signed() - clip.source_start.cast_signed();

    let mut starts: Vec<&mut u64> = Vec::new();
    for track in &mut project.tracks {
        if let TrackContent::Audio { clips, takes, .. } = &mut track.content {
            starts.extend(clips.iter_mut().map(|clip| &mut clip.timeline_start));
            starts.extend(takes.iter_mut().map(|take| &mut take.timeline_start));
        }
    }
    let earliest = starts.iter().map(|start| **start).min().unwrap_or(0);

    let ticks_per_bar = clock.tempo.ticks_per_bar();
    let closest = (clock.ticks(place.max(0).cast_unsigned()) + ticks_per_bar / 2) / ticks_per_bar;
    let moves = |bar: u64| clock.samples(bar * ticks_per_bar).cast_signed() - place;
    let shift = (closest..)
        .map(moves)
        .find(|shift| earliest.checked_add_signed(*shift).is_some())
        .unwrap_or(0);
    for start in starts {
        *start = start.saturating_add_signed(shift);
    }
    Ok(())
}

pub fn trim_start(clip: &mut Clip, to: u64) {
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

pub fn trim_end(project: &mut Project, sources: &Sources, clip: ClipId, to: u64) -> Result<()> {
    let clip = find(project, clip)?;
    let source_length = sources
        .get(&clip.source)
        .ok_or_else(|| Error::UnknownSource {
            name: clip.source.clone(),
        })?
        .frames();
    let earliest = clip.timeline_start + MIN_CLIP_LENGTH;
    let latest = clip.timeline_start + source_length.saturating_sub(clip.source_start);
    clip.length = to.max(earliest).min(latest) - clip.timeline_start;
    refit_fades(clip);
    Ok(())
}

fn refit_fades(clip: &mut Clip) {
    clip.fade_in = clip.fade_in.restart(clip.length);
    clip.fade_out = clip.fade_out.restart(clip.length);
}
