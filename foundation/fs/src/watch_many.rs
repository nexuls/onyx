//! [`FoldersWatch`]: notices entries that come and go in many folders at once.
//!
//! Works only on Linux, where a watch costs next to nothing. Windows would keep each
//! watched folder open, so that nobody could rename or delete what is around it, and
//! macOS starts all over with every folder that is added.

use std::path::Path;

use notify::event::ModifyKind;
use notify::{Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher as _};
use onyx_core::AbsPath;

use crate::WatchError;

/// Reports the folders it was given until it is dropped.
#[derive(Debug)]
pub struct FoldersWatch {
    watcher: RecommendedWatcher,
}

impl FoldersWatch {
    /// Watches nothing yet. `on_change` is called on another thread with a folder
    /// whose entries are others now, and must return quickly. `None` where this
    /// does not work.
    ///
    /// # Errors
    ///
    /// Fails when the user has reached the limit of the system.
    pub fn start(on_change: impl Fn(&Path) + Send + 'static) -> Result<Option<Self>, WatchError> {
        if !cfg!(target_os = "linux") {
            return Ok(None);
        }
        let watcher = notify::recommended_watcher(move |event: notify::Result<Event>| {
            let Ok(event) = event else { return };
            let moves = matches!(
                event.kind,
                EventKind::Create(_)
                    | EventKind::Remove(_)
                    | EventKind::Modify(ModifyKind::Name(_))
            );
            if moves {
                event
                    .paths
                    .iter()
                    .filter_map(|path| path.parent())
                    .for_each(&on_change);
            }
        })?;
        Ok(Some(Self { watcher }))
    }

    /// Watches one more folder. Does nothing new for one that is watched already.
    ///
    /// # Errors
    ///
    /// Fails when the folder is gone or the limit of the system is reached.
    pub fn add(&mut self, folder: &AbsPath) -> Result<(), WatchError> {
        let folder = folder.as_path();
        Ok(self.watcher.watch(folder, RecursiveMode::NonRecursive)?)
    }
}

#[cfg(test)]
#[cfg(target_os = "linux")]
mod tests {
    use std::path::PathBuf;
    use std::sync::mpsc::channel;
    use std::time::Duration;

    use onyx_testkit::Tree;

    use super::*;

    #[test]
    fn only_entries_that_come_and_go_are_reported() {
        let tree = Tree::new(&["one/a", "two/b"]);
        let (sender, folders) = channel::<PathBuf>();
        let watch = FoldersWatch::start(move |folder| {
            let _ = sender.send(folder.to_path_buf());
        });
        let mut watch = watch.unwrap().unwrap();
        for folder in ["one", "two"] {
            watch
                .add(&AbsPath::parse(tree.at(folder)).unwrap())
                .unwrap();
        }
        // The content of a file is not what counts.
        tree.write("one/a", "longer");
        tree.write("two/c", "");
        let next = || folders.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(next(), tree.at("two"));
        tree.remove("one/a");
        assert_eq!(next(), tree.at("one"));
    }
}
