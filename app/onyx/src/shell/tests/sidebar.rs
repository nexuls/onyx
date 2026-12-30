//! Tests of the sidebar, with the mouse and with keys alone.

use gpui_kit::Role;
use onyx_ui::components::GRIP;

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
            ..Places::default()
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

/// Windows moves the window by a grip, so a button there gets no click unless it stops the
/// press, and a window button none at all. On Linux both work, which is why nobody noticed.
#[gpui_kit::test]
async fn nothing_in_the_bars_lies_on_what_moves_the_window(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a = 1"]);
    let (window, shell) = open(tree.path(), cx).await;
    wait_for_status(&shell, "1 item", cx);
    for grips in [2, 1] {
        cx.simulate_keystrokes(window, main_key!("t"));
        cx.run_until_parked();
        let elements = cx.update_window(window, |_, window, cx| {
            window.draw(cx).clear(cx);
            window.elements()
        });
        let elements = elements.unwrap();
        let (moving, others): (Vec<_>, Vec<_>) = elements
            .iter()
            .filter(|element| element.visible())
            .partition(|element| element.path().last() == Some(&GRIP.into()));
        assert_eq!(moving.len(), grips);
        let pressed = [Role::Button, Role::Tab, Role::RadioButton];
        let pressed = others.iter().filter(|element| {
            let role = element.role();
            role.is_some_and(|role| pressed.contains(&role))
        });
        for element in pressed {
            let area = element.bounds();
            let covered = moving.iter().any(|grip| grip.bounds().intersects(&area));
            assert!(!covered, "{element:?}");
        }
        // The sidebar has one, and leaves its buttons to the other bar.
        cx.simulate_keystrokes(window, "f9");
    }
}
