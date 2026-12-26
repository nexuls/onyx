//! Tests of the line, with a server that is a folder.

use gpui_kit::TestAppContext;
use onyx_testkit::Repo;

use super::*;
use crate::testing::Shown;

#[gpui_kit::test]
async fn commits_are_sent_and_fetched(cx: &mut TestAppContext) {
    let server = Repo::new();
    server.git(&["init", "--quiet", "--bare", "--initial-branch=main", "bare"]);
    let place = server.at("bare");
    let place = place.to_str().unwrap();
    let repo = Repo::new();
    repo.write("a", "one\n");
    repo.commit("First");
    repo.git(&["remote", "add", "origin", place]);
    repo.write("a", "two\n");
    let folder = repo.path();
    let shown = Shown::new(repo, cx, move |repositories, _, cx| {
        let mut line = StatusLine::new(repositories.clone());
        line.go_to(folder, cx);
        line
    })
    .await;
    shown.wait_for("Branch: main", cx);
    shown.wait_for("1 file changed", cx);
    shown.click("Publish the branch", 1, cx);
    shown.wait_for("Push", cx);
    shown.repo.commit("Second");
    shown.wait_for("0 files changed, 1 to push", cx);
    shown.click("Push", 1, cx);
    shown.wait_for("0 files changed", cx);

    let other = Repo::new();
    other.git(&["pull", "--quiet", place, "main"]);
    other.commit("Third");
    other.git(&["push", "--quiet", place, "main"]);
    shown.click("Fetch", 1, cx);
    shown.wait_for("0 files changed, 1 to pull", cx);
    shown.click("Pull", 1, cx);
    shown.wait_for("0 files changed", cx);
    let count = shown.repo.git(&["rev-list", "--count", "HEAD"]);
    assert_eq!(count, b"3\n");
}
