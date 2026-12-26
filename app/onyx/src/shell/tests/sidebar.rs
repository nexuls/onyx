//! Tests of the sidebar, with the mouse and with keys alone.

use super::*;

#[gpui_kit::test]
async fn a_place_in_the_sidebar_opens_in_the_current_tab(cx: &mut TestAppContext) {
    let tree = Tree::new(&["docs/", "docs/a = 1", "x = 1", "y = 1"]);
    let (_, shell) = open(tree.path(), cx).await;
    wait_for_status(&shell, "3 items", cx);
    let docs = AbsPath::parse(tree.at("docs")).unwrap();
    cx.update(|cx| {
        let places = shell.read(cx).places.clone();
        places.update(cx, |_, cx| cx.emit(PlaceEvent::Chosen(docs)));
    });
    wait_for_status(&shell, "1 item", cx);
    assert_eq!(tabs(&shell, cx), (vec!["docs".into()], 0));
}

#[gpui_kit::test]
async fn the_sidebar_works_with_keys_alone(cx: &mut TestAppContext) {
    let tree = Tree::new(&["docs/", "docs/a = 1", "x = 1", "y = 1"]);
    let (window, shell) = open(tree.path(), cx).await;
    wait_for_status(&shell, "3 items", cx);
    let docs = AbsPath::parse(tree.at("docs")).unwrap();
    cx.update(|cx| {
        let places = Places {
            folders: vec![
                (StandardFolder::Home, tree.path()),
                (StandardFolder::Documents, docs),
            ],
            volumes: Vec::new(),
        };
        let view = shell.read(cx).places.clone();
        view.update(cx, |view, cx| view.show(places, cx));
    });
    // The key also opens a closed sidebar, and the files have the focus after.
    cx.simulate_keystrokes(window, "f9 shift-f9 down enter");
    wait_for_status(&shell, "1 item", cx);
    cx.simulate_keystrokes(window, "down");
    wait_for_status(&shell, "1 item selected, 1 byte", cx);
    cx.simulate_keystrokes(window, "shift-f9 escape escape");
    wait_for_status(&shell, "1 item", cx);
}
