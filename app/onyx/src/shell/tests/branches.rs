//! Tests of branches where the app has a part in it: the question before commits are lost,
//! and the message about files in the way.

use onyx_testkit::Repo;

use super::git::{click, wait_for_label};
use super::transfers::{press, press_button};
use super::*;

/// On `main`, with the branch `side` that has another version of `x`.
fn repo() -> Repo {
    let repo = Repo::new();
    repo.write("x", "one\n");
    repo.commit("First");
    repo.git(&["switch", "--quiet", "--create", "side"]);
    repo.write("x", "side\n");
    repo.commit("Aside");
    repo.git(&["switch", "--quiet", "main"]);
    repo
}

#[gpui_kit::test]
async fn commits_that_are_nowhere_else_need_a_clear_yes(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, _shell) = open(repo.path(), cx).await;
    press(window, main_key!("alt-g"), cx);
    click(window, "On main, choose another branch", cx);
    let question = "Delete “side” with a commit that is nowhere else?";
    click(window, "Delete side", cx);
    wait_for_label(window, question, cx);
    // Enter takes what is harmless.
    press_button(window, cx);
    repo.git(&["rev-parse", "refs/heads/side"]);

    click(window, "Delete side", cx);
    wait_for_label(window, question, cx);
    click(window, "Delete anyway", cx);
    let start = Instant::now();
    while repo
        .try_git(&["rev-parse", "--verify", "refs/heads/side"])
        .status
        .success()
    {
        cx.run_until_parked();
        assert!(start.elapsed() < Duration::from_secs(20), "still there");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[gpui_kit::test]
async fn files_in_the_way_are_named(cx: &mut TestAppContext) {
    let repo = repo();
    repo.write("x", "mine\n");
    let (window, _shell) = open(repo.path(), cx).await;
    press(window, main_key!("alt-g"), cx);
    click(window, "On main, choose another branch", cx);
    click(window, "side", cx);
    wait_for_label(window, "Could not switch", cx);
    assert_eq!(std::fs::read(repo.at("x")).unwrap(), b"mine\n");
}
