//! Undo and redo. Projects are small (audio lives in files), so remembering
//! whole copies is simpler and safer than reversing each edit.

use std::time::{Duration, Instant};

use crate::model::project::Project;

const MAX_STEPS: usize = 300;
/// Edits with the same key closer than this become a single step.
const MERGE_WINDOW: Duration = Duration::from_millis(800);

#[derive(Default)]
pub struct History {
    past: Vec<Project>,
    future: Vec<Project>,
    last_merge: Option<(String, Instant)>,
}

impl History {
    /// Remembers how the project was before a change.
    pub fn record(&mut self, before: Project, merge_key: Option<String>) {
        let now = Instant::now();
        let continues = match (&self.last_merge, &merge_key) {
            (Some((last, at)), Some(key)) => last == key && now - *at < MERGE_WINDOW,
            _ => false,
        };
        self.last_merge = merge_key.map(|key| (key, now));
        self.future.clear();
        if continues {
            return;
        }

        self.past.push(before);
        if self.past.len() > MAX_STEPS {
            self.past.remove(0);
        }
    }

    /// Swaps the current project for the previous one. Returns whether there
    /// was something to undo.
    pub fn undo(&mut self, current: &mut Project) -> bool {
        self.last_merge = None;
        step(&mut self.past, &mut self.future, current)
    }

    pub fn redo(&mut self, current: &mut Project) -> bool {
        self.last_merge = None;
        step(&mut self.future, &mut self.past, current)
    }

    pub fn can_undo(&self) -> bool {
        !self.past.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.future.is_empty()
    }
}

fn step(from: &mut Vec<Project>, to: &mut Vec<Project>, current: &mut Project) -> bool {
    let Some(target) = from.pop() else {
        return false;
    };
    to.push(std::mem::replace(current, target));
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing;

    fn named(name: &str) -> Project {
        Project {
            name: name.into(),
            ..testing::project()
        }
    }

    #[test]
    fn undo_and_redo_walk_through_every_step() {
        let mut history = History::default();
        let mut current = named("a");
        for next in ["b", "c"] {
            history.record(current.clone(), None);
            current = named(next);
        }

        assert!(history.undo(&mut current) && history.undo(&mut current));
        assert_eq!(current, named("a"));
        assert!(!history.undo(&mut current));

        assert!(history.redo(&mut current) && history.redo(&mut current));
        assert_eq!(current, named("c"));
        assert!(!history.can_redo());
    }

    #[test]
    fn a_new_change_forgets_what_was_undone() {
        let mut history = History::default();
        let mut current = named("a");
        history.record(current.clone(), None);
        current.name = "b".into();
        history.undo(&mut current);
        history.record(current, None);

        assert!(!history.can_redo());
    }

    #[test]
    fn dragging_a_slider_is_a_single_step() {
        let mut history = History::default();
        let mut current = named("a");
        for next in ["b", "c", "d"] {
            history.record(current.clone(), Some("volume 1".into()));
            current = named(next);
        }

        history.undo(&mut current);
        assert_eq!(current, named("a"));
        assert!(!history.can_undo());
    }
}
