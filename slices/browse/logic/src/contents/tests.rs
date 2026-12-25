//! Tests of the working copy, without a disk.

use onyx_core::{ByteSize, Category, EntryKind};
use proptest::prelude::*;

use super::*;
use crate::SortBy;

fn file(name: &str, size: u64) -> Entry {
    Entry {
        name: EntryName::parse(name).unwrap(),
        kind: EntryKind::File {
            size: ByteSize::new(size),
        },
        category: Category::Other,
        modified: None,
        permissions: None,
        hidden: name.starts_with('.'),
    }
}

fn names(contents: &Contents) -> Vec<String> {
    let rows = contents.rows();
    rows.iter()
        .map(|row| row.name.display().to_string())
        .collect()
}

fn news<const N: usize>(news: [(&str, Option<Entry>); N]) -> HashMap<EntryName, Option<Entry>> {
    let name = |name| EntryName::parse(name).unwrap();
    news.into_iter()
        .map(|(n, entry)| (name(n), entry))
        .collect()
}

#[test]
fn hidden_and_filtered_entries_come_back() {
    let mut contents = Contents::default();
    contents.add([file("Notes", 1), file(".git", 1), file("photo", 1)]);
    assert_eq!(names(&contents), ["Notes", "photo"]);
    assert_eq!(contents.rows().hidden, 1);

    contents.set_options(Options {
        show_hidden: true,
        filter: Filter::new("OT"),
        ..Options::default()
    });
    assert_eq!(names(&contents), ["Notes", "photo"]);
    contents.set_options(Options {
        show_hidden: true,
        ..Options::default()
    });
    assert_eq!(names(&contents), [".git", "Notes", "photo"]);
}

#[test]
fn updates_add_change_and_remove() {
    let mut contents = Contents::new(Options {
        order: Order::default().after_click(SortBy::Size),
        ..Options::default()
    });
    contents.add([file("a", 1), file("b", 2), file("c", 3)]);
    let changed = contents.update(news([
        ("a", Some(file("a", 9))),
        ("b", None),
        ("d", Some(file("d", 5))),
        ("never-seen", None),
    ]));
    assert!(changed);
    assert_eq!(names(&contents), ["a", "d", "c"]);
}

#[test]
fn news_that_is_not_new_makes_no_difference() {
    let mut contents = Contents::default();
    contents.add([file("a", 1)]);
    assert!(!contents.update(news([("a", Some(file("a", 1))), ("x", None)])));
    assert!(!contents.replace(vec![file("a", 1)]));
    assert_eq!(names(&contents), ["a"]);
}

proptest! {
    /// However the changes are split up, the result is that of a fresh list.
    #[test]
    fn updates_end_where_a_new_list_would(
        before in prop::collection::btree_map("[a-c]{1,2}", 0..3_u64, 0..8),
        after in prop::collection::btree_map("[a-c]{1,2}", 0..3_u64, 0..8),
    ) {
        let list = |entries: &std::collections::BTreeMap<String, u64>| {
            entries.iter().map(|(name, size)| file(name, *size)).collect::<Vec<_>>()
        };
        let mut updated = Contents::default();
        updated.add(list(&before));
        for name in before.keys().chain(after.keys()) {
            let now = after.get(name).map(|size| file(name, *size));
            updated.update(news([(name, now)]));
        }
        let mut fresh = Contents::default();
        fresh.add(list(&after));
        let entries = |contents: &Contents| {
            contents.rows().iter().map(|row| row.entry().clone()).collect::<Vec<_>>()
        };
        prop_assert_eq!(entries(&updated), entries(&fresh));
    }
}
