//! [`Tree`]: which folders are unfolded, and the lines that this makes.

use std::collections::{BTreeSet, HashMap};

use onyx_core::{AbsPath, EntryName};
use onyx_fs::FolderError;

use crate::{Fold, HiddenNames, Line, Listing, News};

/// A folder with everything that is unfolded in it.
///
/// It reads nothing by itself. Whoever unfolds a folder has to ask the
/// [`Feed`](crate::Feed) for its content, and hand over what arrives.
#[derive(Debug)]
pub struct Tree {
    root: AbsPath,
    /// Folders below the root. One may be in a folder that is folded, and appears
    /// as it was once that is unfolded again.
    unfolded: BTreeSet<AbsPath>,
    known: HashMap<AbsPath, Result<Listing, FolderError>>,
    /// What gets no line. Everything else knows of it as of any other file.
    hidden: HiddenNames,
    lines: Vec<Line>,
}

impl Tree {
    /// The tree of a folder. Of `unfolded`, those outside of it are left out.
    #[must_use]
    pub fn new(root: AbsPath, unfolded: impl IntoIterator<Item = AbsPath>) -> Self {
        let unfolded = unfolded.into_iter();
        Self {
            unfolded: unfolded.filter(|folder| folder.is_below(&root)).collect(),
            root,
            known: HashMap::new(),
            hidden: HiddenNames::default(),
            lines: Vec::new(),
        }
    }

    /// The folder that is shown as a tree.
    #[must_use]
    pub const fn root(&self) -> &AbsPath {
        &self.root
    }

    /// The folders below it that are unfolded, to unfold them again some day.
    pub fn unfolded(&self) -> impl Iterator<Item = &AbsPath> {
        self.unfolded.iter()
    }

    /// Leaves out what has one of these names. Says whether these are others than before.
    pub fn hide(&mut self, names: HiddenNames) -> bool {
        let new = self.hidden != names;
        if new {
            self.hidden = names;
            self.arrange();
        }
        new
    }

    /// Whether the root holds something, which may be hidden.
    #[must_use]
    pub fn has_content(&self) -> bool {
        let listing = self.known.get(&self.root).and_then(|it| it.as_ref().ok());
        listing.is_some_and(|listing| listing.iter().next().is_some())
    }

    /// Everything that can be seen, from top to bottom.
    #[must_use]
    pub fn lines(&self) -> &[Line] {
        &self.lines
    }

    /// The line of something, if it can be seen.
    #[must_use]
    pub fn position(&self, path: &AbsPath) -> Option<usize> {
        self.lines.iter().position(|line| line.path == *path)
    }

    /// Why the root cannot be shown, if so.
    #[must_use]
    pub fn problem(&self) -> Option<&FolderError> {
        self.known.get(&self.root)?.as_ref().err()
    }

    /// Whether the root has been read, or cannot be.
    #[must_use]
    pub fn is_known(&self) -> bool {
        self.known.contains_key(&self.root)
    }

    /// Whether a folder of the tree is known to hold something of this name.
    #[must_use]
    pub fn has(&self, folder: &AbsPath, name: &EntryName) -> bool {
        let listing = self.known.get(folder).and_then(|known| known.as_ref().ok());
        listing.is_some_and(|listing| listing.has(name))
    }

    /// Shows what is in a folder. Says whether that is new, and has to be read.
    pub fn unfold(&mut self, folder: &AbsPath) -> bool {
        let new = folder.is_below(&self.root) && self.unfolded.insert(folder.clone());
        if new {
            self.arrange();
        }
        new
    }

    /// Hides what is in a folder. Says whether it was shown.
    pub fn fold(&mut self, folder: &AbsPath) -> bool {
        let was_open = self.unfolded.remove(folder);
        if was_open {
            self.known.remove(folder);
            self.arrange();
        }
        was_open
    }

