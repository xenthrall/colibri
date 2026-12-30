//! A change to a song that already exists. It only says what is different, so
//! whatever it does not name stays exactly as it was.

use std::collections::BTreeSet;

use colibri_audio::model::composer::Composer;
use colibri_audio::model::edit::{Edit, MAX_VOLUME_DB, MIN_VOLUME_DB};
use colibri_audio::model::effects::Send;
use colibri_audio::model::instrument::{DrumKit, Instrument};
use colibri_audio::model::key::Key;
use colibri_audio::model::notation;
use colibri_audio::model::pattern::{Pattern as SongPattern, PatternId, PatternKind};
use colibri_audio::model::project::{PatternClip, Project, Track, TrackContent, TrackId};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::Error;
use crate::score::{pattern_names, track_names};
use crate::written::{
    self, MAX_BARS, Pattern, Sound, TRACKS_AS_TEXT, Written, WrittenKey, Wrong, add_pattern,
    add_track, note, unwrapped,
};

#[derive(Clone, Deserialize)]
pub struct Change {
    /// What it does, for the user.
    summary: String,
    bpm: Option<u32>,
    key: Option<WrittenKey>,
    /// Semitones that everything that is not a recording goes up or down.
    transpose: Option<i8>,
    #[serde(default)]
    tracks: Vec<TrackChange>,
    /// The song that the model read.
    #[serde(skip)]
    song: Option<Project>,
    /// That song, already changed.
    #[serde(skip)]
    changed: Option<Project>,
}

#[derive(Clone, Deserialize)]
struct TrackChange {
    name: String,
    new_name: Option<String>,
    #[serde(default)]
    remove: bool,
    instrument: Option<String>,
    /// How much it goes up, or down.
    volume_change_db: Option<f32>,
    pan: Option<f32>,
    echo: Option<f32>,
    reverb: Option<f32>,
    #[serde(default)]
    patterns: Vec<Pattern>,
    #[serde(default)]
    place: Vec<Place>,
}

/// What is heard in some bars, instead of what there was.
#[derive(Clone, Deserialize)]
struct Place {
    /// Without one, silence.
    pattern: Option<String>,
    bar: u64,
    bars: u64,
}

pub fn schema() -> Value {
    let text = json!({"type": "string"});
    let amount = json!({"type": "number", "minimum": 0, "maximum": 1});
    json!({
        "type": "object",
        "required": ["summary", "tracks"],
        "properties": {
            "summary": {"type": "string", "description": "One or two short sentences for the user, in the language of the request"},
            "bpm": {"type": "integer", "minimum": 40, "maximum": 220},
            "key": written::key_schema(),
            "transpose": {"type": "integer", "minimum": -12, "maximum": 12, "description": "Semitones for the whole song"},
            "tracks": {"type": "array", "items": {
                "type": "object",
                "required": ["name"],
                "properties": {
                    "name": {"type": "string", "description": "The track to change, or a new one"},
                    "new_name": text,
                    "remove": {"type": "boolean"},
                    "instrument": written::instrument_schema(),
                    "volume_change_db": {"type": "number", "minimum": -24, "maximum": 24, "description": "Negative to make it quieter"},
                    "pan": {"type": "number", "minimum": -1, "maximum": 1},
                    "echo": amount,
                    "reverb": amount,
                    "patterns": {"type": "array", "items": {
                        "type": "object",
                        "required": ["name"],
                        "properties": {
                            "name": text,
                            "notes": {"type": "string", "description": "A melody: piano, guitar and synth"},
                            "velocity": {"type": "integer", "minimum": 40, "maximum": 120, "description": "Only to change how strong all its notes are"},
                            "chords": {"type": "string", "description": "Strummed chords, instead of notes"},
                            "strokes": text,
                            "drums": written::drums_schema()
                        }
                    }},
                    "place": {"type": "array", "items": {
                        "type": "object",
                        "required": ["bar", "bars"],
                        "properties": {
                            "pattern": {"type": "string", "description": "Without it, silence"},
                            "bar": {"type": "integer", "minimum": 1},
                            "bars": {"type": "integer", "minimum": 1}
                        }
                    }}
                }
            }}
        }
    })
}

