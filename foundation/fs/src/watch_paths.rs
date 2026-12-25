//! [`PathsWatch`]: notices changes in a set of folders that grows and shrinks.
//!
//! For work that depends on many places at once, such as the state of a git
//! repository. Which folders matter is decided by the caller: on Linux every folder
//! costs a watch of its own, and there is a limit for all programs of the user
//! together. Elsewhere the system watches everything below a folder in one go.
//!
//! Links are never followed. A link to `/` would otherwise watch the whole disk.

use std::path::PathBuf;

use notify::event::{AccessKind, AccessMode, ModifyKind};
use notify::{Config, Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher as _};
use onyx_core::AbsPath;

use crate::WatchError;

/// How much of a folder is watched.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Reach {
    /// Its entries, but not what is inside of those.
    Entries,
    /// Everything below it.
    Below,
}

/// What may have changed. As everywhere, the disk knows better.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change {
    /// Something with this path came, went, or has another name now.
    Entry(PathBuf),
    /// The content or the permissions of something.
    Content(PathBuf),
    /// Changes were lost, for example because there were too many.
    Unknown,
}

/// Reports changes until it is dropped.
#[derive(Debug)]
pub struct PathsWatch(RecommendedWatcher);

impl PathsWatch {
    /// Watches nothing yet. `on_change` is called on another thread and must return
    /// quickly.
    ///
    /// # Errors
    ///
    /// Fails when the system has no more room for watches.
    pub fn start(on_change: impl Fn(Change) + Send + 'static) -> Result<Self, WatchError> {
        let report = move |event: notify::Result<Event>| match event {
            Ok(event) => changes(event).into_iter().for_each(&on_change),
            Err(error) => {
                log::warn!("a watch reported an error: {error}");
                on_change(Change::Unknown);
            }
        };
        let config = Config::default().with_follow_symlinks(false);
        Ok(Self(RecommendedWatcher::new(report, config)?))
    }

    /// Watches one more folder. Start this before reading what is in it.
    ///
    /// Adding a folder again is harmless, and needed if it may have been deleted and
    /// created since.
    ///
    /// # Errors
    ///
    /// Fails when the folder is gone or cannot be watched.
    pub fn add(&mut self, folder: &AbsPath, reach: Reach) -> Result<(), WatchError> {
        let mode = match reach {
            Reach::Entries => RecursiveMode::NonRecursive,
            Reach::Below => RecursiveMode::Recursive,
        };
        Ok(self.0.watch(folder.as_path(), mode)?)
    }

    /// Leaves a folder alone again. Does nothing if it is not watched, since the
    /// system forgets a folder that is deleted.
    pub fn remove(&mut self, folder: &AbsPath) {
        let _ = self.0.unwatch(folder.as_path());
    }
}

fn changes(event: Event) -> Vec<Change> {
    if event.need_rescan() {
        return vec![Change::Unknown];
    }
    let kind = match event.kind {
        EventKind::Create(_) | EventKind::Remove(_) | EventKind::Modify(ModifyKind::Name(_)) => {
            Change::Entry
        }
        // Reading changes nothing, and would cause the next reading.
        EventKind::Access(kind) if kind != AccessKind::Close(AccessMode::Write) => {
            return Vec::new();
        }
        EventKind::Access(_) | EventKind::Modify(_) | EventKind::Any | EventKind::Other => {
            Change::Content
        }
    };
    event.paths.into_iter().map(kind).collect()
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::{Receiver, channel};
    use std::time::Duration;

    use onyx_testkit::Tree;

    use super::*;

    fn watch() -> (PathsWatch, Receiver<Change>) {
        let (sender, changes) = channel();
        let watch = PathsWatch::start(move |change| {
            // The test may have ended.
            let _ = sender.send(change);
        });
        (watch.unwrap(), changes)
    }

    fn at(tree: &Tree, name: &str) -> AbsPath {
        AbsPath::parse(tree.at(name).canonicalize().unwrap()).unwrap()
    }

    /// Waits for a change, and returns all that came before it.
    fn until(changes: &Receiver<Change>, wanted: &Change) -> Vec<Change> {
        let mut before = Vec::new();
        loop {
            let change = changes.recv_timeout(Duration::from_secs(5));
            let change = change.expect("a change");
            if change == *wanted {
                return before;
            }
            before.push(change);
        }
    }

    #[test]
    fn changes_below_a_folder_are_told_apart() {
        let tree = Tree::new(&["refs/heads/main"]);
        let (mut watch, changes) = watch();
        let refs = at(&tree, "refs");
        watch.add(&refs, Reach::Below).unwrap();
        let main = refs.as_path().join("heads/main");
        tree.write("refs/heads/main", "content");
        until(&changes, &Change::Content(main.clone()));
        tree.rename("refs/heads/main", "refs/heads/other");
        until(&changes, &Change::Entry(main));
        // Also in folders that are new.
        tree.write("refs/tags/a/b", "");
        until(&changes, &Change::Entry(refs.as_path().join("tags")));
    }

    /// Only Linux watches single folders; the others may tell more.
    #[cfg(target_os = "linux")]
    #[test]
    fn only_the_wanted_folders_are_watched() {
        let tree = Tree::new(&["one/a", "two/deep/", "three/"]);
        let (mut watch, changes) = watch();
        for name in ["one", "two", "three"] {
            watch.add(&at(&tree, name), Reach::Entries).unwrap();
        }
        watch.remove(&at(&tree, "one"));
        watch.remove(&at(&tree, "one"));
        std::fs::read(tree.at("one/a")).unwrap();
        tree.write("one/a", "content");
        tree.write("two/deep/a", "");
        tree.write("three/last", "");
        let before = until(&changes, &Change::Entry(tree.at("three/last")));
        assert_eq!(before, []);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn links_are_not_followed() {
        let tree = Tree::new(&["watched/inner/", "outside/"]);
        tree.link("watched/link", "../outside");
        let (mut watch, changes) = watch();
        watch.add(&at(&tree, "watched"), Reach::Below).unwrap();
        tree.write("outside/a", "");
        tree.write("watched/inner/last", "");
        let before = until(&changes, &Change::Entry(tree.at("watched/inner/last")));
        assert_eq!(before, []);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_folder_that_returns_can_be_added_again() {
        let tree = Tree::new(&["a/b"]);
        let (mut watch, changes) = watch();
        let folder = at(&tree, "a");
        watch.add(&folder, Reach::Entries).unwrap();
        tree.remove("a");
        until(&changes, &Change::Entry(folder.as_path().to_path_buf()));
        assert!(watch.add(&folder, Reach::Entries).is_err());
        tree.write("a/b", "");
        watch.add(&folder, Reach::Entries).unwrap();
        tree.write("a/c", "");
        until(&changes, &Change::Entry(tree.at("a/c")));
    }
}
