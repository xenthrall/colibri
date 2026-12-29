//! What can be done to any clip, whatever it holds.

use super::{audio_clips, patterns};
use crate::model::project::{Clip, ClipId, PatternClip, Project};
use crate::{Error, Result};

const OUTSIDE: Error = Error::Invalid("Pon el cursor dentro del clip para dividirlo.");

/// Both halves together sound exactly like the original, even when the cut
/// falls inside a fade or in the middle of a pattern.
pub fn split(project: &mut Project, id: ClipId, at: u64) -> Result<()> {
    if audio_clips::find(project, id).is_ok() {
        split_audio(project, id, at)
    } else {
        let at = project.clock().ticks(at);
        split_pattern(project, id, at)
    }
}

fn split_audio(project: &mut Project, id: ClipId, at: u64) -> Result<()> {
    let new_id = project.next_clip_id();
    let left = audio_clips::find(project, id)?;
    if at <= left.timeline_start || at >= left.timeline_end() {
        return Err(OUTSIDE);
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

    audio_clips::list_with(project, id)?.push(right);
    Ok(())
}

fn split_pattern(project: &mut Project, id: ClipId, at: u64) -> Result<()> {
    let new_id = project.next_clip_id();
    let left = patterns::find(project, id)?;
    if at <= left.start || at >= left.end() {
        return Err(OUTSIDE);
    }

    let left_length = at - left.start;
    let right = PatternClip {
        id: new_id,
        pattern: left.pattern,
        start: at,
        offset: left.offset + left_length,
        length: left.length - left_length,
    };
    left.length = left_length;

    patterns::list_with(project, id)?.push(right);
    Ok(())
}

/// The copy goes right after the original.
pub fn duplicate(project: &mut Project, id: ClipId) -> Result<()> {
    let new_id = project.next_clip_id();
    if let Ok(original) = audio_clips::find(project, id) {
        let copy = Clip {
            id: new_id,
            timeline_start: original.timeline_end(),
            ..original.clone()
        };
        audio_clips::list_with(project, id)?.push(copy);
    } else {
        let original = patterns::find(project, id)?;
        let copy = PatternClip {
            id: new_id,
            start: original.end(),
            ..original.clone()
        };
        patterns::list_with(project, id)?.push(copy);
    }
    Ok(())
}

pub fn delete(project: &mut Project, id: ClipId) -> Result<()> {
    if let Ok(clips) = audio_clips::list_with(project, id) {
        clips.retain(|clip| clip.id != id);
    } else {
        patterns::list_with(project, id)?.retain(|clip| clip.id != id);
    }
    Ok(())
}
