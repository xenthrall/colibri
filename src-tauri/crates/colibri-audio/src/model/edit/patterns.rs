//! Patterns, their clips and the instruments that play them. Everything in
//! ticks.

use std::collections::BTreeMap;

use serde::Deserialize;

use super::Step;
use crate::model::guitar::{Guitar, GuitarPreset};
use crate::model::instrument::{DrumKit, Instrument};
use crate::model::pattern::{ExamplePattern, Note, Pattern, PatternId, PatternKind};
use crate::model::piano::{Piano, PianoPreset};
use crate::model::project::{ClipId, PatternClip, Project, TrackId};
use crate::model::strumming::Strumming;
use crate::model::synth::{Synth, SynthPreset};
use crate::model::tempo::TICKS_PER_STEP;
use crate::{Error, Result};

/// A pattern clip always has room for at least one step.
const MIN_LENGTH: u64 = TICKS_PER_STEP;

/// What a new instrument track plays.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum NewInstrument {
    Drums,
    Synth,
    Piano,
    Guitar,
    /// The same guitar, ready to write chords instead of a melody.
    Chords,
}

impl NewInstrument {
    fn instrument(self) -> Instrument {
        match self {
            NewInstrument::Drums => Instrument::Drums(DrumKit::default()),
            NewInstrument::Synth => Instrument::Synth(SynthPreset::ElectricPiano.synth()),
            NewInstrument::Piano => Instrument::Piano(PianoPreset::Concert.piano()),
            NewInstrument::Guitar | NewInstrument::Chords => {
                Instrument::Guitar(GuitarPreset::Steel.guitar())
            }
        }
    }

    fn pattern_kind(self) -> PatternKind {
        match self {
            NewInstrument::Drums => PatternKind::Drums,
            NewInstrument::Chords => PatternKind::Chords,
            _ => PatternKind::Melody,
        }
    }
}

pub fn add_track(project: &mut Project, new: NewInstrument, name: String, pattern: String) {
    project.add_instrument_track(name, new.instrument());
    let kind = new.pattern_kind();
    let has_one = project.patterns.iter().any(|other| other.kind == kind);
    if kind != PatternKind::Drums || !has_one {
        add(project, kind, pattern);
    }
}

/// `notes` say their place in the song.
pub fn add_piano_notes(
    project: &mut Project,
    name: String,
    pattern_name: &str,
    notes: &[Note],
) -> Result<()> {
    /// The longest pattern.
    const BARS: u64 = 8;
    let first = notes.iter().map(|note| note.start).min();
    let bar = project.tempo.ticks_per_bar();
    let first = first.ok_or(Error::NoNotes)? / bar * bar;
    let mut parts: BTreeMap<u64, Vec<Note>> = BTreeMap::new();
    for &note in notes {
        let part = (note.start - first) / (BARS * bar);
        parts.entry(part).or_default().push(note);
    }

    let track = project.add_instrument_track(name, NewInstrument::Piano.instrument());
    for ((part, mut notes), number) in parts.into_iter().zip(1..) {
        let start = first + part * BARS * bar;
        for note in &mut notes {
            note.start -= start;
        }
        let last = notes.iter().map(|note| note.start).max().unwrap_or(0);
        let bars = (last / bar + 1).next_power_of_two();
        let length = bars * bar;
        for note in &mut notes {
            note.length = note.length.min(length - note.start);
        }

        let pattern = project.next_pattern_id();
        add(
            project,
            PatternKind::Melody,
            format!("{pattern_name} {number}"),
        );
        let written = project.pattern_mut(pattern)?;
        written.bars = bars as u32;
        written.set_notes(&notes)?;
        let clip = PatternClip {
            id: project.next_clip_id(),
            pattern,
            start,
            offset: 0,
            length,
        };
        project.track_mut(track)?.pattern_clips_mut()?.push(clip);
    }
    Ok(())
}

