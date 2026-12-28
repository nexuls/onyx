//! Tests of single lines: finding them, and putting them back.

use onyx_browse::ViewSettings;
use onyx_ui::ActiveSettings as _;

use super::super::git::{wait_for_label, wait_until};
use super::*;

const NO: &str = "Nothing was imported: The file holds no settings of Onyx";

fn view(shell: &Entity<Shell>, cx: &mut TestAppContext) -> ViewSettings {
    cx.run_until_parked();
    cx.update(|cx| shell.read(cx).memory.read(cx).view())
}

#[gpui_kit::test]
async fn a_search_leaves_single_settings(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a = 1"]);
    let (window, _) = open(tree.path(), cx).await;
    cx.simulate_keystrokes(window, main_key!(","));
    cx.simulate_input(window, "hidden");
    // The page in front has nothing about it, so the first that has comes.
    assert!(shows(window, "Show hidden files", cx));
    assert!(!shows(window, "Layout", cx) && !shows(window, "Player", cx));
}

#[gpui_kit::test]
async fn what_was_changed_can_be_put_back(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a = 1"]);
    let (window, shell) = open(tree.path(), cx).await;
    let usual = view(&shell, cx);
    cx.simulate_keystrokes(window, main_key!(","));
    click(window, "Folders", cx);
    assert!(!shows(window, "Reset page", cx) && !shows(window, "Reset “Layout”", cx));
    click(window, "Grid", cx);
    click(window, "Show hidden files", cx);
    assert_ne!(view(&shell, cx).layout, usual.layout);
    // Beside the control, not above it.
    let [reset, control] = ["Reset “Layout”", "Grid"].map(|label| {
        let found = cx.update_window(window, |_, window, _| in_dialog(window, label));
        found.unwrap().unwrap().bounds()
    });
    assert!(reset.right() < control.left());
    assert!((reset.center().y - control.center().y).abs() < gpui_kit::px(2.0));
    click(window, "Reset “Layout”", cx);
    let now = view(&shell, cx);
    assert_eq!((now.layout, now.show_hidden), (usual.layout, true));
    click(window, "Reset page", cx);
    assert_eq!(view(&shell, cx), usual);
    assert!(!shows(window, "Reset page", cx));
}

#[gpui_kit::test]
async fn settings_travel_in_a_file(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a = 1", "bad.json = no settings"]);
    let (window, shell) = open(tree.path(), cx).await;
    let wraps =
        |cx: &mut TestAppContext| cx.update(|cx| cx.settings::<onyx_editor::Settings>().wraps);
    let usual = view(&shell, cx);
    cx.simulate_keystrokes(window, main_key!(","));
    click(window, "Folders", cx);
    click(window, "Grid", cx);
    let grid = view(&shell, cx);
    cx.update(|cx| onyx_ui::change_settings::<onyx_editor::Settings>(cx, |it| it.wraps = false));

    click(window, "Advanced", cx);
    click(window, "Export…", cx);
    let file = tree.at("mine.json");
    cx.simulate_new_path_selection(|_| Some(file.clone()));
    wait_until("the file", cx, |_| file.exists());
    wait_for_label(window, "The settings were exported.", cx);

    // The first press only asks.
    click(window, "Reset…", cx);
    assert_eq!(view(&shell, cx), grid);
    click(window, "Yes, reset everything", cx);
    assert_eq!((view(&shell, cx), wraps(cx)), (usual, true));

    let mut import = |name: &str, said: &str| {
        click(window, "Import…", cx);
        cx.simulate_path_prompt_response(|_| Some(vec![tree.at(name)]));
        wait_for_label(window, said, cx);
        (view(&shell, cx), wraps(cx))
    };
    assert_eq!(import("bad.json", NO), (usual, true));
    assert_eq!(
        import("mine.json", "The settings were imported."),
        (grid, false)
    );
}
