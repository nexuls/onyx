//! Tests of things that somebody else makes. Whatever goes wrong, no half of anything
//! gets a name, and nothing hidden stays.

use onyx_fs::{create_folder, write_new};

use super::*;
use crate::{Amount, Make, Site, Verb};

pub(super) const VERB: Verb = Verb {
    doing: "making",
    done: "Made",
};

/// Puts something at a place in the site, with the folders around it.
pub(super) fn put(site: &Site<'_, '_>, name: &str, content: &str) -> Result<(), String> {
    let mut path = site.folder().clone();
    let (folders, file) = name.rsplit_once('/').unwrap_or(("", name));
    for folder in folders.split('/').filter(|folder| !folder.is_empty()) {
        path = path.join(&onyx_core::EntryName::parse(folder).unwrap());
        // Often it is there already.
        let _ = create_folder(&path);
    }
    if file.is_empty() {
        return Ok(());
    }
    let path = path.join(&onyx_core::EntryName::parse(file).unwrap());
    let written = write_new(&path, content.as_bytes());
    written.map(drop).map_err(|error| error.to_string())
}

/// Makes files with the content "new", and folders where the name ends with `/`.
pub(super) fn making(tree: &Tree, into: &str, names: &'static [&'static str]) -> Make {
    Make::new(path(tree, "a.zip"), path(tree, into), move |site| {
        names.iter().try_for_each(|name| put(site, name, "new"))
    })
}

pub(super) fn request(makes: impl IntoIterator<Item = Make>) -> Request {
    let makes = NonEmpty::from_items(makes).unwrap();
    Request::Make { makes, verb: VERB }
}

fn words(report: &Report) -> Vec<String> {
    let problems = report.problems.iter();
    let line = |problem: &Problem| {
        let name = problem.path.name().unwrap().display().to_string();
        format!("{name}: {}", problem.reason)
    };
    problems.map(line).collect()
}

#[test]
fn what_was_made_gets_its_place() {
    let (tree, trash) = (Tree::new(&["to/"]), Tree::new(&[]));
    let make = making(&tree, "to", &["b/c/d", "b/empty/", "a"]);
    let report = run_well(request([make]), &trash);
    assert_eq!(report.results, [path(&tree, "to/a"), path(&tree, "to/b")]);
    let after = ["to/", "to/a = new", "to/b/", "to/b/c/", "to/b/c/d = new"];
    assert_eq!(tree.list(), [&after[..], &["to/b/empty/"]].concat());
    #[cfg(target_os = "linux")]
    {
        let undone = run_well(Request::Undo(report.journal), &trash);
        assert_eq!(tree.list(), ["to/"]);
        run_well(Request::Undo(undone.journal), &trash);
        assert_eq!(tree.list().len(), 6);
    }
}

#[test]
fn a_maker_that_fails_leaves_nothing_and_costs_no_other() {
    let (tree, trash) = (Tree::new(&["to/"]), Tree::new(&[]));
    let into = || path(&tree, "to");
    let bad = Make::new(path(&tree, "bad.zip"), into(), |site| {
        put(site, "half", "ha")?;
        Err("it is broken".into())
    });
    let empty = Make::new(path(&tree, "empty.zip"), into(), |_| Ok(()));
    let partly = Make::new(path(&tree, "partly.zip"), into(), |site| {
        site.problem("“x” is damaged".into());
        put(site, "whole", "1")
    });
    let nowhere = Make::new(path(&tree, "a"), path(&tree, "gone"), |_| Ok(()));
    let good = making(&tree, "to", &["good"]);
    let request = request([bad, empty, partly, nowhere, good]);
    let report = run(request, &trash, &[]);
    assert_eq!(
        words(&report),
        [
            "bad.zip: it is broken",
            "empty.zip: there is nothing in it",
            "partly.zip: “x” is damaged",
            "gone: it is no longer there",
        ]
    );
    assert_eq!(tree.list(), ["to/", "to/good = new", "to/whole = 1"]);
}

#[test]
fn a_maker_that_breaks_down_leaves_nothing() {
    let (tree, trash) = (Tree::new(&["to/"]), Tree::new(&[]));
    let make = Make::new(path(&tree, "a"), path(&tree, "to"), |site| {
        put(site, "half", "ha")?;
        panic!("on purpose");
    });
    let job = start(request([make]), Trash::new(Some(trash.path())));
    assert!(job.events.recv_blocking().is_err());
    assert_eq!(tree.list(), ["to/"]);
}

#[test]
fn it_says_how_far_it_is() {
    let (tree, trash) = (Tree::new(&["to/"]), Tree::new(&[]));
    let make = Make::new(path(&tree, "a"), path(&tree, "to"), |site| {
        let (items, bytes) = (1, 10);
        site.expect(Amount { items, bytes });
        let at = site.folder().clone();
        site.done(&at, Amount { items, bytes });
        put(site, "a", "1")
    });
    let job = start(request([make]), Trash::new(Some(trash.path())));
    let Ok(Event::Finished(report)) = job.events.recv_blocking() else {
        panic!("no report");
    };
    assert!(report.problems.is_empty());
    let progress = job.progress.recv_blocking().unwrap();
    assert_eq!(progress.total.bytes, 10);
}

#[test]
fn skipped_and_kept_beside_each_other() {
    let lines = ["to/a.txt = old", "to/f/x = old", "to/file = old"];
    let (tree, trash) = (Tree::new(&lines), Tree::new(&[]));
    // A folder where a file is, and the other way round.
    let make = making(&tree, "to", &["a.txt", "f", "file/y"]);
    let answers = [Choice::KeepBoth, Choice::Skip, Choice::KeepBoth].map(once);
    let report = run(request([make]), &trash, &answers);
    assert!(report.problems.is_empty(), "{:?}", report.problems);
    // By the place where it would have been.
    assert_eq!(report.skipped, [path(&tree, "to/f")]);
    let after = [
        "to/",
        "to/a (2).txt = new",
        "to/a.txt = old",
        "to/f/",
        "to/f/x = old",
        "to/file (2)/",
        "to/file (2)/y = new",
        "to/file = old",
    ];
    assert_eq!(tree.list(), after);
}

#[cfg(target_os = "linux")]
#[test]
fn folders_are_put_together_and_taken_apart_again() {
    let lines = ["to/f/own = old", "to/f/same = old", "to/g = old"];
    let (tree, trash) = (Tree::new(&lines), Tree::new(&[]));
    let before = tree.list();
    let names = &["f/deep/x", "f/same", "g"];
    let answers = [Choice::Merge, Choice::Replace, Choice::Replace].map(once);
    let report = run(request([making(&tree, "to", names)]), &trash, &answers);
    assert!(report.problems.is_empty(), "{:?}", report.problems);
    let after = [
        "to/",
        "to/f/",
        "to/f/deep/",
        "to/f/deep/x = new",
        "to/f/own = old",
        "to/f/same = new",
        "to/g = new",
    ];
    assert_eq!(tree.list(), after);
    assert!(trash.list().contains(&"files/g = old".into()));
    let undone = run_well(Request::Undo(report.journal), &trash);
    assert_eq!(tree.list(), before);
    run_well(Request::Undo(undone.journal), &trash);
    assert_eq!(tree.list(), after);
}
