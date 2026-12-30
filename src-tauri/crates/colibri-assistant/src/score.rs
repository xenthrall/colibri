//! The song as the model reads it: its notes and settings as text. Of what was
//! recorded, only where it is.

use std::collections::HashMap;

use colibri_audio::model::notation;
use colibri_audio::model::pattern::{Pattern, PatternId, PatternKind};
use colibri_audio::model::project::{Project, Track, TrackContent, TrackId};
use colibri_audio::model::tempo::TICKS_PER_STEP;
use serde_json::{Value, json};

use crate::written::{ROOTS, instrument_name};

pub fn describe(song: &Project) -> Value {
    let tracks = song.tracks.iter().zip(track_names(song));
    let tracks: Vec<_> = tracks
        .map(|(track, (_, name))| describe_track(song, track, name))
        .collect();
    let key = song
        .key
        .map(|key| json!({"root": ROOTS[usize::from(key.root % 12)], "scale": key.scale}));
    json!({
        "bpm": f64::from(song.tempo.centi_bpm) / 100.0,
        "sixteenths_per_bar": song.tempo.ticks_per_bar() / TICKS_PER_STEP,
        "key": key,
        "bars": bars(song, song.clock().ticks(song.length())),
        "parts": parts(song),
        "tracks": tracks,
    })
}

fn describe_track(song: &Project, track: &Track, name: String) -> Value {
    let mut written = json!({
        "name": name,
        "volume_db": rounded(track.volume_db),
        "pan": rounded(track.pan),
        "echo": rounded(track.effects.echo),
        "reverb": rounded(track.effects.reverb),
    });
    if track.muted {
        written["muted"] = true.into();
    }
    match &track.content {
        TrackContent::Audio { clips, .. } => {
            let clock = song.clock();
            let clips = clips.iter().map(|clip| {
                let from = clock.ticks(clip.timeline_start);
                let length = clock.ticks(clip.timeline_end()) - from;
                json!({"bar": bars(song, from) + 1.0, "bars": bars(song, length)})
            });
            written["recordings"] = clips.collect();
        }
        TrackContent::Instrument { instrument, clips } => {
            let names: HashMap<_, _> = pattern_names(song, track).into_iter().collect();
            let mut clips: Vec<_> = clips.iter().collect();
            clips.sort_by_key(|clip| clip.start);
            let places = clips.iter().map(|clip| {
                let mut written = json!({
                    "pattern": names.get(&clip.pattern),
                    "bar": bars(song, clip.start) + 1.0,
                    "bars": bars(song, clip.length),
                });
                if clip.offset > 0 {
                    written["skipped_bars"] = bars(song, clip.offset).into();
                }
                written
            });
            written["clips"] = places.collect();
            written["instrument"] = instrument_name(instrument).into();
            let patterns = pattern_names(song, track).into_iter();
            let patterns = patterns.filter_map(|(id, name)| {
                let pattern = song.pattern(id).ok()?;
                let heard = clips.iter().filter(|clip| clip.pattern == id).map(|clip| {
                    let bar = song.tempo.ticks_per_bar();
                    format!("{}-{}", clip.start / bar + 1, clip.end().div_ceil(bar))
                });
                let heard: Vec<_> = heard.collect();
                let mut written = describe_pattern(song, pattern, name);
                written["heard_in"] = heard.into();
                Some(written)
            });
            written["patterns"] = patterns.collect();
        }
    }
    written
}

fn describe_pattern(song: &Project, pattern: &Pattern, name: String) -> Value {
    let length = pattern.length(song.tempo) / TICKS_PER_STEP;
    let bar = song.tempo.ticks_per_bar() / TICKS_PER_STEP;
    match (pattern.kind, &pattern.strumming) {
        (PatternKind::Drums, _) => {
            let rows = notation::write_rhythm(pattern, length).into_iter();
            let rows: Vec<_> = rows
                .map(|(sound, steps)| json!({"sound": sound, "steps": steps}))
                .collect();
            json!({"name": name, "drums": {"swing": pattern.swing, "rows": rows}})
        }
        (PatternKind::Chords, Some(strumming)) => json!({
            "name": name,
            "chords": notation::write_chords(&strumming.chords, length),
            "strokes": notation::write_strokes(&strumming.strokes),
        }),
        _ => json!({"name": name, "notes": notation::write(&pattern.notes, length, bar)}),
    }
}

