//! Tests of several folders in Geode, and of tabs that only pass by.

use gpui_kit::{Modifiers, VisualTestContext};
use onyx_editor_ui::EditorEvent;
use onyx_geode_ui::TreeView;
use onyx_workbench_ui::WorkspaceEvent;

use super::editing::{has, wait_for_text};
use super::geode::{chosen, close, in_geode, titles, wait_for_tree};
use super::transfers::{press, press_button};
use super::*;

pub(super) fn click(label: &'static str, window: AnyWindowHandle, cx: &mut TestAppContext) {
    cx.run_until_parked();
    let mut mouse = VisualTestContext::from_window(window, cx);
    let place = mouse.update(|window, cx| {
        window.draw(cx).clear(cx);
        window.find_by_label(label).bounds().center()
    });
    mouse.simulate_click(place, Modifiers::default());
}

fn wait_for_titles(shell: &Entity<Shell>, wanted: &[&str], cx: &mut TestAppContext) {
    let start = Instant::now();
    while titles(shell, cx) != wanted {
        let spent = start.elapsed();
        assert!(
            spent < Duration::from_secs(10),
            "{:?}, not {wanted:?}",
            titles(shell, cx)
        );
        std::thread::sleep(Duration::from_millis(2));
    }
}

pub(super) fn folder(shell: &Entity<Shell>, cx: &mut TestAppContext) -> Option<AbsPath> {
    cx.run_until_parked();
    cx.update(|cx| {
        let geode = shell.read(cx).geode.as_ref();
        geode.map(|geode| geode.folder.clone())
    })
}

