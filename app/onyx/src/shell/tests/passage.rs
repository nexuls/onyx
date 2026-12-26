//! Tests of the switch between the explorer and Geode, and of the way between them.

use super::geode::{chosen, in_geode, wait_for_tree};
use super::geodes::{click, enter, folder};
use super::transfers::press;
use super::*;

#[gpui_kit::test]
async fn the_switch_opens_the_folder_of_the_explorer_first(cx: &mut TestAppContext) {
    let files = Tree::new(&["a.txt = 1"]);
    let (window, shell) = open(files.path(), cx).await;
    wait_for_status(&shell, "1 item", cx);
    // It is beside the tabs while the sidebar is closed.
    press(window, "f9", cx);
    click("Geode", window, cx);
    assert_eq!(folder(&shell, cx), Some(files.path()));
    // The current half does nothing.
    click("Geode", window, cx);
    assert!(in_geode(&shell, cx));
    click("Onyx", window, cx);
    assert!(!in_geode(&shell, cx));
}

#[gpui_kit::test]
async fn keys_never_wait_for_the_way_to_geode(cx: &mut TestAppContext) {
    let files = Tree::new(&["a.txt = 1", "b.txt = 2"]);
    let path = |name| AbsPath::parse(files.at(name)).unwrap();
    let (window, shell) = open(files.path(), cx).await;
    wait_for_status(&shell, "2 items", cx);
    enter(&shell, &files.path(), window, cx);
    press(window, main_key!("shift-g"), cx);

    // Both are on screen now, and the clock moves only when it is told to.
    cx.update(|cx| cx.set_reduce_motion(false));
    let passing = |cx: &mut TestAppContext| {
        cx.update_window(window, |_, window, cx| window.draw(cx).clear(cx))
            .unwrap();
        cx.update(|cx| shell.read(cx).is_passing())
    };
    assert!(!passing(cx));
    press(window, main_key!("shift-g"), cx);
    assert!(passing(cx));
    cx.executor().advance_clock(Duration::from_millis(100));
    assert!(passing(cx));
    press(window, "shift-f9 down", cx);
    wait_for_tree(&shell, cx, |tree| chosen(tree) == Some(path("a.txt")));
    // Turning round halfway ends in the explorer, with its own keys.
    press(window, main_key!("shift-g"), cx);
    assert!(passing(cx));
    press(window, "down", cx);
    wait_for_status(&shell, "1 item selected, 1 byte", cx);
    cx.update(|cx| cx.set_reduce_motion(true));
    assert!(!passing(cx), "what left is let go");
}
