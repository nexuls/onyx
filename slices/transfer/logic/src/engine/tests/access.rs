//! Tests of changing permissions as a job, and of taking that back.

use std::os::unix::fs::MetadataExt as _;

use onyx_core::{AccessEdit, AccessRules, Permissions, PermissionsEdit};
use onyx_fs::ChangeError;

use super::*;

fn mode(tree: &Tree, name: &str) -> u32 {
    let found = std::fs::symlink_metadata(tree.at(name)).unwrap();
    found.mode() & 0o7777
}

fn closed(tree: &Tree, names: &[&str]) -> Request {
    let exactly = |mode| PermissionsEdit::exactly(Permissions::from_mode(mode));
    let rules = AccessRules {
        files: exactly(0o600),
        folders: exactly(0o500),
    };
    let edit = AccessEdit {
        chosen: rules,
        inside: Some(rules),
        ..AccessEdit::default()
    };
    let items = paths(tree, names);
    Request::ChangeAccess { items, edit }
}

#[test]
fn a_folder_and_all_in_it_goes_there_and_back() {
    let (tree, trash) = (Tree::new(&["a/b/c = 1", "a/d = 2"]), Tree::new(&[]));
    let names = ["a", "a/b", "a/b/c", "a/d"];
    for (name, mode) in names.iter().zip([0o755, 0o775, 0o644, 0o4755]) {
        tree.chmod(name, mode);
    }
    let modes = || names.map(|name| mode(&tree, name));
    let before = modes();
    let done = run_well(closed(&tree, &["a"]), &trash);
    let after = [0o500, 0o500, 0o600, 0o600];
    assert_eq!(modes(), after);
    // Nothing went anywhere, so nothing needs to be selected.
    assert!(done.results.is_empty() && done.journal.moves().next().is_none());

    let undone = run_well(Request::Undo(done.journal), &trash);
    assert_eq!(modes(), before);
    let redone = run_well(Request::Undo(undone.journal), &trash);
    assert_eq!(modes(), after);
    run_well(Request::Undo(redone.journal), &trash);
    assert_eq!(modes(), before);
}

#[test]
fn what_changed_since_keeps_its_permissions() {
    let (tree, trash) = (Tree::new(&["a", "b"]), Tree::new(&[]));
    tree.chmod("b", 0o644);
    let done = run_well(closed(&tree, &["a", "b"]), &trash);
    tree.chmod("a", 0o666);
    let undone = run(Request::Undo(done.journal), &trash, &[]);
    let [problem] = &undone.problems[..] else {
        panic!("{:?}", undone.problems);
    };
    assert!(matches!(
        problem.reason,
        Reason::Change(ChangeError::Changed)
    ));
    assert_eq!([mode(&tree, "a"), mode(&tree, "b")], [0o666, 0o644]);
}

#[test]
fn what_could_not_be_changed_is_named() {
    let (tree, trash) = (Tree::new(&["a"]), Tree::new(&[]));
    let report = run(closed(&tree, &["gone", "a"]), &trash, &[]);
    let failed = report.problems.iter().map(|problem| &problem.path);
    assert!(failed.eq([&path(&tree, "gone")]));
    assert_eq!(mode(&tree, "a"), 0o600);
}

#[test]
fn a_job_that_is_stopped_can_be_taken_back() {
    let (tree, trash) = (Tree::new(&["a"]), Tree::new(&[]));
    let before = mode(&tree, "a");
    let job = start(closed(&tree, &["a"]), Trash::new(Some(trash.path())));
    job.control.cancel();
    let Ok(Event::Finished(report)) = job.events.recv_blocking() else {
        panic!("no question is asked");
    };
    // It may have been faster than we were.
    assert!(report.cancelled || !report.journal.is_empty());
    run_well(Request::Undo(report.journal), &trash);
    assert_eq!(mode(&tree, "a"), before);
}
