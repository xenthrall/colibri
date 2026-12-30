//! Demo songs, created as normal Colibrí projects through the same edits the
//! application uses. See `demos/README.md`.

mod songs;

use std::path::{Path, PathBuf};

use colibri_audio::files::session::Session;
use colibri_audio::model::composer::Composer;
use colibri_audio::model::project::Project;
use colibri_audio::{Action, Error, Result};
use serde::Serialize;

const SAMPLE_RATE: u32 = 48_000;

pub struct Demo {
    /// Also the name of its folder.
    pub name: &'static str,
    description: Description,
    compose: fn(&mut Composer) -> Result<()>,
}

pub const DEMOS: [Demo; 2] = [
    Demo {
        name: "Carta sin abrir",
        description: Description::CartaSinAbrir,
        compose: songs::carta_sin_abrir::compose,
    },
    Demo {
        name: "Madrugada sin ti",
        description: Description::MadrugadaSinTi,
        compose: songs::madrugada_sin_ti::compose,
    },
];

/// Projects that somebody left here to have them at hand. They are not in the
/// repository, so they can be versions of songs written by other people.
const OWN: &str = "propias";

/// What a song is like. The interface has the words.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Description {
    CartaSinAbrir,
    MadrugadaSinTi,
    /// Somebody left it in this computer.
    Own,
}

/// What the application shows of a song.
#[derive(Debug, PartialEq, Serialize)]
pub struct Listed {
    pub name: String,
    pub description: Description,
}

/// The demos, and the own songs that are inside `parent`.
pub fn list(parent: &Path) -> Vec<Listed> {
    let demos = DEMOS.iter().map(|demo| Listed {
        name: demo.name.into(),
        description: demo.description,
    });
    let folders = std::fs::read_dir(parent.join(OWN)).into_iter().flatten();
    let own = folders
        .flatten()
        .filter(|folder| folder.path().join("project.json").is_file())
        .filter_map(|folder| folder.file_name().into_string().ok());
    let mut own: Vec<_> = own.collect();
    own.sort();
    let own = own.into_iter().map(|name| Listed {
        name,
        description: Description::Own,
    });
    demos.chain(own).collect()
}

/// Folder of a demo inside `parent`. It is created the first time; afterwards
/// it is never touched, because it could have changes made by the user.
pub fn prepare(name: &str, parent: &Path) -> Result<PathBuf> {
    let Some(demo) = DEMOS.iter().find(|demo| demo.name == name) else {
        let listed = list(parent).iter().any(|own| own.name == name);
        return match listed {
            true => Ok(parent.join(OWN).join(name)),
            false => Err(Error::UnknownDemo),
        };
    };
    let folder = parent.join(demo.name);
    if folder.exists() {
        return Ok(folder);
    }

    // Composed apart, so an interruption never leaves half a song in its place.
    let unfinished = parent.join(".sin-terminar");
    if unfinished.exists() {
        std::fs::remove_dir_all(&unfinished)
            .map_err(|error| Error::failed(Action::PrepareDemo, error))?;
    }
    let draft = unfinished.join(demo.name);
    let mut song = Composer::new(Project::new(demo.name.into(), SAMPLE_RATE));
    (demo.compose)(&mut song)?;
    Session::keep(&draft, song.finish())?;
    std::fs::rename(&draft, &folder)
        .and_then(|()| std::fs::remove_dir(&unfinished))
        .map_err(|error| Error::failed(Action::SaveDemo, error))?;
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
    fn own_songs_are_listed_after_the_demos() {
        let root = tempfile::tempdir().unwrap();
        assert_eq!(list(root.path()).len(), DEMOS.len());

        let own = root.path().join(OWN);
        for name in ["Mía", "Vacía"] {
            std::fs::create_dir_all(own.join(name)).unwrap();
        }
        std::fs::write(own.join("Mía/project.json"), "{}").unwrap();
        let listed = list(root.path());
        assert_eq!(listed.len(), DEMOS.len() + 1);
        assert_eq!(listed.last().unwrap().name, "Mía");
        assert_eq!(prepare("Mía", root.path()).unwrap(), own.join("Mía"));
        assert!(prepare("Vacía", root.path()).is_err());
        assert!(prepare("../otra", root.path()).is_err());
    }

    #[test]
    fn a_demo_changed_by_the_user_is_respected() {
        let root = tempfile::tempdir().unwrap();
        let folder = root.path().join("Carta sin abrir");
        std::fs::create_dir(&folder).unwrap();
        std::fs::write(folder.join("nota.txt"), "mía").unwrap();

        assert_eq!(prepare("Carta sin abrir", root.path()).unwrap(), folder);
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 1);
    }
}
