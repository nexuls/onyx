//! [`Selection`]: which entries are chosen, and where the keyboard is.
//!
//! Entries are remembered by name. When rows move, appear or vanish, the
//! selection stays on the same files, so a command can never hit a file that
//! merely took the place of the chosen one.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use onyx_core::{EntryName, NonEmpty};

use crate::{Row, Rows};

/// The chosen entries of one folder.
#[derive(Clone, Debug, Default)]
pub struct Selection {
    /// With the rows they had when they were chosen, which finds them again
    /// without looking at every name in the folder.
    chosen: HashMap<EntryName, Arc<Row>>,
    /// Where the keyboard is. Arrow keys start here.
    cursor: Option<Arc<Row>>,
    /// The fixed end of a range.
    anchor: Option<Arc<Row>>,
    /// Entries to choose as soon as they appear.
    awaited: HashSet<EntryName>,
    /// Whether one of them has appeared, so that the others join it.
    joining: bool,
}

/// What a click or key does with the entries that were chosen before.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Click {
    /// Chooses only this one.
    Only,
    /// Adds this one, or takes it out.
    Toggle,
    /// Chooses everything between the last single choice and this one.
    Range,
}

/// A way to move the cursor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// Some rows down, or up when negative.
    By(isize),
    /// To the first row.
    First,
    /// To the last row.
    Last,
}

impl Selection {
    /// Nothing chosen. The cursor goes to the named entry when it appears.
    #[must_use]
    pub fn starting_at(awaited: Option<EntryName>) -> Self {
        Self {
            awaited: awaited.into_iter().collect(),
            ..Self::default()
        }
    }

    /// Chooses these entries as soon as they appear, in place of the others. They
    /// may be there already, so call [`Selection::follow`] next.
    pub fn expect(&mut self, names: impl IntoIterator<Item = EntryName>) {
        self.awaited = names.into_iter().collect();
        self.joining = false;
    }

    /// Whether an entry is chosen.
    #[must_use]
    pub fn contains(&self, name: &EntryName) -> bool {
        self.chosen.contains_key(name)
    }

    /// How many entries are chosen.
    #[must_use]
    pub fn count(&self) -> usize {
        self.chosen.len()
    }

    /// The row the keyboard is on.
    #[must_use]
    pub fn cursor(&self) -> Option<&Arc<Row>> {
        self.cursor.as_ref()
    }

    /// The chosen rows in their order, or `None` when nothing is chosen.
    #[must_use]
    pub fn rows(&self, rows: &Rows) -> Option<NonEmpty<Arc<Row>>> {
        // Asked for after each key press, and mostly about a few of very many. A
        // lookup costs about as much as passing by some dozens of rows.
        if self.count() >= rows.count() / 32 {
            let chosen = rows.iter().filter(|row| self.contains(&row.name));
            return NonEmpty::from_items(chosen.cloned());
        }
        let places = self.chosen.values().filter_map(|row| rows.locate(row).ok());
        let mut places: Vec<_> = places.collect();
        places.sort_unstable();
        NonEmpty::from_items(places.into_iter().filter_map(|at| rows.get(at)).cloned())
    }

    /// Acts on the row at a position. Positions outside are ignored, since the
    /// rows may have changed between drawing and clicking.
    pub fn click(&mut self, rows: &Rows, position: usize, click: Click) {
        let Some(row) = rows.get(position) else {
            return;
        };
        self.awaited.clear();
        match click {
            Click::Only => {
                self.chosen = HashMap::from([chosen(row)]);
                self.anchor = Some(Arc::clone(row));
            }
            Click::Toggle => {
                if self.chosen.remove(&row.name).is_none() {
                    self.chosen.extend([chosen(row)]);
                }
                self.anchor = Some(Arc::clone(row));
            }
            Click::Range => {
                let anchor = self.anchor.as_ref();
                let start = anchor.map_or(0, |anchor| nearest(rows, anchor));
                let (first, last) = (start.min(position), start.max(position));
                let range = rows.iter().skip(first).take(last - first + 1);
                self.chosen = range.map(chosen).collect();
            }
        }
        self.cursor = Some(Arc::clone(row));
    }

