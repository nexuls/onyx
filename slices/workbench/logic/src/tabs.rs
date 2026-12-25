//! [`Tabs`]: an ordered list that is never empty and has a current item.

use std::mem;

/// Tabs from left to right.
///
/// The current tab is stored apart from the others, so there is no index that
/// could point at nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tabs<T> {
    before: Vec<T>,
    current: T,
    after: Vec<T>,
}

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
            current: tab,
            after: Vec::new(),
        }
    }

    /// The same tabs with something else in them.
    pub(crate) fn map<U>(&self, mut change: impl FnMut(&T) -> U) -> Tabs<U> {
        Tabs {
            before: self.before.iter().map(&mut change).collect(),
            current: change(&self.current),
            after: self.after.iter().map(change).collect(),
        }
    }

    /// The tab on screen.
    pub const fn current(&self) -> &T {
        &self.current
    }

    /// The tab on screen, to change it.
    pub const fn current_mut(&mut self) -> &mut T {
        &mut self.current
    }

    /// Gives up the list for the tab on screen.
    pub fn into_current(self) -> T {
        self.current
    }

    /// The position of the tab on screen.
    pub const fn position(&self) -> usize {
        self.before.len()
    }

    /// How many tabs there are. Never zero.
    pub const fn count(&self) -> usize {
        self.before.len() + 1 + self.after.len()
    }

    /// All tabs from left to right.
    pub fn iter(&self) -> impl Iterator<Item = &T> {
        let current = std::iter::once(&self.current);
        self.before.iter().chain(current).chain(&self.after)
    }

    /// All tabs from left to right, to change them.
    pub fn iter_mut(&mut self) -> impl Iterator<Item = &mut T> {
        let current = std::iter::once(&mut self.current);
        self.before.iter_mut().chain(current).chain(&mut self.after)
    }

    /// Adds a tab to the right of the current one and shows it.
    pub fn open(&mut self, tab: T) {
        self.before.push(mem::replace(&mut self.current, tab));
    }

    /// Adds a tab to the right of the current one, which stays on screen.
    pub fn open_behind(&mut self, tab: T) {
        self.after.insert(0, tab);
    }

    /// Adds a tab at a position, or at the end, and shows it.
    pub fn open_at(&mut self, position: usize, tab: T) {
        self.select(position.saturating_sub(1).min(self.count() - 1));
        self.open(tab);
        if position == 0 {
            self.move_tab(1, 0);
        }
    }

    /// Shows the tab at a position. Other positions change nothing.
    pub fn select(&mut self, position: usize) {
        while position < self.position() {
            let Some(tab) = self.before.pop() else { return };
            self.after.insert(0, mem::replace(&mut self.current, tab));
        }
        while position > self.position() && !self.after.is_empty() && position < self.count() {
            let tab = self.after.remove(0);
            self.open(tab);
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

    /// Takes a tab out. After the current one, its right neighbour is shown, or
    /// the left one at the end.
    pub fn close(&mut self, position: usize) -> Closing<T> {
        if position >= self.count() {
            return Closing::NoSuchTab;
        }
        if position < self.before.len() {
            return Closing::Closed(self.before.remove(position));
        }
        if position > self.before.len() {
            return Closing::Closed(self.after.remove(position - self.before.len() - 1));
        }
        let next = if self.after.is_empty() {
            self.before.pop()
        } else {
            Some(self.after.remove(0))
        };
        match next {
            Some(next) => Closing::Closed(mem::replace(&mut self.current, next)),
            None => Closing::OnlyTab,
        }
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
mod tests {
    use proptest::prelude::*;

    use super::*;

    fn tabs(count: usize, shown: usize) -> Tabs<usize> {
        let mut tabs = Tabs::new(0);
        for tab in 1..count {
            tabs.open(tab);
        }
        tabs.select(shown);
        tabs
    }

    #[test]
    fn closing_shows_a_neighbour_and_the_last_tab_stays() {
        let mut tabs = tabs(3, 1);
        assert_eq!(tabs.close(1), Closing::Closed(1));
        assert_eq!(*tabs.current(), 2);
        assert_eq!(tabs.close(1), Closing::Closed(2));
        assert_eq!(*tabs.current(), 0);
        assert_eq!(tabs.close(0), Closing::OnlyTab);
        assert_eq!(tabs.close(1), Closing::NoSuchTab);
    }

    #[test]
    fn stepping_goes_around() {
        let mut tabs = tabs(3, 2);
        tabs.select_next();
        assert_eq!(tabs.position(), 0);
        tabs.select_previous();
        assert_eq!(tabs.position(), 2);
    }

    proptest! {
        /// Compares each change with the same change of a plain list.
        #[test]
        fn tabs_behave_like_a_list(count in 1..6usize, shown in 0..6usize, a in 0..6usize, b in 0..6usize) {
            let shown = shown % count;
            let (from, to) = (a % count, b % count);
            let list: Vec<_> = (0..count).collect();
            let before = tabs(count, shown);
            prop_assert_eq!(before.iter().copied().collect::<Vec<_>>(), list.clone());
            prop_assert_eq!(*before.current(), shown);

            let mut moved = before.clone();
            moved.move_tab(from, to);
            let mut wanted = list.clone();
            let tab = wanted.remove(from);
            wanted.insert(to, tab);
            prop_assert_eq!(moved.iter().copied().collect::<Vec<_>>(), wanted);
            prop_assert_eq!(*moved.current(), shown);

            let mut opened = before;
            opened.open_at(a, 9);
            let mut wanted = list;
            wanted.insert(a.min(count), 9);
            prop_assert_eq!(opened.iter().copied().collect::<Vec<_>>(), wanted);
            prop_assert_eq!(*opened.current(), 9);
        }
    }
}
