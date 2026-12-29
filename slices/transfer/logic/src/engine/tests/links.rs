//! Tests of making links.

use super::*;

fn link(tree: &Tree, names: &[&str], into: &str) -> Request {
    let (items, into) = (paths(tree, names), path(tree, into));
    Request::Link { items, into }
}

/// Where a link leads.
fn target(tree: &Tree, link: &str) -> std::path::PathBuf {
    std::fs::read_link(tree.at(link)).unwrap()
}

#[test]
fn links_get_names_that_are_free() {
    let (tree, trash) = (Tree::new(&["a.txt = 1", "f/", "to/"]), Tree::new(&[]));
    for wanted in [
        ["Link to a.txt", "Link to f"],
        ["Link to a (2).txt", "Link to f (2)"],
    ] {
        let report = run_well(link(&tree, &["a.txt", "f"], ""), &trash);
        assert_eq!(report.results, wanted.map(|name| path(&tree, name)));
        assert_eq!(target(&tree, wanted[0]), tree.at("a.txt"));
        assert_eq!(target(&tree, wanted[1]), tree.at("f"));
    }
    run_well(link(&tree, &["a.txt", "f"], "to"), &trash);
    assert_eq!(target(&tree, "to/a.txt"), tree.at("a.txt"));
    assert_eq!(target(&tree, "to/f"), tree.at("f"));
}

#[cfg(target_os = "linux")]
#[test]
fn undoing_takes_the_link_and_not_its_target() {
    let (tree, trash) = (Tree::new(&["f/", "f/x = 1", "to/"]), Tree::new(&[]));
    let before = tree.list();
    let report = run_well(link(&tree, &["f"], "to"), &trash);
    let undone = run_well(Request::Undo(report.journal), &trash);
    assert_eq!(tree.list(), before);
    run_well(Request::Undo(undone.journal), &trash);
    assert_eq!(target(&tree, "to/f"), tree.at("f"));
}

#[test]
fn nothing_leads_nowhere() {
    let (tree, trash) = (Tree::new(&["to/"]), Tree::new(&[]));
    let report = run(link(&tree, &["gone"], "to"), &trash, &[]);
    assert!(matches!(
        report.problems[0].reason,
        Reason::Change(ChangeError::Missing)
    ));
    assert_eq!(tree.list(), ["to/"]);
}