/// The song from beginning to end: a new part begins whenever a track enters,
/// leaves or plays something else. It is what the ear follows, and finding it in
/// the clips of every track is hard for the model.
fn parts(song: &Project) -> Vec<Value> {
    let clock = song.clock();
    let bar = song.tempo.ticks_per_bar();
    let mut heard: Vec<(u64, u64, String)> = Vec::new();
    for (track, (_, name)) in song.tracks.iter().zip(track_names(song)) {
        for clip in track.audio_clips() {
            let (from, to) = (clip.timeline_start, clip.timeline_end());
            heard.push((
                clock.ticks(from),
                clock.ticks(to),
                format!("{name}: recording"),
            ));
        }
        let patterns: HashMap<_, _> = pattern_names(song, track).into_iter().collect();
        for clip in track.pattern_clips() {
            let pattern = patterns.get(&clip.pattern).map_or("", |name| name);
            heard.push((clip.start, clip.end(), format!("{name}: {pattern}")));
        }
    }
    // In whole bars, counted from 0.
    let edges = heard
        .iter()
        .flat_map(|(from, to, _)| [from / bar, to.div_ceil(bar)]);
    let mut edges: Vec<u64> = edges.collect();
    edges.sort_unstable();
    edges.dedup();
    let parts = edges.windows(2).map(|edges| {
        let playing = heard
            .iter()
            .filter(|(from, to, _)| from / bar < edges[1] && edges[0] < to.div_ceil(bar));
        let mut playing: Vec<_> = playing.map(|(_, _, name)| name).collect();
        playing.dedup();
        json!({"bars": format!("{}-{}", edges[0] + 1, edges[1]), "playing": playing})
    });
    parts.collect()
}

/// A different name for each track, although two are called the same.
pub fn track_names(song: &Project) -> Vec<(TrackId, String)> {
    different(song.tracks.iter().map(|track| (track.id, &track.name[..])))
}

/// The patterns that a track plays, in the order in which they are heard.
pub fn pattern_names(song: &Project, track: &Track) -> Vec<(PatternId, String)> {
    let mut clips: Vec<_> = track.pattern_clips().iter().collect();
    clips.sort_by_key(|clip| clip.start);
    let mut patterns: Vec<(PatternId, &str)> = Vec::new();
    for clip in clips {
        let known = patterns.iter().any(|(id, _)| *id == clip.pattern);
        if let Some(pattern) = song.pattern(clip.pattern).ok().filter(|_| !known) {
            patterns.push((pattern.id, &pattern.name));
        }
    }
    different(patterns.into_iter())
}

fn different<'a>(named: impl Iterator<Item = (u64, &'a str)>) -> Vec<(u64, String)> {
    let mut names: Vec<(u64, String)> = Vec::new();
    for (id, name) in named {
        let numbered = (2..).map(|number| format!("{name} ({number})"));
        let mut options = std::iter::once(name.to_owned()).chain(numbered);
        let free = options.find(|option| names.iter().all(|(_, used)| used != option));
        names.extend(free.map(|name| (id, name)));
    }
    names
}

fn bars(song: &Project, ticks: u64) -> f64 {
    let bars = ticks as f64 / song.tempo.ticks_per_bar() as f64;
    (bars * 100.0).round() / 100.0
}

fn rounded(value: f32) -> f64 {
    (f64::from(value) * 100.0).round() / 100.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_that_are_the_same_get_a_number() {
        let named = [(1, "Piano"), (2, "Bajo"), (3, "Piano"), (4, "Piano")];
        let names = different(named.into_iter()).into_iter();
        let names: Vec<_> = names.map(|(_, name)| name).collect();
        assert_eq!(names, ["Piano", "Bajo", "Piano (2)", "Piano (3)"]);
    }
}
