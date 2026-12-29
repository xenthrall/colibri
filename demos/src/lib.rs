//! Demo songs, created as normal Colibrí projects through the same edits the
//! application uses. See `demos/README.md`.

mod notes;
mod song;
mod songs;
mod synth;

use std::path::{Path, PathBuf};

use colibri_audio::{Error, Result};
use serde::Serialize;

use song::Song;

#[derive(Serialize)]
pub struct Demo {
    /// Also the name of its folder.
    pub name: &'static str,
    pub description: &'static str,
    #[serde(skip)]
    compose: fn(&Path) -> Result<Song>,
}

pub const DEMOS: [Demo; 4] = [
    Demo {
        name: "Luciérnagas",
        description: "Electrónica tranquila con sintetizador, 100 BPM",
        compose: songs::luciernagas::compose,
    },
    Demo {
        name: "Noche violeta",
        description: "Hip hop lento con swing, 82 BPM",
        compose: songs::noche_violeta::compose,
    },
    Demo {
        name: "Vuelo",
        description: "Pop por capas, 118 BPM",
        compose: songs::vuelo::compose,
    },
    Demo {
        name: "Vals de la pluma",
        description: "Vals en 3/4, 132 BPM",
        compose: songs::vals_de_la_pluma::compose,
    },
];

/// Folder of a demo inside `parent`. It is created the first time; afterwards
/// it is never touched, because it could have changes made by the user.
pub fn prepare(name: &str, parent: &Path) -> Result<PathBuf> {
    let demo = DEMOS
        .iter()
        .find(|demo| demo.name == name)
        .ok_or(Error::Invalid("Esa demo no existe."))?;
    let folder = parent.join(demo.name);
    if folder.exists() {
        return Ok(folder);
    }

    // Composed apart, so an interruption never leaves half a song in its place.
    let unfinished = parent.join(".sin-terminar");
    if unfinished.exists() {
        std::fs::remove_dir_all(&unfinished)
            .map_err(|error| Error::file("preparar la demo", error))?;
    }
    let draft = unfinished.join(demo.name);
    (demo.compose)(&draft)?.save()?;
    std::fs::rename(&draft, &folder)
        .and_then(|()| std::fs::remove_dir(&unfinished))
        .map_err(|error| Error::file("guardar la demo", error))?;
    Ok(folder)
}

#[cfg(test)]
mod tests {
    use super::*;
    use colibri_audio::engine::sequencer::{Plan, Sequencer};
    use colibri_audio::files::session::Session;

    #[test]
    fn every_demo_opens_and_does_not_clip() {
        let root = tempfile::tempdir().unwrap();
        for demo in DEMOS {
            let folder = prepare(demo.name, root.path()).unwrap();
            let mut session = Session::open(&folder).unwrap();
            assert_eq!(session.project().name, demo.name);
            assert!(session.take_notices().is_empty());

            let song = Plan::song(session.project(), session.bank());
            let mut out = vec![0.0; song.mix.length() as usize * 2];
            let mut sequencer = Sequencer::new(song, 0, None);
            sequencer.render(&mut out);
            // The limiter is a safety net: a demo must not need it.
            assert_eq!(sequencer.take_levels().master.reduction, 0.0);
            let peak = out
                .iter()
                .fold(0.0_f32, |peak, sample| peak.max(sample.abs()));
            assert!((0.3..1.0).contains(&peak), "{}: {peak}", demo.name);
        }
    }

    #[test]
    fn a_demo_changed_by_the_user_is_respected() {
        let root = tempfile::tempdir().unwrap();
        let folder = root.path().join("Vuelo");
        std::fs::create_dir(&folder).unwrap();
        std::fs::write(folder.join("nota.txt"), "mía").unwrap();

        assert_eq!(prepare("Vuelo", root.path()).unwrap(), folder);
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 1);
    }
}
