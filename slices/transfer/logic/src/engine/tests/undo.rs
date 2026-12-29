//! Tests of taking things back, and of doing them again.

use super::*;

/// Does, undoes, does again, and undoes again.
fn there_and_back(tree: &Tree, trash: &Tree, request: Request) {
    let before = tree.list();
    let done = run_well(request, trash);
    let after = tree.list();
    assert_ne!(after, before);
    let undone = run_well(Request::Undo(done.journal), trash);
    assert_eq!(tree.list(), before);
    let redone = run_well(Request::Undo(undone.journal), trash);
    assert_eq!(tree.list(), after);
    run_well(Request::Undo(redone.journal), trash);
    assert_eq!(tree.list(), before);
}

#[cfg(target_os = "linux")]
#[test]
fn everything_but_deleting_can_be_undone_and_redone() {
    let (tree, trash) = (Tree::new(&["a/x = 1", "b = 2", "to/"]), Tree::new(&[]));
    let folder = || tree.path();
    let name = || new_name("new");
    let item = path(&tree, "a");
    for request in [
        copy(&tree, &["a", "b"], "to"),
        copy(&tree, &["a", "b"], ""),
        move_to(&tree, &["a", "b"], "to"),
        Request::Trash(paths(&tree, &["a", "b"])),
        Request::Rename { item, name: name() },
        Request::CreateFolder {
            folder: folder(),
            name: name(),
        },
        Request::CreateFile {
            folder: folder(),
            name: name(),
        },
    ] {
        there_and_back(&tree, &trash, request);
    }
}

/// Works without the trash, so on every system.
#[test]
fn what_was_moved_goes_back_and_there_again() {
    let (tree, trash) = (Tree::new(&["a/x = 1", "b = 2", "to/"]), Tree::new(&[]));
    let (item, name) = (path(&tree, "a"), new_name("new"));
    there_and_back(&tree, &trash, move_to(&tree, &["a", "b"], "to"));
    there_and_back(&tree, &trash, Request::Rename { item, name });
}

#[cfg(target_os = "linux")]
#[test]
fn a_copy_that_was_written_to_stays() {
    let (tree, trash) = (Tree::new(&["a = 1", "b = 2", "to/"]), Tree::new(&[]));
    let report = run_well(copy(&tree, &["a", "b"], "to"), &trash);
    tree.write("to/a", "work of an hour");
    let undone = run(Request::Undo(report.journal), &trash, &[]);
    assert_eq!(undone.problems.len(), 1);
    assert_eq!(
        tree.list(),
        ["a = 1", "b = 2", "to/", "to/a = work of an hour"]
    );
}

#[cfg(target_os = "linux")]
#[test]
fn a_name_that_is_taken_again_is_left_alone() {
    let (tree, trash) = (Tree::new(&["a = old", "b = 2"]), Tree::new(&[]));
    let report = run_well(Request::Trash(paths(&tree, &["a", "b"])), &trash);
    tree.write("a", "new");
    let undone = run(Request::Undo(report.journal), &trash, &[]);
    assert_eq!(undone.problems.len(), 1);
    assert_eq!(tree.list(), ["a = new", "b = 2"]);
    assert!(trash.list().contains(&"files/a = old".into()));
}
