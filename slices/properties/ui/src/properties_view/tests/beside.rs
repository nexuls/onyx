//! Tests of the pages beside the files.

use super::*;

#[gpui_kit::test]
async fn folders_are_added_up_only_when_somebody_asks(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a/b = 123"]);
    let open = open_as(PropertiesView::beside, &tree, &["a"], Page::General, cx).await;
    assert!(cx.update(|cx| open.view.read(cx).size.is_none()));
    open.click("Calculate", cx);
    open.wait(
        |view, cx| view.size.as_ref().is_some_and(|size| size.read(cx).done),
        cx,
    );
}

#[cfg(unix)]
#[gpui_kit::test]
async fn buttons_come_with_a_change_and_go_with_it(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a = 1"]);
    tree.chmod("a", 0o600);
    let open = open_as(PropertiesView::beside, &tree, &["a"], Page::Permissions, cx).await;
    assert!(!open.shows("Apply", cx) && !open.shows("OK", cx));
    open.click("Files: Everyone else can read", cx);
    open.click("Reset", cx);
    assert!(!open.shows("Apply", cx));

    open.click("Files: Everyone else can read", cx);
    open.click("Apply", cx);
    let edit = open.wanted().unwrap();
    assert_eq!(edit.chosen.files.wanted(OTHERS_READ), Some(true));
    assert!(open.events.is_empty(), "nothing is closed");
    assert!(!open.shows("Apply", cx), "it is on its way");

    // The app has done it, and says that something changed.
    tree.chmod("a", 0o604);
    let read = cx.update_window(open.window, |_, window, cx| {
        open.view.update(cx, |view, cx| view.refresh(window, cx));
    });
    read.unwrap();
    open.wait(|view, _| !view.handed_over, cx);
    assert!(cx.update(|cx| open.view.read(cx).draft.edit().is_none()));
}
