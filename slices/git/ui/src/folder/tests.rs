//! Tests with real repositories, changed as in a terminal.

use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use gpui_kit::{AppContext as _, Entity, TestAppContext};
use onyx_core::Mark;
use onyx_git::{Git, Known, Looks};
use onyx_testkit::{Repo, Tree};

use super::*;
use crate::words;

fn repositories(repo: &Repo, cx: &mut TestAppContext) -> Entity<Repositories> {
    // The threads of the repositories may wake us at any time.
    cx.executor().allow_parking();
    let settings = repo.settings();
    let find_git = move || Some(Git::find()?.with_users_settings(settings.clone()));
    cx.update(|cx| {
        cx.new(|_| Repositories::new(Arc::new(find_git), Looks::default(), Known::default()))
    })
}

fn at(folder: impl AsRef<std::path::Path>) -> AbsPath {
    AbsPath::parse(folder).unwrap()
}

fn look(
    folder: AbsPath,
    repositories: &Entity<Repositories>,
    cx: &mut TestAppContext,
) -> Entity<FolderModel> {
    cx.update(|cx| cx.new(|cx| FolderModel::new(folder, repositories.clone(), cx)))
}

#[track_caller]
fn wait(cx: &mut TestAppContext, what: &str, done: impl Fn(&App) -> bool) {
    let start = Instant::now();
    loop {
        cx.run_until_parked();
        if cx.update(|cx| done(cx)) {
            return;
        }
        assert!(start.elapsed() < Duration::from_secs(20), "never: {what}");
        thread::sleep(Duration::from_millis(2));
    }
}

/// Waits for a branch, or for none.
#[track_caller]
fn wait_for(folder: &Entity<FolderModel>, wanted: Option<&str>, cx: &mut TestAppContext) {
    wait(cx, &format!("{wanted:?}"), |cx| {
        let folder = folder.read(cx);
        let branch = folder.marks(cx).and_then(|_| match folder.whereabouts() {
            Whereabouts::In(model) => model.read(cx).state().map(|state| words::branch(state)),
            Whereabouts::Unknown | Whereabouts::Nowhere => None,
        });
        folder.looking.is_none() && branch.as_deref() == wanted
    });
}

fn mark(folder: &Entity<FolderModel>, path: &AbsPath, cx: &mut TestAppContext) -> Option<Mark> {
    cx.update(|cx| folder.read(cx).marks(cx)?.of(path))
}

#[gpui_kit::test]
fn folders_in_one_repository_share_it_until_the_last_one_leaves(cx: &mut TestAppContext) {
    let repo = Repo::new();
    repo.write("a/b", "");
    repo.write("c", "");
    let repositories = repositories(&repo, cx);
    let top = look(repo.path(), &repositories, cx);
    let deep = look(at(repo.at("a")), &repositories, cx);
    for folder in [&top, &deep] {
        wait_for(folder, Some("main"), cx);
        assert_eq!(mark(folder, &at(repo.at("c")), cx), Some(Mark::New));
    }
    let models = cx.update(|cx| {
        [&top, &deep].map(|folder| {
            let found = folder.read(cx).found.as_ref();
            found.unwrap().model.downgrade()
        })
    });
    assert_eq!(models[0].entity_id(), models[1].entity_id());

    let elsewhere = Tree::new(&[]);
    cx.update(|cx| top.update(cx, |top, cx| top.go_to(elsewhere.path(), cx)));
    wait_for(&top, None, cx);
    assert!(models[0].upgrade().is_some());
    drop(deep);
    // Models go at the end of an update.
    cx.update(|_| {});
    assert!(models[0].upgrade().is_none());
}

#[gpui_kit::test]
fn what_is_known_counts_at_once_in_the_same_repository_only(cx: &mut TestAppContext) {
    let repo = Repo::new();
    repo.write("a/b", "");
    let elsewhere = Tree::new(&[]);
    let repositories = repositories(&repo, cx);
    let folder = look(repo.path(), &repositories, cx);
    wait_for(&folder, Some("main"), cx);
    for (to, known) in [(at(repo.at("a")), true), (elsewhere.path(), false)] {
        let marks = cx.update(|cx| {
            folder.update(cx, |folder, cx| {
                folder.go_to(to, cx);
                folder.marks(cx)
            })
        });
        assert_eq!(marks.is_some(), known);
    }
}

#[gpui_kit::test]
fn a_repository_that_comes_later_is_found_by_looking_again(cx: &mut TestAppContext) {
    let repo = Repo::new();
    repo.rename(".git", "later");
    let repositories = repositories(&repo, cx);
    let folder = look(repo.path(), &repositories, cx);
    wait_for(&folder, None, cx);
    repo.rename("later", ".git");
    cx.update(|cx| folder.update(cx, FolderModel::look_again));
    wait_for(&folder, Some("main"), cx);
    // Changes in it come by themselves.
    repo.git(&["switch", "--quiet", "--create", "side"]);
    wait_for(&folder, Some("side"), cx);
    repo.rename(".git", "later");
    cx.update(|cx| folder.update(cx, FolderModel::refresh));
    wait_for(&folder, None, cx);
}

#[cfg(unix)]
#[gpui_kit::test]
fn through_a_link_the_files_have_the_same_marks(cx: &mut TestAppContext) {
    let repo = Repo::new();
    repo.write("a/b", "");
    let elsewhere = Tree::new(&[]);
    elsewhere.link("link", repo.at("a").to_str().unwrap());
    let repositories = repositories(&repo, cx);
    let folder = look(at(elsewhere.at("link")), &repositories, cx);
    wait_for(&folder, Some("main"), cx);
    let file = at(elsewhere.at("link/b"));
    assert_eq!(mark(&folder, &file, cx), Some(Mark::New));
}
