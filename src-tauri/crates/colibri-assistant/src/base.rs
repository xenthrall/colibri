//! A song as the model writes it, and how it becomes tracks.

use colibri_audio::engine::mix::SoundBank;
use colibri_audio::engine::sequencer::{Plan, Sequencer};
use colibri_audio::files::session;
use colibri_audio::model::composer::Composer;
use colibri_audio::model::edit::{Edit, MAX_VOLUME_DB};
use colibri_audio::model::key::Key;
use colibri_audio::model::pattern::PatternId;
use colibri_audio::model::project::Project;
use colibri_audio::model::tempo::TICKS_PER_STEP;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::Error;
use crate::written::{
    self, MAX_BARS, Pattern, ROOTS, Sound, TRACKS_AS_TEXT, Written, WrittenKey, add_pattern,
    add_track, note, unwrapped,
};

/// How loud its loudest instant is.
const PEAK_DB: f32 = -1.0;
const QUIET_DB: f32 = -30.0;
const BLOCK: usize = 4_096;

#[derive(Clone, Deserialize)]
pub struct Base {
    title: String,
    bpm: u32,
    beats_per_bar: u32,
    key: WrittenKey,
    tracks: Vec<Track>,
    /// Ticks of its bars, once it is known for which song it is.
    #[serde(skip)]
    bar: u64,
}

#[derive(Clone, Deserialize)]
struct Track {
    name: String,
    /// Family and sound, such as `piano.intimate`.
    instrument: String,
    volume_db: f32,
    pan: f32,
    echo: f32,
    reverb: f32,
    patterns: Vec<Pattern>,
    clips: Vec<Clip>,
}

#[derive(Clone, Deserialize)]
struct Clip {
    pattern: String,
    bar: u64,
    bars: u64,
}

impl Track {
    fn sound(&self) -> Sound<'_> {
        Sound {
            name: &self.name,
            instrument: &self.instrument,
            volume_db: self.volume_db,
            pan: self.pan,
            echo: self.echo,
            reverb: self.reverb,
        }
    }
}

/// The same shape, as the model receives it.
pub fn schema() -> Value {
    let text = json!({"type": "string"});
    let amount = json!({"type": "number", "minimum": 0, "maximum": 1});
    json!({
        "type": "object",
        "required": ["title", "bpm", "beats_per_bar", "key", "tracks"],
        "properties": {
            "title": text,
            "bpm": {"type": "integer", "minimum": 40, "maximum": 220},
            "beats_per_bar": {"type": "integer", "minimum": 2, "maximum": 7},
            "key": written::key_schema(),
            "tracks": {"type": "array", "items": {
                "type": "object",
                "required": ["name", "instrument", "volume_db", "pan", "echo", "reverb", "patterns", "clips"],
                "properties": {
                    "name": text,
                    "instrument": written::instrument_schema(),
                    "volume_db": {"type": "number", "minimum": -24, "maximum": 6},
                    "pan": {"type": "number", "minimum": -1, "maximum": 1},
                    "echo": amount,
                    "reverb": amount,
                    "patterns": {"type": "array", "items": {
                        "type": "object",
                        "required": ["name"],
                        "properties": {
                            "name": text,
                            "notes": {"type": "string", "description": "Only for piano, guitar and synth"},
                            "drums": written::drums_schema()
                        }
                    }},
                    "clips": {"type": "array", "items": {
                        "type": "object",
                        "required": ["pattern", "bar", "bars"],
                        "properties": {
                            "pattern": {"type": "string", "description": "Name of a pattern of this track"},
                            "bar": {"type": "integer", "minimum": 1, "description": "Where it begins"},
                            "bars": {"type": "integer", "minimum": 1, "description": "How long it lasts; the pattern repeats"}
                        }
                    }}
                }
            }}
        }
    })
}

/// What the model has to respect of a song that already has something.
pub fn context(song: &Project) -> String {
    if song.is_empty() {
        return String::new();
    }
    let steps = song.tempo.ticks_per_bar() / TICKS_PER_STEP;
    let bpm = f64::from(song.tempo.centi_bpm) / 100.0;
    let key = song.key.map_or(String::new(), |key| {
        format!(
            " The key is {} {:?}.",
            ROOTS[usize::from(key.root % 12)],
            key.scale
        )
    });
    format!(
        "\n\nThe tracks go into a song that already has music. Its tempo is {bpm} BPM and its \
         bars have {steps} sixteenths: respect both.{key}"
    )
}

