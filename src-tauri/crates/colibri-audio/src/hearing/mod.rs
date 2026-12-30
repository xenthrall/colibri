//! What can be known of a song by hearing it: how fast it goes, where its bars
//! begin, its key and its notes. It proposes; the user corrects it.

mod beat;
mod harmony;
pub mod notes;
mod spectrum;

use serde::Serialize;

use crate::files::source::Source;
use crate::model::key::Key;
use crate::model::tempo::{TICKS_PER_STEP, Tempo};

/// Enough to know them, and long songs do not take longer.
const LONGEST_SECONDS: usize = 240;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Heard {
    pub centi_bpm: u32,
    /// Sample of the recording where its first bar begins.
    pub start: u64,
    pub key: Key,
}

/// `None` if it is too short, or if nothing in it marks a rhythm. `signature`
/// is only for how many beats a bar has.
pub fn hear(source: &Source, signature: Tempo) -> Option<Heard> {
    let rate = source.sample_rate();
    let frames = source
        .frames()
        .min((LONGEST_SECONDS * rate as usize) as u64);
    let mono: Vec<f32> = (0..frames)
        .map(|at| source.frame(at))
        .map(|(left, right)| (left + right) / 2.0)
        .collect();

    let steps_per_bar = (signature.ticks_per_bar() / TICKS_PER_STEP).max(1) as usize;
    let hits = beat::Hits::new(&mono, rate);
    let grid = beat::Grid::new(&hits, mono.len() as f64 / f64::from(rate))?;
    let notes = harmony::Notes::new(&mono, rate, &grid);
    let first = beat::first_bar(&hits, &notes, &grid, steps_per_bar);
    Some(Heard {
        centi_bpm: grid.centi_bpm(),
        start: (grid.time(first) * f64::from(rate)).round() as u64,
        key: notes.key(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::mix::SoundBank;
    use crate::engine::sequencer::Plan;
    use crate::files::decode::decode;
    use crate::files::export::{Format, export};
    use crate::model::composer::Composer;
    use crate::model::instrument::{DrumPreset, DrumSound};
    use crate::model::key::Scale;
    use crate::model::project::Project;
    use crate::model::synth::SynthPreset;

    const RATE: u32 = 48_000;

    /// A song of sixteen bars, heard after some silence.
    fn song(bpm: u32, silence: usize) -> Source {
        let mut song = Composer::new(Project::new("Prueba".into(), RATE));
        song.set_tempo(bpm, 4).unwrap();
        let drums = song.drum_track("Ritmo", DrumPreset::Electronic, 0.0, -6.0);
        let rows = [
            (DrumSound::Kick, "x... .... ..x. ...."),
            (DrumSound::Snare, ".... x... .... x..."),
            (DrumSound::ClosedHat, "x.x. x.x. x.x. x.x."),
        ];
        let rhythm = song.pattern("Ritmo", 1, 0, &rows).unwrap();
        song.repeat(drums.unwrap(), rhythm, 1, 16).unwrap();
        for (preset, melody) in [
            (
                SynthPreset::Pad,
                "A3+C4+E4:16 F3+A3+C4:16 D3+F3+A3:16 E3+G#3+B3:16",
            ),
            (SynthPreset::Bass, "A1:16 F1:16 D1:16 E1:16"),
        ] {
            let track = song.synth_track("Notas", preset.synth(), -6.0, 0.0);
            let notes = song.melody("Notas", 100, melody).unwrap();
            song.repeat(track.unwrap(), notes, 1, 16).unwrap();
        }
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("song.wav");
        let plan = Plan::song(&song.finish(), &SoundBank::new(RATE));
        export(plan, Format::Wav16, &path).unwrap();
        let audio = decode(&path).unwrap();
        let mut samples = vec![0.0; silence * audio.channels];
        samples.extend(audio.samples);
        Source::new(samples, audio.channels, RATE)
    }

    #[test]
    fn the_tempo_the_first_bar_and_the_key_are_found() {
        for (bpm, silence) in [(92, 0), (120, 17_000)] {
            let heard = hear(&song(bpm, silence), Tempo::default()).unwrap();
            assert_eq!(heard.centi_bpm, bpm * 100);
            let bar = f64::from(RATE) * 240.0 / f64::from(bpm);
            let bars = (heard.start as f64 - silence as f64) / bar;
            let away = (bars - bars.round()).abs() * bar / f64::from(RATE);
            assert!(away < 0.012, "{bpm} BPM: {away} s");
            assert_eq!(heard.key.root, 9);
            assert_eq!(heard.key.scale, Scale::Minor);
        }
    }

    #[test]
    fn silence_and_a_moment_have_no_tempo() {
        let quiet = Source::new(vec![0.0; 20 * RATE as usize], 1, RATE);
        assert_eq!(hear(&quiet, Tempo::default()), None);
        let short = Source::new(crate::testing::spoken(120.0, 700.0, 9_000), 1, RATE);
        assert_eq!(hear(&short, Tempo::default()), None);
    }
}
