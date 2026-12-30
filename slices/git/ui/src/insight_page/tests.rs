//! Tests of the page about a small repository. No test asks anybody for a picture.

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{Entity, TestAppContext};
use onyx_testkit::Repo;

use super::*;
use crate::testing::Shown;

fn commit(repo: &Repo, name: &str, file: &str, text: &str) {
    repo.write(file, text);
    repo.git(&["add", "--all"]);
    let author = format!("--author={name} <{}@example.invalid>", name.to_lowercase());
    repo.git(&["commit", "-q", "-m", "Work", &author]);
}

fn repo() -> Repo {
    let repo = Repo::new();
    commit(&repo, "Ada", "src/main.rs", "one\ntwo\n");
    commit(&repo, "Ada", "src/main.rs", "one\n2\nthree\n");
    commit(&repo, "Grace", "read.md", "words\n");
    repo
}

async fn open(repo: Repo, cx: &mut TestAppContext) -> Shown<InsightPage> {
    let path = repo.path();
    let shown = Shown::new(repo, cx, move |all, window, cx| {
        InsightPage::new(path, all.clone(), window, cx)
    });
    let shown = shown.await;
    shown.wait("everything", cx, |_, _| true);
    shown
}

fn settle(shown: &Shown<InsightPage>, cx: &mut TestAppContext) {
    let view: Entity<InsightPage> = shown.view.clone();
    shown.wait("the numbers", cx, move |_, cx| view.read(cx).is_settled(cx));
    shown.draw(cx);
}

#[gpui_kit::test]
async fn each_part_tells_what_was_counted(cx: &mut TestAppContext) {
    let shown = open(repo(), cx).await;
    settle(&shown, cx);
    shown.wait_for("3 commits", cx);
    shown.wait_for("2 contributors", cx);
    shown.wait_for("Share of lines: Rust 100%", cx);
    shown.click("Languages", 1, cx);
    shown.wait_for("Rust: 100%, 3 lines in 1 file", cx);
    shown.wait_for("Markdown: 100%, 1 lines in 1 file", cx);
    shown.click("Activity", 1, cx);
    shown.wait_for("1 active days", cx);
    // Its files are a way to their commits.
    let (sender, wanted) = async_channel::unbounded();
    cx.update(|cx| {
        cx.subscribe(&shown.view, move |_, event: &InsightEvent, _| {
            let _ = sender.try_send(event.clone());
        })
        .detach();
        shown.view.read(cx).scrolls[3].scroll_to_bottom();
    });
    shown.draw(cx);
    shown.click("src/main.rs, 2 commits", 1, cx);
    let InsightEvent::HistoryWanted(path) = wanted.try_recv().unwrap();
    assert!(path.as_path().ends_with("src/main.rs"));
}

#[gpui_kit::test]
async fn somebody_can_be_found_and_looked_at(cx: &mut TestAppContext) {
    let shown = open(repo(), cx).await;
    settle(&shown, cx);
    shown.click("Contributors", 1, cx);
    // Whoever did most is there without a choice.
    shown.wait_for("Ada, 2 commits, +4 −1", cx);
    shown.wait("Ada", cx, |window, _| {
        window.try_find_by_label("2 commits").is_some()
    });
    shown.click("Ada, 2 commits, +4 −1", 1, cx);
    shown.press("down", cx);
    settle(&shown, cx);
    shown.wait("Grace", cx, |window, _| {
        window.try_find_by_label("1 commits").is_some()
    });
    shown.click("Search contributors", 1, cx);
    shown.press("a d a", cx);
    shown.wait("only Ada", cx, |window, _| {
        window.try_find_by_label("Grace, 1 commit, +1 −0").is_none()
    });
}

#[gpui_kit::test]
async fn new_commits_are_counted_and_the_old_numbers_stay_until_then(cx: &mut TestAppContext) {
    let shown = open(repo(), cx).await;
    settle(&shown, cx);
    shown.wait_for("3 commits", cx);
    commit(&shown.repo, "Ada", "x.py", "x\n");
    shown.view.update(cx, InsightPage::refresh);
    shown.wait("4 commits", cx, |window, _| {
        let old = window.try_find_by_label("3 commits").is_some();
        let new = window.try_find_by_label("4 commits").is_some();
        assert!(old || new, "there is nothing");
        new
    });
}

#[gpui_kit::test]
async fn it_says_why_there_is_nothing(cx: &mut TestAppContext) {
    let shown = open(Repo::new(), cx).await;
    shown.wait_for("There are no commits yet.", cx);
    commit(&shown.repo, "Ada", "x.py", "x\n");
    shown.view.update(cx, InsightPage::refresh);
    shown.wait_for("1 commits", cx);
    let nowhere = Repo::new();
    nowhere.remove(".git");
    let shown = open(nowhere, cx).await;
    shown.wait_for("This is in no git repository.", cx);
}

#[gpui_kit::test]
async fn the_calendar_shows_the_last_year_that_had_commits(cx: &mut TestAppContext) {
    let repo = Repo::new();
    for day in ["2017-01-01", "2019-03-06"] {
        repo.write("x.py", day);
        repo.git(&["add", "--all"]);
        let date = format!("--date={day}T12:00:00+0000");
        repo.git(&["commit", "--quiet", "-m", "Long ago", &date]);
    }
    let shown = open(repo, cx).await;
    settle(&shown, cx);
    shown.click("Activity", 1, cx);
    shown.wait_for("Days: 1 commit on 1 day from 5 Mar 2018 to 6 Mar 2019", cx);
}
