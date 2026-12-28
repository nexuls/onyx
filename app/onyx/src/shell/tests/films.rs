//! Tests of films in tabs, on the card, beside the files, and on the stage. The films are
//! made up, so nothing is heard.

use onyx_places_ui::PlaceEvent;
use onyx_player_ui::{Extent, PlayerView};

use super::super::dialog::Content;
use super::transfers::press;
use super::*;

mod small;

pub(super) const FILES: &[&str] = &[
    "a.mp4 = seconds 50\npicture 64 36\nsound",
    "b.txt = hello",
    "c.mp3 = seconds 50\nsound",
];

pub(super) async fn open_cinema(
    tree: &Tree,
    cx: &mut TestAppContext,
) -> (AnyWindowHandle, Entity<Shell>) {
    onyx_player::testing::make_up();
    let (window, shell) = open(tree.path(), cx).await;
    wait_for_status(&shell, "3 items", cx);
    (window, shell)
}

/// Draws and goes on until something is there.
#[track_caller]
pub(super) fn wait_for<T>(
    window: AnyWindowHandle,
    cx: &mut TestAppContext,
    find: impl Fn(&App) -> Option<T>,
) -> T {
    let start = Instant::now();
    loop {
        cx.run_until_parked();
        cx.update_window(window, |_, window, cx| window.draw(cx).clear(cx))
            .unwrap();
        if let Some(found) = cx.update(|cx| find(cx)) {
            return found;
        }
        assert!(start.elapsed() < Duration::from_secs(10), "it never came");
        cx.executor().advance_clock(Duration::from_millis(10));
        std::thread::sleep(Duration::from_millis(2));
    }
}

pub(super) fn in_tab(shell: &Entity<Shell>, cx: &App) -> Option<Entity<PlayerView>> {
    let tab = shell.read(cx).files.read(cx).current(cx).read(cx);
    let film = tab.player().cloned()?;
    film.read(cx).is_settled().then_some(film)
}

fn on_card(shell: &Entity<Shell>, cx: &App) -> Option<Entity<PlayerView>> {
    match shell.read(cx).content() {
        Some(Content::QuickPreview(_, reader)) => reader.read(cx).film().cloned(),
        _ => None,
    }
}

#[gpui_kit::test]
async fn a_film_opens_in_a_tab_and_plays(cx: &mut TestAppContext) {
    let tree = Tree::new(FILES);
    let (window, shell) = open_cinema(&tree, cx).await;
    press(window, "home enter", cx);
    let film = wait_for(window, cx, |cx| in_tab(&shell, cx));
    assert_eq!(tabs(&shell, cx).0[1], "a.mp4");
    wait_for(window, cx, |cx| film.read(cx).is_playing().then_some(()));
    let content = shell.read_with(cx, |shell, cx| {
        shell.files.read(cx).current(cx).read(cx).content(cx)
    });
    let path = AbsPath::parse(tree.at("a.mp4")).unwrap();
    assert_eq!(content, TabContent::Played(path));
    // It has the keys.
    press(window, "k", cx);
    assert!(!cx.update(|cx| film.read(cx).is_playing()));
}

#[gpui_kit::test]
async fn films_of_the_last_time_wait(cx: &mut TestAppContext) {
    onyx_player::testing::make_up();
    let tree = Tree::new(FILES);
    let path = AbsPath::parse(tree.at("a.mp4")).unwrap();
    let last = Workspace::new(TabContent::Played(path));
    let (window, shell) = open_with(tree.path(), last, cx).await;
    let film = wait_for(window, cx, |cx| in_tab(&shell, cx));
    assert!(!cx.update(|cx| film.read(cx).is_playing()));
}

#[gpui_kit::test]
async fn a_film_on_the_card_has_the_keys_and_escape_closes_both(cx: &mut TestAppContext) {
    let tree = Tree::new(FILES);
    let (window, shell) = open_cinema(&tree, cx).await;
    press(window, "home space", cx);
    let film = wait_for(window, cx, |cx| on_card(&shell, cx));
    wait_for(window, cx, |cx| film.read(cx).is_playing().then_some(()));
    press(window, "k", cx);
    assert!(!cx.update(|cx| film.read(cx).is_playing()));

    // The next file is a text, which gets the keys of the card back.
    press(window, "pagedown", cx);
    wait_for(window, cx, |cx| on_card(&shell, cx).is_none().then_some(()));
    assert!(cx.update(|cx| shell.read(cx).has_dialog()));
    press(window, "pageup", cx);
    wait_for(window, cx, |cx| on_card(&shell, cx));
    press(window, "escape", cx);
    assert!(!cx.update(|cx| shell.read(cx).has_dialog()));
}

