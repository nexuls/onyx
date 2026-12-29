//! Notices when something in a folder changes.
//!
//! What the system reports differs a lot between platforms and is often
//! incomplete, so a [`Hint`] says only where to look again. The receiver reads
//! the disk to learn what is true now.
//!
//! The parent folder is watched as well. That is the only way to learn that the
//! folder itself was renamed, or came back after it was deleted, as happens when
//! git switches branches.

use std::path::{Path, PathBuf};

use notify::event::{AccessKind, AccessMode};
use notify::{Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher as _};
use onyx_core::{AbsPath, EntryName};

/// Where something may have changed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Hint {
    /// An entry was created, changed, renamed or deleted.
    Entry(EntryName),
    /// The folder itself was, so the watch may no longer work. Start a new one.
    Folder,
    /// Changes were lost, for example because there were too many.
    Unknown,
}

/// The folder cannot be watched. This happens on some network file systems, or
/// when the user has reached the system's limit of watches.
#[derive(Debug, thiserror::Error)]
#[error("changes in the folder cannot be watched: {0}")]
pub struct WatchError(#[from] notify::Error);

/// Reports changes until it is dropped.
#[derive(Debug)]
pub struct FolderWatch {
    _watcher: RecommendedWatcher,
}

impl FolderWatch {
    /// Watches a folder, but not the folders inside it. `on_hint` is called on
    /// another thread and must return quickly.
    ///
    /// Start the watch before reading the folder. In the other order, a change
    /// between the two would be missed.
    ///
    /// # Errors
    ///
    /// Fails when neither the folder nor its parent can be watched. A missing
    /// folder with a readable parent works: its return is reported.
    pub fn start(
        folder: &AbsPath,
        on_hint: impl Fn(Hint) + Send + 'static,
    ) -> Result<Self, WatchError> {
        let places = Places::of(folder);
        let mut watcher = notify::recommended_watcher(move |event| match event {
            Ok(event) => places.hints(&event).into_iter().for_each(&on_hint),
            Err(error) => {
                log::warn!("a folder watch reported an error: {error}");
                on_hint(Hint::Unknown);
            }
        })?;
        let itself = watcher.watch(folder.as_path(), RecursiveMode::NonRecursive);
        let parent = folder
            .parent()
            .map(|parent| watcher.watch(parent.as_path(), RecursiveMode::NonRecursive));
        if let (Err(error), None | Some(Err(_))) = (itself, parent) {
            return Err(error.into());
        }
        Ok(Self { _watcher: watcher })
    }
}

/// The watched folder as it may be spelled in reports. macOS reports the real
/// path when the folder was opened through a link.
struct Places(Vec<PathBuf>);

impl Places {
    fn of(folder: &AbsPath) -> Self {
        let given = folder.as_path().to_path_buf();
        let real = given.canonicalize().ok().filter(|real| *real != given);
        Self(std::iter::once(given).chain(real).collect())
    }

    fn hints(&self, event: &Event) -> Vec<Hint> {
        if event.need_rescan() {
            return vec![Hint::Unknown];
        }
        // Reading changes nothing. Our own listing would otherwise trigger the
        // next one, without end.
        if let EventKind::Access(kind) = event.kind
            && kind != AccessKind::Close(AccessMode::Write)
        {
            return Vec::new();
        }
        let paths = event.paths.iter();
        paths.filter_map(|path| self.hint(path)).collect()
    }

    /// Reports about siblings of the folder come from watching the parent, and
    /// do not concern us.
    fn hint(&self, path: &Path) -> Option<Hint> {
        if self.0.iter().any(|folder| folder == path) {
            return Some(Hint::Folder);
        }
        let inside = path
            .parent()
            .is_some_and(|parent| self.0.iter().any(|f| f == parent));
        let name = path.file_name().filter(|_| inside)?;
        EntryName::parse(name).ok().map(Hint::Entry)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::{Receiver, channel};
    use std::time::Duration;

    use onyx_testkit::Tree;

    use super::*;

    fn watch(folder: &AbsPath) -> (FolderWatch, Receiver<Hint>) {
        let (sender, hints) = channel();
        let watch = FolderWatch::start(folder, move |hint| {
            // The test may have ended.
            let _ = sender.send(hint);
        });
        (watch.unwrap(), hints)
    }

    /// Fails if the hint does not come. Others may come first.
    fn expect(hints: &Receiver<Hint>, wanted: &Hint) {
        while hints.recv_timeout(Duration::from_secs(5)).expect("a hint") != *wanted {}
    }

    fn entry(name: &str) -> Hint {
        Hint::Entry(EntryName::parse(name).unwrap())
    }

    #[test]
    fn every_kind_of_change_gives_a_hint() {
        let tree = Tree::new(&["old", "inner/"]);
        let (_watch, hints) = watch(&tree.path());
        tree.write("new", "");
        expect(&hints, &entry("new"));
        tree.write("old", "longer");
        expect(&hints, &entry("old"));
        tree.rename("old", "renamed");
        expect(&hints, &entry("renamed"));
        tree.remove("inner");
        expect(&hints, &entry("inner"));
    }

    #[test]
    fn a_folder_that_goes_and_returns_is_noticed() {
        let tree = Tree::new(&["project/a"]);
        let project = AbsPath::parse(tree.at("project")).unwrap();
        let (watch_one, hints) = watch(&project);
        tree.remove("project");
        expect(&hints, &Hint::Folder);
        drop(watch_one);

        let (_watch, hints) = watch(&project);
        tree.write("project/a", "");
        expect(&hints, &Hint::Folder);
    }

    #[test]
    fn reading_and_siblings_give_no_hint() {
        let tree = Tree::new(&["project/a", "sibling/"]);
        let project = AbsPath::parse(tree.at("project")).unwrap();
        let (_watch, hints) = watch(&project);
        // macOS also reports what happened shortly before.
        if cfg!(target_vendor = "apple") {
            while hints.recv_timeout(Duration::from_millis(500)).is_ok() {}
        }
        let _ = std::fs::read_dir(project.as_path()).unwrap().count();
        std::fs::read(tree.at("project/a")).unwrap();
        tree.remove("sibling");
        // Reports arrive in order, so nothing may come before this one.
        tree.write("project/last", "");
        let first = hints.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(first, entry("last"));
    }
}