impl Base {
    /// Accepts what the model sent only if all of it can be written.
    pub fn read(arguments: &Value, song: &Project) -> Result<Self, Vec<String>> {
        let arguments = unwrapped(arguments);
        if arguments["tracks"].is_string() {
            return Err(vec![TRACKS_AS_TEXT.into()]);
        }
        let mut base: Self = serde_json::from_value(arguments)
            .map_err(|error| vec![format!("invalid arguments: {:.300}", error.to_string())])?;
        let mut problems = Vec::new();
        let mut composer = Composer::new(song.clone());
        base.try_to_write(&mut composer, &mut problems);
        let written = composer.finish();
        base.bar = written.tempo.ticks_per_bar();
        // The song keeps its own if it already had music.
        base.bpm = (written.tempo.centi_bpm + 50) / 100;
        if let Some(key) = written.key {
            base.key = key.into();
        }
        match problems.is_empty() {
            true => Ok(base),
            false => Err(problems),
        }
    }

    /// Adds its tracks to a song, which decides the tempo and the key unless it
    /// is empty.
    pub fn write(&self, song: &mut Composer) -> Result<(), Error> {
        let mut problems = Vec::new();
        self.try_to_write(song, &mut problems);
        // It was already written once: only the bars of the song can be others.
        match problems.is_empty() && song.project().tempo.ticks_per_bar() == self.bar {
            true => Ok(()),
            false => Err(Error::DoesNotFit),
        }
    }

    fn try_to_write(&self, song: &mut Composer, problems: &mut Vec<String>) {
        if song.project().is_empty() {
            note(problems, "song", self.set_up(song));
        }
        self.write_tracks(song, problems);
    }

    fn write_tracks(&self, song: &mut Composer, problems: &mut Vec<String>) {
        for track in &self.tracks {
            write_track(song, track, problems);
        }
        if self.tracks.is_empty() {
            problems.push("the song has no tracks".into());
        }
    }

    fn set_up(&self, song: &mut Composer) -> Written<()> {
        song.set_tempo(self.bpm, self.beats_per_bar)?;
        let key = Some(self.key.key()?);
        song.edit(Edit::SetKey { key })?;
        Ok(())
    }

    /// Raises or lowers every track the same, so it is as loud as it can be
    /// without the limiter.
    pub fn level(&mut self, song: &Project) -> Result<(), Error> {
        let mut alone = Project::new(String::new(), song.sample_rate);
        alone.tempo = song.tempo;
        let mut composer = Composer::new(alone);
        let mut problems = Vec::new();
        if song.is_empty() {
            note(&mut problems, "song", self.set_up(&mut composer));
        }
        self.write_tracks(&mut composer, &mut problems);
        // Far below the limiter, which would hide how loud it is.
        composer.edit(Edit::SetMasterVolume { db: QUIET_DB })?;
        let project = composer.finish();
        project
            .instruments()
            .try_for_each(session::prepare_instrument)?;
        let loudest = self.tracks.iter().map(|track| track.volume_db);
        let room = MAX_VOLUME_DB - loudest.fold(f32::MIN, f32::max);
        let change = (PEAK_DB - (peak_db(&project) - QUIET_DB)).min(room);
        for track in &mut self.tracks {
            track.volume_db += change;
        }
        Ok(())
    }

    pub fn summary(&self) -> Summary {
        Summary {
            title: self.title.clone(),
            bpm: self.bpm,
            key: Key {
                root: ROOTS
                    .iter()
                    .position(|root| *root == self.key.root)
                    .unwrap_or(0) as u8,
                scale: self.key.scale,
            },
            tracks: self.tracks.iter().map(|track| track.name.clone()).collect(),
        }
    }
}

/// What the user sees before adding it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Summary {
    pub title: String,
    pub bpm: u32,
    pub key: Key,
    pub tracks: Vec<String>,
}

