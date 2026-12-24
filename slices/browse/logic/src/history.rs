//! [`History`]: where the user has been, for back and forward.

use onyx_core::{AbsPath, EntryName};

/// A folder, and what to return to in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Visit {
    /// The folder.
    pub folder: AbsPath,
    /// The entry the keyboard was on.
    pub cursor: Option<EntryName>,
    /// The first entry that was visible, to restore the scroll position.
    pub top: Option<EntryName>,
}

impl Visit {
    /// A first visit, starting at the top.
    #[must_use]
    pub fn new(folder: AbsPath) -> Self {
        Self {
            folder,
            cursor: None,
            top: None,
        }
    }
}

/// The current folder with those before and after it.
#[derive(Clone, Debug)]
pub struct History {
    back: Vec<Visit>,
    now: Visit,
    forward: Vec<Visit>,
}

impl History {
    /// Starts at a folder.
    #[must_use]
    pub fn new(folder: AbsPath) -> Self {
        Self {
            back: Vec::new(),
            now: Visit::new(folder),
            forward: Vec::new(),
        }
    }

    /// The current visit. Keep it up to date before leaving.
    #[must_use]
    pub fn now(&self) -> &Visit {
        &self.now
    }

    /// Remembers what to return to in the current folder.
    pub fn remember(&mut self, cursor: Option<EntryName>, top: Option<EntryName>) {
        self.now.cursor = cursor;
        self.now.top = top;
    }

    /// Goes to a folder. What was ahead is forgotten, as in a web browser.
    pub fn go(&mut self, visit: Visit) {
        self.back.push(std::mem::replace(&mut self.now, visit));
        self.forward.clear();
    }

    /// Goes elsewhere without keeping the current folder, for one that turned
    /// out to be the wrong place.
    pub fn replace(&mut self, visit: Visit) {
        self.now = visit;
    }

    /// Goes one step back. Returns `false` at the start.
    pub fn back(&mut self) -> bool {
        Self::step(&mut self.back, &mut self.now, &mut self.forward)
    }

    /// Goes one step forward again. Returns `false` at the end.
    pub fn forward(&mut self) -> bool {
        Self::step(&mut self.forward, &mut self.now, &mut self.back)
    }

    /// Whether there is somewhere to go back to.
    #[must_use]
    pub fn can_go_back(&self) -> bool {
        !self.back.is_empty()
    }

    /// Whether there is somewhere to go forward to.
    #[must_use]
    pub fn can_go_forward(&self) -> bool {
        !self.forward.is_empty()
    }

    fn step(from: &mut Vec<Visit>, now: &mut Visit, to: &mut Vec<Visit>) -> bool {
        let Some(next) = from.pop() else {
            return false;
        };
        to.push(std::mem::replace(now, next));
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn visit(path: &str) -> Visit {
        // Works on every system, unlike a path that starts with a slash.
        let folder = std::env::temp_dir().join(path);
        Visit::new(AbsPath::parse(folder).unwrap())
    }

    #[test]
    fn back_and_forward_restore_what_was_remembered() {
        let mut history = History::new(visit("a").folder);
        let cursor = EntryName::parse("b").unwrap();
        history.remember(Some(cursor.clone()), None);
        history.go(visit("b"));
        assert!(history.back());
        assert_eq!(history.now().cursor, Some(cursor));
        assert!(!history.back());
        assert!(history.forward());
        assert_eq!(*history.now(), visit("b"));
    }

    #[test]
    fn a_new_folder_forgets_what_was_ahead() {
        let mut history = History::new(visit("a").folder);
        history.go(visit("b"));
        history.back();
        history.go(visit("c"));
        assert!(!history.can_go_forward());
        assert!(history.can_go_back());
    }
}
