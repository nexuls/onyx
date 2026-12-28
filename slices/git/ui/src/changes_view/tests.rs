//! Tests of the page with real repositories.

use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::TestAppContext;
use onyx_git::{Columns, CommitId};
use onyx_testkit::Repo;
use onyx_ui::ActiveSettings as _;

use super::*;
use crate::testing::Shown;

mod staging;

fn repo() -> Repo {
    let repo = Repo::new();
    for name in ["a", "b", "c"] {
        repo.write(name, "one\n");
    }
    repo.commit("First");
    for name in ["a", "b"] {
        repo.write(name, "two\n");
    }
    repo.commit("Second\n\nWith a reason.");
    repo
}

async fn open(
    repo: Repo,
    of: DiffOf,
    layout: Layout,
    cx: &mut TestAppContext,
) -> Shown<ChangesView> {
    let root = repo.path();
    let shown = Shown::new(repo, cx, move |repositories, window, cx| {
        ChangesView::new(root, of, layout, repositories.clone(), window, cx)
    })
    .await;
    let view = shown.view.clone();
    shown.wait("a page", cx, |_, cx| {
        view.read(cx).diff.read(cx).is_settled()
    });
    cx.update_window(shown.window, |_, window, cx| {
        window.focus(&view.focus_handle(cx), cx);
    })
    .unwrap();
    shown.draw(cx);
    shown
}

fn commit(repo: &Repo, name: &str) -> DiffOf {
    DiffOf::Commit(CommitId::parse(repo.git(&["rev-parse", name]).trim_ascii()).unwrap())
}

#[gpui_kit::test]
async fn a_commit_says_who_and_why_and_how_much(cx: &mut TestAppContext) {
    let repo = repo();
    let of = commit(&repo, "HEAD");
    let shown = open(repo, of, Layout::Below, cx).await;
    for label in ["Second", "With a reason.", "2 files, 2 added, 2 removed"] {
        shown.wait_for(label, cx);
    }
    let title = cx.update(|cx| shown.view.read(cx).title());
    assert!(title.ends_with(" Second"), "{title}");
    // One choice holds for all pages, also for those opened later.
    shown.click("Side by side", 1, cx);
    let columns = cx.update(|cx| {
        let columns = shown.view.read(cx).diff.read(cx).columns();
        (cx.settings::<Looks>().columns, columns)
    });
    assert_eq!(columns, (Columns::Two, Columns::Two));
}

#[gpui_kit::test]
async fn a_commit_that_is_gone_says_so(cx: &mut TestAppContext) {
    let gone = DiffOf::Commit(CommitId::parse([b'1'; 40]).unwrap());
    let shown = open(repo(), gone, Layout::Below, cx).await;
    let of = shown.view.read_with(cx, |view, cx| {
        (view.title(), view.diff.read(cx).changed().len())
    });
    assert_eq!(of, ("1111111".into(), 0));
    shown.wait_for("This commit does not exist any more.", cx);
}

#[gpui_kit::test]
async fn the_list_and_the_diff_follow_each_other(cx: &mut TestAppContext) {
    let repo = repo();
    let of = commit(&repo, "HEAD");
    let shown = open(repo, of, Layout::List, cx).await;
    let wanted = Rc::new(RefCell::new(Vec::new()));
    cx.update(|cx| {
        let wanted = Rc::clone(&wanted);
        let note = move |_, event: &ChangesEvent, _: &mut App| {
            if let ChangesEvent::FileWanted(file) = event {
                wanted.borrow_mut().push(file.clone());
            }
        };
        cx.subscribe(&shown.view, note).detach();
    });
    let on_screen = |cx: &TestAppContext| {
        let file = |view: &ChangesView, cx: &App| view.diff.read(cx).file_on_screen();
        let (_, path) = shown.view.read_with(cx, file).unwrap();
        path.as_path().display().to_string()
    };
    assert_eq!(on_screen(cx), "a");
    shown.press("down", cx);
    assert_eq!(on_screen(cx), "b");
    // The keys of the diff work from the list.
    shown.press("alt-up", cx);
    assert_eq!(on_screen(cx), "a");
    shown.click("b, changed", 1, cx);
    assert_eq!(on_screen(cx), "b");
    // On to the diff, and from there to the file.
    shown.press("enter enter", cx);
    let file = AbsPath::parse(shown.repo.at("b")).unwrap();
    assert_eq!(*wanted.borrow(), [file]);
}

#[gpui_kit::test]
async fn current_changes_stay_current(cx: &mut TestAppContext) {
    let repo = repo();
    repo.write("c", "two\n");
    let shown = open(repo, DiffOf::Current, Layout::List, cx).await;
    shown.wait_for("1 file, 1 added, 1 removed", cx);
    // The same file is changed again, which the status does not show.
    shown.repo.write("c", "two\nthree\n");
    shown.wait_for("1 file, 2 added, 1 removed", cx);
    shown.repo.write("new/d", "one\n");
    shown.wait_for("new/d, not under version control", cx);
    shown.repo.git(&["add", "c"]);
    shown.wait_for("c, changed, staged", cx);
    shown.repo.rename(".git", "elsewhere");
    shown.press("f5", cx);
    shown.wait_for("There is no repository in this folder any more.", cx);
}

#[gpui_kit::test]
async fn a_page_about_one_file_follows_only_that(cx: &mut TestAppContext) {
    let repo = repo();
    repo.write("b", "three\n");
    repo.write("c", "two\n");
    let only = Layout::Only(RepoPath::parse("c").unwrap());
    let shown = open(repo, DiffOf::Current, only, cx).await;
    shown.wait_for("1 file, 1 added, 1 removed", cx);
    let title = shown.view.read_with(cx, |view, _| view.title());
    assert_eq!(title, "c");
    // Both parts of it, as soon as there are two.
    shown.repo.git(&["add", "c"]);
    shown.repo.write("c", "three\n");
    shown.wait_for("2 files, 2 added, 2 removed", cx);
    shown.repo.write("c", "one\n");
    shown.repo.git(&["add", "c"]);
    shown.wait_for("This file has no changes any more.", cx);
}
