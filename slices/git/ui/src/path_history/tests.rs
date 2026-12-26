//! Tests of the tab with real repositories.

use gpui_kit::TestAppContext;
use onyx_testkit::Repo;

use super::*;
use crate::testing::Shown;

/// `docs/b` was `docs/a` before, and each commit has changed `x` as well.
fn repo() -> Repo {
    let repo = Repo::new();
    let commit = |file: &str, text: &str, subject: &str| {
        repo.write(file, text);
        repo.write("a-first", subject);
        repo.commit(subject);
    };
    commit("docs/a", "one\ntwo\nthree\n", "First");
    commit("x", "one\n", "Elsewhere");
    repo.git(&["mv", "docs/a", "docs/b"]);
    commit("docs/b", "one\ntwo\nthree\nfour\n", "Renamed");
    repo
}

async fn open(
    subject: impl FnOnce(&Repo) -> Subject,
    cx: &mut TestAppContext,
) -> Shown<PathHistory> {
    let repo = repo();
    let subject = subject(&repo);
    let shown = Shown::new(repo, cx, move |repositories, window, cx| {
        PathHistory::new(subject, repositories.clone(), window, cx)
    })
    .await;
    settle(&shown, cx);
    shown
}

fn settle(shown: &Shown<PathHistory>, cx: &mut TestAppContext) {
    let view = shown.view.clone();
    shown.wait("the history", cx, |_, cx| view.read(cx).is_settled(cx));
}

fn path(repo: &Repo, name: &str) -> AbsPath {
    AbsPath::parse(repo.at(name)).unwrap()
}

fn count(shown: &Shown<PathHistory>, cx: &TestAppContext) -> usize {
    let count = |page: &PathHistory, cx: &App| page.history.read(cx).count();
    shown.view.read_with(cx, count)
}

#[gpui_kit::test]
async fn a_file_is_shown_under_the_name_that_it_had(cx: &mut TestAppContext) {
    let shown = open(|repo| Subject::File(path(repo, "docs/b")), cx).await;
    shown.wait_for("History of docs/b", cx);
    assert_eq!(count(&shown, cx), 2);
    // Not the first file of the commit, but the one that this is about.
    shown.wait_for("docs/b, was docs/a, 1 added", cx);
    cx.update_window(shown.window, |_, window, cx| {
        window.focus(&shown.view.focus_handle(cx), cx);
    })
    .unwrap();
    shown.press("down", cx);
    shown.wait_for("docs/a, new, 3 added", cx);

    // It follows what is committed elsewhere.
    shown.repo.write("docs/b", "one\n");
    shown.repo.commit("Shorter");
    let view = shown.view.clone();
    shown.wait("another commit", cx, |_, cx| {
        view.read(cx).history.read(cx).count() == 3
    });
}

#[gpui_kit::test]
async fn a_folder_has_the_commits_of_what_is_in_it(cx: &mut TestAppContext) {
    let shown = open(|repo| Subject::Folder(path(repo, "docs")), cx).await;
    assert_eq!(count(&shown, cx), 2);
    // Something was moved out of a folder.
    let moved = |repo: &Repo| {
        repo.git(&["mv", "docs/b", "z"]);
        repo.write("a-first", "Moved");
        repo.commit("Moved");
        Subject::Folder(path(repo, "docs"))
    };
    let shown = open(moved, cx).await;
    shown.wait_for("z, was docs/b", cx);
    let shown = open(|repo| Subject::Folder(repo.path()), cx).await;
    assert_eq!(count(&shown, cx), 3);
}

#[gpui_kit::test]
async fn it_says_why_there_is_nothing(cx: &mut TestAppContext) {
    let new = |repo: &Repo| {
        repo.write("new", "");
        Subject::File(path(repo, "new"))
    };
    let shown = open(new, cx).await;
    shown.wait_for("No commit has changed this file.", cx);
    let elsewhere = onyx_testkit::Tree::new(&["a"]);
    let file = AbsPath::parse(elsewhere.at("a")).unwrap();
    let shown = open(|_| Subject::File(file), cx).await;
    shown.wait_for("This is in no git repository.", cx);
}
