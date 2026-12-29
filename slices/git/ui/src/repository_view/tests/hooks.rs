//! Tests of commits in repositories with hooks. They are scripts here, so only on Unix.

use onyx_git::{Action, Message, Programs};

use super::*;
use crate::Wanted;

#[gpui_kit::test]
async fn hooks_wait_for_an_answer_and_can_refuse(cx: &mut TestAppContext) {
    let repo = repo();
    repo.write("a", "two\n");
    repo.git(&["add", "a"]);
    repo.script(".git/hooks/pre-commit", "echo 'too long'; exit 1");
    let shown = open(repo, Part::Changes, cx).await;
    let told = note::<RepositoriesEvent, _>(&shown.repositories, cx);
    let root = shown.repo.path();
    let wanted = cx
        .update(|cx| shown.view.read(cx).root(cx).cloned())
        .unwrap();
    assert_eq!(wanted, root);
    shown.repositories.update(cx, |repositories, cx| {
        repositories.write(&root, "Why", cx);
    });
    shown.click("Commit 1 file to main", 1, cx);
    let question = |event: &RepositoriesEvent| match event {
        RepositoriesEvent::TrustWanted {
            programs, wanted, ..
        } => Some((programs.clone(), wanted.clone())),
        RepositoriesEvent::AmendingDoubted { .. }
        | RepositoriesEvent::DiscardWanted { .. }
        | RepositoriesEvent::DeletingDoubted { .. }
        | RepositoriesEvent::DroppingDoubted { .. }
        | RepositoriesEvent::FilesWillChange { .. }
        | RepositoriesEvent::Asked { .. }
        | RepositoriesEvent::Failed { .. }
        | RepositoriesEvent::KnownChanged => None,
    };
    shown.wait("a question", cx, |_, _| {
        told.borrow().iter().any(|event| question(event).is_some())
    });
    let asked = told.borrow().iter().find_map(question);
    let (programs, wanted) = asked.unwrap();
    assert_eq!(programs.words().collect::<Vec<_>>(), ["hook pre-commit"]);
    shown.repositories.update(cx, |repositories, cx| {
        repositories.trust(&root, programs, wanted, cx);
    });
    shown.wait_for("Could not commit: too long", cx);
    // The message is not lost, and the answer is known.
    shown.repositories.read_with(cx, |repositories, _| {
        assert_eq!(repositories.known().message(&root), "Why");
        assert!(!repositories.known().accepted(&root).is_empty());
    });
}

#[gpui_kit::test]
async fn a_hook_can_let_a_commit_pass_with_a_warning(cx: &mut TestAppContext) {
    let repo = repo();
    repo.write("a", "two\n");
    repo.git(&["add", "a"]);
    repo.script(".git/hooks/post-commit", "echo 'a bit long'");
    let shown = open(repo, Part::Changes, cx).await;
    let root = shown.repo.path();
    let programs = Programs::from_words(["hook post-commit".into()]);
    let commit = Wanted::Act(Action::Commit(Message::parse("Why").unwrap()));
    shown.repositories.update(cx, |repositories, cx| {
        repositories.trust(&root, programs, commit, cx);
    });
    shown.wait_for("The commit was made: a bit long", cx);
    shown.click("Hide what was said", 1, cx);
    shown.wait("silence", cx, |window, _| {
        window.try_find_by_label("Hide what was said").is_none()
    });
}