pub fn add(project: &mut Project, kind: PatternKind, name: String) {
    let id = project.next_pattern_id();
    project.patterns.push(Pattern::new(id, name, kind));
}

pub fn add_example(project: &mut Project, example: ExamplePattern, name: String) {
    let id = project.next_pattern_id();
    project.patterns.push(example.create(id, name));
}

pub fn duplicate(project: &mut Project, id: PatternId, name: String) -> Result<()> {
    let original = project.pattern(id)?.clone();
    let copy = Pattern {
        id: project.next_pattern_id(),
        name,
        ..original
    };
    // Next to the original, where it is easy to find.
    let index = project.patterns.iter().position(|other| other.id == id);
    let index = index.map_or(project.patterns.len(), |index| index + 1);
    project.patterns.insert(index, copy);
    Ok(())
}

pub fn delete(project: &mut Project, id: PatternId) -> Result<()> {
    project.pattern(id)?;
    project.patterns.retain(|pattern| pattern.id != id);
    for track in &mut project.tracks {
        if let Ok(clips) = track.pattern_clips_mut() {
            clips.retain(|clip| clip.pattern != id);
        }
    }
    Ok(())
}

pub fn set_steps(project: &mut Project, id: PatternId, steps: &[Step]) -> Result<()> {
    let tempo = project.tempo;
    let pattern = project.pattern_mut(id)?;
    if pattern.kind != PatternKind::Drums {
        return Err(Error::StepsNeedDrums);
    }
    let count = pattern.length(tempo) / TICKS_PER_STEP;
    for step in steps {
        if u64::from(step.step) >= count {
            return Err(Error::StepOutside);
        }
        pattern.set_roll(step.sound, step.step, step.velocity, step.hits);
    }
    Ok(())
}

pub fn set_notes(project: &mut Project, id: PatternId, notes: &[Note]) -> Result<()> {
    let pattern = project.pattern_mut(id)?;
    if pattern.kind != PatternKind::Melody {
        return Err(Error::NotesNeedMelody);
    }
    pattern.set_notes(notes)
}

pub fn set_strumming(project: &mut Project, id: PatternId, strumming: Strumming) -> Result<()> {
    let pattern = project.pattern_mut(id)?;
    if pattern.kind != PatternKind::Chords {
        return Err(Error::ChordsNeedTheirPattern);
    }
    pattern.strumming = Some(strumming.tidy()?);
    Ok(())
}

pub fn kit(project: &mut Project, track: TrackId) -> Result<&mut DrumKit> {
    match project.track_mut(track)?.instrument_mut()? {
        Instrument::Drums(kit) => Ok(kit),
        _ => Err(Error::NotDrums),
    }
}

pub fn synth(project: &mut Project, track: TrackId) -> Result<&mut Synth> {
    match project.track_mut(track)?.instrument_mut()? {
        Instrument::Synth(synth) => Ok(synth),
        _ => Err(Error::NotSynth),
    }
}

pub fn piano(project: &mut Project, track: TrackId) -> Result<&mut Piano> {
    match project.track_mut(track)?.instrument_mut()? {
        Instrument::Piano(piano) => Ok(piano),
        _ => Err(Error::NotPiano),
    }
}

pub fn guitar(project: &mut Project, track: TrackId) -> Result<&mut Guitar> {
    match project.track_mut(track)?.instrument_mut()? {
        Instrument::Guitar(guitar) => Ok(guitar),
        _ => Err(Error::NotGuitar),
    }
}

/// An instrument that plays melodies, whichever it is.
pub fn melodic(project: &mut Project, track: TrackId) -> Result<&mut Instrument> {
    match project.track_mut(track)?.instrument_mut()? {
        Instrument::Drums(_) => Err(Error::NotMelodic),
        instrument => Ok(instrument),
    }
}

pub fn find(project: &mut Project, id: ClipId) -> Result<&mut PatternClip> {
    list_with(project, id)?
        .iter_mut()
        .find(|clip| clip.id == id)
        .ok_or(Error::UnknownClip)
}

