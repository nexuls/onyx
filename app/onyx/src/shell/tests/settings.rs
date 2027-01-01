//! Tests of the settings dialog together with the window around it.

use gpui_kit::test::ElementSnapshot;
use gpui_kit::{Modifiers, VisualTestContext};
use onyx_browse::Layout;
use onyx_theme::Density;

use super::*;

mod changes;
mod keys;
mod lines;
#[cfg(unix)]
mod roles;
mod shelves;
mod signals;

const PAGES: [&str; 4] = ["Appearance", "Icons", "Folders", "Keyboard shortcuts"];

/// The files behind the dialog may have something with the same name, and are
/// drawn first.
fn in_dialog(window: &Window, label: &str) -> Option<ElementSnapshot> {
    let dialog = window.find_all_by_label("Pages").pop()?.bounds();
    let mut found = window.find_all_by_label(label);
    found.retain(|element| element.bounds().left() >= dialog.left());
    found.pop()
}

/// Draws, and says whether something with this name is on screen.
#[track_caller]
pub(super) fn shows(window: AnyWindowHandle, label: &str, cx: &mut TestAppContext) -> bool {
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.draw(cx).clear(cx);
        in_dialog(window, label).is_some()
    })
    .unwrap()
}

pub(super) fn click(window: AnyWindowHandle, label: &str, cx: &mut TestAppContext) {
    assert!(shows(window, label, cx), "{label}");
    let mut cx = VisualTestContext::from_window(window, cx);
    let spot = cx.update(|window, _| in_dialog(window, label).unwrap().bounds().center());
    cx.simulate_click(spot, Modifiers::default());
    cx.run_until_parked();
}

#[gpui_kit::test]
async fn escape_leads_back_to_the_files(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a = 1", "b = 1"]);
    let (window, shell) = open(tree.path(), cx).await;
    wait_for_status(&shell, "2 items", cx);
    cx.simulate_keystrokes(window, main_key!(","));
    assert!(shows(window, "Appearance", cx));
    // First the search, then the dialog.
    cx.simulate_input(window, "sort");
    cx.simulate_keystrokes(window, "escape");
    assert!(cx.update(|cx| shell.read(cx).has_dialog()));
    cx.simulate_keystrokes(window, "escape");
    assert!(!cx.update(|cx| shell.read(cx).has_dialog()));
    cx.simulate_keystrokes(window, "down");
    wait_for_status(&shell, "1 item selected, 1 byte", cx);
}

#[gpui_kit::test]
async fn a_search_leaves_the_pages_that_are_about_it(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a = 1"]);
    let (window, _) = open(tree.path(), cx).await;
    cx.simulate_keystrokes(window, main_key!(","));
    let pages = |cx: &mut TestAppContext, text: &str| {
        cx.simulate_keystrokes(window, "escape");
        cx.simulate_keystrokes(window, main_key!(","));
        cx.simulate_input(window, text);
        PAGES.map(|page| shows(window, page, cx))
    };
    assert_eq!(pages(cx, ""), [true; 4]);
    assert_eq!(pages(cx, "theme"), [true, true, false, false]);
    assert_eq!(pages(cx, " Reopen "), [false, false, false, true]);
    assert_eq!(pages(cx, "nothing like it"), [false; 4]);
}

#[gpui_kit::test]
async fn the_dialog_opens_where_it_was_left(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a = 1"]);
    let (window, shell) = open(tree.path(), cx).await;
    let page = |cx: &mut TestAppContext| cx.update(|cx| shell.read(cx).settings_page);
    // Enter goes from the search to the pages, where the arrow keys work.
    cx.simulate_keystrokes(window, main_key!(","));
    cx.simulate_keystrokes(window, "enter down down down down escape");
    assert_eq!(page(cx), Page::Files);
    cx.simulate_keystrokes(window, main_key!(","));
    assert!(shows(window, "Sort by", cx));
    cx.simulate_keystrokes(window, "f1");
    assert!(!shows(window, "Sort by", cx));
    cx.simulate_keystrokes(window, "escape");
    assert_eq!(page(cx), Page::Shortcuts);
}

#[gpui_kit::test]
async fn changes_reach_every_open_folder_and_are_remembered(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a = 1", ".b = 1"]);
    let (window, shell) = open(tree.path(), cx).await;
    cx.simulate_keystrokes(window, main_key!("t"));
    cx.simulate_keystrokes(window, "f3");
    cx.simulate_keystrokes(window, main_key!(","));
    click(window, "Folders", cx);
    click(window, "Grid", cx);
    click(window, "Show hidden files", cx);
    click(window, "Sidebar and layout", cx);
    click(window, "Show the sidebar", cx);
    cx.update(|cx| {
        let shell = shell.read(cx);
        let folders = shell.files.read(cx).workspace().read(cx).workspace();
        let views: Vec<_> = folders.panes().flat_map(|pane| pane.tabs.iter()).collect();
        assert_eq!(views.len(), 3);
        for view in views {
            let settings = view.read(cx).files().unwrap().read(cx).settings();
            assert_eq!(settings.layout, Layout::Grid);
            assert!(settings.show_hidden);
        }
        let memory = shell.memory.read(cx);
        assert_eq!(memory.view().layout, Layout::Grid);
        assert!(!memory.sidebar().is_open());
    });
    click(window, "Appearance", cx);
    click(window, "Compact", cx);
    let density = cx.update(|cx| shell.read(cx).appearance.read(cx).settings().density);
    assert_eq!(density, Density::Compact);
}

#[gpui_kit::test]
async fn a_switch_and_the_field_hide_the_same_names(cx: &mut TestAppContext) {
    use onyx_ui::ActiveSettings as _;

    let tree = Tree::new(&["a = 1"]);
    let (window, _shell) = open(tree.path(), cx).await;
    let hidden = |cx: &mut TestAppContext| {
        cx.run_until_parked();
        cx.update(|cx| cx.settings::<onyx_geode::Settings>().hidden.to_string())
    };
    cx.simulate_keystrokes(window, main_key!(","));
    cx.simulate_input(window, "exclude");
    click(window, "Hide node_modules", cx);
    assert_eq!(hidden(cx), "node_modules");
    click(window, "All hidden names", cx);
    cx.simulate_keystrokes(window, "end");
    cx.simulate_input(window, ", *.log, .git");
    assert_eq!(hidden(cx), "node_modules, *.log, .git");
    click(window, "Hide .git", cx);
    assert_eq!(hidden(cx), "node_modules, *.log");
}

#[gpui_kit::test]
async fn tab_stays_in_the_dialog(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a = 1"]);
    let (window, shell) = open(tree.path(), cx).await;
    cx.simulate_keystrokes(window, "f1");
    for _ in 0..12 {
        assert!(shows(window, "Keyboard shortcuts", cx));
        cx.simulate_keystrokes(window, "tab");
        let inside = cx.update_window(window, |_, window, cx| {
            let files = shell.read(cx).files.read(cx);
            let places = shell.read(cx).places.focus_handle(cx);
            let view = files.view(cx).unwrap().focus_handle(cx);
            !view.contains_focused(window, cx) && !places.contains_focused(window, cx)
        });
        assert!(inside.unwrap());
    }
    // Escape works wherever the focus went.
    cx.simulate_keystrokes(window, "escape");
    assert!(!cx.update(|cx| shell.read(cx).has_dialog()));
}
