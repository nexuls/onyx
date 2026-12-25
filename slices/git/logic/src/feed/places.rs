//! [`Places`]: what a change on the disk means for a repository.

use std::path::{Path, PathBuf};

use onyx_core::AbsPath;
use onyx_fs::Change;

/// Why the thread has to act.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Signal {
    /// A file or the data of git changed. Read the state again.
    Changed,
    /// Something with this path came or went. If it is a folder, other folders have
    /// to be watched than before.
    Entry(PathBuf),
    /// It may be that other folders have to be watched.
    Folders,
    /// The repository may be another one now, or changes were lost. Start all over.
    Replaced,
    /// The user or the app wants to know now.
    Refresh,
}

/// Where git keeps its data.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Data {
    /// What belongs to this worktree: its index, and what is checked out.
    pub(super) own: AbsPath,
    /// What all worktrees share: branches and commits. Often the same folder.
    pub(super) shared: AbsPath,
}

/// The folders that decide what a change means.
#[derive(Clone, Debug)]
pub(super) struct Places {
    pub(super) root: AbsPath,
    /// `None` as long as git does not find it, for example while it clones.
    pub(super) data: Option<Data>,
}

/// These say nothing about branches or files, but change with every commit.
const SILENT: [&str; 3] = ["objects", "logs", "lfs"];

impl Places {
    /// `None` if a change does not matter.
    pub(super) fn meaning(&self, change: Change) -> Option<Signal> {
        let (path, is_entry) = match change {
            // A folder may have gone and come back, and is no longer watched.
            Change::Unknown => return Some(Signal::Replaced),
            Change::Entry(path) => (path, true),
            Change::Content(path) => (path, false),
        };
        let root = self.root.as_path();
        if is_entry && (path == root || path == root.join(".git")) {
            return Some(Signal::Replaced);
        }
        let Some(data) = &self.data else {
            return path.starts_with(root).then_some(Signal::Replaced);
        };
        for data in [&data.own, &data.shared] {
            if let Ok(inside) = path.strip_prefix(data.as_path()) {
                return in_data(inside);
            }
        }
        // The folder around the repository is watched as well.
        if !path.starts_with(root) || path == root {
            return None;
        }
        if is_entry {
            Some(Signal::Entry(path))
        } else if path.file_name().is_some_and(|name| name == ".gitignore") {
            Some(Signal::Folders)
        } else {
            Some(Signal::Changed)
        }
    }
}

fn in_data(inside: &Path) -> Option<Signal> {
    // Git writes a file under this name first, and then renames it.
    let is_lock = inside.extension().is_some_and(|ending| ending == "lock");
    if is_lock || SILENT.iter().any(|folder| inside.starts_with(folder)) {
        None
    } else if inside == Path::new("index") {
        // Files in other folders may be known to git now.
        Some(Signal::Folders)
    } else {
        Some(Signal::Changed)
    }
}

#[cfg(test)]
#[cfg(unix)]
mod tests {
    use super::*;

    fn path(text: &str) -> AbsPath {
        AbsPath::parse(text).unwrap()
    }

    #[test]
    fn a_change_means_what_its_place_says() {
        let mut places = Places {
            root: path("/a/repo"),
            data: Some(Data {
                own: path("/a/repo/.git"),
                shared: path("/b/.git"),
            }),
        };
        let entry = |text: &str| Change::Entry(text.into());
        let content = |text: &str| Change::Content(text.into());
        let file = Signal::Entry("/a/repo/f".into());
        for (change, meaning) in [
            (entry("/a/repo/f"), Some(file)),
            (content("/a/repo/f"), Some(Signal::Changed)),
            (content("/a/repo/x/.gitignore"), Some(Signal::Folders)),
            (content("/a/repo"), None),
            (entry("/a/repo"), Some(Signal::Replaced)),
            (entry("/a/repo/.git"), Some(Signal::Replaced)),
            (entry("/a/other"), None),
            (entry("/a/repository"), None),
            (entry("/a/repo/.git/index.lock"), None),
            (entry("/a/repo/.git/index"), Some(Signal::Folders)),
            (entry("/a/repo/.git/HEAD"), Some(Signal::Changed)),
            (content("/a/repo/.git/objects/ab/c"), None),
            (entry("/b/.git/refs/heads/main"), Some(Signal::Changed)),
            (entry("/b/.git/refs/heads/main.lock"), None),
            (content("/b/.git/logs/HEAD"), None),
            (Change::Unknown, Some(Signal::Replaced)),
        ] {
            assert_eq!(places.meaning(change.clone()), meaning, "{change:?}");
        }
        places.data = None;
        let head = entry("/a/repo/.git/HEAD");
        assert_eq!(places.meaning(head), Some(Signal::Replaced));
        assert_eq!(places.meaning(entry("/a/other")), None);
    }
}
