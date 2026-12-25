//! Tests of the page with real repositories.

use gpui_kit::TestAppContext;
use onyx_testkit::Repo;

use super::*;
use crate::testing::Shown;

#[gpui_kit::test]
async fn what_is_chosen_stands_beside_the_list(cx: &mut TestAppContext) {
    let repo = Repo::new();
    repo.write("a", "one\n");
    repo.commit("First\n\nThe reason.");
    repo.write("b", "one\n");
    repo.commit("Second");
    repo.write("a", "two\n");
    repo.write("b", "two\n");
    let folder = repo.path();
    let shown = Shown::new(repo, cx, move |repositories, window, cx| {
        RepositoryPage::new(folder, repositories.clone(), window, cx)
    })
    .await;
    // The first file and the newest commit are there without a click.
    shown.wait_for("a, 1 added, 1 removed", cx);
    shown.click("b, changed", 1, cx);
    shown.wait_for("b, 1 added, 1 removed", cx);
    shown.click("History", 1, cx);
    let title = |shown: &Shown<RepositoryPage>, cx: &TestAppContext| {
        shown.view.read_with(cx, |page, cx| {
            let commit = page.commit.as_ref();
            commit.map(|commit| commit.view.read(cx).title().to_string())
        })
    };
    let view = shown.view.clone();
    shown.wait("a commit", cx, |_, cx| {
        view.read(cx).commit.is_some() && view.read(cx).is_settled(cx)
    });
    assert!(title(&shown, cx).unwrap().ends_with(" Second"));
    // The keys go on in the list.
    shown.press("down", cx);
    shown.wait_for("The reason.", cx);
    assert!(title(&shown, cx).unwrap().ends_with(" First"));
}
