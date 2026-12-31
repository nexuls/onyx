//! Tests of the boxes in which the buttons of the sidebar are arranged.

use gpui_kit::{MouseButton, point, px};
use onyx_settings::{General, Shelf, Tool, Toolbar};
use onyx_ui::ActiveSettings as _;

use super::*;

const INSIGHT: &str = "Onyx: Git insight, put it into the menu";

fn general(cx: &mut TestAppContext) -> General {
    cx.run_until_parked();
    cx.update(|cx| cx.settings())
}

/// Opens the page and leaves only the buttons on it, so that nothing has to be scrolled.
async fn open_shelves(cx: &mut TestAppContext) -> (Tree, AnyWindowHandle) {
    let tree = Tree::new(&["a = 1"]);
    let (window, _) = open(tree.path(), cx).await;
    cx.simulate_keystrokes(window, main_key!(","));
    cx.simulate_input(window, "footer toolbar");
    assert!(shows(window, INSIGHT, cx));
    (tree, window)
}

#[gpui_kit::test]
async fn a_click_moves_a_button_to_the_next_box(cx: &mut TestAppContext) {
    let (_tree, window) = open_shelves(cx).await;
    click(window, INSIGHT, cx);
    let now = general(cx);
    assert!(!now.onyx_tools.on(Shelf::Bar).contains(&Tool::GitInsight));
    assert_eq!(
        now.onyx_tools.on(Shelf::Menu).last(),
        Some(&Tool::GitInsight)
    );
    assert_eq!(now.geode_tools, Toolbar::of_geode(), "Geode has its own");
    click(window, "Onyx: Git insight, hide it", cx);
    let hidden = general(cx).onyx_tools;
    assert_eq!(hidden.on(Shelf::Hidden).last(), Some(&Tool::GitInsight));
    click(window, "Onyx: Git insight, put it into the sidebar", cx);
    assert_eq!(
        general(cx).onyx_tools.on(Shelf::Bar).last(),
        Some(&Tool::GitInsight)
    );
    click(window, "Onyx: Open a terminal, put it into the menu", cx);
    click(window, "Reset “In Onyx”", cx);
    assert_eq!(general(cx), General::default());
}

#[gpui_kit::test]
async fn buttons_are_dragged_within_a_box_and_into_the_other(cx: &mut TestAppContext) {
    let (_tree, window) = open_shelves(cx).await;
    let drag = |from: &str, to: &str, cx: &mut TestAppContext| {
        assert!(shows(window, from, cx) && shows(window, to, cx));
        let mut mouse = VisualTestContext::from_window(window, cx);
        let ends = mouse.update(|window, _| {
            [from, to].map(|label| in_dialog(window, label).unwrap().bounds().center())
        });
        let none = Modifiers::default();
        mouse.simulate_mouse_down(ends[0], MouseButton::Left, none);
        for place in [ends[0] + point(px(6.0), px(0.0)), ends[1], ends[1]] {
            mouse.simulate_mouse_move(place, MouseButton::Left, none);
        }
        mouse.simulate_mouse_up(ends[1], MouseButton::Left, none);
        mouse.run_until_parked();
    };
    drag(INSIGHT, "Onyx: Open a terminal, put it into the menu", cx);
    let tools = general(cx).onyx_tools;
    assert_eq!(
        tools.on(Shelf::Bar)[..2],
        [Tool::GitInsight, Tool::Terminal]
    );
    let first = tools.on(Shelf::Menu)[0];
    drag(INSIGHT, "Onyx: Open the system's terminal, hide it", cx);
    assert_eq!(first, Tool::OtherTerminal);
    let tools = general(cx).onyx_tools;
    assert_eq!(tools.on(Shelf::Menu)[..2], [Tool::GitInsight, first]);
    // Geode has the same, until somebody wants something else there.
    assert!(!shows(
        window,
        "Geode: Open a terminal, put it into the menu",
        cx
    ));
    click(window, "Same buttons in Geode as in Onyx", cx);
    assert!(!general(cx).same_tools);
    // What belongs to Onyx does not go to Geode.
    let into = "Geode: Open a terminal, put it into the menu";
    drag("Onyx: Git insight, hide it", into, cx);
    assert_eq!(general(cx).geode_tools, Toolbar::of_geode());
}

#[gpui_kit::test]
async fn the_keys_change_the_order(cx: &mut TestAppContext) {
    let (_tree, window) = open_shelves(cx).await;
    let is_there = |cx: &mut TestAppContext| {
        general(cx).onyx_tools.on(Shelf::Bar)[0] == Tool::JoinPresentation
    };
    // As far as the first button.
    for _ in 0..60 {
        cx.simulate_keystrokes(window, "tab");
        cx.simulate_keystrokes(window, "alt-right");
        if is_there(cx) {
            break;
        }
    }
    assert!(is_there(cx));
    cx.simulate_keystrokes(window, "alt-left");
    assert_eq!(general(cx).onyx_tools, Toolbar::of_onyx());
}
