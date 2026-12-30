//! Tests that put something in the trash.
//!
//! They run on Linux only. On Windows it would be the real one of whoever runs them, and
//! nothing could be found again in it.

use gpui_kit::{Modifiers, MouseButton, VisualTestContext};

use super::*;

#[gpui_kit::test]
async fn deleting_moves_to_the_trash_and_deleting_for_good_asks(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a = 1", "b = 2"]);
    let (window, shell) = open(tree.path(), cx).await;
    wait_for_status(&shell, "2 items", cx);
    let (trash, delete) = if cfg!(target_os = "macos") {
        ("cmd-backspace", "cmd-alt-backspace")
    } else {
        ("delete", "shift-delete")
    };
    press(window, "down", cx);
    press(window, trash, cx);
    wait_for_files(&tree, &["b = 2"], cx);
    assert!(tree.at(".trash/files/a").exists());

    wait_for_status(&shell, "1 item, 1 hidden", cx);
    press(window, "down", cx);
    press(window, delete, cx);
    assert!(cx.update(|cx| shell.read(cx).questions.read(cx).asks()));
    // Commands for what lies below have to wait.
    press(window, main_key!("t"), cx);
    assert_eq!(tabs(&shell, cx).0.len(), 1);
    press(window, "escape", cx);
    assert!(!cx.update(|cx| shell.read(cx).questions.read(cx).asks()));
    assert_eq!(list(&tree), ["b = 2"]);
    // The keys are back in the list.
    press(window, main_key!("d"), cx);
    wait_for_files(&tree, &["b (2) = 2", "b = 2"], cx);
}

#[gpui_kit::test]
async fn the_menu_acts_on_the_file_below_the_pointer(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a = 1", "b = 2"]);
    let (window, shell) = open(tree.path(), cx).await;
    wait_for_status(&shell, "2 items", cx);
    let mut screen = VisualTestContext::from_window(window, cx);
    let place = |label: &str, screen: &mut VisualTestContext| {
        screen.update(|window, _| window.find_by_label(label).bounds().center())
    };
    let row = place("b", &mut screen);
    screen.simulate_mouse_down(row, MouseButton::Right, Modifiers::default());
    screen.simulate_mouse_up(row, MouseButton::Right, Modifiers::default());
    screen.run_until_parked();
    let item = place("Move to the trash", &mut screen);
    screen.simulate_click(item, Modifiers::default());
    wait_for_files(&tree, &["a = 1"], cx);
}
