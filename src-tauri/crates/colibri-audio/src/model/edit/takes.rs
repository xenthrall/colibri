//! Several recordings of the same part. The takes of a track are kept apart
//! from its clips: clips are what is heard, and using a part of a take puts a
//! clip there. So everything that can be done to a clip still works.

use super::MIN_CLIP_LENGTH;
use crate::files::source::Sources;
use crate::model::project::{Clip, ClipId, Fade, KeptTake, Project, TakeId, TrackContent, TrackId};
use crate::{Error, Result};

/// Two pieces that meet are crossed for this part of a second.
const JOINTS_PER_SECOND: u64 = 100;
/// Sharing less than this part of a second is not singing it again.
const SHARED_PER_SECOND: u64 = 4;

/// Adds a finished recording. Over something that was already there, it is
/// heard instead, and both are kept as takes.
pub fn record(
    project: &mut Project,
    sources: &Sources,
    track: TrackId,
    recorded: KeptTake,
) -> Result<()> {
    let shared = u64::from(project.sample_rate) / SHARED_PER_SECOND;
    let (start, end) = (recorded.timeline_start, recorded.timeline_end());
    let shares = |from: u64, to: u64| to.min(end) >= from.max(start) + shared;
    let id = project.next_clip_id();
    let (takes, clips) = parts(project, track)?;

    let under: Vec<Clip> = clips
        .iter()
        .filter(|clip| shares(clip.timeline_start, clip.timeline_end()))
        .cloned()
        .collect();
    let mut again = takes.iter();
    if under.is_empty() && !again.any(|take| shares(take.timeline_start, take.timeline_end())) {
        clips.push(recorded.clip(id));
        return Ok(());
    }
    for clip in under {
        keep(takes, KeptTake::of(&clip));
    }
    let take = keep(takes, recorded);
    choose(project, sources, track, take, start, end)?;
    // Nobody stops twice at the same instant: that is not a part of the song.
    let (_, clips) = parts(project, track)?;
    clips.retain(|clip| clip.timeline_start != end || clip.length >= shared);
    Ok(())
}

/// Remembers a take, or the rest of one that was already known.
fn keep(takes: &mut Vec<KeptTake>, new: KeptTake) -> TakeId {
    let known = takes
        .iter_mut()
        .find(|take| is_same(&take.source, take.shift(), &new.source, new.shift()));
    if let Some(take) = known {
        let end = take.timeline_end().max(new.timeline_end());
        if new.timeline_start < take.timeline_start {
            take.timeline_start = new.timeline_start;
            take.source_start = new.source_start;
        }
        take.length = end - take.timeline_start;
        return take.id;
    }
    let id = takes.iter().map(|take| take.id).max().unwrap_or(0) + 1;
    takes.push(KeptTake { id, ..new });
    id
}

/// The same recording in the same place.
fn is_same(source: &str, shift: i128, other: &str, other_shift: i128) -> bool {
    source == other && shift == other_shift
}

