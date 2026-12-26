//! Tests of whole requests, on real files in temporary folders.

use std::collections::VecDeque;

use onyx_core::{NameRules, NewName, NonEmpty};
use onyx_fs::ConfirmedDelete;
use onyx_jobs::Event;
use onyx_testkit::Tree;

use super::*;
use crate::{Choice, Problem, Reason};

#[cfg(unix)]
mod access;
mod conflicts;
#[cfg(unix)]
mod denied;
mod discard;
#[cfg(unix)]
mod links;
#[cfg(target_os = "linux")]
mod trash;
mod undo;

fn path(tree: &Tree, name: &str) -> AbsPath {
    AbsPath::parse(tree.at(name)).unwrap()
}

fn paths(tree: &Tree, names: &[&str]) -> NonEmpty<AbsPath> {
    NonEmpty::from_items(names.iter().map(|name| path(tree, name))).unwrap()
}

fn copy(tree: &Tree, names: &[&str], into: &str) -> Request {
    let (items, into) = (paths(tree, names), path(tree, into));
    Request::Copy { items, into }
}

fn move_to(tree: &Tree, names: &[&str], into: &str) -> Request {
    let (items, into) = (paths(tree, names), path(tree, into));
    Request::Move { items, into }
}

const fn once(choice: Choice) -> Answer {
    let for_all = false;
    Answer { choice, for_all }
}

const fn always(choice: Choice) -> Answer {
    let for_all = true;
    Answer { choice, for_all }
}

/// Runs a request. Each question takes the next answer, and all must be asked
/// for. The trash is a temporary folder, too.
fn run(request: Request, trash: &Tree, answers: &[Answer]) -> Report {
    let job = start(request, Trash::new(Some(trash.path())));
    let mut answers: VecDeque<_> = answers.iter().copied().collect();
    loop {
        match job.events.recv_blocking().expect("the job broke down") {
            Event::Asked(question) => {
                let answer = answers.pop_front();
                let answer = answer.unwrap_or_else(|| panic!("asked about {:?}", question.about));
                question.answer(answer);
            }
            Event::Finished(report) => {
                assert!(answers.is_empty(), "not asked for {answers:?}");
                return report;
            }
        }
    }
}

/// For requests that should work without a question.
fn run_well(request: Request, trash: &Tree) -> Report {
    let report = run(request, trash, &[]);
    assert!(report.problems.is_empty(), "{:?}", report.problems);
    report
}

fn new_name(name: &str) -> NewName {
    NewName::parse(name, NameRules::Unix).unwrap()
}

#[test]
fn a_folder_is_copied_with_everything_inside() {
    let (tree, trash) = (Tree::new(&["a/b/c = 1", "a/empty/", "to/"]), Tree::new(&[]));
    let report = run_well(copy(&tree, &["a"], "to"), &trash);
    assert_eq!(report.results, [path(&tree, "to/a")]);
    let list = tree.list();
    assert!(list.contains(&"to/a/b/c = 1".into()) && list.contains(&"to/a/empty/".into()));
    assert!(list.contains(&"a/b/c = 1".into()));
}

#[test]
fn copies_beside_their_source_get_a_number() {
    let (tree, trash) = (Tree::new(&["a.txt = 1", "f/x = 2"]), Tree::new(&[]));
    for _ in 0..2 {
        run_well(copy(&tree, &["a.txt", "f"], ""), &trash);
    }
    let wanted = [
        "a (2).txt = 1",
        "a (3).txt = 1",
        "a.txt = 1",
        "f (2)/",
        "f (2)/x = 2",
        "f (3)/",
        "f (3)/x = 2",
        "f/",
        "f/x = 2",
    ];
    assert_eq!(tree.list(), wanted);
}

#[test]
fn moving_within_a_folder_does_nothing() {
    let (tree, trash) = (Tree::new(&["a = 1"]), Tree::new(&[]));
    let report = run_well(move_to(&tree, &["a"], ""), &trash);
    assert!(report.journal.is_empty());
    assert_eq!(tree.list(), ["a = 1"]);
}

#[test]
fn a_folder_never_goes_into_itself() {
    let (tree, trash) = (Tree::new(&["a/b/", "a/x = 1", "c = 2"]), Tree::new(&[]));
    let before = tree.list();
    for request in [copy(&tree, &["a"], "a/b"), move_to(&tree, &["a"], "a/b")] {
        let report = run(request, &trash, &[]);
        assert!(matches!(
            report.problems[..],
            [Problem {
                reason: Reason::IntoItself,
                ..
            }]
        ));
    }
    assert_eq!(tree.list(), before);
}

#[cfg(unix)]
#[test]
fn a_link_cannot_hide_that_a_folder_goes_into_itself() {
    let (tree, trash) = (Tree::new(&["a/b/"]), Tree::new(&[]));
    tree.link("way", "a/b");
    let report = run(copy(&tree, &["a"], "way"), &trash, &[]);
    assert!(matches!(
        report.problems[..],
        [Problem {
            reason: Reason::IntoItself,
            ..
        }]
    ));
}

