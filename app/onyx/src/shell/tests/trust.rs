//! Tests of the question before a repository runs programs of its own.

use onyx_testkit::Repo;

use super::git::{click, wait_for_label};
use super::transfers::{press, press_button};
use super::*;

#[gpui_kit::test]
async fn a_hook_runs_only_after_a_clear_yes(cx: &mut TestAppContext) {
    let repo = Repo::new();
    // The app knows nobody here, see `shell_with`.
    repo.git(&["config", "user.name", "Ada"]);
    repo.git(&["config", "user.email", "ada@example.invalid"]);
    repo.write("x", "one\n");
    repo.git(&["add", "x"]);
    repo.script(".git/hooks/pre-commit", "echo ran >> .git/ran");
    let (window, shell) = open(repo.path(), cx).await;
    press(window, main_key!("shift-g"), cx);
    press(window, main_key!("alt-g"), cx);
    wait_for_label(window, "x, added, staged", cx);
    click(window, "Message of the commit", cx);
    cx.simulate_input(window, "Why");

    let root = repo.path();
    let name = root.as_path().file_name().unwrap().display();
    let question = format!("Let “{name}” run its programs?");
    let button = "Commit 1 file to main";
    click(window, button, cx);
    wait_for_label(window, &question, cx);
    wait_for_label(window, "hook pre-commit", cx);
    // Enter takes what is harmless.
    press_button(window, cx);
    assert!(!repo.at(".git/ran").exists());
    assert!(!repo.try_git(&["rev-parse", "HEAD"]).status.success());
    let known = |cx: &mut TestAppContext| {
        cx.update(|cx| shell.read(cx).memory.read(cx).repositories().clone())
    };
    assert_eq!(known(cx).message(&root), "Why");

    cx.update(|cx| assert!(!shell.read(cx).has_dialog()));
    click(window, button, cx);
    wait_for_label(window, &question, cx);
    click(window, "Allow and go on", cx);
    wait_for_label(window, "Nothing has changed.", cx);
    assert!(repo.at(".git/ran").exists());
    // It does not ask again after the next start.
    let known = known(cx);
    assert_eq!(known.accepted(&root).words().count(), 1);
    assert_eq!(known.message(&root), "");
}