/// What the user sees before hearing it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Summary {
    /// What the model says. It is not always what it did.
    pub text: String,
    /// What is really different. Without anything, the model only answers.
    pub differences: Vec<Difference>,
    /// Sample where the first one is heard.
    pub from: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Difference {
    Tempo {
        bpm: u32,
    },
    Key {
        key: Key,
    },
    NewTrack {
        track: String,
    },
    Removed {
        track: String,
    },
    Renamed {
        track: String,
        name: String,
    },
    Sound {
        track: String,
    },
    Volume {
        track: String,
        db: f32,
    },
    Pan {
        track: String,
    },
    Echo {
        track: String,
        more: bool,
    },
    Reverb {
        track: String,
        more: bool,
    },
    /// Something else is played in these bars, counted from 1: the first and the
    /// last one of each group.
    Notes {
        track: String,
        bars: Vec<(u64, u64)>,
    },
}

impl Change {
    /// Accepts what the model sent only if all of it can be done. With `only`,
    /// in no other track.
    pub fn read(
        arguments: &Value,
        song: &Project,
        only: Option<TrackId>,
    ) -> Result<Self, Vec<String>> {
        let mut arguments = unwrapped(arguments);
        if arguments["tracks"].is_string() {
            return Err(vec![TRACKS_AS_TEXT.into()]);
        }
        let tracks = arguments.get_mut("tracks").and_then(Value::as_array_mut);
        tracks.into_iter().flatten().for_each(take_places_out);
        let mut change: Self = serde_json::from_value(arguments)
            .map_err(|error| vec![format!("invalid arguments: {:.300}", error.to_string())])?;
        let mut problems = Vec::new();
        if let Some(only) = only {
            change.check_only(song, only, &mut problems);
        }
        let mut composer = Composer::new(song.clone());
        change.try_to_write(&mut composer, &mut problems);
        let changed = composer.finish();
        if problems.is_empty() && change.changes() && differences(song, &changed).is_empty() {
            problems.push(
                "the song would stay exactly the same: look in `parts` if those tracks play in \
                 those bars. If there is nothing to change, send `tracks` empty and say why"
                    .into(),
            );
        }
        change.song = Some(song.clone());
        change.changed = Some(changed);
        match problems.is_empty() {
            true => Ok(change),
            false => Err(problems),
        }
    }

    fn check_only(&self, song: &Project, only: TrackId, problems: &mut Vec<String>) {
        let names = track_names(song);
        let Some((_, name)) = names.iter().find(|(id, _)| *id == only) else {
            return;
        };
        let others = self.tracks.iter().any(|track| track.name != *name);
        if others || self.bpm.is_some() || self.key.is_some() || self.transpose.is_some() {
            problems.push(format!("only the track «{name}» can be changed"));
        }
    }

    pub fn changes(&self) -> bool {
        !self.tracks.is_empty()
            || self.bpm.is_some()
            || self.key.is_some()
            || self.transpose.is_some()
    }

    /// Changes the song, unless what it was written for is no longer there.
    pub fn write(&self, song: &mut Composer) -> Result<(), Error> {
        let mut problems = Vec::new();
        let read = self.song.as_ref().ok_or(Error::SongChanged)?;
        if !self.is_for(read, song.project()) {
            return Err(Error::SongChanged);
        }
        self.try_to_write(song, &mut problems);
        match problems.is_empty() {
            true => Ok(()),
            false => Err(Error::SongChanged),
        }
    }

    /// Whether the tracks that it changes play the same in both songs. Their
    /// settings can be others: they are not lost.
    fn is_for(&self, read: &Project, now: &Project) -> bool {
        read.tempo.ticks_per_bar() == now.tempo.ticks_per_bar()
            && self.tracks.iter().all(|change| {
                match (find(read, &change.name), find(now, &change.name)) {
                    (Some(read_track), Some(track)) => {
                        read_track.id == track.id && played(read, read_track) == played(now, track)
                    }
                    (read_track, track) => read_track.is_none() && track.is_none(),
                }
            })
    }

