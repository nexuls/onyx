//! Tests of the switch between the explorer and Geode.

use super::geode::in_geode;
use super::geodes::{click, folder};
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