/// Makes a take be what is heard between two places of the timeline.
pub fn choose(
    project: &mut Project,
    sources: &Sources,
    track: TrackId,
    take: TakeId,
    from: u64,
    to: u64,
) -> Result<()> {
    let joint = joint(project);
    let id = project.next_clip_id();
    let (takes, clips) = parts(project, track)?;
    let take = takes.iter().find(|other| other.id == take);
    let take = take.ok_or(Error::UnknownTake)?;
    let (mut from, mut to) = (from.max(take.timeline_start), to.min(take.timeline_end()));
    if to < from.saturating_add(MIN_CLIP_LENGTH) {
        return Err(Error::TakeNotThere);
    }
    let mut fade_in = Fade::new(joint);
    let mut fade_out = None;

    // What was already heard of this take becomes a single clip with it.
    let mut index = 0;
    while index < clips.len() {
        let clip = &clips[index];
        let end = end_before_joint(clips, clip, joint);
        let is_ours = is_same(&clip.source, clip.shift(), &take.source, take.shift());
        if !is_ours || clip.timeline_start > to || end < from {
            index += 1;
            continue;
        }
        if clip.timeline_start <= from {
            from = clip.timeline_start;
            fade_in = clip.fade_in;
        }
        if end >= to {
            to = end;
            fade_out = (end == clip.timeline_end()).then_some(clip.fade_out);
        }
        clips.remove(index);
        // The part is longer now: another one may touch it.
        index = 0;
    }

    clear(clips, id + 1, from, to, joint);
    let left = |clip: &Clip| {
        let source = sources.get(&clip.source);
        source.map_or(0, |source| {
            source.frames().saturating_sub(clip.source_end())
        })
    };
    let mut goes_on = false;
    for clip in clips.iter_mut() {
        // Those that ended or began exactly here have no joint yet.
        if clip.timeline_end() == from && clip.fade_out.length == 0 {
            clip.length += left(clip).min(joint);
            clip.fade_out = Fade::new(joint.min(clip.length));
        }
        if clip.timeline_start == to {
            goes_on = true;
            if clip.fade_in.length == 0 {
                clip.fade_in = Fade::new(joint.min(clip.length));
            }
        }
    }

    let mut chosen = Clip {
        id,
        source: take.source.clone(),
        timeline_start: from,
        source_start: (i128::from(from) - take.shift()) as u64,
        length: to - from,
        fade_in,
        fade_out: Fade::default(),
    };
    if goes_on {
        chosen.length += left(&chosen).min(joint);
    }
    let cut = goes_on || to < take.timeline_end();
    chosen.fade_out = fade_out.unwrap_or(if cut {
        Fade::new(joint)
    } else {
        Fade::default()
    });
    chosen.fade_in = chosen.fade_in.restart(chosen.length);
    chosen.fade_out = chosen.fade_out.restart(chosen.length);
    clips.push(chosen);
    Ok(())
}

/// Forgets a take. What is heard of it stays as a clip.
pub fn delete(project: &mut Project, track: TrackId, take: TakeId) -> Result<()> {
    let (takes, _) = parts(project, track)?;
    let index = takes.iter().position(|other| other.id == take);
    takes.remove(index.ok_or(Error::UnknownTake)?);
    Ok(())
}

/// Leaves a track silent from a place on, to record there.
pub fn silence_from(project: &mut Project, track: TrackId, from: u64) -> Result<()> {
    let joint = joint(project);
    let id = project.next_clip_id();
    let (_, clips) = parts(project, track)?;
    clear(clips, id, from, u64::MAX, joint);
    Ok(())
}

/// Takes out what is heard between two places. What was sounding before goes
/// on for the length of a joint, so that what comes next can cross it.
fn clear(clips: &mut Vec<Clip>, mut next_id: ClipId, from: u64, to: u64, joint: u64) {
    let mut kept = Vec::with_capacity(clips.len() + 1);
    for clip in clips.drain(..) {
        let (start, end) = (clip.timeline_start, clip.timeline_end());
        if end <= from || start >= to {
            kept.push(clip);
            continue;
        }
        let has_left = start.saturating_add(joint) < from;
        let has_right = end > to.saturating_add(joint);
        if has_left {
            let mut left = clip.clone();
            if end > from + joint {
                left.length = from + joint - start;
                left.fade_out = Fade::new(joint);
                left.fade_in = left.fade_in.restart(left.length);
            }
            kept.push(left);
        }
        if has_right {
            let mut right = clip;
            right.source_start += to - start;
            right.timeline_start = to;
            right.length = end - to;
            right.fade_in = Fade::new(joint);
            right.fade_out = right.fade_out.restart(right.length);
            if has_left {
                right.id = next_id;
                next_id += 1;
            }
            kept.push(right);
        }
    }
    *clips = kept;
}

/// Where a clip gives way to the next one, if they cross.
fn end_before_joint(clips: &[Clip], clip: &Clip, joint: u64) -> u64 {
    let end = clip.timeline_end();
    let before = end.saturating_sub(joint);
    let crosses =
        clip.fade_out.length == joint && clips.iter().any(|next| next.timeline_start == before);
    if crosses { before } else { end }
}

fn joint(project: &Project) -> u64 {
    (u64::from(project.sample_rate) / JOINTS_PER_SECOND).max(1)
}

