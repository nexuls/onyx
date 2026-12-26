//! Tests of the questions around a server, which is a folder.

use gpui_kit::{Modifiers, VisualTestContext};
use onyx_testkit::Repo;

use super::git::{click, wait_for_label, wait_until};
use super::transfers::{press, press_button};
use super::*;
use crate::tab::TabView;

/// A repository with a commit, and a server without any.
fn repo() -> (Repo, Repo) {
    let server = Repo::new();
    server.git(&["init", "--quiet", "--bare", "--initial-branch=main", "bare"]);
    let repo = Repo::new();
    // The app runs without the settings of the tests, and a merge needs a name.
    repo.git(&["config", "user.name", "Ada"]);
    repo.git(&["config", "user.email", "ada@example.invalid"]);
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
    // The buttons follow what the view knows by now.
    wait_for_label(window, "0 files changed, 1 to push", cx);
    click(window, "Push", cx);
    wait_for_label(window, "Fetch first?", cx);
    press_button(window, cx);
    wait_for_label(window, "0 files changed, 1 to push, 1 to pull", cx);
}

/// The button is above the changes and in the status bar, and both do the same.
#[track_caller]
fn pull(window: AnyWindowHandle, cx: &mut TestAppContext) {
    let find = |window: &Window| window.find_all_by_label("Pull");
    wait_until("both buttons", cx, |cx| {
        cx.update_window(window, |_, window, cx| {
            window.draw(cx).clear(cx);
            find(window).len() == 2
        })
        .unwrap()
    });
    let mut mouse = VisualTestContext::from_window(window, cx);
    let place = mouse.update(|window, _| find(window)[0].bounds().center());
    mouse.simulate_click(place, Modifiers::default());
    mouse.run_until_parked();
}

#[gpui_kit::test]
async fn a_merge_is_offered_finished_and_aborted(cx: &mut TestAppContext) {
    let (repo, server) = repo();
    repo.git(&["push", "--quiet", "--set-upstream", "origin", "main"]);
    go_on_elsewhere(&server, "x");
    repo.write("x", "ours\n");
    repo.commit("Ours");
    repo.git(&["fetch", "--quiet"]);
    let ours = tip(&repo, "main");
    // Git takes the file away for a moment when it writes another version.
    let read = |repo: &Repo| std::fs::read_to_string(repo.at("x")).unwrap_or_default();
    let (window, _shell) = open(repo.path(), cx).await;
    press(window, main_key!("alt-g"), cx);
    let question = "Merge 1 commit of origin/main?";
    pull(window, cx);
    wait_for_label(window, question, cx);
    press(window, "escape", cx);
    assert_eq!(read(&repo), "ours\n");

    pull(window, cx);
    wait_for_label(window, question, cx);
    press_button(window, cx);
    let conflict = "A merge has a conflict in 1 file";
    wait_for_label(window, conflict, cx);
    assert!(read(&repo).contains("<<<<<<<"));
    // Enter leaves it as it is.
    click(window, "Abort…", cx);
    wait_for_label(window, "Abort the merge?", cx);
    press_button(window, cx);
    assert!(read(&repo).contains("<<<<<<<"));
    click(window, "Abort…", cx);
    click(window, "Abort the merge", cx);
    wait_until("the way back", cx, |_| read(&repo) == "ours\n");
    assert_eq!(tip(&repo, "main"), ours);
    wait_for_label(window, "0 files changed, 1 to push, 1 to pull", cx);

    pull(window, cx);
    wait_for_label(window, question, cx);
    press_button(window, cx);
    wait_for_label(window, conflict, cx);
    repo.write("x", "both\n");
    repo.git(&["add", "x"]);
    wait_for_label(window, "A merge is not finished", cx);
    click(window, "Commit the merge", cx);
    wait_until("the merge", cx, |_| !tip(&repo, "main^2").is_empty());
    assert_eq!(tip(&repo, "main^1"), ours);
}

#[gpui_kit::test]
async fn a_login_that_git_cannot_ask_for_leads_to_a_terminal(cx: &mut TestAppContext) {
    let (repo, _server) = repo();
    repo.git(&["remote", "set-url", "origin", "ssh://localhost/none"]);
    // Stands for an SSH that found neither key nor window.
    let ssh = "echo 'ada@localhost: Permission denied (publickey).' >&2; exit 255 #";
    repo.git(&["config", "core.sshCommand", ssh]);
    let (window, shell) = open(repo.path(), cx).await;
    cx.update(|cx| {
        let files = shell.read(cx).files.clone();
        let program = onyx_terminal::Program::Other("git".into(), vec!["--version".into()]);
        files.update(cx, |files, _| files.use_shell(program));
    });
    click(window, "Fetch", cx);
    click(window, "Allow and go on", cx);
    wait_for_label(window, "The server wants a login", cx);
    press_button(window, cx);
    cx.update(|cx| {
        let tab = shell.read(cx).files.read(cx).current(cx).read(cx);
        assert!(matches!(tab, TabView::Terminal(_)));
    });
}
