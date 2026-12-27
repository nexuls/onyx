//! Tests of text files in tabs, and of the question before one is lost.

use super::transfers::{press, press_button};
use super::*;

/// Waits until the current tab is an editor that has read its file.
#[track_caller]
pub(super) fn wait_for_text(shell: &Entity<Shell>, unsaved: bool, cx: &mut TestAppContext) {
    let start = Instant::now();
    loop {
        cx.run_until_parked();
        let done = cx.update(|cx| {
            let tab = shell.read(cx).files.read(cx).current(cx).read(cx);
            tab.editor().is_some_and(|editor| {
                let editor = editor.read(cx);
                editor.is_settled() && editor.is_unsaved(cx) == unsaved
            })
        });
        if done {
            return;
        }
        assert!(start.elapsed() < Duration::from_secs(10), "no text");
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn read(tree: &Tree, name: &str) -> String {
    std::fs::read_to_string(tree.at(name)).unwrap()
}

/// Waits until a file has this content.
#[track_caller]
pub(super) fn wait_for_content(tree: &Tree, name: &str, wanted: &str, cx: &mut TestAppContext) {
    let start = Instant::now();
    while read(tree, name) != wanted {
        cx.run_until_parked();
        assert!(start.elapsed() < Duration::from_secs(10), "{wanted:?}");
        std::thread::sleep(Duration::from_millis(2));
    }
    cx.run_until_parked();
}

pub(super) fn has(label: &'static str, window: AnyWindowHandle, cx: &mut TestAppContext) -> bool {
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.draw(cx).clear(cx);
        window.try_find_by_label(label).is_some()
    })
    .unwrap()
}

#[gpui_kit::test]
async fn a_file_opens_once_and_asks_before_it_closes(cx: &mut TestAppContext) {
    let tree = Tree::new(&["docs/", "a.txt = 1"]);
    let (window, shell) = open(tree.path(), cx).await;
    wait_for_status(&shell, "2 items", cx);
    // A folder has no text.
    press(window, "home", cx);
    press(window, main_key!("e"), cx);
    assert_eq!(tabs(&shell, cx).0.len(), 1);
    press(window, "end", cx);
    press(window, main_key!("e"), cx);
    wait_for_text(&shell, false, cx);
    assert_eq!(tabs(&shell, cx).0[1], "a.txt");
    // So does Enter, and finds the tab that is open.
    press(window, "ctrl-tab", cx);
    press(window, "enter", cx);
    wait_for_text(&shell, false, cx);
    assert_eq!(tabs(&shell, cx).0.len(), 2);

    press(window, "x", cx);
    wait_for_text(&shell, true, cx);
    press(window, main_key!("w"), cx);
    assert!(has("Save the changes to “a.txt”?", window, cx));
    press(window, "escape", cx);
    assert_eq!(tabs(&shell, cx).0.len(), 2);
    wait_for_text(&shell, true, cx);
    // Enter saves.
    press(window, main_key!("w"), cx);
    press_button(window, cx);
    wait_for_content(&tree, "a.txt", "x1", cx);
    let start = Instant::now();
    while tabs(&shell, cx).0.len() == 2 {
        cx.run_until_parked();
        assert!(start.elapsed() < Duration::from_secs(10), "still open");
    }
    wait_for_status(&shell, "1 item selected, 2 bytes", cx);
}

#[gpui_kit::test]
async fn the_window_stays_until_a_text_is_safe(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a.txt = 1"]);
    let file = AbsPath::parse(tree.at("a.txt")).unwrap();
    let only = Workspace::new(TabContent::File(file));
    let (window, shell) = open_with(tree.path(), only, cx).await;
    wait_for_text(&shell, false, cx);
    press(window, "x", cx);
    wait_for_text(&shell, true, cx);
    tree.write("a.txt", "theirs");
    press(window, main_key!("w"), cx);
    assert!(has("Save the changes to “a.txt”?", window, cx));
    press_button(window, cx);
    // It cannot be saved like that, and nothing was lost.
    let notice = "Another program has changed this file since it was opened.";
    let start = Instant::now();
    while !has(notice, window, cx) {
        assert!(start.elapsed() < Duration::from_secs(10), "no notice");
    }
    assert_eq!(read(&tree, "a.txt"), "theirs");
    assert_eq!(tabs(&shell, cx).0, ["a.txt"]);
}