fn parts(project: &mut Project, track: TrackId) -> Result<(&mut Vec<KeptTake>, &mut Vec<Clip>)> {
    match &mut project.track_mut(track)?.content {
        TrackContent::Audio { takes, clips, .. } => Ok((takes, clips)),
        TrackContent::Instrument { .. } => Err(Error::TrackIsInstrument),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::engine::mix::{Mix, SoundBank};
    use crate::engine::note_part::Voices;
    use crate::files::source::Source;
    use crate::testing::{self, RATE};

    const JOINT: u64 = RATE as u64 / JOINTS_PER_SECOND;
    const SECOND: u64 = RATE as u64;

    /// Every source is a constant, so what is heard says which one it is.
    fn sources() -> Sources {
        [("one", 0.1), ("two", 0.2), ("three", 0.3)]
            .map(|(name, value)| {
                let samples = vec![value; 5 * RATE as usize];
                (name.to_string(), Arc::new(Source::new(samples, 1, RATE)))
            })
            .into()
    }

    fn sung(source: &str, start: u64, length: u64) -> KeptTake {
        KeptTake {
            id: 0,
            source: source.into(),
            timeline_start: start,
            source_start: 100,
            length,
        }
    }

    /// Two takes of four seconds in track 1: the second one is heard.
    fn recorded() -> Project {
        let mut project = Project::new("x".into(), RATE);
        project.add_track("Voz".into());
        for source in ["one", "two"] {
            record(&mut project, &sources(), 1, sung(source, 0, 4 * SECOND)).unwrap();
        }
        project
    }

    fn takes(project: &Project) -> &[KeptTake] {
        project.tracks[0].takes()
    }

    fn use_take(project: &mut Project, take: TakeId, from: u64, to: u64) {
        choose(project, &sources(), 1, take, from, to).unwrap();
        let mut ids: Vec<_> = project.audio_clips().map(|clip| clip.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), project.audio_clips().count());
    }

    fn heard(project: &Project) -> Vec<f32> {
        let bank = SoundBank {
            audio: sources(),
            ..SoundBank::new(RATE)
        };
        let mut out = vec![0.0; 2 * 4 * RATE as usize];
        let mix = Mix::new(project, &bank);
        testing::render(&mix, 0, &mut Voices::default(), &mut out);
        out.chunks(2).map(|frame| frame[0]).collect()
    }

    /// What sounds at some tenths of a second.
    fn at(project: &Project, tenths: &[usize]) -> Vec<f32> {
        let heard = heard(project);
        let place = |tenth: &usize| heard[tenth * RATE as usize / 10];
        tenths.iter().map(place).collect()
    }

    /// Nothing falls to silence nor jumps where two takes meet.
    fn assert_no_clicks(project: &Project) {
        let heard = heard(project);
        let middle = &heard[JOINT as usize..heard.len() - JOINT as usize];
        assert!(middle.iter().all(|value| (0.099..0.301).contains(value)));
        let jump = middle.windows(2).map(|pair| (pair[1] - pair[0]).abs());
        assert!(jump.fold(0.0, f32::max) < 0.002);
    }

    #[test]
    fn a_new_take_is_heard_instead_and_the_other_is_kept() {
        let project = recorded();
        assert_eq!(takes(&project).len(), 2);
        assert_eq!(project.audio_clips().count(), 1);
        assert_eq!(at(&project, &[5, 20, 35]), [0.2, 0.2, 0.2]);
    }

    #[test]
    fn what_is_recorded_somewhere_else_is_not_a_take() {
        let mut project = Project::new("x".into(), RATE);
        project.add_track("Voz".into());
        for start in [0, SECOND - 100, 3 * SECOND] {
            record(&mut project, &sources(), 1, sung("one", start, SECOND)).unwrap();
        }
        assert!(takes(&project).is_empty());
        assert_eq!(project.audio_clips().count(), 3);
    }

    #[test]
    fn a_shorter_take_only_replaces_its_part() {
        let mut project = recorded();
        let third = sung("three", SECOND, SECOND);
        record(&mut project, &sources(), 1, third).unwrap();
        assert_eq!(at(&project, &[5, 15, 25]), [0.2, 0.3, 0.2]);
        assert_eq!(takes(&project).len(), 3);
        assert_eq!(takes(&project)[1].length, 4 * SECOND);
        assert_no_clicks(&project);
    }

    #[test]
    fn stopping_a_little_earlier_does_not_leave_a_crumb() {
        let mut project = recorded();
        let third = sung("three", 0, 4 * SECOND - 600);
        record(&mut project, &sources(), 1, third).unwrap();
        let [clip] = project.tracks[0].audio_clips() else {
            panic!("{:?}", project.tracks[0].audio_clips());
        };
        assert_eq!(clip.source, "three");
    }

    #[test]
    fn parts_of_different_takes_are_joined_without_clicks() {
        let mut project = recorded();
        use_take(&mut project, 1, SECOND, 2 * SECOND);
        assert_eq!(at(&project, &[5, 15, 25]), [0.2, 0.1, 0.2]);
        assert_no_clicks(&project);

        // From the joint on, before it and over it.
        for (from, to) in [(20, 30), (5, 10), (8, 22), (10, 20)] {
            let tenth = SECOND / 10;
            for take in [1, 2] {
                use_take(&mut project, take, from * tenth, to * tenth);
                assert_no_clicks(&project);
            }
        }
    }

    #[test]
    fn choosing_everything_again_leaves_one_whole_clip() {
        let mut project = recorded();
        let whole = project.audio_clips().next().unwrap().clone();
        use_take(&mut project, 1, SECOND, 2 * SECOND);
        use_take(&mut project, 1, 3 * SECOND, 4 * SECOND);
        assert_eq!(project.audio_clips().count(), 4);
        use_take(&mut project, 2, SECOND, 2 * SECOND);
        use_take(&mut project, 2, 0, 4 * SECOND);
        let [clip] = project.tracks[0].audio_clips() else {
            panic!("{:?}", project.tracks[0].audio_clips());
        };
        assert_eq!(clip.source, whole.source);
        assert_eq!(
            (clip.timeline_start, clip.source_start, clip.length),
            (whole.timeline_start, whole.source_start, whole.length)
        );
    }

    #[test]
    fn a_divided_clip_can_change_only_one_half() {
        let mut project = recorded();
        let clip = project.audio_clips().next().unwrap().id;
        crate::model::edit::clips::split(&mut project, clip, 2 * SECOND).unwrap();
        let mut other = project.clone();
        use_take(&mut project, 1, 0, 2 * SECOND);
        assert_eq!(at(&project, &[10, 30]), [0.1, 0.2]);
        assert_no_clicks(&project);
        use_take(&mut other, 1, 2 * SECOND, 4 * SECOND);
        assert_eq!(at(&other, &[10, 30]), [0.2, 0.1]);
        assert_no_clicks(&other);
    }

    #[test]
    fn a_take_only_sounds_where_it_was_sung() {
        let mut project = recorded();
        record(&mut project, &sources(), 1, sung("three", SECOND, SECOND)).unwrap();
        let before = project.clone();
        let missing = choose(&mut project, &sources(), 1, 3, 3 * SECOND, 4 * SECOND);
        assert_eq!(missing, Err(Error::TakeNotThere));
        let unknown = choose(&mut project, &sources(), 1, 9, 0, SECOND);
        assert_eq!(unknown, Err(Error::UnknownTake));
        assert_eq!(project, before);
    }

    #[test]
    fn forgetting_a_take_does_not_change_what_is_heard() {
        let mut project = recorded();
        let before = heard(&project);
        delete(&mut project, 1, 2).unwrap();
        assert_eq!(takes(&project).len(), 1);
        assert_eq!(heard(&project), before);
    }

    #[test]
    fn the_track_is_silent_from_where_it_is_recorded() {
        let mut project = recorded();
        silence_from(&mut project, 1, 2 * SECOND).unwrap();
        assert_eq!(at(&project, &[10, 19, 21, 30]), [0.2, 0.2, 0.0, 0.0]);
    }
}
