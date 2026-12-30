//! Tests of the way to the history of a file or folder.

use gpui_kit::{Modifiers, MouseButton, VisualTestContext};
use onyx_testkit::Repo;
use onyx_workbench::TabContent;

use super::geode::wait_for_tree;
use super::git::{click, wait_for_label, wait_until};
use super::transfers::press;
use super::*;
use crate::tab::TabView;

fn repo() -> Repo {
    let repo = Repo::new();
    repo.write("docs/a", "one\n");
    repo.write("x", "one\n");
    repo.commit("First");
    repo
}

pub(super) fn right_click(window: AnyWindowHandle, label: &str, cx: &mut TestAppContext) {
    wait_for_label(window, label, cx);
    let mut mouse = VisualTestContext::from_window(window, cx);
    let place = mouse.update(|window, _| window.find_by_label(label).bounds().center());
    mouse.simulate_mouse_down(place, MouseButton::Right, Modifiers::default());
    mouse.simulate_mouse_up(place, MouseButton::Right, Modifiers::default());
    mouse.run_until_parked();
}

/// Chooses the fourth command from below.
fn choose_history(window: AnyWindowHandle, cx: &mut TestAppContext) {
    press(window, "up up up up enter", cx);
}

/// What the current tab shows, once it was read.
#[track_caller]
fn history(shell: &Entity<Shell>, cx: &mut TestAppContext) -> TabContent {
    let shell = shell.clone();
    wait_until("history", cx, |cx| {
        let tab = shell.read(cx).files.read(cx).current(cx).read(cx);
        matches!(tab, TabView::History(view) if view.read(cx).root(cx).is_some())
    });
    cx.update(|cx| {
        let files = shell.read(cx).files.read(cx);
        files.current(cx).read(cx).content(cx)
    })
}

#[gpui_kit::test]
async fn the_history_opens_from_the_menu_and_by_key(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, shell) = open(repo.path(), cx).await;
    let path = |name| AbsPath::parse(repo.at(name)).unwrap();
    wait_for_label(window, "Open Git view", cx);
    right_click(window, "x", cx);
    choose_history(window, cx);
    assert_eq!(history(&shell, cx), TabContent::FileHistory(path("x")));
    wait_for_label(window, "History of x", cx);
    wait_for_label(window, "x, new, 1 added", cx);
    press(window, "ctrl-tab", cx);
    click(window, "docs", cx);
    press(window, main_key!("shift-h"), cx);
    let docs = TabContent::FolderHistory(path("docs"));
    assert_eq!(history(&shell, cx), docs);

    // It has one tab, and that one is there again at the next start.
    press(window, main_key!("shift-h"), cx);
    assert_eq!(tabs(&shell, cx).0.len(), 3);
    let session = cx.update(|cx| shell.read(cx).memory.read(cx).session().clone());
    let kept = format!("{session:?}");
    assert!(kept.contains("FileHistory") && kept.contains("FolderHistory"));
}

#[gpui_kit::test]
async fn the_history_opens_from_the_tree_of_geode(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, shell) = open(repo.path(), cx).await;
    cx.update_window(window, |_, window, cx| {
        shell.update(cx, |shell, cx| shell.enter_geode(&repo.path(), window, cx));
    })
    .unwrap();
    wait_for_tree(&shell, cx, |tree| tree.is_settled() && tree.is_versioned());
    right_click(window, "docs", cx);
    choose_history(window, cx);
    let docs = AbsPath::parse(repo.at("docs")).unwrap();
    assert_eq!(history(&shell, cx), TabContent::FolderHistory(docs));

    // With the keys in the tabs it is about what is there, and a history has none.
    let before = tabs(&shell, cx).0.len();
    cx.update_window(window, |_, window, cx| {
        let tab = shell.read(cx).files.read(cx).current(cx).clone();
        window.focus(&tab.focus_handle(cx), cx);
    })
    .unwrap();
    press(window, main_key!("shift-h"), cx);
    assert_eq!(tabs(&shell, cx).0.len(), before);
}
