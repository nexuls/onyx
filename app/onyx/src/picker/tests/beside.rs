//! Tests of the preview at the right of the files in a dialog.

use gpui_kit::{px, size};

use super::*;

/// The name of the file that is shown there.
fn beside(dialog: &mut Dialog) -> Option<String> {
    let picker = dialog.picker.clone();
    let path = dialog.cx.update(|cx| picker.read(cx).previewed(cx))?;
    Some(path.name().unwrap().display().to_string())
}

#[track_caller]
fn wait_beside(dialog: &mut Dialog, wanted: Option<&str>) {
    dialog.wait("the preview", |dialog| {
        dialog
            .cx
            .executor()
            .advance_clock(Duration::from_millis(50));
        // The room is known after a layout.
        dialog.shows("Files");
        beside(dialog).as_deref() == wanted
    });
}

#[gpui_kit::test]
async fn the_preview_follows_what_is_chosen(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a.txt = 1", "b.txt = 2"]);
    let asked = question(Wanted::Files(Count::One));
    let mut dialog = Dialog::open(asked, tree.path(), cx).await;
    dialog.wait_for("b.txt");
    dialog.press("home");
    assert!(!dialog.shows("Preview"), "it is off at first");

    dialog.press("alt-p");
    dialog.wait_for("Preview");
    wait_beside(&mut dialog, Some("a.txt"));
    dialog.press("down");
    wait_beside(&mut dialog, Some("b.txt"));
    dialog.press("alt-p");
    assert!(!dialog.shows("Preview"));

    // The button does the same, and the keys stay with the files.
    dialog.click("Preview sidebar");
    wait_beside(&mut dialog, Some("b.txt"));
    dialog.press("enter");
    let chosen = dialog.answer().unwrap();
    assert_eq!(chosen.paths, paths(&tree, &["b.txt"]));
}

#[gpui_kit::test]
async fn the_preview_leaves_when_the_window_is_narrow(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a.txt = 1"]);
    let asked = question(Wanted::Files(Count::One));
    let mut dialog = Dialog::open(asked, tree.path(), cx).await;
    dialog.wait_for("a.txt");
    dialog.press("home alt-p");
    wait_beside(&mut dialog, Some("a.txt"));
    let resize = |dialog: &mut Dialog, width: f32| {
        let window = VisualTestContext::from_window(dialog.window, dialog.cx);
        window.simulate_resize(size(px(width), px(600.0)));
    };
    resize(&mut dialog, 560.0);
    wait_beside(&mut dialog, None);
    resize(&mut dialog, 900.0);
    wait_beside(&mut dialog, Some("a.txt"));
}
