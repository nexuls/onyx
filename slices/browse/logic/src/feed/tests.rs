//! Tests of the feed on real folders. They wait for a state and never for a
//! time, so a slow computer does not make them fail.

use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use onyx_testkit::Tree;

use super::*;
use crate::Filter;

struct Open {
    feed: Feed,
    snapshots: Receiver<Snapshot>,
}

fn open(folder: &AbsPath) -> Open {
    let (sender, snapshots) = channel();
    let feed = Feed::open(folder.clone(), Options::default(), move |snapshot| {
        // The test may have ended.
        let _ = sender.send(snapshot);
    });
    Open { feed, snapshots }
}

impl Open {
    /// Waits for a state that fits.
    fn until(&self, fits: impl Fn(&Listing) -> bool) -> Snapshot {
        loop {
            let snapshot = self.snapshots.recv_timeout(Duration::from_secs(10));
            let snapshot = snapshot.expect("the wanted state");
            if fits(&snapshot.listing) {
                return snapshot;
            }
        }
    }

    fn until_names(&self, wanted: &[&str]) -> Snapshot {
        self.until(|listing| matches!(listing, Listing::Ready(rows) if names(rows) == wanted))
    }
}

fn names(rows: &Rows) -> Vec<String> {
    rows.iter()
        .map(|row| row.name.display().to_string())
        .collect()
}

#[test]
fn changes_on_disk_appear_by_themselves() {
    let tree = Tree::new(&["docs/", "b"]);
    let open = open(&tree.path());
    assert!(open.until_names(&["docs", "b"]).live);
    tree.write("a", "");
    open.until_names(&["docs", "a", "b"]);
    tree.rename("a", "c");
    open.until_names(&["docs", "b", "c"]);
    tree.remove("docs");
    open.until_names(&["b", "c"]);
    tree.write("b", "12345");
    open.until(|listing| {
        listing
            .rows()
            .is_some_and(|rows| rows[0].kind.size().unwrap().bytes() == 5)
    });
}

#[test]
fn a_deleted_folder_is_shown_again_when_it_returns() {
    let tree = Tree::new(&["project/a"]);
    let open = open(&AbsPath::parse(tree.at("project")).unwrap());
    open.until_names(&["a"]);
    tree.remove("project");
    open.until(|listing| matches!(listing, Listing::Failed(FolderError::Missing)));
    tree.write("project/b", "");
    open.until_names(&["b"]);
    // The new folder must be watched too, not only the one that is gone.
    tree.write("project/c", "");
    open.until_names(&["b", "c"]);
}

#[test]
fn options_are_applied_without_listing_again() {
    let tree = Tree::new(&["apple", "banana"]);
    // Windows hides files by a mark, not by their name.
    if !cfg!(windows) {
        tree.write(".hidden", "");
    }
    let open = open(&tree.path());
    open.until_names(&["apple", "banana"]);
    open.feed.set_options(Options {
        filter: Filter::new("an"),
        ..Options::default()
    });
    open.until_names(&["banana"]);
}

#[test]
fn a_refresh_without_changes_publishes_nothing() {
    let tree = Tree::new(&["a"]);
    let open = open(&tree.path());
    open.until_names(&["a"]);
    open.feed.refresh();
    tree.write("b", "");
    let next = open.until(|_| true);
    assert_eq!(names(next.listing.rows().unwrap()), ["a", "b"]);
}

#[test]
fn a_flood_of_new_files_is_shown_completely() {
    const FILES: usize = 3000;
    let tree = Tree::new(&[]);
    let open = open(&tree.path());
    open.until_names(&[]);
    for number in 0..FILES {
        tree.write(&format!("{number}"), "");
    }
    open.until(|listing| listing.rows().is_some_and(|rows| rows.count() == FILES));
}

#[test]
fn what_is_in_folders_is_counted_and_followed() {
    let tree = Tree::new(&["docs/a", "docs/.b", "empty/", "file"]);
    let open = open(&tree.path());
    let until_items = |wanted: &[Option<usize>]| {
        open.until(|listing| {
            let rows = listing.rows().into_iter().flat_map(Rows::iter);
            rows.map(|row| row.items()).eq(wanted.iter().copied())
        })
    };
    let hidden = usize::from(cfg!(windows));
    until_items(&[Some(1 + hidden), Some(0), None]);
    // What happens inside is noticed without help only on Linux.
    tree.write("docs/c", "");
    if !cfg!(target_os = "linux") {
        open.feed.refresh();
    }
    until_items(&[Some(2 + hidden), Some(0), None]);
    open.feed.set_options(Options {
        show_hidden: true,
        ..Options::default()
    });
    until_items(&[Some(3), Some(0), None]);
    // One that comes later is counted as well.
    tree.write("new/a", "");
    until_items(&[Some(3), Some(0), Some(1), None]);
}

#[test]
fn closing_ends_the_thread() {
    let tree = Tree::new(&["a"]);
    let open = open(&tree.path());
    open.until_names(&["a"]);
    drop(open.feed);
    // The sender lives in the thread, so an error means the thread is gone.
    let start = Instant::now();
    while open.snapshots.recv_timeout(Duration::from_secs(5)).is_ok() {}
    assert!(start.elapsed() < Duration::from_secs(5));
}

#[test]
fn folders_are_counted_once_that_is_wanted() {
    let tree = Tree::new(&["docs/a", "docs/b"]);
    let (sender, snapshots) = channel();
    let uncounted = Options {
        uncounted: true,
        ..Options::default()
    };
    let feed = Feed::open(tree.path(), uncounted, move |snapshot| {
        let _ = sender.send(snapshot);
    });
    let open = Open { feed, snapshots };
    let items = |listing: &Listing| listing.rows().and_then(|rows| rows.get(0)?.items());
    assert_eq!(items(&open.until_names(&["docs"]).listing), None);
    open.feed.set_options(Options::default());
    open.until(|listing| items(listing) == Some(2));
}
