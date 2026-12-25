//! Tests of taking things out of the trash.

use onyx_fs::{ConfirmedErase, TrashedItem};

use super::*;

/// Throws items away, and returns what the trash then says it holds.
fn throw_away(tree: &Tree, trash: &Tree, names: &[&str]) -> NonEmpty<TrashedItem> {
    run_well(Request::Trash(paths(tree, names)), trash);
    let folders = Trash::new(Some(trash.path())).folders(&[]);
    let found = folders.iter().flat_map(|folder| folder.list().unwrap());
    NonEmpty::from_items(found.map(|found| found.item)).unwrap()
}

#[test]
fn restoring_can_be_undone_and_done_again() {
    let (tree, trash) = (Tree::new(&["a = 1", "docs/b = 2"]), Tree::new(&[]));
    let items = throw_away(&tree, &trash, &["a", "docs"]);
    let report = run_well(Request::Restore(items), &trash);
    assert_eq!(report.results, [path(&tree, "a"), path(&tree, "docs")]);
    assert_eq!(tree.list(), ["a = 1", "docs/", "docs/b = 2"]);
    let undone = run_well(Request::Undo(report.journal), &trash);
    assert_eq!(tree.list().len(), 0);
    run_well(Request::Undo(undone.journal), &trash);
    assert_eq!(tree.list(), ["a = 1", "docs/", "docs/b = 2"]);
}

#[test]
fn folders_that_are_gone_come_back_with_a_file() {
    let (tree, trash) = (Tree::new(&["x/y/a = 1", "x/y/b = 2"]), Tree::new(&[]));
    let items = throw_away(&tree, &trash, &["x/y/a"]);
    throw_away(&tree, &trash, &["x"]);
    let report = run_well(Request::Restore(items), &trash);
    assert_eq!(tree.list(), ["x/", "x/y/", "x/y/a = 1"]);
    // Undoing leaves nothing behind.
    run_well(Request::Undo(report.journal), &trash);
    assert_eq!(tree.list().len(), 0);
}

#[test]
fn restoring_replaces_nothing_and_goes_on() {
    let (tree, trash) = (Tree::new(&["a = old", "b = 2"]), Tree::new(&[]));
    let items = throw_away(&tree, &trash, &["a", "b"]);
    tree.write("a", "new");
    let report = run(Request::Restore(items), &trash, &[]);
    assert_eq!(tree.list(), ["a = new", "b = 2"]);
    let [problem] = &report.problems[..] else {
        panic!("{:?}", report.problems);
    };
    assert_eq!(problem.path, path(&tree, "a"));
    assert!(matches!(
        problem.reason,
        Reason::Change(ChangeError::Exists)
    ));
    assert!(trash.at("files/a").exists());
}

#[test]
fn what_is_no_longer_in_the_trash_makes_no_folders() {
    let (tree, trash) = (Tree::new(&["x/a = 1"]), Tree::new(&[]));
    let items = throw_away(&tree, &trash, &["x/a"]);
    tree.remove("x");
    trash.remove("files/a");
    let report = run(Request::Restore(items), &trash, &[]);
    assert_eq!(report.problems.len(), 1);
    assert_eq!(tree.list().len(), 0);
}

#[test]
fn erasing_cannot_be_undone() {
    let (tree, trash) = (Tree::new(&["a = 1", "docs/b = 2"]), Tree::new(&[]));
    let items = throw_away(&tree, &trash, &["a", "docs"]);
    let confirmed = ConfirmedErase::by_the_user(items);
    let report = run_well(Request::Erase(confirmed), &trash);
    assert!(report.journal.is_empty());
    assert_eq!(trash.list(), ["files/", "info/"]);
}