    fn try_to_write(&self, song: &mut Composer, problems: &mut Vec<String>) {
        if let Some(bpm) = self.bpm {
            let centi_bpm = bpm.saturating_mul(100);
            let done = song.edit(Edit::SetBpm { centi_bpm });
            note(problems, "bpm", done.map_err(Into::into));
        }
        if let Some(key) = &self.key {
            let done = key.key().and_then(|key| {
                song.edit(Edit::SetKey { key: Some(key) })?;
                Ok(())
            });
            note(problems, "key", done);
        }
        if let Some(semitones) = self.transpose {
            let done = song.transpose(semitones);
            note(problems, "transpose", done.map_err(Into::into));
        }
        // Removing or renaming a track cannot change how the others are called.
        let names = track_names(song.project());
        for track in &self.tracks {
            let id = names.iter().find(|(_, name)| *name == track.name);
            let place = format!("track «{}»", track.name);
            match id {
                Some((id, _)) => change_track(song, *id, track, &place, problems),
                None => create_track(song, track, &place, problems),
            }
        }
    }

    /// What it really does, for the model to compare it with the request.
    pub fn effect(&self, request: &str) -> String {
        if !self.changes() {
            return "This changes nothing in the song. If the request was a question, or it cannot \
                    be done, answer only: ok. If `summary` says that something changed, call \
                    change_song again with those changes in `tracks`."
                .into();
        }
        let differences = json!(self.summary().differences);
        format!(
            "It can be done, and the author has not heard it yet. The request was:\n{request}\n\n\
             This is what changes in the song, with the bars where the notes are different:\n\
             {differences}\n\n\
             Look in `parts` for the bars that the request talks about. If other bars change too, \
             it is wrong: the usual reason is a pattern that is also heard in another part. Then \
             give the new pattern another name and `place` it only in the right bars. It is also \
             wrong if something is missing, or if `summary` is not in the language of the request. \
             To correct it, send the complete change again with change_song: it starts from the \
             original song. If everything is right, answer only: ok"
        )
    }

    pub fn summary(&self) -> Summary {
        let (differences, from) = match (&self.song, &self.changed) {
            (Some(before), Some(after)) => (
                differences(before, after),
                after.clock().samples(first_difference(before, after)),
            ),
            _ => (Vec::new(), 0),
        };
        Summary {
            text: self.summary.clone(),
            differences,
            from,
        }
    }
}

/// Some models say where a pattern goes inside it, and not next to it.
fn take_places_out(track: &mut Value) {
    let patterns = track.get_mut("patterns").and_then(Value::as_array_mut);
    let Some(patterns) = patterns else {
        return;
    };
    let mut places = Vec::new();
    patterns.retain_mut(|pattern| {
        let name = pattern["name"].clone();
        let Some(Value::Array(inside)) = pattern.as_object_mut().and_then(|p| p.remove("place"))
        else {
            return true;
        };
        places.extend(inside.into_iter().map(|mut place| {
            if place.is_object() && place["pattern"].is_null() {
                place["pattern"] = name.clone();
            }
            place
        }));
        // Only its name is left when the music was in another one.
        ["notes", "drums", "chords"]
            .iter()
            .any(|music| !pattern[*music].is_null())
    });
    if places.is_empty() {
        return;
    }
    match track.get_mut("place").and_then(Value::as_array_mut) {
        Some(place) => place.extend(places),
        None => track["place"] = places.into(),
    }
}

fn differences(before: &Project, after: &Project) -> Vec<Difference> {
    let mut found = Vec::new();
    if before.tempo != after.tempo {
        let bpm = (after.tempo.centi_bpm + 50) / 100;
        found.push(Difference::Tempo { bpm });
    }
    if let Some(key) = after.key.filter(|key| before.key != Some(*key)) {
        found.push(Difference::Key { key });
    }
    for old in &before.tracks {
        let track = old.name.clone();
        let Ok(new) = after.track(old.id) else {
            found.push(Difference::Removed { track });
            continue;
        };
        if new.name != old.name {
            let (track, name) = (track.clone(), new.name.clone());
            found.push(Difference::Renamed { track, name });
        }
        if sound(new) != sound(old) {
            let track = track.clone();
            found.push(Difference::Sound { track });
        }
        let bars = other_bars((before, old), (after, new));
        if !bars.is_empty() {
            let track = track.clone();
            found.push(Difference::Notes { track, bars });
        }
        let db = new.volume_db - old.volume_db;
        if db != 0.0 {
            let track = track.clone();
            found.push(Difference::Volume { track, db });
        }
        if new.pan != old.pan {
            let track = track.clone();
            found.push(Difference::Pan { track });
        }
        if new.effects.echo != old.effects.echo {
            let more = new.effects.echo > old.effects.echo;
            let track = track.clone();
            found.push(Difference::Echo { track, more });
        }
        if new.effects.reverb != old.effects.reverb {
            let more = new.effects.reverb > old.effects.reverb;
            found.push(Difference::Reverb { track, more });
        }
    }
    let new = after
        .tracks
        .iter()
        .filter(|new| before.track(new.id).is_err());
    found.extend(new.map(|new| Difference::NewTrack {
        track: new.name.clone(),
    }));
    found
}

