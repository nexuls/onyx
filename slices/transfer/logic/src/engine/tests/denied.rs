//! Tests of folders that let nothing in or out. Whatever fails, every file must
//! still be somewhere.

use super::*;

/// Runs a request while a folder is closed for changes, and opens it again.
/// Gives the paths that failed.
fn run_locked(tree: &Tree, locked: &str, request: Request, trash: &Tree) -> Vec<AbsPath> {
    tree.chmod(locked, 0o500);
    let report = run(request, trash, &[]);
    tree.chmod(locked, 0o700);
    let problems = report.problems.into_iter();
    problems.map(|problem| problem.path).collect()
}

#[test]
fn a_locked_target_takes_nothing_and_loses_nothing() {
    let (tree, trash) = (Tree::new(&["a/x = 1", "b = 2", "to/"]), Tree::new(&[]));
    let before = tree.list();
    for request in [
        copy(&tree, &["a", "b"], "to"),
        move_to(&tree, &["a", "b"], "to"),
    ] {
        let failed = run_locked(&tree, "to", request, &trash);
        assert_eq!(failed.len(), 2, "{failed:?}");
        assert_eq!(tree.list(), before);
    }
}

#[cfg(target_os = "linux")]
#[test]
fn nothing_leaves_a_locked_folder() {
    let (tree, trash) = (Tree::new(&["from/a = 1", "to/"]), Tree::new(&[]));
    let before = tree.list();
    let item = path(&tree, "from/a");
    let confirmed = ConfirmedDelete::by_the_user(paths(&tree, &["from/a"]));
    for request in [
        move_to(&tree, &["from/a"], "to"),
        Request::Trash(paths(&tree, &["from/a"])),
        Request::Delete(confirmed),
        Request::Rename {
            item: item.clone(),
            name: new_name("b"),
        },
    ] {
        let failed = run_locked(&tree, "from", request, &trash);
        assert_eq!(failed, std::slice::from_ref(&item));
        assert_eq!(tree.list(), before);
        assert!(trash.list().iter().all(|name| !name.contains("= 1")));
    }
}

/// The copy worked and only removing did not, so there are two files then.
#[test]
fn a_locked_source_on_another_volume_stays() {
    let Some(other) = Tree::on_another_volume() else {
        return;
    };
    let (tree, trash) = (Tree::new(&["from/a = 1"]), Tree::new(&[]));
    let (items, into) = (paths(&tree, &["from/a"]), other.path());
    let failed = run_locked(&tree, "from", Request::Move { items, into }, &trash);
    assert_eq!(failed, [path(&tree, "from/a")]);
    assert_eq!(tree.list(), ["from/", "from/a = 1"]);
    assert_eq!(other.list(), ["a = 1"]);
}
