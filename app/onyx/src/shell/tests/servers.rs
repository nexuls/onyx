//! Tests of the questions around a server, which is a folder.

use onyx_testkit::Repo;

use super::git::{click, wait_for_label, wait_until};
use super::transfers::{press, press_button};
use super::*;

/// A repository with a commit, and a server without any.
fn repo() -> (Repo, Repo) {
    let server = Repo::new();
    server.git(&["init", "--quiet", "--bare", "--initial-branch=main", "bare"]);
    let repo = Repo::new();
    repo.write("x", "one\n");
    repo.commit("First");
    repo.git(&["remote", "add", "origin", place(&server).as_str()]);
    (repo, server)
}

fn place(server: &Repo) -> String {
    server.at("bare").to_str().unwrap().to_owned()
}

/// Somebody else sends a commit with another version of this file.
fn go_on_elsewhere(server: &Repo, name: &str) {
    let other = Repo::new();
    other.git(&["pull", "--quiet", &place(server), "main"]);
    other.write(name, "theirs\n");
    other.commit("Theirs");
    other.git(&["push", "--quiet", &place(server), "main"]);
}

fn tip(repo: &Repo, name: &str) -> Vec<u8> {
    repo.try_git(&["rev-parse", "--verify", "--quiet", name])
        .stdout
}

#[gpui_kit::test]
async fn a_branch_is_published_only_after_a_look_at_the_place(cx: &mut TestAppContext) {
    let (repo, server) = repo();
    let (window, _shell) = open(repo.path(), cx).await;
    click(window, "Publish the branch", cx);
    let question = "Publish “main” to origin?";
    wait_for_label(window, question, cx);
    press(window, "escape", cx);
    assert_eq!(server.git(&["-C", "bare", "for-each-ref"]), b"");

    click(window, "Publish the branch", cx);
    wait_for_label(window, question, cx);
    press_button(window, cx);
    wait_until("the branch there", cx, |_| {
        tip(&repo, "origin/main") == tip(&repo, "main")
    });

    go_on_elsewhere(&server, "y");
    repo.commit("Ours");
    click(window, "Push", cx);
    wait_for_label(window, "Fetch first?", cx);
    press_button(window, cx);
    wait_for_label(window, "0 files changed, 1 to push, 1 to pull", cx);
}
