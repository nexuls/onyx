//! [`Tabs`]: an ordered list that is never empty and has a current item.

use std::mem;

/// Tabs from left to right.
///
/// The current tab is stored apart from the others, so there is no index that
/// could point at nothing. Two lists are the same if they look the same: which tabs
/// were on screen before does not count.
#[derive(Clone, Debug)]
pub struct Tabs<T> {
    before: Vec<Slot<T>>,
    current: Slot<T>,
    after: Vec<Slot<T>>,
    /// Goes up whenever another tab comes on screen.
    clock: u64,
}

/// A tab, and when it was on screen last.
#[derive(Clone, Debug)]
struct Slot<T> {
    tab: T,
    /// Zero if it never was.
    seen: u64,
}

impl<T> Slot<T> {
    const fn new(tab: T) -> Self {
        Self { tab, seen: 0 }
    }
}

impl<T: PartialEq> PartialEq for Tabs<T> {
    fn eq(&self, other: &Self) -> bool {
        self.position() == other.position() && self.iter().eq(other.iter())
    }
}

impl<T: Eq> Eq for Tabs<T> {}

/// What became of a request to close a tab.
#[derive(Debug, PartialEq, Eq)]
pub enum Closing<T> {
    /// It is gone from the list.
    Closed(T),
    /// It is the only one, so it stays until the caller decides.
    OnlyTab,
    /// There is no tab at that position.
    NoSuchTab,
}

impl<T> Tabs<T> {
    /// A window with one tab.
    pub const fn new(tab: T) -> Self {
        Self {
            before: Vec::new(),
            current: Slot::new(tab),
            after: Vec::new(),
            clock: 0,
        }
    }

    /// The same tabs with something else in them.
    pub(crate) fn map<U>(&self, mut change: impl FnMut(&T) -> U) -> Tabs<U> {
        let mut change = |slot: &Slot<T>| Slot {
            tab: change(&slot.tab),
            seen: slot.seen,
        };
        Tabs {
            before: self.before.iter().map(&mut change).collect(),
            current: change(&self.current),
            after: self.after.iter().map(change).collect(),
            clock: self.clock,
        }
    }

    /// The tab on screen.
    pub const fn current(&self) -> &T {
        &self.current.tab
    }

    /// The tab on screen, to change it.
    pub const fn current_mut(&mut self) -> &mut T {
        &mut self.current.tab
    }

    /// Gives up the list for the tab on screen.
    pub fn into_current(self) -> T {
        self.current.tab
    }

    /// The position of the tab on screen.
    pub const fn position(&self) -> usize {
        self.before.len()
    }

    /// How many tabs there are. Never zero.
    pub const fn count(&self) -> usize {
        self.before.len() + 1 + self.after.len()
    }

    fn slots(&self) -> impl Iterator<Item = &Slot<T>> {
        let current = std::iter::once(&self.current);
        self.before.iter().chain(current).chain(&self.after)
    }

    fn slots_mut(&mut self) -> impl Iterator<Item = &mut Slot<T>> {
        let current = std::iter::once(&mut self.current);
        self.before.iter_mut().chain(current).chain(&mut self.after)
    }

    /// All tabs from left to right.
    pub fn iter(&self) -> impl Iterator<Item = &T> {
        self.slots().map(|slot| &slot.tab)
    }

    /// All tabs from left to right, to change them.
    pub fn iter_mut(&mut self) -> impl Iterator<Item = &mut T> {
        self.slots_mut().map(|slot| &mut slot.tab)
    }

    /// Forgets which tabs were on screen before, for a list that was only put together.
    pub(crate) fn forget_order(&mut self) {
        self.clock = 0;
        for slot in self.slots_mut() {
            slot.seen = 0;
        }
    }

    /// The tab on screen leaves it, or has come.
    const fn note(&mut self) {
        self.clock += 1;
        self.current.seen = self.clock;
    }

