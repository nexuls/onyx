//! Tests of the pinned folders, through the whole window.

use super::transfers::press;
use super::*;

#[gpui_kit::test]
async fn a_folder_is_pinned_from_the_list(cx: &mut TestAppContext) {
    let tree = Tree::new(&["docs/", "docs/a = 1", "x = 1"]);
    let (window, shell) = open(tree.path(), cx).await;
    wait_for_status(&shell, "2 items", cx);
    let pins = |cx: &mut TestAppContext| {
        cx.update(|cx| {
            let shell = shell.read(cx);
            let pins = shell.memory.read(cx).pins().clone();
            assert_eq!(pins, *shell.places.read(cx).pins());
            pins.iter().cloned().collect::<Vec<_>>()
        })
    };
    press(window, "down", cx);
    press(window, main_key!("shift-b"), cx);
    let docs = AbsPath::parse(tree.at("docs")).unwrap();
    assert_eq!(pins(cx), [docs]);
    // The place below the trash.
    press(window, "shift-f9 end enter", cx);
    wait_for_status(&shell, "1 item", cx);
    // Nothing is chosen now, so it is about the folder on screen.
    press(window, main_key!("shift-b"), cx);
    assert_eq!(pins(cx).len(), 0);
}
