//! [`Watches`]: which folders have to be watched for a repository.
//!
//! On Linux every folder costs a watch, and folders that git ignores can be many
//! times more than those it knows: of the 34,000 below that of Onyx itself, 144 hold
//! files of the repository. So git is asked which folders count: those with files it
//! knows, and those that are new and not ignored. Elsewhere the whole tree is watched
//! at once, for the price of more events.

use std::collections::{BTreeSet, HashSet};
use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::Sender;

use onyx_core::{AbsPath, EntryName};
use onyx_fs::{PathsWatch, Reach};
use onyx_jobs::Control;

use super::places::{Places, Signal};
use crate::{GitError, Read, RepoPath, Repository};

/// How folders are watched.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Way {
    /// One by one.
    Single,
    /// Everything below the top folder.
    Tree,
}

impl Way {
    pub(super) const fn of_system() -> Self {
        if cfg!(target_os = "linux") {
            Self::Single
        } else {
            Self::Tree
        }
    }
}

/// The limit of the system holds for all programs of the user together, so one
/// repository must not use it up.
const MOST: usize = 20_000;

/// Somebody may have unpacked something large and not told git to ignore it yet.
const MOST_NEW: usize = 1_000;

/// The watches for one repository. Dropping them ends the signals.
#[derive(Debug)]
pub(super) struct Watches {
    way: Way,
    watch: Option<PathsWatch>,
    /// The single folders.
    folders: HashSet<AbsPath>,
    /// Whether the data of git and the place of the repository are watched.
    basis: bool,
    /// Whether every folder that counts is watched.
    complete: bool,
    /// Whether [`update`](Self::update) has still to succeed.
    outdated: bool,
}

impl Watches {
    /// Watches the data of git and the place of the repository, but on Linux none of
    /// its folders yet.
    pub(super) fn start(way: Way, places: Places, signals: Sender<Signal>) -> Self {
        let mut wanted = vec![(places.root.clone(), Reach::Entries)];
        // Tells when the repository is deleted, and when it returns.
        wanted.extend(places.root.parent().map(|parent| (parent, Reach::Entries)));
        if let Some(data) = &places.data {
            wanted.push((data.own.clone(), Reach::Entries));
            if data.own != data.shared {
                wanted.push((data.shared.clone(), Reach::Entries));
            }
            // Both ways in which git can store branches.
            wanted.push((inside(&data.shared, "refs"), Reach::Below));
            wanted.push((inside(&data.shared, "reftable"), Reach::Entries));
        } else {
            wanted.push((inside(&places.root, ".git"), Reach::Entries));
        }
        if way == Way::Tree {
            wanted.retain(|(folder, _)| !folder.is_below(&places.root));
            wanted[0].1 = Reach::Below;
        }
        let places = Arc::new(places);
        let watch = PathsWatch::start(move |change| {
            if let Some(signal) = places.meaning(change) {
                // Fails only while the thread ends.
                let _ = signals.send(signal);
            }
        });
        let mut watches = Self {
            way,
            basis: watch.is_ok(),
            complete: true,
            outdated: true,
            watch: watch.inspect_err(|error| log::warn!("{error}")).ok(),
            folders: HashSet::new(),
        };
        for (folder, reach) in wanted {
            watches.add(&folder, reach);
        }
        watches.basis &= watches.complete;
        watches
    }

    pub(super) const fn are_complete(&self) -> bool {
        self.basis && self.complete && !self.outdated
    }

    /// Whether other folders may count than those that are watched.
    pub(super) const fn are_outdated(&self) -> bool {
        self.outdated
    }

    /// Whether a change of this entry changes which folders count.
    pub(super) fn depend_on(&self, entry: &Path) -> bool {
        self.way == Way::Single
            && (AbsPath::parse(entry).is_ok_and(|entry| self.folders.contains(&entry))
                || entry.symlink_metadata().is_ok_and(|entry| entry.is_dir()))
    }

    /// Lets go of a folder that was deleted or moved, and of what was in it. If there is
    /// one with the same name again, it is another one and needs a new watch.
    pub(super) fn forget(&mut self, entry: &Path) {
        let is_gone = |folder: &AbsPath| folder.as_path().starts_with(entry);
        let gone: Vec<_> = self.folders.extract_if(is_gone).collect();
        for folder in gone {
            self.remove(&folder);
        }
        self.outdated = true;
    }

