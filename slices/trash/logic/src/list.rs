//! [`TrashList`]: the content of the trash in its order, and what is chosen.
//!
//! Items are remembered by their place in the trash, not by their position. When
//! others come and go the choice stays on the same ones, which matters here more
//! than anywhere, because the next command may delete them for good.

use std::cmp::Reverse;
use std::collections::HashSet;

use onyx_core::{AbsPath, NonEmpty};
use onyx_fs::{TrashEntry, TrashedItem};

/// What a click or key does with the items that were chosen before.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    /// Chooses only this one.
    Only,
    /// Adds this one, or takes it out.
    Toggle,
    /// Chooses everything between the last single choice and this one.
    Range,
}

/// Everything in the trash, what was deleted last at the top.
#[derive(Clone, Debug, Default)]
pub struct TrashList {
    entries: Vec<TrashEntry>,
    chosen: HashSet<AbsPath>,
    /// Where the keyboard is.
    cursor: usize,
    /// The fixed end of a range.
    anchor: usize,
}

impl TrashList {
    /// The entries in their order.
    #[must_use]
    pub fn entries(&self) -> &[TrashEntry] {
        &self.entries
    }

    /// The position the keyboard is at. There may be nothing there.
    #[must_use]
    pub const fn cursor(&self) -> usize {
        self.cursor
    }

    /// Whether an entry is chosen.
    #[must_use]
    pub fn is_chosen(&self, entry: &TrashEntry) -> bool {
        self.chosen.contains(entry.item.place())
    }

    /// Takes in what is in the trash now. What is gone is no longer chosen.
    pub fn update(&mut self, mut entries: Vec<TrashEntry>) {
        entries.sort_by(|a, b| {
            let key = |entry: &TrashEntry| Reverse(entry.deleted);
            let paths = || a.item.original().cmp(b.item.original());
            key(a).cmp(&key(b)).then_with(paths)
        });
        let follow = |position: usize| {
            let place = self.entries.get(position)?.item.place();
            entries.iter().position(|entry| entry.item.place() == place)
        };
        let last = entries.len().saturating_sub(1);
        // Whatever took the place of the one that is gone.
        let near = |position| follow(position).unwrap_or_else(|| last.min(position));
        (self.cursor, self.anchor) = (near(self.cursor), near(self.anchor));
        let there: HashSet<_> = entries.iter().map(|entry| entry.item.place()).collect();
        self.chosen.retain(|place| there.contains(place));
        self.entries = entries;
    }

    /// Acts on the entry at a position. One outside is ignored, since the list
    /// may have changed between drawing and clicking.
    pub fn choose(&mut self, position: usize, choice: Choice) {
        let Some(entry) = self.entries.get(position) else {
            return;
        };
        let place = entry.item.place();
        match choice {
            Choice::Only => self.chosen = HashSet::from([place.clone()]),
            Choice::Toggle => {
                if !self.chosen.remove(place) {
                    self.chosen.insert(place.clone());
                }
            }
            Choice::Range => {
                let (first, last) = (self.anchor.min(position), self.anchor.max(position));
                let range = self.entries.iter().take(last + 1).skip(first);
                self.chosen = range.map(|entry| entry.item.place().clone()).collect();
            }
        }
        if choice != Choice::Range {
            self.anchor = position;
        }
        self.cursor = position;
    }

    /// Moves the cursor, at most to either end, and chooses there.
    pub fn step(&mut self, by: isize, choice: Choice) {
        let last = self.entries.len().saturating_sub(1);
        // The first key press only shows where the cursor is.
        let by = if self.chosen.is_empty() && matches!(by, -1 | 1) {
            0
        } else {
            by
        };
        self.choose(self.cursor.saturating_add_signed(by).min(last), choice);
    }

    /// Chooses everything.
    pub fn choose_all(&mut self) {
        let places = self.entries.iter().map(|entry| entry.item.place().clone());
        self.chosen = places.collect();
    }

    /// The chosen items in their order.
    #[must_use]
    pub fn chosen(&self) -> Option<NonEmpty<TrashedItem>> {
        let chosen = self.entries.iter().filter(|entry| self.is_chosen(entry));
        NonEmpty::from_items(chosen.map(|entry| entry.item.clone()))
    }

    /// Everything that is listed, for emptying the trash.
    #[must_use]
    pub fn all(&self) -> Option<NonEmpty<TrashedItem>> {
        NonEmpty::from_items(self.entries.iter().map(|entry| entry.item.clone()))
    }
}

#[cfg(test)]
#[cfg(target_os = "linux")]
mod tests {
    use std::time::{Duration, SystemTime};

    use onyx_fs::Trash;
    use onyx_testkit::Tree;

    use super::*;

    /// Entries named `a`, `b` and so on, the last of them deleted last.
    fn entries(tree: &Tree) -> Vec<TrashEntry> {
        let path = |name: &str| AbsPath::parse(tree.at(name)).unwrap();
        let trash = Trash::new(Some(path("trash")));
        for name in ["a", "b", "c", "d"] {
            tree.write(name, name);
            trash.put(&path(name)).unwrap();
        }
        let mut entries = trash.folders(&[])[0].list().unwrap();
        entries.sort_by_key(|entry| entry.item.original().clone());
        for (second, entry) in (0..).zip(&mut entries) {
            entry.deleted = Some(SystemTime::UNIX_EPOCH + Duration::from_secs(second));
        }
        entries
    }

    fn names(items: Option<&NonEmpty<TrashedItem>>) -> String {
        let items = items.into_iter().flat_map(NonEmpty::iter);
        let names = items.filter_map(|item| Some(item.original().name()?.display().to_string()));
        names.collect()
    }

    #[test]
    fn keys_and_clicks_choose() {
        let tree = Tree::new(&[]);
        let mut list = TrashList::default();
        list.step(1, Choice::Only);
        assert_eq!(list.chosen(), None);
        list.update(entries(&tree));
        assert_eq!(names(list.all().as_ref()), "dcba");
        list.step(1, Choice::Only);
        assert_eq!(names(list.chosen().as_ref()), "d");
        list.step(1, Choice::Range);
        list.step(1, Choice::Range);
        assert_eq!(names(list.chosen().as_ref()), "dcb");
        list.choose(1, Choice::Toggle);
        assert_eq!(names(list.chosen().as_ref()), "db");
        list.step(isize::MAX, Choice::Only);
        assert_eq!(names(list.chosen().as_ref()), "a");
        list.choose_all();
        assert_eq!(names(list.chosen().as_ref()), "dcba");
    }

    #[test]
    fn the_choice_stays_on_its_items() {
        let tree = Tree::new(&[]);
        let (mut list, all) = (TrashList::default(), entries(&tree));
        let without = |gone: &str| {
            let mut entries = all.clone();
            entries.retain(|entry| entry.entry.name.display().to_string() != gone);
            entries
        };
        list.update(without("d"));
        list.choose(1, Choice::Only);
        assert_eq!(names(list.chosen().as_ref()), "b");
        // Another one arrives above it.
        list.update(all.clone());
        assert_eq!(
            (names(list.chosen().as_ref()).as_str(), list.cursor()),
            ("b", 2)
        );
        // It goes, and nothing else is chosen in its place.
        list.update(without("b"));
        assert_eq!((list.chosen(), list.cursor()), (None, 2));
    }
}
