//! [`Contents`]: all entries of a folder, and the rows made from them.
//!
//! This is the working copy of the feed. It keeps every entry, also those that
//! are not shown, so changing a filter does not need the disk.

use std::collections::HashMap;
use std::sync::Arc;

use onyx_core::{Entry, EntryName};

use crate::row::fold;
use crate::{Order, Row, Rows};

/// What to show, and in which order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Options {
    /// The order of the rows.
    pub order: Order,
    /// Whether hidden entries are shown.
    pub show_hidden: bool,
    /// Shows only names that contain a text.
    pub filter: Filter,
}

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
}

impl Contents {
    pub(crate) fn new(options: Options) -> Self {
        Self {
            all: Vec::new(),
            options,
        }
    }

    pub(crate) fn set_options(&mut self, options: Options) {
        let same_order = self.options.order == options.order;
        self.options = options;
        if !same_order {
            self.sort();
        }
    }

    /// Adds entries that are not in the folder yet.
    pub(crate) fn add(&mut self, entries: impl IntoIterator<Item = Entry>) {
        let rows = entries.into_iter().map(|entry| Arc::new(Row::new(entry)));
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
            self.options.filter.accepts(row)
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

#[cfg(test)]
mod tests;
