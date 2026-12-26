//! Tests of putting changes aside and getting them back.

use super::*;

fn status(shown: &Shown<RepositoryView>) -> String {
    let status = shown.repo.git(&["status", "--porcelain"]);
    String::from_utf8(status).unwrap()
}

async fn changed(cx: &mut TestAppContext) -> Shown<RepositoryView> {
    let repo = repo();
    repo.write("a", "two\n");
    repo.write("new", "one\n");
    let shown = open(repo, Part::Changes, cx).await;
    shown.click("Put changes aside, or get them back", 1, cx);
    shown.wait_for("What you put aside waits here.", cx);
    shown
}

#[gpui_kit::test]
async fn changes_go_and_come_back(cx: &mut TestAppContext) {
    let shown = changed(cx).await;
    let told = note::<RepositoryEvent, _>(&shown.view, cx);
    // The field has the keys.
    cx.simulate_input(shown.window, "Try it");
    shown.press("enter", cx);
    shown.wait_for("“Try it” on main", cx);
    assert_eq!(status(&shown), "");
    shown.wait_for("Nothing to put aside", cx);

    shown.click("“Try it” on main", 1, cx);
    let id = shown.repo.git(&["rev-parse", "stash@{0}"]);
    let id = CommitId::parse(id.trim_ascii()).unwrap();
    let chosen = RepositoryEvent::Commit(id.clone(), Choice::Pressed);
    assert_eq!(*told.borrow(), [chosen]);
    shown.press("enter", cx);
    let opened = RepositoryEvent::Commit(id, Choice::Opened);
    assert_eq!(told.borrow().last(), Some(&opened));

    shown.click("Get “Try it” on main back", 1, cx);
    // Back among the changes, which are there again.
    shown.wait_for("new, not under version control", cx);
    assert_eq!(status(&shown), " M a\n?? new\n");
    shown.wait_for("1 stash, put changes aside or get them back", cx);
}

#[gpui_kit::test]
async fn a_stash_is_dropped_only_after_a_yes(cx: &mut TestAppContext) {
    let shown = changed(cx).await;
    let told = note::<RepositoriesEvent, _>(&shown.repositories, cx);
    shown.click("Put 2 files aside", 1, cx);
    shown.click("Drop changes on main…", 1, cx);
    let asked = || {
        told.borrow().iter().find_map(|event| {
            let RepositoriesEvent::DroppingDoubted { stash, .. } = event else {
                return None;
            };
            Some(stash.clone())
        })
    };
    let stash = asked().unwrap();
    shown.wait_for("changes on main", cx);
    let root = shown.repo.path();
    shown.repositories.update(cx, |repositories, cx| {
        repositories.drop_stash(&root, &stash, cx);
    });
    shown.wait_for("What you put aside waits here.", cx);
    assert_eq!(shown.repo.git(&["stash", "list"]), b"");
    shown.press("escape", cx);
    shown.wait_for("Nothing has changed.", cx);
}
