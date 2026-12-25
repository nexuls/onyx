//! Tests of several folders in Geode.

use gpui_kit::{Modifiers, VisualTestContext};
use onyx_editor_ui::EditorEvent;
use onyx_geode_ui::TreeView;

use super::editing::{has, wait_for_text};
use super::geode::{chosen, close, in_geode, titles, wait_for_tree};
use super::transfers::{press, press_button};
use super::*;

fn click(label: &'static str, window: AnyWindowHandle, cx: &mut TestAppContext) {
    cx.run_until_parked();
    let mut mouse = VisualTestContext::from_window(window, cx);
    let place = mouse.update(|window, cx| {
        window.draw(cx).clear(cx);
        window.find_by_label(label).bounds().center()
    });
    mouse.simulate_click(place, Modifiers::default());
}

fn folder(shell: &Entity<Shell>, cx: &mut TestAppContext) -> Option<AbsPath> {
    cx.run_until_parked();
    cx.update(|cx| {
        let geode = shell.read(cx).geode.as_ref();
        geode.map(|geode| geode.folder.clone())
    })
}

fn enter(
    shell: &Entity<Shell>,
    folder: &AbsPath,
    window: AnyWindowHandle,
    cx: &mut TestAppContext,
) {
    cx.update_window(window, |_, window, cx| {
        shell.update(cx, |shell, cx| shell.enter_geode(folder, window, cx));
    })
    .unwrap();
    wait_for_tree(shell, cx, TreeView::is_settled);
}

#[gpui_kit::test]
async fn several_folders_are_open_together(cx: &mut TestAppContext) {
    let files = Tree::new(&["one/", "one/a.txt = 1", "two/", "two/b.txt = 2"]);
    let path = |name| AbsPath::parse(files.at(name)).unwrap();
    let (one, two) = (path("one"), path("two"));
    let (window, shell) = open(files.path(), cx).await;
    wait_for_status(&shell, "2 items", cx);

    enter(&shell, &one, window, cx);
    press(window, "down enter", cx);
    wait_for_text(&shell, false, cx);
    press(window, "x", cx);
    wait_for_text(&shell, true, cx);
    enter(&shell, &two, window, cx);
    assert_eq!(titles(&shell, cx), ["Start"]);

    // Both are in the sidebar, and each has its own tabs with their texts.
    click("one", window, cx);
    assert_eq!(folder(&shell, cx), Some(one.clone()));
    assert_eq!(titles(&shell, cx), ["a.txt"]);
    wait_for_text(&shell, true, cx);
    press(window, "ctrl-alt-pagedown", cx);
    assert_eq!(folder(&shell, cx), Some(two.clone()));
    press(window, "ctrl-alt-pagedown", cx);
    assert_eq!(folder(&shell, cx), Some(one.clone()));

    // The explorer keeps them, and leads back to the last one.
    press(window, main_key!("shift-g"), cx);
    assert!(!in_geode(&shell, cx));
    assert!(has("Close two", window, cx));
    press(window, main_key!("shift-g"), cx);
    assert_eq!(folder(&shell, cx), Some(one.clone()));

    // One that is not on screen is asked about as well.
    enter(&shell, &two, window, cx);
    click("Close one", window, cx);
    assert!(has("Save the changes to “a.txt”?", window, cx));
    press_button(window, cx);
    let start = Instant::now();
    while has("Close one", window, cx) {
        assert!(start.elapsed() < Duration::from_secs(10), "still open");
        std::thread::sleep(Duration::from_millis(2));
    }
    assert_eq!(
        std::fs::read_to_string(files.at("one/a.txt")).unwrap(),
        "x1"
    );
    assert_eq!(folder(&shell, cx), Some(two.clone()));
    close(&shell, &two, window, cx);
    assert!(!in_geode(&shell, cx));
    assert!(!has("Close two", window, cx));
}

#[gpui_kit::test]
async fn the_window_asks_about_folders_below(cx: &mut TestAppContext) {
    let files = Tree::new(&["one/", "one/a.txt = 1"]);
    let one = AbsPath::parse(files.at("one")).unwrap();
    let (window, shell) = open(files.path(), cx).await;
    wait_for_status(&shell, "1 item", cx);
    enter(&shell, &one, window, cx);
    press(window, "down enter", cx);
    wait_for_text(&shell, false, cx);
    press(window, "x", cx);
    wait_for_text(&shell, true, cx);
    press(window, main_key!("shift-g"), cx);
    assert!(!in_geode(&shell, cx));

    // The text cannot be saved over that of someone else, so it is shown.
    files.write("one/a.txt", "theirs");
    cx.update_window(window, |_, window, cx| {
        shell.update(cx, |shell, cx| shell.close(window, cx));
    })
    .unwrap();
    assert!(has("Save the changes to “a.txt”?", window, cx));
    press_button(window, cx);
    let start = Instant::now();
    while !in_geode(&shell, cx) {
        assert!(start.elapsed() < Duration::from_secs(10), "not shown");
        std::thread::sleep(Duration::from_millis(2));
    }
    assert_eq!(titles(&shell, cx), ["a.txt"]);
}

#[gpui_kit::test]
async fn the_way_to_a_file_leads_into_the_tree(cx: &mut TestAppContext) {
    let files = Tree::new(&["docs/", "docs/a.txt = 1"]);
    let path = |name| AbsPath::parse(files.at(name)).unwrap();
    let (window, shell) = open(files.path(), cx).await;
    wait_for_status(&shell, "1 item", cx);
    enter(&shell, &files.path(), window, cx);
    cx.update_window(window, |_, window, cx| {
        let files = shell.read(cx).files.clone();
        let file = path("docs/a.txt");
        files.update(cx, |files, cx| files.edit(file, window, cx));
    })
    .unwrap();
    wait_for_text(&shell, false, cx);
    cx.update(|cx| {
        let files = shell.read(cx).files.read(cx);
        let editor = files.current(cx).read(cx).editor().unwrap().clone();
        editor.update(cx, |_, cx| cx.emit(EditorEvent::FolderWanted(path("docs"))));
    });
    wait_for_tree(&shell, cx, |tree| chosen(tree) == Some(path("docs")));
}
