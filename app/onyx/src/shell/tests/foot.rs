//! Tests of the line at the bottom of the sidebar.

use onyx_core::{ByteSize, Capacity, Release, Volume, VolumeKind};
use onyx_settings::{General, Shelf, Tool, Toolbar};
use onyx_ui::{ActiveStrata as _, change_settings};

use super::films::{FILES, in_tab, open_cinema, wait_for};
use super::git::{click, wait_for_label};
use super::settings::shows;
use super::transfers::press;
use super::*;

/// Whether something with this name is in the line.
pub(super) fn has(window: AnyWindowHandle, label: &str, cx: &mut TestAppContext) -> bool {
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.draw(cx).clear(cx);
        let edge = window.find_by_label("Sidebar").bounds().right();
        let mut found = window.find_all_by_label(label).into_iter();
        found.any(|found| found.bounds().right() <= edge)
    })
    .unwrap()
}

#[gpui_kit::test]
async fn it_tells_how_much_room_is_left(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a = 1"]);
    let (window, shell) = open(tree.path(), cx).await;
    assert!(!has(window, "Free space", cx), "no drive is known");
    let size = ByteSize::new;
    let places = Places {
        volumes: vec![Volume {
            name: "Disk".into(),
            folder: tree.path(),
            kind: VolumeKind::System,
            capacity: Capacity::parse(size(1000), size(400)).ok(),
            release: Release::Never,
        }],
        ..Places::default()
    };
    cx.update(|cx| {
        let view = shell.read(cx).places.clone();
        view.update(cx, |view, cx| view.show(places, cx));
    });
    assert!(has(window, "Free space", cx));
    cx.update(|cx| change_settings::<General>(cx, |general| general.foot_space = false));
    assert!(!has(window, "Free space", cx) && has(window, "Settings", cx));
}

#[gpui_kit::test]
async fn its_buttons_lead_on_and_can_be_left_out(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a = 1"]);
    let (window, shell) = open(tree.path(), cx).await;
    let look = |cx: &mut TestAppContext| cx.update(|cx| cx.strata().palette().appearance);
    let before = look(cx);
    cx.update(|cx| {
        change_settings::<General>(cx, |general| {
            let tools = general.onyx_tools.clone();
            general.onyx_tools = tools.with(Tool::Brightness, Shelf::Bar, 0);
        });
    });
    click(window, "Switch to light", cx);
    assert_ne!(look(cx), before);
    assert!(has(window, "Switch to dark", cx));
    assert!(has(window, "Open a browser tab", cx));
    choose_more(window, "Show keyboard shortcuts", cx);
    let page = cx.update(|cx| match shell.read(cx).content() {
        Some(super::super::dialog::Content::Settings(view)) => Some(view.read(cx).chosen()),
        _ => None,
    });
    assert_eq!(page, Some(Page::Shortcuts));
    press(window, "escape", cx);
    // Without status bars the bell comes here.
    assert!(!has(window, "Notifications", cx));
    cx.update(|cx| {
        change_settings::<General>(cx, |general| {
            general.onyx_tools = Toolbar::arranged(&[Tool::Trash], &[]);
            general.status_bars = false;
        });
    });
    assert!(!has(window, "Switch to dark", cx) && !has(window, "Open a browser tab", cx));
    assert!(has(window, "Notifications", cx) && !shows(window, "Status bar", cx));
}

#[gpui_kit::test]
async fn what_plays_can_be_stopped_and_found_there(cx: &mut TestAppContext) {
    let tree = Tree::new(FILES);
    let (window, shell) = open_cinema(&tree, cx).await;
    press(window, "end enter", cx);
    let song = wait_for(window, cx, |cx| in_tab(&shell, cx));
    wait_for(window, cx, |cx| song.read(cx).is_playing().then_some(()));
    press(window, "ctrl-tab", cx);
    assert_eq!(tabs(&shell, cx).1, 0);
    click(window, "Pause what is playing", cx);
    assert!(!cx.update(|cx| song.read(cx).is_playing()));
    wait_for_label(window, "Play on", cx);
    click(window, "Show c.mp3", cx);
    assert_eq!(tabs(&shell, cx).1, 1);
    press(window, main_key!("w"), cx);
    drop(song);
    // The last frame still held it.
    has(window, "Play on", cx);
    assert!(!has(window, "Play on", cx));
}