#[cfg(unix)]
#[test]
fn links_stay_links() {
    let (tree, trash) = (Tree::new(&["a/file = 1", "to/"]), Tree::new(&[]));
    tree.link("a/good", "file");
    tree.link("a/broken", "nowhere");
    tree.link("a/loop", ".");
    run_well(copy(&tree, &["a"], "to"), &trash);
    let list = tree.list();
    for line in [
        "to/a/good -> file",
        "to/a/broken -> nowhere",
        "to/a/loop -> .",
    ] {
        assert!(list.contains(&line.into()), "{list:?}");
    }
}

#[cfg(unix)]
#[test]
fn one_locked_file_does_not_stop_the_others() {
    let (tree, trash) = (
        Tree::new(&["a/1 = x", "a/2 = y", "a/3 = z", "to/"]),
        Tree::new(&[]),
    );
    tree.chmod("a/2", 0);
    let report = run(copy(&tree, &["a", "gone"], "to"), &trash, &[]);
    let failed: Vec<_> = report
        .problems
        .iter()
        .map(|problem| problem.path.clone())
        .collect();
    assert_eq!(failed, [path(&tree, "a/2"), path(&tree, "gone")]);
    assert!(tree.at("to/a/1").exists() && tree.at("to/a/3").exists());
    assert!(!tree.at("to/a/2").exists());
}

#[test]
fn new_things_take_the_next_free_name() {
    let (tree, trash) = (Tree::new(&["New folder/", "text.txt = 1"]), Tree::new(&[]));
    let folder = tree.path();
    let request = Request::CreateFolder {
        folder,
        name: new_name("New folder"),
    };
    let report = run_well(request, &trash);
    assert_eq!(report.results, [path(&tree, "New folder (2)")]);
    let folder = tree.path();
    run_well(
        Request::CreateFile {
            folder,
            name: new_name("text.txt"),
        },
        &trash,
    );
    assert_eq!(
        tree.list(),
        [
            "New folder (2)/",
            "New folder/",
            "text (2).txt = ",
            "text.txt = 1"
        ]
    );
}

#[test]
fn renaming_to_a_taken_name_fails() {
    let (tree, trash) = (Tree::new(&["a = 1", "b = 2"]), Tree::new(&[]));
    let rename = |name| Request::Rename {
        item: path(&tree, "a"),
        name: new_name(name),
    };
    let report = run(rename("b"), &trash, &[]);
    assert!(matches!(
        report.problems[0].reason,
        Reason::Change(ChangeError::Exists)
    ));
    run_well(rename("c"), &trash);
    assert_eq!(tree.list(), ["b = 2", "c = 1"]);
}

#[test]
fn deleting_for_good_leaves_nothing() {
    let (tree, trash) = (Tree::new(&["a/b = 1", "c = 2"]), Tree::new(&[]));
    let confirmed = ConfirmedDelete::by_the_user(paths(&tree, &["a"]));
    let report = run_well(Request::Delete(confirmed), &trash);
    assert!(report.journal.is_empty() && trash.list().is_empty());
    assert_eq!(tree.list(), ["c = 2"]);
}

#[test]
fn a_cancelled_copy_keeps_what_is_finished_and_no_part() {
    let (tree, trash) = (Tree::new(&["a = 1", "b = 2", "to/b = old"]), Tree::new(&[]));
    let job = start(
        copy(&tree, &["a", "b"], "to"),
        Trash::new(Some(trash.path())),
    );
    // The question about `b` is a moment when `a` is surely finished.
    let question = job.events.recv_blocking().unwrap();
    job.control.cancel();
    let Ok(Event::Finished(report)) = job.events.recv_blocking() else {
        panic!("no report");
    };
    drop(question);
    assert!(report.cancelled);
    assert_eq!(
        tree.list(),
        ["a = 1", "b = 2", "to/", "to/a = 1", "to/b = old"]
    );
    run_well(Request::Undo(report.journal), &trash);
    assert_eq!(tree.list(), ["a = 1", "b = 2", "to/", "to/b = old"]);
}

#[test]
fn a_move_to_another_volume_and_back() {
    let Some(other) = Tree::on_another_volume() else {
        return;
    };
    let (tree, trash) = (
        Tree::new(&["a/b/c = 1", "a/d = 2", "e = 3"]),
        Tree::new(&[]),
    );
    let before = tree.list();
    let (items, into) = (paths(&tree, &["a", "e"]), other.path());
    let report = run_well(Request::Move { items, into }, &trash);
    assert!(tree.list().is_empty(), "{:?}", tree.list());
    assert_eq!(other.list(), before);
    run_well(Request::Undo(report.journal), &trash);
    assert_eq!(tree.list(), before);
    assert_eq!(other.list(), Vec::<String>::new());
}

#[cfg(unix)]
#[test]
fn a_failed_move_to_another_volume_leaves_the_source_whole() {
    let Some(other) = Tree::on_another_volume() else {
        return;
    };
    let (tree, trash) = (Tree::new(&["a/1 = x", "a/2 = y"]), Tree::new(&[]));
    tree.chmod("a/2", 0);
    let (items, into) = (paths(&tree, &["a"]), other.path());
    let report = run(Request::Move { items, into }, &trash, &[]);
    assert_eq!(report.problems.len(), 1);
    tree.chmod("a/2", 0o600);
    assert_eq!(tree.list(), ["a/", "a/1 = x", "a/2 = y"]);
}
