//! Tests of the trash, through the whole window.

use gpui_kit::{InputEvent as _, KeyUpEvent, Keystroke};

use super::super::dialog::Content;
use super::transfers::{press, wait_for_files};
use super::*;

pub(super) fn throw_away(tree: &Tree, names: &[&str]) {
    let trash = Trash::new(Some(AbsPath::parse(tree.at(".trash")).unwrap()));
    for name in names {
        let path = AbsPath::parse(tree.at(name)).unwrap();
        trash.put(&path).unwrap();
    }
}

/// Buttons act when the key is let go.
fn press_button(window: AnyWindowHandle, cx: &mut TestAppContext) {
    press(window, "enter", cx);
    let keystroke = Keystroke::parse("enter").unwrap();
    let up = KeyUpEvent { keystroke }.to_platform_input();
    cx.update_window(window, |_, window, cx| {
        window.dispatch_event(up, cx);
    })
    .unwrap();
    cx.run_until_parked();
}

#[track_caller]
fn wait_for_trash(shell: &Entity<Shell>, wanted: &str, cx: &mut TestAppContext) {
    let start = Instant::now();
    loop {
        cx.run_until_parked();
        let status = cx.update(|cx| match shell.read(cx).content() {
            Some(Content::Trash(view)) => view.read(cx).status(),
            Some(Content::Settings(_) | Content::Apps(_)) | None => "closed".into(),
        });
        if status == wanted {
            return;
        }
        assert!(start.elapsed() < Duration::from_secs(10), "{status:?}");
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[gpui_kit::test]
async fn the_trash_gives_back_and_empties(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a = 1", "b = 2", "c = 3", "docs/"]);
    throw_away(&tree, &["a", "b", "docs"]);
    let (window, shell) = open(tree.path(), cx).await;
    wait_for_status(&shell, "1 item, 1 hidden", cx);
    // The trash is the only place here.
    press(window, "shift-f9 enter", cx);
    wait_for_trash(&shell, "3 items", cx);

    press(window, main_key!("a"), cx);
    press(window, "enter", cx);
    wait_for_files(&tree, &["a = 1", "b = 2", "c = 3", "docs/"], cx);
    wait_for_trash(&shell, "0 items", cx);
    // Taking that back is a job as well, and the open list follows it.
    cx.update(|cx| {
        let transfers = shell.read(cx).transfers.clone();
        transfers.update(cx, TransferModel::undo);
    });
    wait_for_files(&tree, &["c = 3"], cx);
    wait_for_trash(&shell, "3 items", cx);

    press(window, main_key!("a"), cx);
    let erase = if cfg!(target_os = "macos") {
        "cmd-backspace"
    } else {
        "delete"
    };
    // The first answer loses nothing, and the keys go back to the list.
    press(window, erase, cx);
    press_button(window, cx);
    wait_for_trash(&shell, "3 items selected", cx);
    press(window, erase, cx);
    press(window, "tab", cx);
    press_button(window, cx);
    wait_for_trash(&shell, "0 items", cx);
    assert!(!tree.at(".trash/files/docs").exists());
    press(window, "escape", cx);
    wait_for_trash(&shell, "closed", cx);
    press(window, "down", cx);
    wait_for_status(&shell, "1 item selected, 1 byte", cx);
}