    /// Folds everything, and returns what was unfolded.
    pub fn fold_all(&mut self) -> Vec<AbsPath> {
        let folded: Vec<_> = std::mem::take(&mut self.unfolded).into_iter().collect();
        self.known.retain(|folder, _| *folder == self.root);
        self.arrange();
        folded
    }

    /// Unfolds every folder around something, so that it can be seen. Returns
    /// those that have to be read.
    pub fn reveal(&mut self, path: &AbsPath) -> Vec<AbsPath> {
        let mut around = Vec::new();
        let mut next = path.parent();
        while let Some(folder) = next.filter(|folder| folder.is_below(&self.root)) {
            next = folder.parent();
            around.push(folder);
        }
        around.retain(|folder| self.unfolded.insert(folder.clone()));
        if !around.is_empty() {
            self.arrange();
        }
        around
    }

    /// Takes in what a folder holds now. Returns the folders that are gone, which
    /// nobody has to watch any more.
    pub fn receive(&mut self, news: News) -> Vec<AbsPath> {
        let News { folder, listing } = news;
        if folder != self.root && !self.unfolded.contains(&folder) {
            // It was folded while this was on its way.
            return Vec::new();
        }
        let gone: Vec<_> = match &listing {
            Ok(listing) => {
                let below = self.unfolded.iter().filter(|open| open.is_below(&folder));
                let lost = below.filter(|open| {
                    let child = child_towards(&folder, open);
                    !listing.iter().any(|entry| {
                        entry.kind.opens_as_folder() && child.as_ref() == Some(&entry.name)
                    })
                });
                lost.cloned().collect()
            }
            Err(_) => Vec::new(),
        };
        for folder in &gone {
            self.unfolded.remove(folder);
            self.known.remove(folder);
        }
        self.known.insert(folder, listing);
        self.arrange();
        gone
    }

    /// Something was moved or renamed. Folders stay unfolded under their new name.
    /// Returns the old names, and the new ones that have to be read.
    pub fn follow_move(&mut self, from: &AbsPath, to: &AbsPath) -> (Vec<AbsPath>, Vec<AbsPath>) {
        let moved = self.unfolded.iter();
        let moved = moved.filter_map(|old| Some((old.clone(), old.moved_along(from, to)?)));
        let (old, mut new): (Vec<_>, Vec<_>) = moved.unzip();
        for folder in &old {
            self.unfolded.remove(folder);
            self.known.remove(folder);
        }
        new.retain(|folder| folder.is_below(&self.root) && self.unfolded.insert(folder.clone()));
        if !old.is_empty() {
            self.arrange();
        }
        (old, new)
    }

    fn arrange(&mut self) {
        let mut lines = Vec::new();
        self.add_lines(&self.root, 0, &mut lines);
        self.lines = lines;
    }

    fn add_lines(&self, folder: &AbsPath, depth: usize, lines: &mut Vec<Line>) {
        let Some(Ok(listing)) = self.known.get(folder) else {
            return;
        };
        for entry in listing.iter().filter(|it| !self.hidden.hide(&it.name)) {
            let path = folder.join(&entry.name);
            let open = entry.kind.opens_as_folder() && self.unfolded.contains(&path);
            let fold = match self.known.get(&path) {
                _ if !entry.kind.opens_as_folder() => Fold::Leaf,
                Some(Err(error)) if open => Fold::Unreadable(error.clone()),
                _ if open => Fold::Unfolded,
                _ => Fold::Folded,
            };
            lines.push(Line {
                path: path.clone(),
                entry: entry.clone(),
                depth,
                fold,
            });
            if open {
                self.add_lines(&path, depth + 1, lines);
            }
        }
    }
}

/// The name in `folder` that leads to something below it.
fn child_towards(folder: &AbsPath, below: &AbsPath) -> Option<EntryName> {
    let rest = below.as_path().strip_prefix(folder.as_path()).ok()?;
    EntryName::parse(rest.components().next()?.as_os_str()).ok()
}

#[cfg(test)]
mod tests;
