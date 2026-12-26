//! Tests that git asks before it changes files whose text is not saved.

use onyx_testkit::Repo;

use super::editing::{has, wait_for_text};
use super::git::{click, wait_for_label, wait_until};
use super::transfers::{press, press_button};
use super::*;

const QUESTION: &str = "Save the changes to “x”?";

/// With `x` in an editor, changed and not saved, and the branches on screen. `side` has
/// another version of `other`, and of `x` too if so wanted.
async fn edited(aside: &[&str], cx: &mut TestAppContext) -> (Repo, AnyWindowHandle, Entity<Shell>) {
    let repo = Repo::new();
    repo.write("other", "one\n");
    repo.write("x", "one\n");
    repo.commit("First");
    repo.git(&["switch", "--quiet", "--create", "side"]);
    for name in aside {
        repo.write(name, "side\n");
    }
    repo.commit("Aside");
    repo.git(&["switch", "--quiet", "main"]);
    let (window, shell) = open(repo.path(), cx).await;
    wait_for_status(&shell, "2 items, 1 hidden", cx);
    press(window, "end", cx);
    press(window, main_key!("e"), cx);
    wait_for_text(&shell, false, cx);
    press(window, "m", cx);
    wait_for_text(&shell, true, cx);
    press(window, "ctrl-tab", cx);
    press(window, main_key!("alt-g"), cx);
    click(window, "On main, choose another branch", cx);
    (repo, window, shell)
}

fn branch(repo: &Repo) -> String {
    let name = repo.git(&["branch", "--show-current"]);
    String::from_utf8(name).unwrap().trim().to_owned()
}

fn text(repo: &Repo) -> String {
    std::fs::read_to_string(repo.at("x")).unwrap()
}

#[gpui_kit::test]
async fn nothing_happens_until_the_user_has_decided(cx: &mut TestAppContext) {
    let (repo, window, shell) = edited(&["x"], cx).await;
    click(window, "side", cx);
    wait_for_label(window, QUESTION, cx);
    press(window, "escape", cx);
    assert!(!has(QUESTION, window, cx));
    assert_eq!(branch(&repo), "main");

    click(window, "On main, choose another branch", cx);
    click(window, "side", cx);
    click(window, "Don’t save", cx);
    wait_until("the other branch", cx, |_| branch(&repo) == "side");
    assert_eq!(text(&repo), "side\n");
    // The text is still in its editor, which will not write over the new file.
    let editor = cx.update(|cx| {
        let tabs = shell.read(cx).files.read(cx).tabs(cx);
        let mut editors = tabs.iter().filter_map(|tab| tab.read(cx).editor().cloned());
        editors.next().unwrap()
    });
    assert!(cx.update(|cx| editor.read(cx).is_unsaved(cx)));
}

#[gpui_kit::test]
async fn saved_text_comes_along(cx: &mut TestAppContext) {
    let (repo, window, _shell) = edited(&["other"], cx).await;
    click(window, "side", cx);
    wait_for_label(window, QUESTION, cx);
    // Enter saves.
    press_button(window, cx);
    wait_until("the other branch", cx, |_| branch(&repo) == "side");
    assert_eq!(text(&repo), "mone\n");
}

#[gpui_kit::test]
async fn saved_text_in_the_way_stops_git(cx: &mut TestAppContext) {
    let (repo, window, _shell) = edited(&["x"], cx).await;
    click(window, "side", cx);
    wait_for_label(window, QUESTION, cx);
    press_button(window, cx);
    wait_for_label(window, "Could not switch", cx);
    assert_eq!(branch(&repo), "main");
    assert_eq!(text(&repo), "mone\n");
}

#[gpui_kit::test]
async fn a_new_branch_changes_no_file_and_does_not_ask(cx: &mut TestAppContext) {
    let (repo, window, _shell) = edited(&["x"], cx).await;
    // They have been read then.
    wait_for_label(window, "side", cx);
    cx.simulate_input(window, "new");
    press(window, "enter", cx);
    wait_until("the new branch", cx, |_| branch(&repo) == "new");
    assert!(!has(QUESTION, window, cx));
}
