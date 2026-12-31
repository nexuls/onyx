//! Finding the way in a [`Tree`]: to a thing, to what is in a folder, and out of the archive.

use onyx_core::{EntryName, NonEmpty};

use super::{Id, Nature, Order, Tree};
use crate::{ArchivePath, Choice};

impl Tree {
    /// The folders on the way to something and at last the thing itself, without the top.
    #[must_use]
    pub fn way(&self, id: Id) -> Vec<Id> {
        let up = |id: &Id| (*id != Self::TOP).then(|| self.around(*id));
        let mut way: Vec<_> = std::iter::successors(Some(id), up).collect();
        way.pop();
        way.reverse();
        way
    }

    /// The names on that way.
    #[must_use]
    pub fn names(&self, id: Id) -> Vec<EntryName> {
        let way = self.way(id).into_iter();
        way.filter_map(|id| self.get(id).name.clone()).collect()
    }

    /// What lies there, for finding the same again in a new tree.
    #[must_use]
    pub fn at(&self, names: &[EntryName]) -> Option<Id> {
        names.iter().try_fold(Self::TOP, |around, name| {
            self.places.get(&(around, name.clone())).copied()
        })
    }

    /// What is in a folder.
    #[must_use]
    pub fn rows(&self, folder: Id, order: Order) -> Vec<Id> {
        let Nature::Folder(inside) = &self.get(folder).nature else {
            return Vec::new();
        };
        let mut rows = inside.things.clone();
        order.sort(self, &mut rows);
        rows
    }

    /// Everything in a folder and below it whose name has these words in it.
    #[must_use]
    pub fn find(&self, folder: Id, words: &str, order: Order) -> Vec<Id> {
        let words = words.trim().to_lowercase();
        let below = self.below(folder);
        let mut found: Vec<_> = below
            .filter(|id| self.get(*id).folded.contains(&words))
            .collect();
        order.sort(self, &mut found);
        found
    }

    /// Everything in a folder and in those below it.
    fn below(&self, folder: Id) -> impl Iterator<Item = Id> {
        let inside = |id: Id| match &self.get(id).nature {
            Nature::Folder(inside) => &inside.things[..],
            Nature::File { .. } | Nature::Link | Nature::Special => &[],
        };
        let mut waiting = inside(folder).to_vec();
        std::iter::from_fn(move || {
            let next = waiting.pop()?;
            waiting.extend(inside(next));
            Some(next)
        })
    }

    /// The way to get these out of the archive. `None` if there is nothing to get.
    #[must_use]
    pub fn choose(&self, chosen: impl IntoIterator<Item = Id>) -> Option<Choice> {
        let (mut paths, mut needed) = (Vec::new(), Vec::new());
        for id in chosen {
            let Some(path) = ArchivePath::from_names(self.names(id)) else {
                continue;
            };
            for id in std::iter::once(id).chain(self.below(id)) {
                if let Nature::File { same_as, .. } = &self.get(id).nature {
                    needed.extend(same_as.clone());
                }
            }
            paths.push(path);
        }
        NonEmpty::from_items(paths).map(|paths| Choice::new(paths, needed))
    }
}
