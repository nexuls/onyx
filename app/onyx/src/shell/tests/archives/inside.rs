//! Tests of looking into archives without unpacking them.

use onyx_core::ByteSize;

use super::super::editing::wait_for_text;
use super::super::git::wait_until;
use super::*;

const THINGS: &[(&str, &str)] = &[
    ("docs/deep/c.txt", "3"),
    ("docs/a.txt", "1"),
    ("b.txt", "2"),
];

async fn look_into(
    archive: &[u8],
    cx: &mut TestAppContext,
) -> (Tree, AnyWindowHandle, Entity<Shell>) {
    pretend();
    let tree = Tree::new(&["to/"]);
    tree.write_bytes("things.zip", archive);
    let (window, shell) = open(tree.path(), cx).await;
    wait_for_status(&shell, "2 items", cx);
    press(window, "end enter", cx);
    wait_until("tab", cx, |cx| {
        let tab = shell.read(cx).files.read(cx).current(cx).read(cx);
        tab.archive().is_some_and(|view| view.read(cx).is_settled())
    });
    (tree, window, shell)
}

#[gpui_kit::test]
async fn enter_looks_inside_and_unpacks_nothing(cx: &mut TestAppContext) {
    let archive = zip(THINGS, None);
    let (tree, window, shell) = look_into(&archive, cx).await;
    let before = tree.list();
    assert_eq!(tabs(&shell, cx).0[1], "things.zip");
    let packed = ByteSize::new(archive.len() as u64);
    let status = format!("3 files, 3 bytes unpacked, {packed} packed");
    wait_for_label(window, &status, cx);
    press(window, "home enter", cx);
    wait_for_label(window, "a.txt", cx);
    // Folders come first.
    press(window, "home enter", cx);
    wait_for_label(window, "c.txt", cx);
    press(window, "backspace", cx);
    wait_for_label(window, "1 item selected, 1 byte", cx);
    press(window, "end enter", cx);
    wait_for_text(&shell, false, cx);
    let content = cx.update(|cx| {
        let tab = shell.read(cx).files.read(cx).current(cx).read(cx);
        tab.editor().unwrap().read(cx).path().clone()
    });
    assert_eq!(std::fs::read(content.as_path()).unwrap(), b"1");
    assert!(onyx_archive::is_copy(&content));
    assert_eq!(tree.list(), before);
}

#[gpui_kit::test]
async fn what_is_chosen_is_unpacked_beside_the_archive(cx: &mut TestAppContext) {
    let (tree, window, shell) = look_into(&zip(THINGS, None), cx).await;
    wait_for_label(window, "docs", cx);
    press(window, "home", cx);
    click(window, "Extract 1 item", cx);
    let wanted = [
        "docs/",
        "docs/a.txt = 1",
        "docs/deep/",
        "docs/deep/c.txt = 3",
        "to/",
    ];
    wait_for_others(&tree, &wanted, &shell, cx);
}

#[gpui_kit::test]
async fn what_is_copied_is_unpacked_where_it_is_pasted(cx: &mut TestAppContext) {
    let (tree, window, shell) = look_into(&zip(THINGS, None), cx).await;
    wait_for_label(window, "b.txt", cx);
    press(window, main_key!("f"), cx);
    press(window, "a . t", cx);
    wait_for_label(window, "1 found", cx);
    press(window, "enter", cx);
    press(window, main_key!("c"), cx);
    wait_for_label(window, "Paste it into a folder to extract it there", cx);
    // It does not need the tab any more.
    press(window, main_key!("w"), cx);
    press(window, "home enter", cx);
    wait_for_status(&shell, "0 items", cx);
    press(window, main_key!("v"), cx);
    wait_for_others(&tree, &["to/", "to/a.txt = 1"], &shell, cx);
}

#[gpui_kit::test]
async fn a_locked_file_asks_for_the_password(cx: &mut TestAppContext) {
    let (_tree, window, shell) = look_into(&zip(&[("a.txt", "1")], Some(b"right")), cx).await;
    wait_for_label(window, "With a password", cx);
    press(window, "home enter", cx);
    wait_for_label(window, "This file is locked with a password.", cx);
    press(window, "n o enter", cx);
    wait_for_label(window, "This is not the password.", cx);
    press(window, "r i g h t enter", cx);
    wait_for_text(&shell, false, cx);
    assert_eq!(tabs(&shell, cx).0[2], "a.txt");
}

#[gpui_kit::test]
async fn the_card_shows_the_list(cx: &mut TestAppContext) {
    pretend();
    let tree = Tree::new(&[]);
    tree.write_bytes("things.zip", &zip(THINGS, None));
    let (window, shell) = open(tree.path(), cx).await;
    wait_for_status(&shell, "1 item", cx);
    press(window, "end space", cx);
    wait_for_label(window, "docs", cx);
    wait_for_label(window, "In the archive", cx);
}
