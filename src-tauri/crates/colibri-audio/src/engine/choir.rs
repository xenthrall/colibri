//! Several singers out of one voice: the same recording sung again, a little
//! late and a little out of tune, as people do, or on other notes of the key.

use std::f32::consts::{FRAC_PI_4, TAU};
use std::sync::Arc;

use crate::engine::cleaning::CleanVoice;
use crate::engine::tuning::{self, SungNote};
use crate::engine::voice::{ChangedVoice, Performance};
use crate::model::choir::Choir as Settings;
use crate::model::key::Key;
use crate::model::tuning::Tuning;
use crate::model::voice::VoiceChange;

/// Several S at slightly different moments are heard as a mess, so only the
/// main voice pronounces them fully.
const CONSONANTS: f32 = 0.3;
/// The most that a singer drifts out of tune, in semitones.
const DRIFT: f32 = 0.07;
/// The most that a singer moves around their usual delay, in seconds.
const HESITATION: f32 = 0.006;
/// How slowly they do it, compared with the pitch. Arriving later and later
/// is also being flat.
const PATIENCE: f32 = 0.2;

/// Someone who sings along.
struct Singer {
    part: Part,
    volume: f32,
    /// From -1, on the left, to 1.
    side: f32,
    /// Seconds behind the main voice.
    late: f32,
    timbre: f32,
}

#[derive(Clone, Copy, PartialEq)]
enum Part {
    Same,
    ThirdAbove,
    ThirdBelow,
    OctaveBelow,
}

pub struct Choir {
    /// Each one with the volume of each side.
    singers: Vec<(ChangedVoice, (f32, f32))>,
}

fn singers(choir: Settings) -> [Singer; 5] {
    let singer = |part, volume, side, late, timbre| Singer {
        part,
        volume,
        side,
        late,
        timbre,
    };
    [
        singer(Part::Same, choir.doubles, -1.0, 0.018, 0.97),
        singer(Part::Same, choir.doubles, 1.0, 0.029, 1.03),
        singer(Part::ThirdAbove, choir.above, 0.7, 0.014, 1.03),
        singer(Part::ThirdBelow, choir.below, -0.7, 0.022, 0.98),
        singer(Part::OctaveBelow, choir.octave, 0.0, 0.016, 0.95),
    ]
}

impl Choir {
    /// `change` and `tuning` are those of the main voice, which they follow.
    /// Without a key nobody knows which third is the right one, so nobody
    /// sings it.
    pub fn new(
        voice: &Arc<CleanVoice>,
        choir: Settings,
        change: VoiceChange,
        tuning: Tuning,
        key: Option<Key>,
    ) -> Self {
        let choir = choir.limited();
        let change = change.heard();
        let source = voice.source();
        let analysis = source.analysis();
        let line = analysis.line();
        let notes = tuning::notes(line, key);
        let tuned = tuning
            .is_heard()
            .then(|| tuning::correction(line, key, change.pitch, tuning.limited()));
        let rate = source.sample_rate() as f32;
        let moment = analysis.hop() as f32 / rate;

        let singers = singers(choir)
            .into_iter()
            .enumerate()
            .filter(|(_, singer)| singer.volume > 0.0)
            .filter_map(|(index, singer)| {
                let mut movement = singer.part.movement(line, &notes, key, change.pitch)?;
                for (at, moved) in movement.iter_mut().enumerate() {
                    if let (Part::Same, Some(tuned)) = (singer.part, &tuned) {
                        *moved += tuned[at];
                    }
                    *moved += DRIFT * wander(at as f32 * moment, index);
                }
                let late = |at: f64| {
                    let seconds = (at / f64::from(rate)) as f32;
                    // Another drift than the one of the pitch.
                    let late = singer.late + HESITATION * wander(seconds * PATIENCE, index + 5);
                    f64::from(late * rate)
                };
                let performance = Performance {
                    movement: &movement,
                    timbre: change.timbre * singer.timbre,
                    consonants: CONSONANTS,
                    late: &late,
                };
                let sound = ChangedVoice::performed(Arc::clone(voice), performance);
                Some((sound, sides(singer.volume, singer.side * choir.width)))
            })
            .collect();
        Self { singers }
    }

    pub fn frame(&self, position: u64) -> (f32, f32) {
        let mut sum = (0.0, 0.0);
        for (singer, (left, right)) in &self.singers {
            let frame = singer.frame(position);
            sum.0 += frame.0 * left;
            sum.1 += frame.1 * right;
        }
        sum
    }
}

impl Part {
    /// Semitones to move the recording in every moment. `None` if this part
    /// cannot be sung.
    fn movement(
        self,
        line: &[f32],
        notes: &[SungNote],
        key: Option<Key>,
        raised: f32,
    ) -> Option<Vec<f32>> {
        let third = |up| {
            let key = key?;
            Some(tuning::harmony(line, notes, |note| {
                let lead = tuning::closest(note as f32 + raised, Some(key));
                key.third(lead as i32, up) as f32
            }))
        };
        match self {
            Part::Same => Some(vec![raised; line.len()]),
            Part::ThirdAbove => third(true),
            Part::ThirdBelow => third(false),
            Part::OctaveBelow => Some(tuning::harmony(line, notes, |note| {
                tuning::closest(note as f32 + raised, key) - 12.0
            })),
        }
    }
}

