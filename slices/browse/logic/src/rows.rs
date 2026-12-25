//! [`Rows`]: the visible entries of a folder in their order.

use std::ops::Index;
use std::sync::Arc;

use onyx_core::EntryName;

use crate::row::fold;
use crate::{Order, Row};

/// Sorted rows. Never changed after they were built, so a copy shares the list.
#[derive(Clone, Debug, Default)]
pub struct Rows {
    sorted: Arc<Vec<Arc<Row>>>,
    order: Order,
    /// How many entries are left out because they are hidden.
    pub hidden: usize,
}

impl Rows {
    /// The rows must be sorted by `order`.
    pub(crate) fn new(sorted: Vec<Arc<Row>>, order: Order, hidden: usize) -> Self {
        Self {
            sorted: Arc::new(sorted),
            order,
            hidden,
        }
    }

    /// How many rows there are.
    #[must_use]
    pub fn count(&self) -> usize {
        self.sorted.len()
    }

    /// Whether there is nothing to show.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.sorted.is_empty()
    }

    /// The order they are in.
    #[must_use]
    pub fn order(&self) -> Order {
        self.order
    }

    /// The row at a position, if there is one.
    #[must_use]
    pub fn get(&self, position: usize) -> Option<&Arc<Row>> {
        self.sorted.get(position)
    }

    /// All rows in order.
    pub fn iter(&self) -> impl ExactSizeIterator<Item = &Arc<Row>> {
        self.sorted.iter()
    }

    /// Where a row from this or an older snapshot is now.
    ///
    /// # Errors
    ///
    /// Gives the position where it would be when it is gone.
    pub fn locate(&self, row: &Row) -> Result<usize, usize> {
        let search = self
            .sorted
            .binary_search_by(|other| self.order.compare(other, row));
        // It may still be there with a new size or date, which moves it.
        search.or_else(|expected| self.position(&row.name).ok_or(expected))
    }

    /// Where the entry of this name is. Slower than [`Self::locate`].
    #[must_use]
    pub fn position(&self, name: &EntryName) -> Option<usize> {
        self.sorted.iter().position(|row| row.name == *name)
    }

    /// The first row at or after `from` whose name starts with `text`, going on
    /// from the top after the end.
    #[must_use]
    pub fn find(&self, text: &str, from: usize) -> Option<usize> {
        let text = fold(text);
        let (before, after) = self.sorted.split_at(from.min(self.sorted.len()));
        let matches = |row: &Arc<Row>| row.folded().starts_with(&text);
        let found = after
            .iter()
            .position(matches)
            .map(|found| found + before.len());
        found.or_else(|| before.iter().position(matches))
    }
}

impl Index<usize> for Rows {
    type Output = Arc<Row>;

    fn index(&self, position: usize) -> &Arc<Row> {
        &self.sorted[position]
    }
}
