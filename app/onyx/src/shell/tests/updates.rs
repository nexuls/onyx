//! Tests of what an update asks before Onyx closes for it.

use onyx_updates::testing::{NEW, Signer, release};
use onyx_updates::{Installed, Source};

use super::editing::{has, wait_for_text};
use super::git::{click, wait_for_label, wait_until};
use super::transfers::{press, press_button};
use super::*;

/// Nobody has to look for one, and nobody would be there to ask.
pub(super) fn nothing_new(cx: &mut App) -> Entity<UpdateModel> {
    let source = Source::at("http://127.0.0.1:9", Signer::new().key());
    follow(source, Installed::Otherwise, cx)
}

fn follow(source: Source, installed: Installed, cx: &mut App) -> Entity<UpdateModel> {
    let own = "0.1.0".parse().unwrap();
    cx.new(|_| UpdateModel::new(source, Arc::new(move || installed.clone()), own))
}

/// Whether the new version is in place.
fn is_new(programs: &Tree) -> bool {
    std::fs::read(programs.at("Onyx.AppImage")).unwrap() == NEW
}

#[gpui_kit::test]
async fn an_update_loses_no_text_and_starts_the_new_version(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a.txt = 1"]);
    // Not in the folder that is open, where it would be the first file on Windows.
    let programs = Tree::new(&["Onyx.AppImage = old"]);
    let (window, shell) = open(tree.path(), cx).await;
    let program = AbsPath::parse(programs.at("Onyx.AppImage")).unwrap();
    cx.update_window(window, |_, window, cx| {
        let installed = Installed::AppImage(program.clone());
        let source = release(&Signer::new(), &installed, NEW);
        let model = follow(source, installed, cx);
        shell.update(cx, |shell, cx| {
            shell.updates = super::super::updates::Updates::new(model, window, cx);
            shell.updates.model.update(cx, UpdateModel::go_on);
        });
    })
    .unwrap();
    wait_for_label(window, "Onyx 9.0.0 is available", cx);

    // A text that is not saved.
    press(window, "home", cx);
    press(window, main_key!("e"), cx);
    wait_for_text(&shell, false, cx);
    press(window, "x", cx);
    wait_for_text(&shell, true, cx);

    click(window, "Install", cx);
    wait_for_label(window, "Onyx 9.0.0 is ready", cx);
    assert!(!is_new(&programs), "the user was not asked yet");
    click(window, "Install and restart", cx);
    assert!(has("Save the changes to “a.txt”?", window, cx));
    press(window, "escape", cx);
    assert!(!is_new(&programs));

    click(window, "Install and restart", cx);
    press_button(window, cx);
    wait_until("the end", cx, |cx| cx.windows().is_empty());
    assert!(is_new(&programs));
    assert!(
        std::fs::read_to_string(tree.at("a.txt"))
            .unwrap()
            .contains('x')
    );
    assert!(cx.update(|cx| after_end(cx)).is_some());
}