fn sound(track: &Track) -> Option<String> {
    match &track.content {
        TrackContent::Instrument { instrument, .. } => Some(written::instrument_name(instrument)),
        TrackContent::Audio { .. } => None,
    }
}

/// The bars where a track does not play the same, from 1. The ones that are in a
/// row, or almost, go together: what a person calls a part.
fn other_bars(before: (&Project, &Track), after: (&Project, &Track)) -> Vec<(u64, u64)> {
    let bar = before.0.tempo.ticks_per_bar();
    let [old, new] = [before, after].map(|(song, track)| heard_notes(song, track));
    let mut groups: Vec<(u64, u64)> = Vec::new();
    for note in old.symmetric_difference(&new) {
        let number = note.0 / bar + 1;
        match groups.last_mut() {
            Some((_, last)) if number <= *last + 2 => *last = number,
            _ => groups.push((number, number)),
        }
    }
    groups
}

/// Everything that a track plays: when, how long, which note and how strong.
/// Chords count as another note.
fn heard_notes(song: &Project, track: &Track) -> BTreeSet<(u64, u64, String)> {
    let mut heard = BTreeSet::new();
    for clip in track.pattern_clips() {
        let Ok(pattern) = song.pattern(clip.pattern) else {
            continue;
        };
        let notes = pattern.notes.iter().map(|note| {
            let played = format!("{} {} {}", note.pitch, note.velocity, pattern.swing);
            (note.start, note.length, played)
        });
        let strumming = pattern.strumming.iter().flat_map(|strumming| {
            let hand = notation::write_strokes(&strumming.strokes);
            let chords = strumming.chords.iter();
            chords.map(move |placed| (placed.start, 0, format!("{:?} {hand}", placed.chord)))
        });
        let length = pattern.length(song.tempo).max(1);
        for (start, long, played) in notes.chain(strumming) {
            // Each time that it is repeated inside the clip.
            let times = (clip.offset / length)..=((clip.offset + clip.length) / length);
            let starts = times.map(|time| time * length + start);
            let inside = clip.offset..clip.offset + clip.length;
            let starts = starts.filter(|start| inside.contains(start));
            heard.extend(starts.map(|at| (clip.start + at - clip.offset, long, played.clone())));
        }
    }
    heard
}

/// The tick from which it is worth listening.
fn first_difference(before: &Project, after: &Project) -> u64 {
    let bar = before.tempo.ticks_per_bar();
    let start = |track: &Track| track.pattern_clips().iter().map(|clip| clip.start).min();
    let new = after.tracks.iter().filter_map(|new| {
        let Ok(old) = before.track(new.id) else {
            return start(new);
        };
        if let Some((from, _)) = other_bars((before, old), (after, new)).first() {
            return Some((from - 1) * bar);
        }
        // How it sounds is heard as soon as it plays.
        if new == old { None } else { start(new) }
    });
    let removed = before
        .tracks
        .iter()
        .filter(|old| after.track(old.id).is_err());
    let removed = removed.filter_map(start);
    match before.tempo == after.tempo {
        true => new.chain(removed).min().unwrap_or(0),
        false => 0,
    }
}

fn find<'a>(song: &'a Project, name: &str) -> Option<&'a Track> {
    let names = track_names(song);
    let (id, _) = names.iter().find(|(_, known)| known == name)?;
    song.track(*id).ok()
}