fn peak_db(project: &Project) -> f32 {
    let plan = Plan::song(project, &SoundBank::new(project.sample_rate));
    let mut left = plan.mix.length();
    let mut sequencer = Sequencer::new(plan, 0, None);
    let mut block = vec![0.0; BLOCK * 2];
    let mut peak = 1e-6_f32;
    while left > 0 {
        sequencer.render(&mut block);
        peak = block
            .iter()
            .fold(peak, |peak, sample| peak.max(sample.abs()));
        left = left.saturating_sub(BLOCK as u64);
    }
    20.0 * peak.log10()
}

/// Changes in `draft` the tracks that come in `fixed`, by their name.
pub fn replace_tracks(draft: &mut Value, fixed: &Value) {
    *draft = unwrapped(draft);
    let fixed = unwrapped(fixed);
    let (Some(draft), Some(fixed)) = (draft.as_object_mut(), fixed["tracks"].as_array()) else {
        return;
    };
    let tracks = draft.entry("tracks").or_insert_with(|| json!([]));
    if !tracks.is_array() {
        *tracks = json!([]);
    }
    let Some(tracks) = tracks.as_array_mut() else {
        return;
    };
    for track in fixed {
        match tracks.iter_mut().find(|old| old["name"] == track["name"]) {
            Some(old) => *old = track.clone(),
            None => tracks.push(track.clone()),
        }
    }
}