/// Whether something with this name is anywhere in the window.
fn shows_menu(window: AnyWindowHandle, label: &str, cx: &mut TestAppContext) -> bool {
    cx.update_window(window, |_, window, cx| {
        window.draw(cx).clear(cx);
        window.try_find_by_label(label).is_some()
    })
    .unwrap()
}

/// Presses a line in the menu of the other tools.
fn choose_more(window: AnyWindowHandle, label: &str, cx: &mut TestAppContext) {
    click(window, "More tools", cx);
    click(window, label, cx);
}

#[gpui_kit::test]
async fn the_menu_has_what_is_no_button(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a = 1"]);
    let (window, shell) = open(tree.path(), cx).await;
    cx.update(|cx| {
        change_settings::<General>(cx, |general| {
            let tools = general.onyx_tools.clone();
            let tools = tools.with(Tool::NewFolder, Shelf::Menu, 0);
            general.onyx_tools = tools.with(Tool::Redo, Shelf::Hidden, 0);
        });
    });
    assert!(!has(window, "Open a new tab", cx));
    click(window, "More tools", cx);
    assert!(shows_menu(window, "New folder", cx));
    assert!(!shows_menu(window, "Redo the file change", cx));
    press(window, "escape", cx);
    choose_more(window, "Open a new tab", cx);
    assert_eq!(tabs(&shell, cx).0.len(), 2);
    // The dialog has the keys, although the menu gives them back.
    choose_more(window, "Open the trash", cx);
    assert!(cx.update(|cx| shell.read(cx).has_dialog()));
    press(window, "escape", cx);
    assert!(!cx.update(|cx| shell.read(cx).has_dialog()));
    click(window, "Join a presentation", cx);
    assert_eq!(tabs(&shell, cx).0.len(), 3);
    // No folder is in front any more, where a new one could go.
    wait_for_label(window, "More tools", cx);
    choose_more(window, "New folder", cx);
    assert_eq!(std::fs::read_dir(tree.path().as_path()).unwrap().count(), 1);
}

#[gpui_kit::test]
async fn buttons_without_room_go_into_the_menu(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a = 1"]);
    let (window, shell) = open(tree.path(), cx).await;
    let bar = [
        Tool::Terminal,
        Tool::Shortcuts,
        Tool::Themes,
        Tool::Undo,
        Tool::Redo,
        Tool::SplitDown,
        Tool::SplitRight,
        Tool::Trash,
    ];
    cx.update(|cx| {
        change_settings::<General>(cx, |general| {
            general.onyx_tools = Toolbar::arranged(&bar, &[]);
        });
    });
    assert!(has(window, "Open a terminal", cx) && !has(window, "Open the trash", cx));
    // The settings are always the first, and the menu is the last.
    let edges = cx.update_window(window, |_, window, _| {
        ["Settings", "Open a terminal", "More tools"]
            .map(|label| window.find_by_label(label).bounds().left())
    });
    assert!(edges.unwrap().is_sorted());
    cx.update(|cx| {
        shell.update(cx, |shell, cx| {
            shell.change_sidebar(cx, |it| it.drag_to(400.0));
        });
    });
    assert!(has(window, "Open the trash", cx));
}

#[gpui_kit::test]
async fn geode_can_have_buttons_of_its_own(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a = 1"]);
    let (window, shell) = open(tree.path(), cx).await;
    cx.update(|cx| {
        change_settings::<General>(cx, |general| {
            general.onyx_tools = Toolbar::arranged(&[Tool::Themes], &[]);
            general.geode_tools = general.geode_tools.clone().with(Tool::Undo, Shelf::Bar, 0);
        });
    });
    assert!(has(window, "Choose a theme", cx));
    cx.update_window(window, |_, window, cx| {
        shell.update(cx, |shell, cx| shell.enter_geode(&tree.path(), window, cx));
    })
    .unwrap();
    assert!(has(window, "Choose a theme", cx), "the same as in Onyx");
    cx.update(|cx| change_settings::<General>(cx, |general| general.same_tools = false));
    assert!(has(window, "Undo the last file change", cx));
    assert!(!has(window, "Choose a theme", cx));
}