/// Its clips and what is in them.
fn played<'a>(song: &'a Project, track: &'a Track) -> (&'a [PatternClip], Vec<&'a SongPattern>) {
    let patterns = pattern_names(song, track).into_iter();
    let patterns = patterns.filter_map(|(id, _)| song.pattern(id).ok());
    (track.pattern_clips(), patterns.collect())
}

fn create_track(
    song: &mut Composer,
    change: &TrackChange,
    place: &str,
    problems: &mut Vec<String>,
) {
    let Some(instrument) = change.instrument.as_deref().filter(|_| !change.remove) else {
        let names = track_names(song.project()).into_iter();
        let names: Vec<_> = names.map(|(_, name)| format!("«{name}»")).collect();
        problems.push(format!(
            "{place}: there is no such track, and a new one needs `instrument`. The tracks are {}",
            names.join(", ")
        ));
        return;
    };
    let sound = Sound {
        name: &change.name,
        instrument,
        volume_db: -8.0 + change.volume_change_db.unwrap_or(0.0),
        pan: change.pan.unwrap_or(0.0),
        echo: change.echo.unwrap_or(0.0),
        reverb: change.reverb.unwrap_or(0.15),
    };
    if change.place.is_empty() {
        problems.push(format!("{place}: without `place` it is never heard"));
    }
    if let Some(id) = note(problems, place, add_track(song, &sound)) {
        write_music(song, id, change, place, problems);
    }
}

fn change_track(
    song: &mut Composer,
    id: TrackId,
    change: &TrackChange,
    place: &str,
    problems: &mut Vec<String>,
) {
    if change.remove {
        note(problems, place, remove_track(song, id));
        return;
    }
    if let Some(name) = &change.instrument {
        note(problems, place, change_instrument(song, id, name));
    }
    let volume = song
        .project()
        .track(id)
        .map_or(0.0, |track| track.volume_db);
    let settings = [
        change
            .new_name
            .clone()
            .map(|name| Edit::RenameTrack { track: id, name }),
        change.volume_change_db.map(|db| {
            let db = (volume + db).clamp(MIN_VOLUME_DB, MAX_VOLUME_DB);
            Edit::SetVolume { track: id, db }
        }),
        change.pan.map(|pan| Edit::SetPan { track: id, pan }),
        change.echo.map(|amount| Edit::SetSend {
            track: id,
            send: Send::Echo,
            amount,
        }),
        change.reverb.map(|amount| Edit::SetSend {
            track: id,
            send: Send::Reverb,
            amount,
        }),
    ];
    for edit in settings.into_iter().flatten() {
        note(problems, place, song.edit(edit).map_err(Into::into));
    }
    write_music(song, id, change, place, problems);
}

fn remove_track(song: &mut Composer, id: TrackId) -> Written<()> {
    if song.project().track(id)?.recordings().next().is_some() {
        return Err("it has recordings of the user, and cannot be removed".into());
    }
    Ok(song.edit(Edit::DeleteTrack { track: id })?)
}

fn change_instrument(song: &mut Composer, id: TrackId, name: &str) -> Written<()> {
    let TrackContent::Instrument { instrument, .. } = &song.project().track(id)?.content else {
        return Err("it is a recording, and has no instrument".into());
    };
    // Asking for the one it has does not take away what the user adjusted.
    if written::instrument_name(instrument) == name {
        return Ok(());
    }
    let new = match (written::instrument(name)?, instrument) {
        (Instrument::Drums(new), Instrument::Drums(kit)) => Instrument::Drums(DrumKit {
            preset: new.preset,
            ..kit.clone()
        }),
        (new, _) => new,
    };
    song.set_instrument(id, new)
        .map_err(|_| Wrong("drums and the other instruments need different tracks".into()))
}