pub(super) fn enter(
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

    // Both are in the menu, and each has its own tabs with their texts.
    click("Folder in Geode: two", window, cx);
    assert!(has("two, on screen", window, cx));
    click("one", window, cx);
    assert_eq!(folder(&shell, cx), Some(one.clone()));
    assert_eq!(titles(&shell, cx), ["a.txt"]);
    wait_for_text(&shell, true, cx);
    press(window, "ctrl-alt-pagedown", cx);
    assert_eq!(folder(&shell, cx), Some(two.clone()));
    press(window, "ctrl-alt-pagedown", cx);
    assert_eq!(folder(&shell, cx), Some(one.clone()));

    // The explorer says nothing about them, but leads back to the last one.
    click("Onyx", window, cx);
    assert!(!in_geode(&shell, cx));
    assert!(!has("Folder in Geode: one", window, cx));
    click("Geode", window, cx);
    assert_eq!(folder(&shell, cx), Some(one.clone()));

    // One that is not on screen is asked about as well.
    enter(&shell, &two, window, cx);
    click("Folder in Geode: two", window, cx);
    click("Close one", window, cx);
    assert!(!has("Close one", window, cx), "the menu is closed");
    assert!(has("Save the changes to “a.txt”?", window, cx));
    press_button(window, cx);
    let start = Instant::now();
    let is_open = |cx: &mut TestAppContext| {
        cx.run_until_parked();
        cx.update(|cx| {
            let shell = shell.read(cx);
            shell.open_geodes(cx).iter().any(|open| open.folder == one)
        })
    };
    while is_open(cx) {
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
}

#[gpui_kit::test]
async fn the_menu_of_folders_works_with_keys_alone(cx: &mut TestAppContext) {
    let files = Tree::new(&["one/", "two/"]);
    let path = |name| AbsPath::parse(files.at(name)).unwrap();
    let (one, two) = (path("one"), path("two"));
    let (window, shell) = open(files.path(), cx).await;
    wait_for_status(&shell, "2 items", cx);
    enter(&shell, &one, window, cx);
    enter(&shell, &two, window, cx);

    // The first row is the first folder, and the last one closes the current.
    click("Folder in Geode: two", window, cx);
    press(window, "down enter", cx);
    assert_eq!(folder(&shell, cx), Some(one.clone()));
    click("Folder in Geode: one", window, cx);
    press(window, "up enter", cx);
    assert_eq!(folder(&shell, cx), Some(two.clone()));
    // What was closed is offered again.
    click("Folder in Geode: two", window, cx);
    assert!(!has("Close one", window, cx));
    click("one", window, cx);
    assert_eq!(folder(&shell, cx), Some(one));
}

#[gpui_kit::test]
async fn closed_folders_leave_the_menu_for_good(cx: &mut TestAppContext) {
    let files = Tree::new(&["one/", "two/", "three/", "four/"]);
    let path = |name| AbsPath::parse(files.at(name)).unwrap();
    let (window, shell) = open(files.path(), cx).await;
    wait_for_status(&shell, "4 items", cx);
    for name in ["one", "two", "three", "four"] {
        enter(&shell, &path(name), window, cx);
    }
    for name in ["one", "two", "three"] {
        close(&shell, &path(name), window, cx);
    }
    let menu = "Folder in Geode: four";
    click(menu, window, cx);
    click("Forget two", window, cx);
    // It is not opened by that, and the folder itself is still there.
    assert_eq!(folder(&shell, cx), Some(path("four")));
    assert!(files.at("two").is_dir());
    click(menu, window, cx);
    assert!(has("one", window, cx) && has("three", window, cx));
    assert!(!has("two", window, cx));
    click("Forget closed folders", window, cx);
    click(menu, window, cx);
    for gone in ["one", "three", "Forget closed folders"] {
        assert!(!has(gone, window, cx), "{gone}");
    }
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
async fn one_click_shows_a_file_for_a_moment(cx: &mut TestAppContext) {
    let files = Tree::new(&["a.txt = 1", "b.txt = 2", "c.txt = 3", "d.png = PNG"]);
    let path = |name| AbsPath::parse(files.at(name)).unwrap();
    let (window, shell) = open(files.path(), cx).await;
    wait_for_status(&shell, "4 items", cx);
    enter(&shell, &files.path(), window, cx);

    // The next file takes the place, and the keys stay in the tree.
    press(window, "down space", cx);
    wait_for_titles(&shell, &["a.txt"], cx);
    press(window, "down space", cx);
    wait_for_titles(&shell, &["b.txt"], cx);
    // So does one that is opened for good, however fast the clicks were.
    press(window, "down enter", cx);
    wait_for_titles(&shell, &["c.txt"], cx);
    press(window, main_key!("w"), cx);
    press(window, "shift-f9 up space", cx);
    wait_for_titles(&shell, &["b.txt"], cx);
    // Neither is it swapped for something that is no text.
    press(window, "end space", cx);
    wait_for_tree(&shell, cx, |tree| chosen(tree) == Some(path("d.png")));
    std::thread::sleep(Duration::from_millis(50));
    assert_eq!(titles(&shell, cx), ["b.txt"]);

    // Two clicks on its tab keep it.
    press(window, "home", cx);
    cx.update(|cx| {
        let files = shell.read(cx).files.read(cx);
        let (tab, tabs) = (files.current(cx).clone(), files.workspace().clone());
        tabs.update(cx, |_, cx| cx.emit(WorkspaceEvent::PressedTwice(tab)));
    });
    press(window, "home space", cx);
    wait_for_titles(&shell, &["b.txt", "a.txt"], cx);
    // So does changing the text.
    wait_for_text(&shell, false, cx);
    cx.update_window(window, |_, window, cx| {
        let files = shell.read(cx).files.clone();
        files.update(cx, |files, cx| files.focus(window, cx));
    })
    .unwrap();
    press(window, "x", cx);
    wait_for_text(&shell, true, cx);
    press(window, main_key!("s"), cx);
    wait_for_text(&shell, false, cx);
    press(window, "shift-f9", cx);
    press(window, "down down space", cx);
    wait_for_titles(&shell, &["b.txt", "a.txt", "c.txt"], cx);
    // Opening it for good does so, too.
    press(window, "enter", cx);
    wait_for_text(&shell, false, cx);
    press(window, "shift-f9", cx);
    press(window, "up space", cx);
    let kept = cx.update(|cx| {
        let tabs = shell.read(cx).files.read(cx).tabs(cx);
        !tabs.iter().any(|tab| tab.read(cx).is_passing(cx))
    });
    assert!(kept);
    assert_eq!(titles(&shell, cx), ["b.txt", "a.txt", "c.txt"]);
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
