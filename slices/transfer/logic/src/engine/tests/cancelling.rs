//! Tests of jobs that the user stops half way.

use super::*;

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
