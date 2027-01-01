//! [`Contents`]: all entries of a folder, and the rows made from them.
//!
//! This is the working copy of the feed. It keeps every entry, also those that
//! are not shown, so changing a filter does not need the disk.

use std::collections::HashMap;
use std::sync::Arc;

use onyx_core::{Children, Entry, EntryKind, EntryName};

use crate::row::fold;
use crate::{Order, Row, Rows};

/// What to show, and in which order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Options {
    /// The order of the rows.
    pub order: Order,
    /// Whether hidden entries are shown.
    pub show_hidden: bool,
    /// Leaves out how many entries folders have, which has to be read from each.
    pub uncounted: bool,
    /// Shows only names that contain a text.
    pub filter: Filter,
    /// Shows only files of some kinds.
    pub kinds: Kinds,
}

/// Which files are of use, going by their names. Usually all. Folders always are, since the
/// way may lead through them.
#[derive(Clone, Default)]
pub struct Kinds(Option<Arc<Accepts>>);

type Accepts = dyn Fn(&EntryName) -> bool + Send + Sync;

impl Kinds {
    /// Only those that this lets through. It is asked on the thread of the folder.
    #[must_use]
    pub fn only(accepts: impl Fn(&EntryName) -> bool + Send + Sync + 'static) -> Self {
        Self(Some(Arc::new(accepts)))
    }

    fn accept(&self, row: &Row) -> bool {
        let Some(accepts) = &self.0 else { return true };
        row.kind.opens_as_folder() || accepts(&row.name)
    }
}

impl std::fmt::Debug for Kinds {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(if self.0.is_some() { "some" } else { "all" })
    }
}

impl PartialEq for Kinds {
    /// Two rules are the same only if they are one.
    fn eq(&self, other: &Self) -> bool {
        match (&self.0, &other.0) {
            (None, None) => true,
            (Some(one), Some(other)) => Arc::ptr_eq(one, other),
            (None, Some(_)) | (Some(_), None) => false,
        }
    }
}

impl Eq for Kinds {}

/// A text that names must contain, in any case. Empty lets everything through.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Filter(String);

impl Filter {
    /// Prepares the text the user typed.
    #[must_use]
    pub fn new(text: &str) -> Self {
        Self(fold(text))
    }

    /// Whether it lets everything through.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    fn accepts(&self, row: &Row) -> bool {
        row.folded().contains(&self.0)
    }
}

/// The entries of one folder, always sorted.
#[derive(Debug, Default)]
pub(crate) struct Contents {
    all: Vec<Arc<Row>>,
    options: Options,
    /// What was counted in the folders, as far as that is done.
    counted: HashMap<EntryName, Children>,
}

impl Contents {
    pub(crate) fn new(options: Options) -> Self {
        Self {
            all: Vec::new(),
            options,
            counted: HashMap::new(),
        }
    }

    pub(crate) fn set_options(&mut self, options: Options) {
        let same_order = self.options.order == options.order;
        let same_items = self.options.show_hidden == options.show_hidden
            && self.options.uncounted == options.uncounted;
        self.options = options;
        if !same_items {
            self.renew_items();
        }
        if !same_order || !same_items {
            self.sort();
        }
    }

    /// Whether anybody wants to know what is in the folders.
    pub(crate) const fn is_counted(&self) -> bool {
        !self.options.uncounted
    }

    /// The folders in here, in the order in which people see them. Links and hidden
    /// ones come last: they may lead far away, or are not seen at all.
    pub(crate) fn folders(&self) -> Vec<EntryName> {
        let folders = self.all.iter().filter(|row| row.kind.opens_as_folder());
        let mut folders: Vec<_> = folders.collect();
        folders.sort_by_key(|row| (row.kind != EntryKind::Folder, row.hidden));
        folders.into_iter().map(|row| row.name.clone()).collect()
    }

    /// Takes in what was counted. Says whether that made a difference.
    pub(crate) fn count(&mut self, news: HashMap<EntryName, Option<Children>>) -> bool {
        for (name, children) in news {
            match children {
                Some(children) => self.counted.insert(name, children),
                None => self.counted.remove(&name),
            };
        }
        let changed = self.renew_items();
        if changed {
            self.sort();
        }
        changed
    }

    fn renew_items(&mut self) -> bool {
        let mut changed = false;
        for row in &mut self.all {
            let items = items(row, &self.counted, &self.options);
            if items != row.items() {
                *row = Arc::new(Row::clone(row).with_items(items));
                changed = true;
            }
        }
        changed
    }

    /// Adds entries that are not in the folder yet.
    pub(crate) fn add(&mut self, entries: impl IntoIterator<Item = Entry>) {
        let rows = entries.into_iter().map(|entry| {
            let row = Row::new(entry);
            let items = items(&row, &self.counted, &self.options);
            Arc::new(row.with_items(items))
        });
        self.all.extend(rows);
        self.sort();
    }

    /// Replaces everything. Says whether that made a difference.
    pub(crate) fn replace(&mut self, entries: Vec<Entry>) -> bool {
        let before = std::mem::take(&mut self.all);
        self.add(entries);
        before.len() != self.all.len()
            || before
                .iter()
                .zip(&self.all)
                .any(|(a, b)| a.entry() != b.entry())
    }

    /// Applies what is now true about some names: an entry, or that there is
    /// none. Says whether that made a difference.
    pub(crate) fn update(&mut self, mut news: HashMap<EntryName, Option<Entry>>) -> bool {
        let mut changed = false;
        self.all.retain(|row| match news.get(&row.name) {
            None => true,
            Some(Some(entry)) if entry == row.entry() => {
                // Nothing new after all, so it must not be added again.
                news.remove(&row.name);
                true
            }
            Some(_) => {
                changed = true;
                false
            }
        });
        let added: Vec<Entry> = news.into_values().flatten().collect();
        changed |= !added.is_empty();
        self.add(added);
        changed
    }

    /// The rows to show.
    pub(crate) fn rows(&self) -> Rows {
        let mut hidden = 0;
        let shown = self.all.iter().filter(|row| {
            if row.hidden && !self.options.show_hidden {
                hidden += 1;
                return false;
            }
            self.options.filter.accepts(row) && self.options.kinds.accept(row)
        });
        let rows = shown.cloned().collect();
        Rows::new(rows, self.options.order, hidden)
    }

    /// Fast when little changed, because the sort makes use of parts that are
    /// in order already.
    fn sort(&mut self) {
        let order = self.options.order;
        self.all.sort_by(|a, b| order.compare(a, b));
    }
}

fn items(row: &Row, counted: &HashMap<EntryName, Children>, options: &Options) -> Option<usize> {
    let children = counted.get(&row.name);
    let is_wanted = !options.uncounted && row.kind.opens_as_folder();
    let children = children.filter(|_| is_wanted)?;
    Some(children.seen(options.show_hidden))
}

#[cfg(test)]
mod tests;