/// The clips of the track where a clip lives.
pub fn list_with(project: &mut Project, id: ClipId) -> Result<&mut Vec<PatternClip>> {
    project
        .tracks
        .iter_mut()
        .filter_map(|track| track.pattern_clips_mut().ok())
        .find(|clips| clips.iter().any(|clip| clip.id == id))
        .ok_or(Error::UnknownClip)
}

pub fn place(project: &mut Project, track: TrackId, pattern: PatternId, start: u64) -> Result<()> {
    project
        .track(track)?
        .check_plays(project.pattern(pattern)?.kind)?;
    let clip = PatternClip {
        id: project.next_clip_id(),
        pattern,
        start,
        offset: 0,
        length: project.pattern(pattern)?.length(project.tempo),
    };
    project.track_mut(track)?.pattern_clips_mut()?.push(clip);
    Ok(())
}

pub fn relocate(project: &mut Project, id: ClipId, track: TrackId, start: u64) -> Result<()> {
    let mut moved = find(project, id)?.clone();
    moved.start = start;
    // The destination is checked before taking the clip out of its track.
    project
        .track(track)?
        .check_plays(project.pattern(moved.pattern)?.kind)?;
    list_with(project, id)?.retain(|clip| clip.id != id);
    project.track_mut(track)?.pattern_clips_mut()?.push(moved);
    Ok(())
}

/// The notes stay in place. To the left there is always more pattern.
pub fn trim_start(project: &mut Project, id: ClipId, to: u64) -> Result<()> {
    let tempo = project.tempo;
    let pattern = find(project, id)?.pattern;
    let cycle = project.pattern(pattern)?.length(tempo);
    let clip = find(project, id)?;

    let end = clip.end();
    let to = to.min(end.saturating_sub(MIN_LENGTH));
    // Whole cycles are added first so the subtraction never goes below zero.
    let cycles = clip.start.div_ceil(cycle) * cycle;
    clip.offset = (clip.offset + cycles + to - clip.start) % cycle;
    clip.start = to;
    clip.length = end - to;
    Ok(())
}

