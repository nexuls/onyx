//! Tests of the sidebar, with the mouse and with keys alone.

use gpui_kit::{Modifiers, MouseButton, Role, VisualTestContext, point, px};
use onyx_theme::Panes;
use onyx_ui::components::GRIP;
use onyx_workbench::Side;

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

/// From edge to edge there is only a line between two areas, and it still has to be found
/// by the pointer.
#[gpui_kit::test]
async fn panes_from_edge_to_edge_fill_the_window_and_are_resized(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a = 1"]);
    let (window, shell) = open(tree.path(), cx).await;
    wait_for_status(&shell, "1 item", cx);
    let bounds = |label: &str, cx: &mut TestAppContext| {
        cx.run_until_parked();
        let bounds = cx.update_window(window, |_, window, cx| {
            cx.set_reduce_motion(true);
            window.draw(cx).clear(cx);
            window.find_by_label(label).bounds()
        });
        bounds.unwrap()
    };
    let drag = |label: &str, by: f32, cx: &mut TestAppContext| {
        let from = bounds(label, cx).center();
        let mut mouse = VisualTestContext::from_window(window, cx);
        mouse.simulate_mouse_down(from, MouseButton::Left, Modifiers::default());
        for part in [0.5, 1.0] {
            let to = from + point(px(by * part), px(0.0));
            mouse.simulate_mouse_move(to, MouseButton::Left, Modifiers::default());
        }
        let to = from + point(px(by), px(0.0));
        mouse.simulate_mouse_up(to, MouseButton::Left, Modifiers::default());
    };
    let appearance = cx.update(|cx| shell.read(cx).appearance.clone());
    appearance.update(cx, |model, cx| {
        model.change(cx, |looks| looks.panes = Panes::Joined);
    });
    let whole = cx.update_window(window, |_, window, _| window.viewport_size());
    let whole = whole.unwrap();
    let (sidebar, pane) = (bounds("Sidebar", cx), bounds("Pane", cx));
    assert_eq!((pane.top(), pane.left()), (px(0.0), sidebar.right()));
    assert_eq!((pane.right(), pane.bottom()), (whole.width, whole.height));

    drag("Resize sidebar", 40.0, cx);
    assert_eq!(bounds("Sidebar", cx).right(), sidebar.right() + px(40.0));
    // Nearly nothing of the handle is left, but enough to pull the sidebar out.
    cx.simulate_keystrokes(window, "f9");
    assert_eq!(bounds("Pane", cx).left(), px(0.0));
    let handle = bounds("Resize sidebar", cx);
    assert!(handle.right() > px(0.0) && handle.right() < px(8.0));

    cx.update_window(window, |_, window, cx| {
        let files = shell.read(cx).files.clone();
        files.update(cx, |files, cx| files.split(Side::Right, window, cx));
    })
    .unwrap();
    let before = bounds("Resize panes", cx).center().x;
    drag("Resize panes", 60.0, cx);
    let moved = bounds("Resize panes", cx).center().x - before;
    assert!((moved - px(60.0)).abs() < px(1.0), "{moved}");
}