    /// Adds a tab after all others and shows it.
    pub fn open_last(&mut self, tab: T) {
        self.open_at(self.count(), tab);
    }

    /// Adds a tab to the right of the current one and shows it.
    pub fn open(&mut self, tab: T) {
        self.note();
        self.put(tab);
        self.note();
    }

    fn put(&mut self, tab: T) {
        let left = mem::replace(&mut self.current, Slot::new(tab));
        self.before.push(left);
    }

    /// Adds a tab to the right of the current one, which stays on screen.
    pub fn open_behind(&mut self, tab: T) {
        self.after.insert(0, Slot::new(tab));
    }

    /// Adds a tab at a position, or at the end, and shows it.
    pub fn open_at(&mut self, position: usize, tab: T) {
        self.note();
        self.turn_to(position.saturating_sub(1).min(self.count() - 1));
        self.put(tab);
        self.note();
        if position == 0 {
            self.move_tab(1, 0);
        }
    }

    /// Shows the tab at a position. Other positions change nothing.
    pub fn select(&mut self, position: usize) {
        if position < self.count() && position != self.position() {
            self.note();
            self.turn_to(position);
            self.note();
        }
    }

    /// Goes to a position. Tabs on the way are not on screen.
    fn turn_to(&mut self, position: usize) {
        while position < self.position() {
            let Some(slot) = self.before.pop() else {
                return;
            };
            self.after.insert(0, mem::replace(&mut self.current, slot));
        }
        while position > self.position() && !self.after.is_empty() {
            let slot = self.after.remove(0);
            self.before.push(mem::replace(&mut self.current, slot));
        }
    }

    /// Shows the next tab, going around at the end.
    pub fn select_next(&mut self) {
        self.select((self.position() + 1) % self.count());
    }

    /// Shows the previous tab, going around at the start.
    pub fn select_previous(&mut self) {
        self.select(self.position().checked_sub(1).unwrap_or(self.count() - 1));
    }

    /// Takes a tab out. After the current one, the tab that was on screen before it is
    /// shown. If none was, its right neighbour, or the left one at the end.
    pub fn close(&mut self, position: usize) -> Closing<T> {
        if position >= self.count() {
            return Closing::NoSuchTab;
        }
        if position < self.before.len() {
            return Closing::Closed(self.before.remove(position).tab);
        }
        if position > self.before.len() {
            let slot = self.after.remove(position - self.before.len() - 1);
            return Closing::Closed(slot.tab);
        }
        let others = self.slots().enumerate().filter(|(at, _)| *at != position);
        let seen = others.filter(|(_, slot)| slot.seen > 0);
        let before = seen.max_by_key(|(_, slot)| slot.seen).map(|(at, _)| at);
        let beside = if self.after.is_empty() {
            position.checked_sub(1)
        } else {
            Some(position + 1)
        };
        let Some(next) = before.or(beside) else {
            return Closing::OnlyTab;
        };
        self.turn_to(next);
        let closed = if next < position {
            self.after.remove(position - next - 1)
        } else {
            self.before.remove(position)
        };
        Closing::Closed(closed.tab)
    }

    /// Puts a tab elsewhere. The same tab stays on screen.
    pub fn move_tab(&mut self, from: usize, to: usize) {
        if from >= self.count() || to >= self.count() {
            return;
        }
        // Step by step past each neighbour, so the order of the others holds.
        for left in from..to {
            self.swap_with_next(left);
        }
        for left in (to..from).rev() {
            self.swap_with_next(left);
        }
    }

    fn swap_with_next(&mut self, left: usize) {
        let shown = self.position();
        if left == shown {
            if !self.after.is_empty() {
                self.before.push(self.after.remove(0));
            }
        } else if left + 1 == shown {
            self.after.extend(self.before.pop());
            self.after.rotate_right(1);
        } else if left < shown {
            self.before.swap(left, left + 1);
        } else {
            self.after.swap(left - shown - 1, left - shown);
        }
    }
}

#[cfg(test)]
mod tests;