/// Longer than the pattern means repeating it.
pub fn trim_end(project: &mut Project, id: ClipId, to: u64) -> Result<()> {
    let clip = find(project, id)?;
    clip.length = to.saturating_sub(clip.start).max(MIN_LENGTH);
    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::files::source::Sources;
    use crate::model::edit::{Edit, NewInstrument};
    use crate::model::project::Project;
    use crate::model::synth::SynthPreset;
    use crate::{Error, testing};

    const BAR: u64 = 3840;

    fn edited(edits: &[Edit]) -> Project {
        let mut project = testing::drum_project();
        for edit in edits {
            edit.apply(&mut project, &Sources::new()).unwrap();
        }
        project
    }

    #[test]
    fn a_stretched_clip_repeats_and_a_trimmed_one_stays_in_place() {
        let project = edited(&[
            Edit::TrimPatternEnd {
                clip: 1,
                to: 3 * BAR,
            },
            Edit::MovePatternClip {
                clip: 1,
                track: 1,
                start: BAR,
            },
            Edit::TrimPatternStart {
                clip: 1,
                to: BAR + 960,
            },
        ]);
        let clip = &project.tracks[0].pattern_clips()[0];
        assert_eq!((clip.start, clip.offset), (BAR + 960, 960));
        assert_eq!(clip.end(), 4 * BAR);

        // Pulling the edge to the left shows the end of the previous cycle.
        let project = edited(&[
            Edit::MovePatternClip {
                clip: 1,
                track: 1,
                start: BAR,
            },
            Edit::TrimPatternStart { clip: 1, to: 2880 },
        ]);
        let clip = &project.tracks[0].pattern_clips()[0];
        assert_eq!((clip.offset, clip.length), (2880, BAR + 960));
    }

    #[test]
    fn audio_and_patterns_never_share_a_track() {
        let mut project = testing::drum_project();
        project.add_track("Voz".into());
        let edit = Edit::MovePatternClip {
            clip: 1,
            track: 2,
            start: 0,
        };

        assert!(matches!(
            edit.apply(&mut project, &Sources::new()),
            Err(Error::TrackIsAudio | Error::TrackIsInstrument)
        ));
        assert_eq!(project.pattern_clips().count(), 1);
    }

    #[test]
    fn drums_and_melodies_never_share_an_instrument() {
        let mut project = edited(&[testing::new_track(NewInstrument::Synth)]);
        let melody = project.patterns[1].id;
        let before = project.clone();
        for edit in [
            Edit::MovePatternClip {
                clip: 1,
                track: 2,
                start: 0,
            },
            Edit::AddPatternClip {
                track: 1,
                pattern: melody,
                start: 0,
            },
            Edit::SetSynthPreset {
                track: 1,
                preset: SynthPreset::Bell,
            },
        ] {
            assert!(edit.apply(&mut project, &Sources::new()).is_err());
        }
        assert_eq!(project, before);
    }

    #[test]
    fn new_things_have_the_name_that_the_interface_gives() {
        let edit = |edit: serde_json::Value| -> Edit { serde_json::from_value(edit).unwrap() };
        let project = edited(&[
            edit(serde_json::json!({ "type": "addTrack", "name": " Track 2 " })),
            edit(serde_json::json!({
                "type": "addInstrumentTrack", "instrument": "chords",
                "name": "Guitar", "pattern": "Chords 2",
            })),
            edit(serde_json::json!({
                "type": "addExamplePattern", "example": "tomFill", "name": "Tom fill",
            })),
        ]);
        let tracks: Vec<_> = project.tracks.iter().map(|track| &track.name).collect();
        assert_eq!(tracks[1..], ["Track 2", "Guitar"]);
        let patterns: Vec<_> = project.patterns.iter().map(|one| &one.name).collect();
        assert_eq!(patterns[1..], ["Chords 2", "Tom fill"]);
        assert_eq!(
            project.patterns[1].kind,
            crate::model::pattern::PatternKind::Chords
        );

        let nameless = Edit::AddTrack { name: " ".into() };
        let mut same = project.clone();
        assert!(nameless.apply(&mut same, &Sources::new()).is_err());
        assert_eq!(same, project);
    }

    #[test]
    fn notes_only_go_in_melodies() {
        let mut project = edited(&[testing::new_track(NewInstrument::Synth)]);
        let notes = |pattern: u64| -> Edit {
            let note =
                serde_json::json!({ "start": 0, "length": 960, "pitch": 60, "velocity": 90 });
            let edit =
                serde_json::json!({ "type": "setNotes", "pattern": pattern, "notes": [note] });
            serde_json::from_value(edit).unwrap()
        };
        assert!(notes(1).apply(&mut project, &Sources::new()).is_err());
        notes(2).apply(&mut project, &Sources::new()).unwrap();
        assert_eq!(project.patterns[1].notes.len(), 1);
    }

    #[test]
    fn chords_go_in_their_own_patterns_and_in_any_melodic_track() {
        let mut project = edited(&[
            testing::new_track(NewInstrument::Chords),
            testing::new_track(NewInstrument::Synth),
        ]);
        let (chords, melody) = (project.patterns[1].id, project.patterns[2].id);
        let edit = |pattern: u64, root: u8| -> Edit {
            let chord = serde_json::json!({ "root": root, "kind": "minorSeventh" });
            let strumming = serde_json::json!({
                "chords": [{ "start": 960, "chord": chord }],
                "strokes": ["down", "rest", "muted"],
                "capo": 2,
            });
            let edit = serde_json::json!({
                "type": "setStrumming", "pattern": pattern, "strumming": strumming,
            });
            serde_json::from_value(edit).unwrap()
        };
        let before = project.clone();
        for wrong in [edit(1, 0), edit(melody, 0), edit(chords, 12)] {
            assert!(wrong.apply(&mut project, &Sources::new()).is_err());
        }
        assert_eq!(project, before);
        edit(chords, 9)
            .apply(&mut project, &Sources::new())
            .unwrap();
        assert_eq!(project.patterns[1].strumming.as_ref().unwrap().capo, 2);

        let place = |track| Edit::AddPatternClip {
            track,
            pattern: chords,
            start: 0,
        };
        assert!(place(1).apply(&mut project, &Sources::new()).is_err());
        place(2).apply(&mut project, &Sources::new()).unwrap();
        place(3).apply(&mut project, &Sources::new()).unwrap();
    }

    #[test]
    fn synth_settings_arrive_as_json_and_are_limited() {
        let mut project = edited(&[testing::new_track(NewInstrument::Synth)]);
        let mut synth = serde_json::to_value(SynthPreset::Pad.synth()).unwrap();
        synth["cutoff"] = 1e9.into();
        synth["volume"]["attack"] = 0.into();
        let edit = serde_json::json!({ "type": "setSynth", "track": 2, "synth": synth });
        let edit: Edit = serde_json::from_value(edit).unwrap();
        edit.apply(&mut project, &Sources::new()).unwrap();

        let synth = super::synth(&mut project, 2).unwrap();
        assert_eq!((synth.cutoff, synth.volume.attack), (16_000.0, 0.002));
        assert_eq!(synth.preset, SynthPreset::Pad);
    }

    #[test]
    fn deleting_a_pattern_takes_its_clips() {
        let project = edited(&[
            Edit::DuplicatePattern {
                pattern: 1,
                name: "Copia".into(),
            },
            Edit::AddPatternClip {
                track: 1,
                pattern: 2,
                start: BAR,
            },
            Edit::DeletePattern { pattern: 1 },
        ]);

        assert_eq!(project.patterns.len(), 1);
        assert_eq!(project.patterns[0].name, "Copia");
        assert_eq!(project.pattern_clips().count(), 1);
    }

    #[test]
    fn changing_the_tempo_moves_patterns_but_not_recordings() {
        let mut project = testing::project();
        let audio: Vec<_> = project.audio_clips().cloned().collect();
        for edit in [
            testing::new_track(NewInstrument::Drums),
            Edit::AddPatternClip {
                track: 3,
                pattern: 1,
                start: BAR,
            },
        ] {
            edit.apply(&mut project, &testing::sources()).unwrap();
        }
        let before = project.length();
        Edit::SetBpm { centi_bpm: 18_000 }
            .apply(&mut project, &testing::sources())
            .unwrap();

        assert_eq!(project.length() * 2, before);
        assert!(project.audio_clips().eq(audio.iter()));
    }

    #[test]
    fn a_roll_fills_one_step_and_is_replaced_whole() {
        let mut project = testing::drum_project();
        project.patterns[0].notes.clear();
        let mut set = |step, velocity, hits| {
            let sound = crate::model::instrument::DrumSound::ClosedHat;
            let steps = [super::Step {
                sound,
                step,
                velocity,
                hits,
            }];
            super::set_steps(&mut project, 1, &steps).unwrap();
            let starts = project.patterns[0].notes.iter().map(|note| note.start);
            starts.collect::<Vec<_>>()
        };
        assert_eq!(set(1, 90, 3), [240, 320, 400]);
        assert_eq!(set(2, 90, 1), [240, 320, 400, 480]);
        assert_eq!(set(1, 90, 2), [240, 360, 480]);
        assert_eq!(set(1, 0, 4), [480]);
        assert_eq!(set(3, 90, 200).len(), 5);
    }

    #[test]
    fn steps_outside_the_pattern_are_refused() {
        let edit: Edit = serde_json::from_str(
            r#"{"type":"setSteps","pattern":1,"steps":[{"sound":"openHat","step":16,"velocity":9,"hits":1}]}"#,
        )
        .unwrap();

        assert!(
            edit.apply(&mut testing::drum_project(), &Sources::new())
                .is_err()
        );
    }
}