fn write_music(
    song: &mut Composer,
    id: TrackId,
    change: &TrackChange,
    place: &str,
    problems: &mut Vec<String>,
) {
    if change.patterns.is_empty() && change.place.is_empty() {
        return;
    }
    let Ok(track) = song.project().track(id) else {
        return;
    };
    let TrackContent::Instrument { instrument, .. } = &track.content else {
        problems.push(format!(
            "{place}: it is a recording: only its volume, pan, echo, reverb and name can change"
        ));
        return;
    };
    let drums = instrument.plays(PatternKind::Drums);
    let mut patterns = pattern_names(song.project(), track);
    for pattern in &change.patterns {
        let place = format!("{place}, pattern «{}»", pattern.name);
        let old = patterns.iter().find(|(_, name)| *name == pattern.name);
        let old = old.map(|(old, _)| *old);
        let written = write_pattern(song, id, drums, pattern, old);
        if let Some(written) = note(problems, &place, written) {
            patterns.retain(|(_, name)| *name != pattern.name);
            patterns.push((written, pattern.name.clone()));
        }
    }
    let end = |place: &Place| place.bar.saturating_add(place.bars);
    for bars in &change.place {
        let place = format!("{place}, place at bar {}", bars.bar);
        if bars.bar == 0 || bars.bars == 0 || end(bars) > MAX_BARS {
            problems.push(format!("{place}: it must be from bar 1 to {MAX_BARS}"));
            continue;
        }
        let known = |name: &String| patterns.iter().find(|(_, known)| known == name);
        let pattern = match bars.pattern.as_ref().map(|name| (name, known(name))) {
            None => None,
            Some((_, Some((pattern, _)))) => Some(*pattern),
            Some((name, None)) => {
                // If it is one that could not be read, that was already said.
                if change.patterns.iter().all(|pattern| pattern.name != *name) {
                    problems.push(format!(
                        "{place}: there is no pattern «{name}» in this track"
                    ));
                }
                continue;
            }
        };
        note(problems, &place, put(song, id, pattern, bars));
    }
}

/// Writes a pattern, in the place of the one with its name if there is one.
fn write_pattern(
    song: &mut Composer,
    track: TrackId,
    drums: bool,
    pattern: &Pattern,
    old: Option<PatternId>,
) -> Written<PatternId> {
    let Some(old) = old else {
        return add_pattern(song, drums, pattern);
    };
    let from = song.project().pattern(old)?.clone();
    let mut pattern = pattern.clone();
    if let (None, Some(strumming)) = (&pattern.strokes, &from.strumming) {
        pattern.strokes = Some(notation::write_strokes(&strumming.strokes));
    }
    let new = add_pattern(song, drums, &pattern)?;
    song.keep_feel(new, &from, pattern.velocity.is_none())?;
    song.replace_pattern(track, old, new)?;
    // The new one stays if other tracks use the old one.
    Ok(song.project().pattern(new).map_or(old, |new| new.id))
}