    /// Watches the folders that count now, and no others.
    pub(super) fn update(
        &mut self,
        repository: &Repository,
        control: &Control,
    ) -> Result<(), GitError> {
        // Stays so if git fails now.
        self.outdated = self.way == Way::Single;
        if !self.outdated {
            return Ok(());
        }
        self.complete = true;
        let known = repository.read(&Read::KnownFiles, control)?;
        let mut wanted = folders_of(repository.root(), &known)?;
        for folder in &wanted {
            self.watch_folder(folder);
        }
        // Only now, so that a folder made in the meantime is either here or reported.
        let new = repository.read(&Read::NewFolders, control)?;
        self.watch_new(repository.root(), &new, &mut wanted)?;
        let old = self
            .folders
            .iter()
            .filter(|folder| !wanted.contains(*folder));
        for folder in old.cloned().collect::<Vec<_>>() {
            self.folders.remove(&folder);
            self.remove(&folder);
        }
        self.outdated = false;
        Ok(())
    }

    /// Goes through folders that git does not know. It names only the outermost.
    fn watch_new(
        &mut self,
        root: &AbsPath,
        answer: &[u8],
        wanted: &mut BTreeSet<AbsPath>,
    ) -> Result<(), GitError> {
        let mut open = Vec::new();
        for path in records(answer) {
            if let Some(folder) = path.strip_suffix(b"/") {
                let folder = RepoPath::parse(folder).map_err(|_| GitError::Misunderstood)?;
                open.push(folder.in_folder(root));
            }
        }
        let mut left = MOST_NEW;
        while let Some(folder) = open.pop() {
            // Another repository, which only counts as a whole.
            if folder.as_path().join(".git").symlink_metadata().is_ok() {
                continue;
            }
            if left == 0 {
                self.complete = false;
                break;
            }
            left -= 1;
            // Before looking into it, for the same reason as above.
            self.watch_folder(&folder);
            let entries = std::fs::read_dir(folder.as_path()).into_iter().flatten();
            for entry in entries.flatten() {
                // Links are not folders here.
                if entry.file_type().is_ok_and(|kind| kind.is_dir())
                    && let Ok(name) = EntryName::parse(entry.file_name())
                {
                    open.push(folder.join(&name));
                }
            }
            wanted.insert(folder);
        }
        Ok(())
    }

    fn watch_folder(&mut self, folder: &AbsPath) {
        if self.folders.contains(folder) {
            return;
        }
        if self.folders.len() >= MOST {
            self.complete = false;
        } else if self.add(folder, Reach::Entries) {
            self.folders.insert(folder.clone());
        }
    }

    fn remove(&mut self, folder: &AbsPath) {
        if let Some(watch) = &mut self.watch {
            watch.remove(folder);
        }
    }

    /// Says whether it is watched now. One that is missing is not a problem: whatever
    /// is around it reports when it comes.
    fn add(&mut self, folder: &AbsPath, reach: Reach) -> bool {
        let Some(watch) = &mut self.watch else {
            return false;
        };
        match watch.add(folder, reach) {
            Ok(()) => true,
            Err(error) => {
                if folder.as_path().symlink_metadata().is_ok() {
                    log::warn!("{error}");
                    self.complete = false;
                }
                false
            }
        }
    }
}

/// All folders that lead to these files, and the top one.
fn folders_of(root: &AbsPath, files: &[u8]) -> Result<BTreeSet<AbsPath>, GitError> {
    let mut names = HashSet::new();
    for file in records(files) {
        let mut path = file;
        while let Some(end) = path.iter().rposition(|byte| *byte == b'/') {
            path = &path[..end];
            if !names.insert(path) {
                break;
            }
        }
    }
    let mut folders = BTreeSet::from([root.clone()]);
    for name in names {
        let folder = RepoPath::parse(name).map_err(|_| GitError::Misunderstood)?;
        folders.insert(folder.in_folder(root));
    }
    Ok(folders)
}

fn records(answer: &[u8]) -> impl Iterator<Item = &[u8]> {
    let records = answer.split(|byte| *byte == 0);
    records.filter(|record| !record.is_empty())
}

fn inside(folder: &AbsPath, name: &str) -> AbsPath {
    // These names are ours, and always valid.
    EntryName::parse(name).map_or_else(|_| folder.clone(), |name| folder.join(&name))
}

#[cfg(test)]
#[cfg(target_os = "linux")]
mod tests;