/// The same loudness wherever it is.
fn sides(volume: f32, side: f32) -> (f32, f32) {
    let (right, left) = ((side + 1.0) * FRAC_PI_4).sin_cos();
    (volume * left, volume * right)
}

/// Something between -1 and 1 that goes slowly from one side to another, in
/// a different way for each `who`. It is not chance: the song always sounds
/// the same.
fn wander(seconds: f32, who: usize) -> f32 {
    let who = who as f32;
    let slow = (TAU * (0.23 + 0.031 * who) * seconds + 1.7 * who).sin();
    let quick = (TAU * (0.61 + 0.047 * who) * seconds + 2.9 * who).sin();
    0.6 * slow + 0.4 * quick
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::pitch;
    use crate::engine::voice::breath;
    use crate::files::source::Source;
    use crate::model::choir::ChoirPreset;
    use crate::model::cleaning::Cleaning;
    use crate::model::key::Scale;
    use crate::testing::{RATE, spoken};

    const A_MINOR: Option<Key> = Some(Key {
        root: 9,
        scale: Scale::Minor,
    });
    const NOBODY: Settings = Settings {
        enabled: true,
        doubles: 0.0,
        above: 0.0,
        below: 0.0,
        octave: 0.0,
        width: 0.0,
    };

    fn sung(samples: Vec<f32>, choir: Settings, key: Option<Key>) -> Vec<(f32, f32)> {
        let frames = samples.len() as u64;
        let source = Arc::new(Source::new(samples, 1, RATE));
        let voice = Arc::new(CleanVoice::new(source, Cleaning::default()));
        let change = VoiceChange::default();
        let choir = Choir::new(&voice, choir, change, Tuning::default(), key);
        (0..frames).map(|at| choir.frame(at)).collect()
    }

    fn power(samples: &[f32]) -> f32 {
        samples.iter().map(|v| v * v).sum::<f32>() / samples.len() as f32
    }

    #[test]
    fn every_singer_goes_to_their_note() {
        // A La: its thirds in La minor are Do, three above, and Fa, four below.
        let parts = [
            (
                Settings {
                    above: 1.0,
                    ..NOBODY
                },
                3.0,
            ),
            (
                Settings {
                    below: 1.0,
                    ..NOBODY
                },
                -4.0,
            ),
            (
                Settings {
                    octave: 1.0,
                    ..NOBODY
                },
                -12.0,
            ),
        ];
        for (choir, semitones) in parts {
            let voice = spoken(220.0, 1_100.0, RATE as usize);
            let frames = sung(voice, choir, A_MINOR);
            let left: Vec<f32> = frames.iter().map(|frame| frame.0).collect();
            let expected = 220.0 * 2.0_f32.powf(semitones / 12.0);
            let line = pitch::track(&left, RATE);
            for found in &line[30..line.len() - 20] {
                let away = 12.0 * (found / expected).log2();
                assert!(away.abs() < 0.2, "{semitones}: {found} no es {expected}");
            }
        }
    }

    #[test]
    fn without_a_key_nobody_guesses_the_third() {
        let voice = spoken(220.0, 1_100.0, 24_000);
        let thirds = Settings {
            above: 1.0,
            below: 1.0,
            ..NOBODY
        };
        let frames = sung(voice.clone(), thirds, None);
        assert!(frames.iter().all(|frame| *frame == (0.0, 0.0)));
        let full = sung(voice, ChoirPreset::Full.choir(), None);
        assert!(full.iter().any(|frame| *frame != (0.0, 0.0)));
    }

    #[test]
    fn the_doubles_go_to_the_sides() {
        let voice = spoken(220.0, 1_100.0, RATE as usize);
        let doubles = |width| Settings {
            doubles: 1.0,
            width,
            ..NOBODY
        };
        let difference = |frames: &[(f32, f32)]| {
            let apart: Vec<f32> = frames.iter().map(|(left, right)| left - right).collect();
            power(&apart)
        };
        assert!(difference(&sung(voice.clone(), doubles(0.0), None)) < 1e-9);
        assert!(difference(&sung(voice.clone(), doubles(1.0), None)) > 0.1 * power(&voice));
    }

    #[test]
    fn consonants_are_left_to_the_main_voice() {
        let hiss: Vec<f32> = (0..24_000).map(|at| breath(at) * 0.1).collect();
        let octave = Settings {
            octave: 1.0,
            ..NOBODY
        };
        let frames = sung(hiss.clone(), octave, None);
        let left: Vec<f32> = frames.iter().map(|frame| frame.0).collect();
        assert!(power(&left[4_800..19_200]) < 0.1 * power(&hiss));
    }

    #[test]
    fn strange_recordings_do_not_break_it() {
        for samples in [vec![], vec![0.3], vec![0.5; 700], vec![0.0; 5_000]] {
            let frames = sung(samples, ChoirPreset::Full.choir(), A_MINOR);
            assert!(frames.iter().all(|(a, b)| a.is_finite() && b.is_finite()));
        }
    }
}