fn put(
    song: &mut Composer,
    track: TrackId,
    pattern: Option<PatternId>,
    Place { bar, bars, .. }: &Place,
) -> Written<()> {
    song.clear(track, *bar, *bars)?;
    if let Some(pattern) = pattern {
        song.repeat(track, pattern, *bar, *bars)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const BAR: u64 = 3_840;

    /// A bass and a rhythm during eight bars, and a track of the voice.
    fn song() -> Project {
        let base = json!({
            "title": "Lluvia", "bpm": 80, "beats_per_bar": 4,
            "key": {"root": "A", "scale": "minor"},
            "tracks": [
                {
                    "name": "Bajo", "instrument": "synth.bass", "volume_db": -6, "pan": 0,
                    "echo": 0, "reverb": 0.1,
                    "patterns": [{"name": "a", "notes": "A1:8 E2:8"}],
                    "clips": [{"pattern": "a", "bar": 1, "bars": 8}]
                },
                {
                    "name": "Ritmo", "instrument": "drums.rock", "volume_db": -6, "pan": 0,
                    "echo": 0, "reverb": 0,
                    "patterns": [{"name": "b", "drums": {"swing": 20, "rows": [
                        {"sound": "kick", "steps": "X... .... x... ...2"}
                    ]}}],
                    "clips": [{"pattern": "b", "bar": 1, "bars": 8}]
                }
            ]
        });
        let mut song = Project::new("Prueba".into(), 48_000);
        song.add_track("Voz".into());
        let base = crate::base::Base::read(&base, &song).unwrap();
        let mut composer = Composer::new(song);
        base.write(&mut composer).unwrap();
        composer.finish()
    }

    fn changed(song: &Project, tracks: Value) -> Project {
        let arguments = json!({"summary": "Listo", "tracks": tracks});
        let change = Change::read(&arguments, song, None);
        let change = change.unwrap_or_else(|problems| panic!("{problems:?}"));
        let mut composer = Composer::new(song.clone());
        change.write(&mut composer).unwrap();
        composer.finish()
    }

    fn problems(song: &Project, tracks: Value, only: Option<TrackId>) -> String {
        let arguments = json!({"summary": "Listo", "tracks": tracks});
        let problems = Change::read(&arguments, song, only).err();
        problems.unwrap_or_default().join("\n")
    }

    fn places(song: &Project, track: usize) -> Vec<(u64, u64, PatternId)> {
        let mut clips = song.tracks[track].pattern_clips().to_vec();
        clips.sort_by_key(|clip| clip.start);
        let places = clips
            .iter()
            .map(|c| (c.start / BAR, c.end() / BAR, c.pattern));
        places.collect()
    }

    #[test]
    fn some_bars_change_and_everything_else_stays() {
        let before = song();
        let after = changed(
            &before,
            json!([{
                "name": "Bajo",
                "patterns": [{"name": "coro", "notes": "A1:16"}],
                "place": [{"pattern": "coro", "bar": 3, "bars": 2}, {"bar": 8, "bars": 1}]
            }]),
        );
        let track = "Bajo".into();
        let expected = [Difference::Notes {
            track,
            bars: vec![(3, 4), (8, 8)],
        }];
        assert_eq!(differences(&before, &after), expected);
        assert_eq!(first_difference(&before, &after), 2 * BAR);
        let old = before.tracks[1].pattern_clips()[0].pattern;
        let new = after.patterns.iter().find(|p| p.name == "coro").unwrap().id;
        assert_eq!(places(&after, 1), [(0, 2, old), (2, 4, new), (4, 7, old)]);
        assert_eq!(after.pattern(old), before.pattern(old));
        assert_eq!(
            (&after.tracks[0], &after.tracks[2]),
            (&before.tracks[0], &before.tracks[2])
        );
        assert_eq!((after.tempo, after.key), (before.tempo, before.key));
    }

    #[test]
    fn a_place_can_come_inside_its_pattern() {
        let before = song();
        let inside = json!([{"name": "Bajo", "patterns": [
            {"name": "coro", "notes": "A1:16"},
            {"name": "coro", "place": [{"bar": 3, "bars": 2}]}
        ]}]);
        let beside = json!([{
            "name": "Bajo",
            "patterns": [{"name": "coro", "notes": "A1:16"}],
            "place": [{"pattern": "coro", "bar": 3, "bars": 2}]
        }]);
        assert_eq!(changed(&before, inside), changed(&before, beside));
    }

    #[test]
    fn a_pattern_with_the_same_name_changes_wherever_it_is_heard() {
        let before = song();
        let patterns = json!([{"name": "a", "notes": "A1:16"}]);
        let after = changed(&before, json!([{"name": "Bajo", "patterns": patterns}]));
        assert_eq!(places(&after, 1), places(&before, 1));
        assert_eq!(after.patterns.len(), before.patterns.len());
        assert_eq!(
            after.pattern(places(&after, 1)[0].2).unwrap().notes.len(),
            1
        );
    }

    #[test]
    fn what_the_model_reads_can_be_sent_back() {
        let song = song();
        let written = crate::score::describe(&song);
        assert_eq!(written["tracks"][1]["patterns"][0]["notes"], "A1:8 E2:8");
        assert_eq!(written["tracks"][2]["instrument"], "drums.rock");
        let parts = json!([{"bars": "1-8", "playing": ["Bajo: a", "Ritmo: b"]}]);
        assert_eq!(written["parts"], parts);
        for track in [1, 2] {
            let name = &written["tracks"][track]["name"];
            let patterns = &written["tracks"][track]["patterns"];
            let same = json!([{"name": name, "patterns": patterns}]);
            assert!(problems(&song, same, None).contains("exactly the same"));
        }
    }

    #[test]
    fn a_track_changes_its_sound_its_name_or_disappears() {
        let song = song();
        let after = changed(
            &song,
            json!([
                {"name": "Bajo", "instrument": "guitar.nylon", "new_name": "Guitarra"},
                {"name": "Ritmo", "instrument": "drums.jazz", "volume_change_db": -3}
            ]),
        );
        assert_eq!(after.tracks[1].name, "Guitarra");
        assert_eq!(places(&after, 1), places(&song, 1));
        assert_eq!(after.tracks[2].volume_db, -9.0);
        let (bass, drums) = ("Bajo".to_owned(), "Ritmo".to_owned());
        let expected = [
            Difference::Renamed {
                track: bass.clone(),
                name: "Guitarra".into(),
            },
            Difference::Sound { track: bass },
            Difference::Sound {
                track: drums.clone(),
            },
            Difference::Volume {
                track: drums,
                db: -3.0,
            },
        ];
        assert_eq!(differences(&song, &after), expected);

        let after = changed(&song, json!([{"name": "Ritmo", "remove": true}]));
        assert_eq!(after.tracks.len(), 2);
        let after = changed(
            &song,
            json!([{
                "name": "Pad", "instrument": "synth.pad",
                "patterns": [{"name": "p", "chords": "Am:16", "strokes": "D..............."}],
                "place": [{"pattern": "p", "bar": 5, "bars": 4}]
            }]),
        );
        assert_eq!(places(&after, 3)[0].0, 4);
    }

    #[test]
    fn what_cannot_be_done_is_said() {
        let song = song();
        let volume = |name: &str| json!([{"name": name, "volume_change_db": -3}]);
        assert!(problems(&song, volume("Piano"), None).contains("«Voz», «Bajo», «Ritmo»"));
        let bass = Some(song.tracks[1].id);
        assert_eq!(problems(&song, volume("Bajo"), bass), "");
        assert!(problems(&song, volume("Ritmo"), bass).contains("only the track «Bajo»"));
        for (track, expected) in [
            (
                json!({"name": "Voz", "patterns": [{"name": "a", "notes": "A3:16"}]}),
                "recording",
            ),
            (
                json!({"name": "Bajo", "instrument": "drums.rock"}),
                "different tracks",
            ),
            (
                json!({"name": "Bajo", "place": [{"pattern": "z", "bar": 1, "bars": 1}]}),
                "«z»",
            ),
            (
                json!({"name": "Bajo", "place": [{"pattern": "a", "bar": 0, "bars": 1}]}),
                "bar 1",
            ),
        ] {
            let said = problems(&song, json!([track]), None);
            assert!(said.contains(expected), "{said}");
        }
    }

    #[test]
    fn the_whole_song_goes_down() {
        let song = song();
        let arguments = json!({"summary": "Listo", "transpose": -2});
        let change = Change::read(&arguments, &song, None).unwrap();
        let mut composer = Composer::new(song.clone());
        change.write(&mut composer).unwrap();
        let after = composer.finish();
        assert_eq!(after.key.map(|key| key.root), Some(7));
        let first = |song: &Project| song.patterns[0].notes[0].pitch;
        assert_eq!(first(&after), first(&song) - 2);
        assert_eq!(after.patterns[1], song.patterns[1]);
    }

    #[test]
    fn a_change_is_only_for_the_song_that_was_read() {
        let song = song();
        let arguments = json!({"summary": "Listo", "tracks": [{
            "name": "Bajo", "place": [{"bar": 5, "bars": 2}]
        }]});
        let change = Change::read(&arguments, &song, None).unwrap();
        let summary = change.summary();
        assert_eq!(summary.from, song.clock().samples(4 * BAR));

        // Another track, or its volume, can have changed meanwhile.
        let mut composer = Composer::new(song.clone());
        let track = song.tracks[1].id;
        composer.edit(Edit::SetVolume { track, db: -20.0 }).unwrap();
        composer
            .edit(Edit::DeleteTrack {
                track: song.tracks[2].id,
            })
            .unwrap();
        change.write(&mut composer).unwrap();

        let mut composer = Composer::new(song.clone());
        composer.clear(track, 1, 1).unwrap();
        assert_eq!(change.write(&mut composer), Err(Error::SongChanged));
        let mut other = Composer::new(Project::new("Otra".into(), 48_000));
        assert_eq!(change.write(&mut other), Err(Error::SongChanged));
    }

    #[test]
    fn the_model_can_only_answer() {
        let arguments = json!({"summary": "No puedo oír tu voz"});
        let change = Change::read(&arguments, &song(), None).unwrap();
        assert_eq!(change.summary().differences, []);
    }
}
