//! [`FileWatch`]: notices when something happens to one file.
//!
//! The folder is watched and not the file, because most programs save by putting
//! a new file in the place of the old one. The report says only that it is time
//! to look: `Seen::is_current` tells whether the content is another one.

use onyx_core::AbsPath;
use onyx_fs::{FolderWatch, Hint, WatchError};

/// Reports until it is dropped.
#[derive(Debug)]
pub struct FileWatch {
    _folder: FolderWatch,
}

impl FileWatch {
    /// Watches a file. `on_hint` is called on another thread and must return
    /// quickly. A link is followed. Blocks for a moment.
    ///
    /// # Errors
    ///
    /// Fails when the folder cannot be watched.
    pub fn start(
        file: &AbsPath,
        on_hint: impl Fn() + Send + 'static,
    ) -> Result<Option<Self>, WatchError> {
        let real = file.as_path().canonicalize().ok();
        let real = real.and_then(|real| AbsPath::parse(real).ok());
        let real = real.unwrap_or_else(|| file.clone());
        let (Some(folder), Some(name)) = (real.parent(), real.name()) else {
            return Ok(None);
        };
        let folder = FolderWatch::start(&folder, move |hint| match hint {
            Hint::Entry(entry) if entry != name => {}
            Hint::Entry(_) | Hint::Folder | Hint::Unknown => on_hint(),
        })?;
        Ok(Some(Self { _folder: folder }))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::channel;
    use std::time::Duration;

    use onyx_testkit::Tree;

    use super::*;

    #[test]
    fn only_its_own_file_is_reported() {
        let tree = Tree::new(&["a = 1", "b = 1"]);
        let (sender, hints) = channel();
        let file = AbsPath::parse(tree.at("a")).unwrap();
        let watch = FileWatch::start(&file, move || {
            // The test may have ended.
            let _ = sender.send(());
        });
        let _watch = watch.unwrap().unwrap();
        // macOS also reports what happened shortly before.
        if cfg!(target_vendor = "apple") {
            while hints.recv_timeout(Duration::from_millis(500)).is_ok() {}
        }
        tree.write("b", "2");
        let quiet = hints.recv_timeout(Duration::from_millis(100));
        assert!(quiet.is_err());
        tree.write("a", "2");
        hints.recv_timeout(Duration::from_secs(5)).unwrap();
    }
}
