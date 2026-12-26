//! Tests that changes that were put aside are dropped only after a clear yes.

use onyx_testkit::Repo;

use super::git::{click, wait_for_label};
use super::transfers::{press, press_button};
use super::*;

#[gpui_kit::test]
async fn what_was_put_aside_is_dropped_only_after_a_yes(cx: &mut TestAppContext) {
    let repo = Repo::new();
    repo.write("x", "one\n");
    repo.commit("First");
    repo.write("x", "half\n");
    repo.git(&["stash", "push", "--quiet", "--message", "Half done"]);
    let (window, _shell) = open(repo.path(), cx).await;
    press(window, main_key!("alt-g"), cx);
    click(window, "1 stash, put changes aside or get them back", cx);
    let question = "Drop “Half done” for good?";
    click(window, "Drop “Half done” on main…", cx);
    wait_for_label(window, question, cx);
    // Enter takes what is harmless.
    press_button(window, cx);
    repo.git(&["rev-parse", "--verify", "refs/stash"]);

    click(window, "Drop “Half done” on main…", cx);
    wait_for_label(window, question, cx);
    click(window, "Drop for good", cx);
    let start = Instant::now();
    while repo
        .try_git(&["rev-parse", "--verify", "refs/stash"])
        .status
        .success()
    {
        cx.run_until_parked();
        assert!(start.elapsed() < Duration::from_secs(20), "still there");
        std::thread::sleep(Duration::from_millis(5));
    }
}
