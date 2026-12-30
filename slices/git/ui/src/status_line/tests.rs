//! Tests of the line, with a server that is a folder.

use gpui_kit::{Render, TestAppContext, Window};
use onyx_testkit::Repo;

use super::*;
use crate::testing::Shown;
use crate::words::shortened;

/// Draws the line, as a bar does.
struct Frame(Entity<StatusLine>);

impl Render for Frame {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let parts = self.0.read(cx).parts(cx);
        div().size_full().flex().children(parts.map(|parts| {
            let (Remote::Offered(remote) | Remote::Working(remote)) = parts.remote;
            let parts = div().flex().child(parts.branch).child(parts.counts);
            parts.child(remote)
        }))
    }
}

#[test]
fn only_long_branches_are_shortened() {
    let short = "feat/a-branch-with-a-usual-name";
    assert_eq!(shortened(short), short);
    let long = "feat/ein-sehr-langer-name-für-einen-zweig";
    assert_eq!(shortened(long), "feat/ein-sehr-l…für-einen-zweig");
}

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
        let repositories = repositories.clone();
        let line = cx.new(|cx| {
            let mut line = StatusLine::new(repositories);
            line.go_to(folder, cx);
            line
        });
        cx.observe(&line, |_, _, cx| cx.notify()).detach();
        Frame(line)
    })
    .await;
    shown.wait_for("Branch: main", cx);
    shown.wait_for("1 file changed", cx);
    shown.click("Publish the branch", 1, cx);
    shown.wait_for("Push", cx);
    shown.repo.commit("Second");
    shown.wait_for("0 files changed, 1 to push", cx);
    shown.click_for_server("Push", cx);
    shown.wait_for("0 files changed", cx);

    let other = Repo::new();
    other.git(&["pull", "--quiet", place, "main"]);
    other.commit("Third");
    other.git(&["push", "--quiet", place, "main"]);
    shown.click_for_server("Fetch", cx);
    shown.wait_for("0 files changed, 1 to pull", cx);
    shown.click_for_server("Pull", cx);
    shown.wait_for("0 files changed", cx);
    let count = shown.repo.git(&["rev-list", "--count", "HEAD"]);
    assert_eq!(count, b"3\n");
}
