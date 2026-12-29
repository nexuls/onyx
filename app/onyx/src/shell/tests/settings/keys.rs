//! Tests of giving commands other keys.

use gpui_kit::px;

use super::*;
use crate::keys::choose;

const LINE: &str = "Change the keys of “Open the settings”";

fn dialog(shell: &Entity<Shell>, cx: &mut TestAppContext) -> bool {
    cx.run_until_parked();
    cx.update(|cx| shell.read(cx).has_dialog())
}

/// Opens the line of a command and lets it listen.
async fn listening(tree: &Tree, cx: &mut TestAppContext) -> (AnyWindowHandle, Entity<Shell>) {
    let (window, shell) = open(tree.path(), cx).await;
    // As at the start of Onyx.
    cx.update(|cx| onyx_ui::follow_settings_everywhere(cx, |keys, cx| choose(&keys, cx)).detach());
    cx.simulate_keystrokes(window, "f1");
    cx.simulate_input(window, "open the settings");
    click(window, LINE, cx);
    click(window, "Add a key", cx);
    (window, shell)
}

#[gpui_kit::test]
async fn a_command_gets_another_key_at_once(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a = 1"]);
    let (window, shell) = listening(&tree, cx).await;
    // While it listens, the key does nothing else.
    cx.simulate_keystrokes(window, "ctrl-alt-y");
    assert!(shows(window, "Remove Ctrl+Alt+Y", cx));
    // The first one empties the search.
    cx.simulate_keystrokes(window, "escape escape");
    assert!(!dialog(&shell, cx));
    cx.simulate_keystrokes(window, "ctrl-alt-y");
    assert!(dialog(&shell, cx));
    // The usual one goes on, until the page is put back.
    click(window, "Reset page", cx);
    cx.simulate_keystrokes(window, "escape ctrl-alt-y");
    assert!(!dialog(&shell, cx));
    cx.simulate_keystrokes(window, main_key!(","));
    assert!(dialog(&shell, cx));
}

#[gpui_kit::test]
async fn a_key_is_taken_from_others_only_after_a_yes(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a = 1"]);
    let (window, shell) = listening(&tree, cx).await;
    let is_open = |cx: &mut TestAppContext| cx.update(|cx| shell.read(cx).sidebar.is_open());
    cx.simulate_keystrokes(window, "f9");
    assert!(is_open(cx), "the key was only heard");
    assert!(!shows(window, "Remove F9", cx));
    click(window, "Take it", cx);
    assert!(shows(window, "Remove F9", cx));
    cx.simulate_keystrokes(window, "escape escape f9");
    assert!(dialog(&shell, cx) && is_open(cx));
}

#[gpui_kit::test]
async fn letters_stay_for_typing(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a = 1"]);
    let (window, _) = listening(&tree, cx).await;
    cx.simulate_keystrokes(window, "j");
    assert!(!shows(window, "Remove J", cx));
    assert!(shows(window, "Add a key", cx));
}

#[gpui_kit::test]
async fn lines_with_the_same_name_open_one_by_one_and_in_sight(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a = 1"]);
    let (window, _) = open(tree.path(), cx).await;
    cx.simulate_keystrokes(window, "f1");
    cx.run_until_parked();
    // Its keys open below the line, and this one is near the lower edge.
    let mut mouse = VisualTestContext::from_window(window, cx);
    let place = mouse.update(|window, cx| {
        window.draw(cx).clear(cx);
        let lines = window.find_all_by_label("Change the keys of “Rename”");
        assert_eq!(lines.len(), 2);
        lines[0].bounds().center()
    });
    mouse.simulate_click(place, Modifiers::default());
    let (found, edge) = mouse.update(|window, cx| {
        window.draw(cx).clear(cx);
        // It was measured in the first frame, and scrolled for the second.
        window.draw(cx).clear(cx);
        let found = window.find_all_by_label("Add a key").into_iter();
        let bottoms: Vec<_> = found.map(|button| button.bounds().bottom()).collect();
        (bottoms, window.viewport_size().height - px(24.0))
    });
    assert_eq!(found.len(), 1);
    assert!(
        place.y < edge && found[0] < edge,
        "{place:?} {found:?} {edge}"
    );
}
