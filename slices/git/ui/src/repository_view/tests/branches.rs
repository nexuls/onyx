//! Tests of choosing a branch, with the field and with the mouse.

use super::*;

fn current(shown: &Shown<RepositoryView>) -> String {
    let name = shown.repo.git(&["branch", "--show-current"]);
    String::from_utf8(name).unwrap().trim().to_owned()
}

async fn open_branches(repo: Repo, cx: &mut TestAppContext) -> Shown<RepositoryView> {
    let shown = open(repo, Part::Changes, cx).await;
    shown.click("On main, choose another branch", 1, cx);
    shown.wait_for("main, checked out", cx);
    shown
}

#[gpui_kit::test]
async fn a_branch_is_made_and_left_again(cx: &mut TestAppContext) {
    let shown = open_branches(repo(), cx).await;
    // The field has the keys.
    cx.simulate_input(shown.window, "feat/x");
    shown.wait_for("Make “feat/x”", cx);
    shown.press("enter", cx);
    shown.wait_for("On feat/x, choose another branch", cx);
    assert_eq!(current(&shown), "feat/x");
    // The changes are back on screen.
    shown.wait_for("Nothing has changed.", cx);

    shown.click("On feat/x, choose another branch", 1, cx);
    shown.click("main", 1, cx);
    shown.wait_for("On main, choose another branch", cx);
    assert_eq!(current(&shown), "main");
}

#[gpui_kit::test]
async fn the_keys_go_through_the_list_and_out_of_it(cx: &mut TestAppContext) {
    let repo = repo();
    repo.git(&["branch", "side"]);
    repo.git(&["tag", "v1"]);
    let shown = open_branches(repo, cx).await;
    shown.wait_for("v1, tag", cx);
    // Past the second branch and the heading, and no further than the last one.
    shown.press("down down down down enter", cx);
    shown.wait("the tag", cx, |_, _| current(&shown).is_empty());

    shown.wait_for("Nothing has changed.", cx);
    cx.simulate_keystrokes(shown.window, onyx_ui::main_key!("alt-b"));
    shown.wait_for("side", cx);
    cx.simulate_input(shown.window, "sid");
    shown.wait("fewer branches", cx, |window, _| {
        window.try_find_by_label("v1, tag").is_none()
    });
    shown.press("escape", cx);
    shown.wait_for("v1, tag", cx);
    shown.press("escape", cx);
    shown.wait_for("Nothing has changed.", cx);
}

#[gpui_kit::test]
async fn a_branch_gets_another_name(cx: &mut TestAppContext) {
    let shown = open_branches(repo(), cx).await;
    shown.press("f2", cx);
    cx.simulate_input(shown.window, "-line");
    shown.press("enter", cx);
    shown.wait("the new name", cx, |_, _| current(&shown).contains("line"));
    assert_eq!(current(&shown), "main-line");
    shown.wait_for("main-line, checked out", cx);
}

#[gpui_kit::test]
async fn commits_go_with_their_branch_only_after_a_yes(cx: &mut TestAppContext) {
    let repo = repo();
    repo.git(&["branch", "same"]);
    repo.git(&["switch", "--quiet", "--create", "side"]);
    repo.commit("Aside");
    repo.git(&["switch", "--quiet", "main"]);
    let shown = open_branches(repo, cx).await;
    let told = note::<RepositoriesEvent, _>(&shown.repositories, cx);
    let has = |name: &str| {
        let name = format!("refs/heads/{name}");
        let found = shown.repo.try_git(&["show-ref", "--verify", &name]);
        found.status.success()
    };
    shown.click("Delete same", 1, cx);
    shown.wait("one branch less", cx, |_, _| !has("same"));

    shown.click("Delete side", 1, cx);
    let asked = || {
        told.borrow().iter().find_map(|event| {
            let RepositoriesEvent::DeletingDoubted {
                deletion, commits, ..
            } = event
            else {
                return None;
            };
            let subjects: Vec<_> = commits.iter().map(|one| one.subject.to_string()).collect();
            Some((deletion.clone(), subjects))
        })
    };
    shown.wait("a question", cx, |_, _| asked().is_some());
    assert!(has("side"));
    let (deletion, commits) = asked().unwrap();
    assert_eq!(commits, ["Aside"]);
    let root = shown.repo.path();
    shown.repositories.update(cx, |repositories, cx| {
        repositories.delete_with_commits(&root, deletion, cx);
    });
    shown.wait("the end of it", cx, |_, _| !has("side"));
}

#[gpui_kit::test]
async fn what_is_in_the_way_is_told(cx: &mut TestAppContext) {
    let repo = repo();
    repo.git(&["switch", "--quiet", "--create", "side"]);
    repo.write("a", "side\n");
    repo.commit("Aside");
    repo.git(&["switch", "--quiet", "main"]);
    repo.write("a", "mine\n");
    let shown = open_branches(repo, cx).await;
    let told = note::<RepositoriesEvent, _>(&shown.repositories, cx);
    shown.click("side", 1, cx);
    let failed = || {
        told.borrow().iter().find_map(|event| match event {
            RepositoriesEvent::Failed { title, reason } => Some(format!("{title}: {reason}")),
            RepositoriesEvent::TrustWanted { .. }
            | RepositoriesEvent::DiscardWanted { .. }
            | RepositoriesEvent::AmendingDoubted { .. }
            | RepositoriesEvent::DeletingDoubted { .. }
            | RepositoriesEvent::DroppingDoubted { .. }
            | RepositoriesEvent::FilesWillChange { .. }
            | RepositoriesEvent::Asked { .. }
            | RepositoriesEvent::KnownChanged => None,
        })
    };
    shown.wait("a message", cx, |_, _| failed().is_some());
    let words = failed().unwrap();
    assert!(words.starts_with("Could not switch: "), "{words}");
    assert!(words.contains("\ta\n"), "{words}");
    assert_eq!(current(&shown), "main");
}
