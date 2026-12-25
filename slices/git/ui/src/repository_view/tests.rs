//! Tests of the view with real repositories.

use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::TestAppContext;
use onyx_testkit::Repo;

use super::*;
use crate::testing::Shown;

async fn open(repo: Repo, cx: &mut TestAppContext) -> Shown<RepositoryView> {
    let folder = repo.path();
    let shown = Shown::new(repo, cx, move |repositories, window, cx| {
        RepositoryView::new(folder, repositories.clone(), Ground::Sheet, window, cx)
    })
    .await;
    let view = shown.view.clone();
    shown.wait("the repository", cx, |_, cx| view.read(cx).is_settled(cx));
    shown
}

fn repo() -> Repo {
    let repo = Repo::new();
    repo.write("a", "one\n");
    repo.commit("First");
    repo
}

/// Waits until so many commits are in the list.
#[track_caller]
fn wait_for_commits(shown: &Shown<RepositoryView>, count: usize, cx: &mut TestAppContext) {
    let view = shown.view.clone();
    shown.wait(&format!("{count} commits"), cx, |_, cx| {
        view.read(cx).history.read(cx).count() == count
    });
}

#[gpui_kit::test]
async fn it_follows_what_is_done_in_a_terminal(cx: &mut TestAppContext) {
    let shown = open(repo(), cx).await;
    shown.wait_for("Nothing has changed.", cx);
    wait_for_commits(&shown, 1, cx);
    shown.repo.write("a", "two\n");
    shown.wait_for("a, changed", cx);
    shown.repo.commit("Second");
    wait_for_commits(&shown, 2, cx);
    shown.wait_for("Nothing has changed.", cx);
    // A branch elsewhere, which says nothing about the files.
    let tree = "HEAD^{tree}";
    let id = shown
        .repo
        .git(&["commit-tree", "-m", "Aside", "-p", "HEAD", tree]);
    let id = String::from_utf8(id).unwrap();
    shown
        .repo
        .git(&["update-ref", "refs/heads/side", id.trim()]);
    wait_for_commits(&shown, 3, cx);
}

#[gpui_kit::test]
async fn what_is_chosen_is_told(cx: &mut TestAppContext) {
    let repo = repo();
    repo.write("a", "two\n");
    let shown = open(repo, cx).await;
    let told = Rc::new(RefCell::new(Vec::new()));
    cx.update(|cx| {
        let told = Rc::clone(&told);
        let note =
            move |_, event: &RepositoryEvent, _: &mut App| told.borrow_mut().push(event.clone());
        cx.subscribe(&shown.view, note).detach();
    });
    shown.click("a, changed", 1, cx);
    cx.update_window(shown.window, |_, window, cx| {
        window.focus(&shown.view.focus_handle(cx), cx);
    })
    .unwrap();
    shown.press("down enter", cx);
    let id = shown.repo.git(&["rev-parse", "HEAD"]);
    let path = RepoPath::parse("a").unwrap();
    assert_eq!(
        *told.borrow(),
        [
            RepositoryEvent::ChangeOpened(Area::Files, path),
            RepositoryEvent::CommitOpened(CommitId::parse(id.trim_ascii()).unwrap()),
        ]
    );
}

#[gpui_kit::test]
async fn a_folder_without_a_repository_says_so(cx: &mut TestAppContext) {
    let repo = repo();
    repo.rename(".git", "elsewhere");
    let shown = open(repo, cx).await;
    shown.wait_for("This folder is in no git repository.", cx);
}
