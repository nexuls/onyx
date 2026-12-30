//! Tests of the line at the bottom of the sidebar.

use onyx_core::{ByteSize, Capacity, Release, Volume, VolumeKind};
use onyx_settings::General;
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
    click(window, "Switch to light", cx);
    assert_ne!(look(cx), before);
    assert!(has(window, "Switch to dark", cx));
    click(window, "Show keyboard shortcuts", cx);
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
            (general.foot_brightness, general.foot_keys) = (false, false);
            general.status_bars = false;
        });
    });
    assert!(!has(window, "Switch to dark", cx) && !has(window, "Show keyboard shortcuts", cx));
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
