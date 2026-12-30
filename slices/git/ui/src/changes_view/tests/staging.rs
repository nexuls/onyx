//! Tests of staging hunks and lines from the page about the current changes.

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{Modifiers, VisualTestContext, point, px};

use super::*;

fn numbers(change: impl Fn(usize) -> Option<&'static str>) -> String {
    let line = |number| change(number).map_or_else(|| number.to_string(), ToOwned::to_owned);
    (1..=60).map(|number| line(number) + "\n").collect()
}

/// A file with changes in its lines 5 and 50.
fn changed() -> Repo {
    let repo = Repo::new();
    repo.write("a", &numbers(|_| None));
    repo.commit("First");
    repo.write("a", &both());
    repo
}

fn both() -> String {
    numbers(|number| match number {
        5 => Some("five"),
        50 => Some("fifty"),
        _ => None,
    })
}

#[track_caller]
fn wait_for_index(shown: &Shown<ChangesView>, wanted: &str, cx: &mut TestAppContext) {
    shown.wait("another index", cx, |_, _| {
        let index = shown.repo.try_git(&["cat-file", "blob", ":a"]);
        index.stdout == wanted.as_bytes()
    });
}

#[gpui_kit::test]
async fn hunks_are_staged_with_their_buttons_and_taken_back(cx: &mut TestAppContext) {
    let shown = open(changed(), DiffOf::Current, Layout::Below, cx).await;
    // Twice, as people do.
    shown.click("Stage the change at line 47 of a", 2, cx);
    let second = numbers(|number| (number == 50).then_some("fifty"));
    wait_for_index(&shown, &second, cx);
    shown.wait_for("a, staged, 1 added, 1 removed", cx);
    shown.wait_for("a, 1 added, 1 removed", cx);
    shown.press("home", cx);
    shown.click("Take the change at line 47 of a back", 1, cx);
    wait_for_index(&shown, &numbers(|_| None), cx);
    shown.wait_for("a, 2 added, 2 removed", cx);
    assert_eq!(
        std::fs::read(shown.repo.at("a")).unwrap(),
        both().as_bytes()
    );
}

#[gpui_kit::test]
async fn keys_go_through_a_file_and_stage(cx: &mut TestAppContext) {
    let shown = open(changed(), DiffOf::Current, Layout::Below, cx).await;
    // Only the new line of the first change.
    shown.press("shift-down shift-down", cx);
    shown.wait_for("Stage 2 lines", cx);
    shown.press("escape shift-down s", cx);
    let without = numbers(|_| None).replacen("5\n", "", 1);
    wait_for_index(&shown, &without, cx);
    shown.wait_for("a, 2 added, 1 removed", cx);
    // The next change, and nothing twice.
    shown.press("f7 s s", cx);
    let more = numbers(|number| (number == 50).then_some("fifty")).replacen("5\n", "", 1);
    wait_for_index(&shown, &more, cx);
    shown.wait_for("a, 1 added", cx);
    // This key is for the others, one after the other as well.
    shown.press("home u", cx);
    let last = numbers(|number| (number == 50).then_some("fifty"));
    wait_for_index(&shown, &last, cx);
    shown.wait_for("a, staged, 1 added, 1 removed", cx);
    shown.press("u", cx);
    shown.wait_for("a, 2 added, 2 removed", cx);
    wait_for_index(&shown, &numbers(|_| None), cx);
}

#[gpui_kit::test]
async fn a_click_beside_a_change_means_its_hunk(cx: &mut TestAppContext) {
    let shown = open(changed(), DiffOf::Current, Layout::Below, cx).await;
    let button = "Stage the change at line 47 of a";
    shown.wait_for(button, cx);
    let mut mouse = VisualTestContext::from_window(shown.window, cx);
    let place = mouse.update(|window, _| window.find_by_label(button).bounds().center());
    // The line below the head of the hunk.
    let below = place + point(px(-200.0), px(25.0));
    mouse.simulate_click(below, Modifiers::default());
    shown.press("s", cx);
    let second = numbers(|number| (number == 50).then_some("fifty"));
    wait_for_index(&shown, &second, cx);
}

#[gpui_kit::test]
async fn files_without_lines_go_as_a_whole(cx: &mut TestAppContext) {
    let repo = Repo::new();
    repo.write("a", "\0");
    let shown = open(repo, DiffOf::Current, Layout::Below, cx).await;
    let view = shown.view.clone();
    shown.wait("the status", cx, |_, cx| {
        let source = view.read(cx).source.as_ref();
        source.is_some_and(|source| source.model.read(cx).state().is_some())
    });
    shown.click("Stage a", 1, cx);
    wait_for_index(&shown, "\0", cx);
    shown.wait_for("Take a back", cx);
    // The diff can be read before the status, which tells what can be taken back.
    let path = RepoPath::parse("a").unwrap();
    shown.wait("the new status", cx, |_, cx| {
        let source = view.read(cx).source.as_ref();
        let state = source.and_then(|source| source.model.read(cx).state());
        state.is_some_and(|state| state.status.unstaging(Some(&path)).is_some())
    });
    shown.press("u", cx);
    shown.wait_for("Stage a", cx);
}

#[gpui_kit::test]
async fn nothing_can_be_staged_in_a_commit(cx: &mut TestAppContext) {
    let repo = repo();
    let of = commit(&repo, "HEAD");
    let shown = open(repo, of, Layout::Below, cx).await;
    shown.press("shift-down s u", cx);
    shown.wait("no button", cx, |window, _| {
        window.try_find_by_label("Stage 1 line").is_none()
    });
    assert_eq!(shown.repo.git(&["status", "--porcelain"]), b"");
}
