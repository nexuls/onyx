//! Tests of deleting from the trash.

use onyx_core::{AbsPath, NonEmpty};
use onyx_testkit::Tree;

use super::*;
use crate::Trash;

fn path(tree: &Tree, name: &str) -> AbsPath {
    AbsPath::parse(tree.at(name)).unwrap()
}

fn throw_away(tree: &Tree, names: &[&str]) -> NonEmpty<TrashedItem> {
    let trash = Trash::new(Some(path(tree, "home/Trash")));
    let items = names.iter().map(|name| trash.put(&path(tree, name)));
    NonEmpty::from_items(items.map(|item| item.unwrap().unwrap())).unwrap()
}

fn go_on() -> ControlFlow<()> {
    ControlFlow::Continue(())
}

#[test]
fn only_the_confirmed_items_go() {
    let tree = Tree::new(&["a/b = 1", "c = 2", "kept = 3", "mine = 4"]);
    tree.link("a/link", "../mine");
    throw_away(&tree, &["kept"]);
    let items = throw_away(&tree, &["a", "c"]);
    let erased = erase(&ConfirmedErase::by_the_user(items), &mut go_on);
    assert!(erased.failed.is_empty(), "{:?}", erased.failed);
    assert_eq!(erased.count, 4);
    // The link went, and not what it leads to.
    assert!(tree.at("mine").exists() && tree.at("home/Trash/files/kept").exists());
    assert_eq!(fs::read_dir(tree.at("home/Trash/info")).unwrap().count(), 1);
}

#[test]
fn another_item_under_the_same_name_stays() {
    let tree = Tree::new(&["a = 1"]);
    let items = throw_away(&tree, &["a"]);
    // The trash was emptied elsewhere, and something new came.
    tree.remove("home/Trash/files/a");
    tree.write("home/Trash/files/a", "new one");
    let erased = erase(&ConfirmedErase::by_the_user(items), &mut go_on);
    assert!(matches!(erased.failed[..], [(_, ChangeError::Missing)]));
    assert!(tree.at("home/Trash/files/a").exists());
}

#[test]
fn what_cannot_be_deleted_is_named_and_can_still_come_back() {
    let tree = Tree::new(&["a/locked/b = 1", "c = 1"]);
    let items = throw_away(&tree, &["a", "c"]);
    tree.chmod("home/Trash/files/a/locked", 0o500);
    let first = items.first().clone();
    let erased = erase(&ConfirmedErase::by_the_user(items), &mut go_on);
    tree.chmod("home/Trash/files/a/locked", 0o700);
    let failed: Vec<_> = erased.failed.iter().map(|(path, _)| path.clone()).collect();
    assert_eq!(failed, [path(&tree, "a/locked/b")]);
    first.restore().unwrap();
    assert!(tree.at("a/locked/b").exists());
}

#[test]
fn stopping_keeps_the_rest() {
    let tree = Tree::new(&["a = 1", "b = 1"]);
    let items = throw_away(&tree, &["a", "b"]);
    let stop = &mut || ControlFlow::Break(());
    let erased = erase(&ConfirmedErase::by_the_user(items), stop);
    assert_eq!(erased.count, 1);
    assert!(!tree.at("home/Trash/files/a").exists());
    assert!(tree.at("home/Trash/files/b").exists());
}