fn write_track(song: &mut Composer, track: &Track, problems: &mut Vec<String>) {
    let place = format!("track «{}»", track.name);
    let Some(id) = note(problems, &place, add_track(song, &track.sound())) else {
        return;
    };
    let drums = track.instrument.starts_with("drums");
    let mut patterns: Vec<(&str, PatternId)> = Vec::new();
    for pattern in &track.patterns {
        let place = format!("{place}, pattern «{}»", pattern.name);
        if let Some(written) = note(problems, &place, add_pattern(song, drums, pattern)) {
            patterns.push((&pattern.name, written));
        }
    }
    if track.clips.is_empty() {
        problems.push(format!("{place}: without clips it is never heard"));
    }
    let mut clips: Vec<_> = track.clips.iter().collect();
    clips.sort_by_key(|clip| clip.bar);
    for (index, Clip { pattern, bar, bars }) in clips.iter().enumerate() {
        let place = format!("{place}, clip at bar {bar}");
        let end = bar.saturating_add(*bars);
        if *bar == 0 || *bars == 0 || end > MAX_BARS {
            problems.push(format!("{place}: it must be from bar 1 to {MAX_BARS}"));
            continue;
        }
        if !track.patterns.iter().any(|known| known.name == *pattern) {
            problems.push(format!(
                "{place}: there is no pattern «{pattern}» in this track"
            ));
        }
        // A fill over the end of a section takes its place.
        let next = clips.get(index + 1).map_or(end, |next| next.bar);
        let bars = end.min(next).saturating_sub(*bar);
        let pattern = patterns.iter().find(|(name, _)| name == pattern);
        if let Some(&(_, pattern)) = pattern.filter(|_| bars > 0) {
            let repeated = song.repeat(id, pattern, *bar, bars);
            note(problems, &place, repeated.map_err(Into::into));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 48_000;

    fn song() -> Project {
        let mut song = Project::new("Prueba".into(), RATE);
        song.add_track("Pista 1".into());
        song
    }

    fn written(notes: &str) -> Value {
        json!({
            "title": "Lluvia", "bpm": 80, "beats_per_bar": 3,
            "key": {"root": "A", "scale": "minor"},
            "tracks": [
                {
                    "name": "Bajo", "instrument": "synth.bass", "volume_db": -6, "pan": 0,
                    "echo": 0, "reverb": 0.1,
                    "patterns": [{"name": "a", "notes": notes}],
                    "clips": [{"pattern": "a", "bar": 1, "bars": 4}]
                },
                {
                    "name": "Ritmo", "instrument": "drums.electronic", "volume_db": -6, "pan": 0,
                    "echo": 0, "reverb": 0,
                    "patterns": [{"name": "b", "drums": {"swing": 0, "rows": [
                        {"sound": "kick", "steps": "X... .... x..."}
                    ]}}],
                    "clips": [{"pattern": "b", "bar": 1, "bars": 4}]
                }
            ]
        })
    }

    #[test]
    fn a_base_sets_up_an_empty_song() {
        let song = song();
        let mut base = Base::read(&written("A1:12 | E2:8 -:4"), &song).unwrap();
        base.level(&song).unwrap();
        let mut composer = Composer::new(song);
        base.write(&mut composer).unwrap();

        let song = composer.finish();
        assert_eq!((song.tempo.centi_bpm, song.tempo.beats), (8_000, 3));
        assert_eq!(song.key.map(|key| key.root), Some(9));
        assert_eq!(song.tracks.len(), 3);
        assert_eq!(song.length(), song.clock().samples(4 * 3 * 960));
        let peak = peak_db(&song);
        assert!((-1.5..=-0.5).contains(&peak), "{peak}");
    }

    #[test]
    fn it_also_arrives_as_text() {
        let base = written("A1:12");
        assert!(Base::read(&base.to_string().into(), &song()).is_ok());
        let mut tracks = base.clone();
        tracks["tracks"] = base["tracks"].to_string().into();
        assert!(Base::read(&tracks, &song()).is_ok());
    }

    #[test]
    fn a_fill_takes_the_place_of_the_end_of_a_section() {
        let mut base = written("A1:12");
        let fill = json!({"pattern": "a", "bar": 4, "bars": 1});
        let clips = base["tracks"][0]["clips"].as_array_mut().unwrap();
        clips.push(fill);
        let mut composer = Composer::new(song());
        let base = Base::read(&base, composer.project()).unwrap();
        base.write(&mut composer).unwrap();
        let clips = composer.project().tracks[1].pattern_clips();
        assert_eq!((clips[0].end(), clips[1].start), (3 * 2_880, 3 * 2_880));
    }

    #[test]
    fn only_the_wrong_tracks_are_sent_again() {
        let mut draft = written("A1:11");
        let fixed = written("A1:12")["tracks"][0].clone();
        replace_tracks(&mut draft, &json!({"tracks": [fixed]}));
        assert_eq!(draft, written("A1:12"));
        let mut broken = written("A1:12");
        broken["tracks"] = "[{".into();
        assert!(Base::read(&broken, &song()).is_err());
        replace_tracks(&mut broken, &written("A1:12"));
        assert_eq!(broken, written("A1:12"));
        // What makes no sense changes nothing.
        replace_tracks(&mut draft, &json!("nothing"));
        assert_eq!(draft, written("A1:12"));
    }

    #[test]
    fn what_is_wrong_is_said_all_together() {
        let mut base = written("A1:7");
        base["tracks"][1]["clips"][0]["pattern"] = "c".into();
        let problems = Base::read(&base, &song()).err().unwrap();
        assert_eq!(problems.len(), 2, "{problems:?}");
        assert!(problems[0].contains("bar 1 has 7"));
        assert!(problems[1].contains("«c»"));

        for (field, value) in [("bar", 0), ("bars", 0), ("bars", 9_999)] {
            let mut base = written("A1:12");
            base["tracks"][0]["clips"][0][field] = value.into();
            assert!(Base::read(&base, &song()).is_err(), "{field} {value}");
        }
    }

    #[test]
    fn a_song_with_music_keeps_its_tempo_and_its_patterns() {
        let mut composer = Composer::new(song());
        composer.set_tempo(120, 3).unwrap();
        let first = Base::read(&written("A1:12"), composer.project()).unwrap();
        first.write(&mut composer).unwrap();
        composer.set_tempo(120, 3).unwrap();
        let before = composer.finish();

        let mut composer = Composer::new(before.clone());
        first.write(&mut composer).unwrap();
        let after = composer.finish();
        assert_eq!(after.tempo, before.tempo);
        assert_eq!(after.tracks[..3], before.tracks[..]);
        assert_eq!(after.patterns[..2], before.patterns[..]);
        assert_eq!(after.tracks.len(), 5);

        let mut composer = Composer::new(before);
        composer.set_tempo(120, 4).unwrap();
        assert_eq!(first.write(&mut composer), Err(Error::DoesNotFit));
    }
}