#[gpui_kit::test]
async fn a_film_fills_the_window_and_comes_back(cx: &mut TestAppContext) {
    let tree = Tree::new(FILES);
    let (window, shell) = open_cinema(&tree, cx).await;
    press(window, "home enter", cx);
    let film = wait_for(window, cx, |cx| in_tab(&shell, cx));
    let extent = |cx: &mut TestAppContext| {
        cx.run_until_parked();
        cx.update(|cx| film.read(cx).extent())
    };
    let is_full = |cx: &mut TestAppContext| {
        cx.update_window(window, |_, window, _| window.is_fullscreen())
            .unwrap()
    };
    press(window, "t", cx);
    assert_eq!((extent(cx), is_full(cx)), (Extent::Theatre, false));
    press(window, "f", cx);
    assert_eq!((extent(cx), is_full(cx)), (Extent::Full, true));
    press(window, "t", cx);
    assert_eq!((extent(cx), is_full(cx)), (Extent::Theatre, false));
    press(window, "f escape", cx);
    assert_eq!((extent(cx), is_full(cx)), (Extent::Inside, false));

    // It still has the keys, and whatever else the user wants is not behind it.
    press(window, "f", cx);
    assert!(is_full(cx));
    press(window, "ctrl-t", cx);
    assert_eq!((extent(cx), is_full(cx)), (Extent::Inside, false));
    assert_eq!(tabs(&shell, cx).0.len(), 3);
}

#[gpui_kit::test]
async fn the_tab_goes_along_to_the_next_film(cx: &mut TestAppContext) {
    let tree = Tree::new(&[
        "a.mp4 = seconds 50\npicture 64 36",
        "b.mp3 = seconds 50\nsound",
        "c.mp4 = seconds 50\npicture 64 36",
    ]);
    let (window, shell) = open_cinema(&tree, cx).await;
    press(window, "home enter", cx);
    let film = wait_for(window, cx, |cx| in_tab(&shell, cx));
    press(window, "shift-n", cx);
    let next = AbsPath::parse(tree.at("c.mp4")).unwrap();
    wait_for(window, cx, |cx| {
        let film = film.read(cx);
        (film.path() == &next && film.is_playing()).then_some(())
    });
    assert_eq!(tabs(&shell, cx).0[1], "c.mp4");
    let content = shell.read_with(cx, |shell, cx| {
        shell.files.read(cx).current(cx).read(cx).content(cx)
    });
    assert_eq!(content, TabContent::Played(next));
}

#[gpui_kit::test]
async fn the_card_goes_on_to_the_next_file(cx: &mut TestAppContext) {
    let tree = Tree::new(FILES);
    let (window, shell) = open_cinema(&tree, cx).await;
    press(window, "end space", cx);
    let film = wait_for(window, cx, |cx| on_card(&shell, cx));
    press(window, "shift-p shift-p", cx);
    wait_for(window, cx, |cx| {
        let now = on_card(&shell, cx)?;
        (now != film && now.read(cx).path().as_path().ends_with("a.mp4")).then_some(())
    });
}

#[gpui_kit::test]
async fn the_folder_shows_how_far_a_film_was_seen(cx: &mut TestAppContext) {
    let tree = Tree::new(FILES);
    let (window, shell) = open_cinema(&tree, cx).await;
    let told = |cx: &mut TestAppContext| {
        cx.run_until_parked();
        cx.update_window(window, |_, window, cx| {
            window.draw(cx).clear(cx);
            window
                .find_by_label("a.mp4")
                .description()
                .map(str::to_owned)
        })
        .unwrap()
    };
    press(window, "home", cx);
    assert_eq!(told(cx), None);
    press(window, "enter", cx);
    wait_for(window, cx, |cx| in_tab(&shell, cx));
    press(window, "k 5 ctrl-w", cx);
    assert_eq!(told(cx).as_deref(), Some("seen to 50 %"));
}

#[gpui_kit::test]
async fn a_film_lets_go_of_a_drive_that_shall_leave(cx: &mut TestAppContext) {
    let tree = Tree::new(FILES);
    let (window, shell) = open_cinema(&tree, cx).await;
    press(window, "home enter", cx);
    let film = wait_for(window, cx, |cx| in_tab(&shell, cx));
    wait_for(window, cx, |cx| film.read(cx).is_playing().then_some(()));
    let places = shell.read_with(cx, |shell, _| shell.places.clone());
    let leaving = PlaceEvent::DriveLeaving(tree.path());
    places.update(cx, |_, cx| cx.emit(leaving));
    cx.run_until_parked();
    assert!(!cx.update(|cx| film.read(cx).is_playing()));
    press(window, "k", cx);
    wait_for(window, cx, |cx| film.read(cx).is_playing().then_some(()));
}
