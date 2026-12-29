//! Tests of what happens when a name is taken.

use super::*;

/// Makes a request to copy or to move.
#[cfg(target_os = "linux")]
type Make = fn(&Tree, &[&str], &str) -> Request;

/// A tree where `a` and `to/a` both exist, as files or as folders.
fn files() -> (Tree, Tree) {
    (Tree::new(&["a = new", "to/a = old"]), Tree::new(&[]))
}

fn folders() -> (Tree, Tree) {
    let lines = [
        "a/both = new",
        "a/mine = 1",
        "to/a/both = old",
        "to/a/theirs = 2",
    ];
    (Tree::new(&lines), Tree::new(&[]))
}

#[test]
fn skipping_leaves_both() {
    let (tree, trash) = files();
    let before = tree.list();
    for request in [copy(&tree, &["a"], "to"), move_to(&tree, &["a"], "to")] {
        let report = run(request, &trash, &[once(Choice::Skip)]);
        assert_eq!(report.skipped, [path(&tree, "a")]);
        assert_eq!(tree.list(), before);
    }
}

#[test]
fn keeping_both_gives_a_number() {
    let (tree, trash) = files();
    let report = run(copy(&tree, &["a"], "to"), &trash, &[once(Choice::KeepBoth)]);
    assert_eq!(report.results, [path(&tree, "to/a (2)")]);
    assert_eq!(
        tree.list(),
        ["a = new", "to/", "to/a (2) = new", "to/a = old"]
    );
}

#[cfg(target_os = "linux")]
#[test]
fn a_replaced_file_is_in_the_trash_and_comes_back() {
    for request in [copy as Make, move_to] {
        let (tree, trash) = files();
        let before = tree.list();
        let report = run(
            request(&tree, &["a"], "to"),
            &trash,
            &[once(Choice::Replace)],
        );
        assert!(tree.list().contains(&"to/a = new".into()));
        assert!(trash.list().contains(&"files/a = old".into()));
        run_well(Request::Undo(report.journal), &trash);
        assert_eq!(tree.list(), before);
    }
}

#[cfg(unix)]
#[test]
fn a_file_that_cannot_come_leaves_the_old_one() {
    let (tree, trash) = (Tree::new(&["to/a = old"]), Tree::new(&[]));
    let socket = std::os::unix::net::UnixListener::bind(tree.at("a"));
    let report = run(copy(&tree, &["a"], "to"), &trash, &[]);
    // A pipe or socket is refused before anybody is asked.
    assert_eq!(report.problems.len(), 1);
    assert!(tree.list().contains(&"to/a = old".into()));
    drop(socket);
}

#[cfg(target_os = "linux")]
#[test]
fn folders_are_put_together() {
    for (request, stays) in [(copy as Make, true), (move_to, false)] {
        let (tree, trash) = folders();
        let before = tree.list();
        let answers = [once(Choice::Merge), once(Choice::Replace)];
        let report = run(request(&tree, &["a"], "to"), &trash, &answers);
        let list = tree.list();
        for line in ["to/a/both = new", "to/a/mine = 1", "to/a/theirs = 2"] {
            assert!(list.contains(&line.into()), "{list:?}");
        }
        assert_eq!(tree.at("a").exists(), stays);
        run_well(Request::Undo(report.journal), &trash);
        assert_eq!(tree.list(), before);
    }
}

#[test]
fn a_merged_folder_stays_while_something_is_left_in_it() {
    let (tree, trash) = folders();
    let answers = [once(Choice::Merge), once(Choice::Skip)];
    run(move_to(&tree, &["a"], "to"), &trash, &answers);
    let list = tree.list();
    assert!(list.contains(&"a/both = new".into()) && list.contains(&"to/a/both = old".into()));
    assert!(!tree.at("a/mine").exists());
}

#[cfg(target_os = "linux")]
#[test]
fn an_answer_for_all_is_asked_for_once() {
    let (tree, trash) = (
        Tree::new(&[
            "1 = a", "2 = b", "3 = c", "to/1 = x", "to/2 = y", "to/3 = z",
        ]),
        Tree::new(&[]),
    );
    let answers = [once(Choice::Skip), always(Choice::Replace)];
    run(copy(&tree, &["1", "2", "3"], "to"), &trash, &answers);
    let list = tree.list();
    for line in ["to/1 = x", "to/2 = b", "to/3 = c"] {
        assert!(list.contains(&line.into()), "{list:?}");
    }
}

#[test]
fn a_folder_that_holds_the_source_is_not_replaced() {
    let (tree, trash) = (Tree::new(&["a/x/a = 1"]), Tree::new(&[]));
    let before = tree.list();
    let answers = [once(Choice::Replace)];
    for request in [copy(&tree, &["a/x/a"], ""), move_to(&tree, &["a/x/a"], "")] {
        let report = run(request, &trash, &answers);
        assert!(matches!(
            report.problems[..],
            [Problem {
                reason: Reason::InTarget,
                ..
            }]
        ));
        assert_eq!(tree.list(), before);
    }
}

#[cfg(target_os = "linux")]
#[test]
fn a_broken_link_can_replace_and_be_replaced() {
    let (tree, trash) = (Tree::new(&["to/a = old", "b = new"]), Tree::new(&[]));
    tree.link("a", "nowhere");
    tree.link("to/b", "nowhere");
    let answers = [once(Choice::Replace), once(Choice::Replace)];
    let report = run(copy(&tree, &["a", "b"], "to"), &trash, &answers);
    assert!(report.problems.is_empty(), "{:?}", report.problems);
    let list = tree.list();
    assert!(list.contains(&"to/a -> nowhere".into()) && list.contains(&"to/b = new".into()));
}

#[test]
fn merging_across_volumes_removes_only_what_arrived() {
    let Some(other) = Tree::on_another_volume() else {
        return;
    };
    let (tree, trash) = (Tree::new(&["a/both = new", "a/mine = 1"]), Tree::new(&[]));
    other.write("a/both", "old");
    let (items, into) = (paths(&tree, &["a"]), other.path());
    let answers = [once(Choice::Merge), once(Choice::Skip)];
    run(Request::Move { items, into }, &trash, &answers);
    assert_eq!(tree.list(), ["a/", "a/both = new"]);
    assert_eq!(other.list(), ["a/", "a/both = old", "a/mine = 1"]);
}
