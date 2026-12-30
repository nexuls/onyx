//! Tests of removing what was moved.

use onyx_testkit::Tree;

use super::*;
use crate::{Copying, copy_file};

fn path(tree: &Tree, name: &str) -> AbsPath {
    AbsPath::parse(tree.at(name)).unwrap()
}

fn copied(tree: &Tree) -> Original {
    let (from, to) = (path(tree, "a"), path(tree, "b"));
    let mut each = |_| ControlFlow::Continue(());
    let copied = copy_file(&from, &to, Copying::ToRemove, &mut each).unwrap();
    copied.original.unwrap()
}

fn set_time(tree: &Tree, time: SystemTime) {
    let file = OpenOptions::new().write(true).open(tree.at("a")).unwrap();
    file.set_modified(time).unwrap();
}

fn remove(original: Original) -> Result<(), ChangeError> {
    original.remove(&mut || ControlFlow::Continue(()))
}

#[test]
fn it_goes_when_nothing_happened() {
    let tree = Tree::new(&[]);
    // More than is compared at once, new and then old.
    for time in [SystemTime::now(), SystemTime::UNIX_EPOCH] {
        tree.write("a", &"onyx ".repeat(500_000));
        set_time(&tree, time);
        remove(copied(&tree)).unwrap();
        assert!(!tree.at("a").exists() && tree.at("b").exists());
        tree.remove("b");
    }
}

#[test]
fn it_stays_when_it_changed() {
    let tree = Tree::new(&["a = 1"]);
    let original = copied(&tree);
    tree.write("a", "new text");
    assert!(matches!(remove(original), Err(ChangeError::Changed)));
    assert_eq!(tree.list(), ["a = new text", "b = 1"]);
}

/// Two writes in one tick of the clock, which would happen here only by chance.
#[test]
fn it_stays_when_it_changed_without_another_size_or_time() {
    let tree = Tree::new(&["a = 1"]);
    let original = copied(&tree);
    let time = original.stamp.modified().unwrap();
    tree.write("a", "2");
    set_time(&tree, time);
    assert_eq!(Stamp::of(original.path()).unwrap(), original.stamp);
    assert!(matches!(remove(original), Err(ChangeError::Changed)));
    assert_eq!(tree.list(), ["a = 2", "b = 1"]);
}

#[test]
fn it_stays_when_comparing_is_stopped() {
    let tree = Tree::new(&["a = 1"]);
    let result = copied(&tree).remove(&mut || ControlFlow::Break(()));
    assert!(matches!(result, Err(ChangeError::Stopped)));
    assert_eq!(tree.list(), ["a = 1", "b = 1"]);
}

#[test]
fn only_an_old_time_tells_enough() {
    let now = SystemTime::now();
    assert!(is_settled(Some(now - SETTLED), now));
    assert!(!is_settled(Some(now - Duration::from_secs(2)), now));
    assert!(!is_settled(Some(now + SETTLED), now));
    assert!(!is_settled(None, now));
}

#[cfg(unix)]
#[test]
fn a_link_goes_only_if_it_leads_to_the_same_place() {
    let tree = Tree::new(&[]);
    tree.link("a", "here");
    let copy = || crate::copy_link(&path(&tree, "a"), &path(&tree, "b")).unwrap();
    let mut original = copy().original.unwrap();
    tree.remove("a");
    tree.link("a", "away");
    // As if it had the same number and time, which a volume may give again.
    original.stamp = Stamp::of(original.path()).unwrap();
    assert!(matches!(remove(original), Err(ChangeError::Changed)));
    tree.remove("b");
    remove(copy().original.unwrap()).unwrap();
    assert_eq!(tree.list(), ["b -> away"]);
}
