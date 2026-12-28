//! [`Order`]: how rows are sorted.
//!
//! Folders come first, unless the user wants them among the files. Every order ends by comparing the exact names,
//! which are unique in a folder, so no two rows are ever equal. Binary search
//! depends on that.

use std::cmp::Ordering;

use crate::Row;

/// The column that decides.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SortBy {
    /// Natural order of names.
    Name,
    /// Size, and for folders the number of entries in them.
    Size,
    /// Time of the last change.
    Modified,
    /// What the names end in, so that files of one kind lie together.
    Kind,
}

/// Which end comes first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    /// Smallest, oldest or first in the alphabet.
    Ascending,
    /// Largest, newest or last in the alphabet.
    Descending,
}

/// A column and a direction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Order {
    /// The column that decides.
    pub by: SortBy,
    /// Which end comes first.
    pub direction: Direction,
    /// Whether folders come before all files.
    pub folders_first: bool,
}

impl Default for Order {
    fn default() -> Self {
        Self {
            by: SortBy::Name,
            direction: Direction::Ascending,
            folders_first: true,
        }
    }
}

impl Order {
    /// The order after a click on a column header. The same column turns
    /// around. Another starts with what people usually look for: the largest
    /// and the newest.
    #[must_use]
    pub fn after_click(self, by: SortBy) -> Self {
        let direction = if self.by == by {
            match self.direction {
                Direction::Ascending => Direction::Descending,
                Direction::Descending => Direction::Ascending,
            }
        } else {
            match by {
                SortBy::Name | SortBy::Kind => Direction::Ascending,
                SortBy::Size | SortBy::Modified => Direction::Descending,
            }
        };
        Self {
            by,
            direction,
            ..self
        }
    }

    /// Compares two rows. Equal only for rows of the same name.
    #[must_use]
    pub fn compare(self, a: &Row, b: &Row) -> Ordering {
        let folders_first = if self.folders_first {
            b.kind.opens_as_folder().cmp(&a.kind.opens_as_folder())
        } else {
            Ordering::Equal
        };
        let by_name = || a.key().cmp(b.key()).then_with(|| a.name.cmp(&b.name));
        let decided = match self.by {
            SortBy::Name => by_name(),
            SortBy::Size => (a.kind.size(), a.items()).cmp(&(b.kind.size(), b.items())),
            SortBy::Modified => a.modified.cmp(&b.modified),
            SortBy::Kind => a.ending().cmp(&b.ending()),
        };
        let directed = match self.direction {
            Direction::Ascending => decided,
            Direction::Descending => decided.reverse(),
        };
        folders_first.then(directed).then_with(by_name)
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, SystemTime};

    use onyx_core::{ByteSize, Category, Entry, EntryKind, EntryName};
    use proptest::prelude::*;

    use super::*;

    fn row(name: &str, size: Option<u64>, modified: u64) -> Row {
        Row::new(Entry {
            name: EntryName::parse(name).unwrap(),
            kind: size.map_or(EntryKind::Folder, |size| EntryKind::File {
                size: ByteSize::new(size),
            }),
            category: Category::Other,
            modified: Some(SystemTime::UNIX_EPOCH + Duration::from_secs(modified)),
            permissions: None,
            hidden: false,
        })
    }

    fn names(order: Order) -> Vec<String> {
        let mut rows = [
            row("b", Some(5), 1),
            row("zoo", None, 2),
            row("a10", Some(1), 3),
            row("a2", Some(5), 4),
            row("lib", None, 5),
        ];
        rows.sort_by(|a, b| order.compare(a, b));
        rows.iter()
            .map(|row| row.name.display().to_string())
            .collect()
    }

    #[test]
    fn folders_come_first_in_every_order() {
        let order = Order::default();
        assert_eq!(names(order), ["lib", "zoo", "a2", "a10", "b"]);
        let order = order.after_click(SortBy::Name);
        assert_eq!(names(order), ["zoo", "lib", "b", "a10", "a2"]);
        let order = order.after_click(SortBy::Size);
        assert_eq!(names(order), ["lib", "zoo", "a2", "b", "a10"]);
        let order = order.after_click(SortBy::Modified);
        assert_eq!(names(order), ["lib", "zoo", "a2", "a10", "b"]);
    }

    #[test]
    fn folders_are_sorted_by_what_is_in_them() {
        let order = Order::default().after_click(SortBy::Size);
        let folder = |name, items| row(name, None, 0).with_items(items);
        let mut rows = [
            folder("a", None),
            folder("b", Some(2)),
            row("d", Some(9), 0),
            folder("c", Some(10)),
        ];
        rows.sort_by(|a, b| order.compare(a, b));
        let names = rows.map(|row| row.name.display().to_string());
        assert_eq!(names, ["c", "b", "a", "d"]);
    }

    #[test]
    fn folders_can_lie_among_the_files() {
        let mixed = Order {
            folders_first: false,
            ..Order::default()
        };
        assert_eq!(names(mixed), ["a2", "a10", "b", "lib", "zoo"]);
    }

    #[test]
    fn files_of_one_kind_lie_together() {
        let order = Order::default().after_click(SortBy::Kind);
        let mut rows =
            ["b.txt", "a", "z.PNG", "c.png", ".bashrc"].map(|name| row(name, Some(1), 0));
        rows.sort_by(|a, b| order.compare(a, b));
        let names = rows.map(|row| row.name.display().to_string());
        assert_eq!(names, [".bashrc", "a", "c.png", "z.PNG", "b.txt"]);
    }

    fn any_row() -> impl Strategy<Value = Row> {
        ("[aA01]{1,4}", prop::option::of(0..3_u64), 0..3_u64)
            .prop_map(|(name, size, modified)| row(&name, size, modified))
    }

    proptest! {
        #[test]
        fn every_order_is_total(a in any_row(), b in any_row(), c in any_row()) {
            for by in [SortBy::Name, SortBy::Size, SortBy::Modified, SortBy::Kind] {
                for (direction, folders_first) in [
                    (Direction::Ascending, true),
                    (Direction::Descending, false),
                ] {
                    let order = Order { by, direction, folders_first };
                    let compare = |x, y| order.compare(x, y);
                    prop_assert_eq!(compare(&a, &b), compare(&b, &a).reverse());
                    if compare(&a, &b).is_le() && compare(&b, &c).is_le() {
                        prop_assert!(compare(&a, &c).is_le());
                    }
                    if a.name != b.name {
                        prop_assert!(compare(&a, &b).is_ne());
                    }
                }
            }
        }
    }
}
