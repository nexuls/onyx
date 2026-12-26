//! Tests of writing the last commit anew.

use super::*;

const CHOICE: &str = "Amend the last commit";

fn subject(shown: &Shown<RepositoryView>) -> String {
    let answer = shown.repo.git(&["log", "-1", "--format=%s"]);
    String::from_utf8(answer).unwrap().trim_end().to_owned()
}

fn written(shown: &Shown<RepositoryView>, cx: &mut TestAppContext) -> String {
    shown.view.read_with(cx, |view, cx| {
        let message = view.commit.read(cx).message.read(cx);
        message.value().to_string()
    })
}

fn button(shown: &Shown<RepositoryView>, words: &str) -> String {
    let id = shown.repo.git(&["rev-parse", "HEAD"]);
    let id = CommitId::parse(id.trim_ascii()).unwrap();
    format!("Amend {}{words}", id.short())
}

#[gpui_kit::test]
async fn the_next_message_waits_for_the_last_commit(cx: &mut TestAppContext) {
    let repo = repo();
    repo.write("b", "one\n");
    let shown = open(repo, Part::Changes, cx).await;
    let root = shown.repo.path();
    shown.repositories.update(cx, |repositories, cx| {
        repositories.write(&root, "Next", cx);
    });
    shown.click(CHOICE, 1, cx);
    // Nothing is staged, but the message can be another one.
    shown.wait_for(&button(&shown, ""), cx);
    assert_eq!(written(&shown, cx), "First");
    // After a change of mind everything is as before.
    shown.click(CHOICE, 1, cx);
    shown.wait_for("Nothing is staged", cx);
    assert_eq!(written(&shown, cx), "Next");

    shown.click(CHOICE, 1, cx);
    shown.wait_for(&button(&shown, ""), cx);
    shown.click("Stage all", 1, cx);
    shown.wait_for(&button(&shown, " with 1 file"), cx);
    shown.repositories.update(cx, |repositories, cx| {
        repositories.write(&root, "Better", cx);
    });
    shown.click(&button(&shown, " with 1 file"), 1, cx);
    shown.wait_for("Nothing has changed.", cx);
    shown.wait_for("Nothing is staged", cx);
    assert_eq!(subject(&shown), "Better");
    assert_eq!(shown.repo.git(&["rev-list", "--count", "HEAD"]), b"1\n");
    assert_eq!(written(&shown, cx), "Next");
}

#[gpui_kit::test]
async fn a_commit_on_a_server_is_replaced_only_after_a_yes(cx: &mut TestAppContext) {
    let repo = repo();
    repo.git(&["update-ref", "refs/remotes/origin/main", "HEAD"]);
    let shown = open(repo, Part::Changes, cx).await;
    let told = note::<RepositoriesEvent, _>(&shown.repositories, cx);
    let root = shown.repo.path();
    shown.click(CHOICE, 1, cx);
    shown.wait_for(&button(&shown, ""), cx);
    shown.repositories.update(cx, |repositories, cx| {
        repositories.write(&root, "Better", cx);
    });
    shown.click(&button(&shown, ""), 1, cx);
    let asked = || {
        told.borrow().iter().find_map(|event| match event {
            RepositoriesEvent::AmendingDoubted { amendment, .. } => Some(amendment.clone()),
            RepositoriesEvent::TrustWanted { .. }
            | RepositoriesEvent::DiscardWanted { .. }
            | RepositoriesEvent::DeletingDoubted { .. }
            | RepositoriesEvent::DroppingDoubted { .. }
            | RepositoriesEvent::FilesWillChange { .. }
            | RepositoriesEvent::Asked { .. }
            | RepositoriesEvent::Failed { .. }
            | RepositoriesEvent::KnownChanged => None,
        })
    };
    shown.wait("a question", cx, |_, _| asked().is_some());
    assert_eq!(subject(&shown), "First");
    shown.repositories.update(cx, |repositories, cx| {
        repositories.amend_published(&root, asked().unwrap(), cx);
    });
    shown.wait_for("Nothing is staged", cx);
    assert_eq!(subject(&shown), "Better");
}

#[gpui_kit::test]
async fn another_last_commit_is_not_replaced(cx: &mut TestAppContext) {
    let shown = open(repo(), Part::Changes, cx).await;
    shown.click(CHOICE, 1, cx);
    let button = button(&shown, "");
    shown.wait_for(&button, cx);
    shown.repo.commit("Second");
    shown.click(&button, 1, cx);
    let refused = "The last commit is another one by now, so look at it first.";
    shown.wait_for(&format!("Could not amend the last commit: {refused}"), cx);
    assert_eq!(subject(&shown), "Second");
}