    /// Moves the cursor and chooses there. Returns the new position, or `None`
    /// when there are no rows.
    pub fn step(&mut self, rows: &Rows, step: Step, click: Click) -> Option<usize> {
        let last = rows.count().checked_sub(1)?;
        let position = match (step, self.cursor.as_ref()) {
            (Step::First, _) => 0,
            (Step::Last, _) => last,
            (Step::By(by), Some(cursor)) => {
                nearest(rows, cursor).saturating_add_signed(by).min(last)
            }
            // The first key press only shows where the cursor is.
            (Step::By(by), None) => {
                if by < 0 {
                    last
                } else {
                    0
                }
            }
        };
        self.click(rows, position, click);
        Some(position)
    }

    /// Chooses the rows that a box touches, given from its start towards the
    /// pointer. `before` is the selection when the box was begun. Each change
    /// of the box starts from there again, so a box that shrinks lets go of
    /// what it no longer touches.
    pub fn enclose(&mut self, rows: &Rows, before: &Self, touched: &[usize], click: Click) {
        self.awaited.clear();
        self.chosen = match click {
            Click::Only => HashMap::new(),
            Click::Toggle | Click::Range => before.chosen.clone(),
        };
        let touched: Vec<_> = touched.iter().filter_map(|at| rows.get(*at)).collect();
        for row in &touched {
            if click == Click::Toggle && before.contains(&row.name) {
                self.chosen.remove(&row.name);
            } else {
                self.chosen.extend([chosen(row)]);
            }
        }
        // A range by keyboard continues where the box ended.
        if let (Some(first), Some(last)) = (touched.first(), touched.last()) {
            self.anchor = Some(Arc::clone(first));
            self.cursor = Some(Arc::clone(last));
        } else {
            self.anchor.clone_from(&before.anchor);
            self.cursor.clone_from(&before.cursor);
        }
    }

    /// Chooses everything.
    pub fn all(&mut self, rows: &Rows) {
        self.awaited.clear();
        self.chosen = rows.iter().map(chosen).collect();
    }

    /// Chooses nothing. The cursor stays.
    pub fn clear(&mut self) {
        self.awaited.clear();
        self.chosen.clear();
    }

    /// Adapts to new rows: entries that vanished are no longer chosen, and the
    /// cursor moves to a neighbour if its own row is gone. Returns the position
    /// of the first awaited entry when it has just appeared.
    pub fn follow(&mut self, rows: &Rows) -> Option<usize> {
        if !self.chosen.is_empty() {
            let mut still = HashMap::with_capacity(self.chosen.len());
            still.extend(
                rows.iter()
                    .filter(|row| self.contains(&row.name))
                    .map(chosen),
            );
            self.chosen = still;
        }
        for place in [&mut self.cursor, &mut self.anchor] {
            if let Some(row) = place {
                *place = rows.get(nearest(rows, row)).cloned();
            }
        }
        self.choose_awaited(rows)
    }

    /// Many files arrive one after the other, and all of them get chosen.
    fn choose_awaited(&mut self, rows: &Rows) -> Option<usize> {
        if self.awaited.is_empty() {
            return None;
        }
        let arrived = rows.iter().enumerate();
        let arrived = arrived.filter(|(_, row)| self.awaited.contains(&row.name));
        let arrived: Vec<_> = arrived.collect();
        let (first, _) = *arrived.first()?;

        // A click ends the waiting, but this one is ours.
        let mut awaited = std::mem::take(&mut self.awaited);
        let begins = !std::mem::replace(&mut self.joining, true);
        if begins {
            self.click(rows, first, Click::Only);
        }
        for (_, row) in arrived {
            awaited.remove(&row.name);
            self.chosen.extend([chosen(row)]);
        }
        self.awaited = awaited;
        begins.then_some(first)
    }
}

fn chosen(row: &Arc<Row>) -> (EntryName, Arc<Row>) {
    (row.name.clone(), Arc::clone(row))
}

/// The position of a row, or of the one that took its place.
fn nearest(rows: &Rows, row: &Row) -> usize {
    match rows.locate(row) {
        Ok(position) => position,
        Err(expected) => expected.min(rows.count().saturating_sub(1)),
    }
}

#[cfg(test)]
mod tests;
