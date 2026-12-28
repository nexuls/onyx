//! Tests of the small player: where a film comes from, where it goes back to, and what
//! closes it.

use gpui_kit::{
    Bounds, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, VisualTestContext,
    point, px,
};

use super::super::git::{click, wait_for_label};
use super::*;

fn extent(film: &Entity<PlayerView>, cx: &mut TestAppContext) -> Extent {
    cx.run_until_parked();
    cx.update(|cx| film.read(cx).extent())
}

fn plays(film: &Entity<PlayerView>, cx: &mut TestAppContext) -> bool {
    cx.update(|cx| film.read(cx).is_playing())
}

/// A film that was opened, and plays in its tab.
async fn playing(
    tree: &Tree,
    cx: &mut TestAppContext,
) -> (AnyWindowHandle, Entity<Shell>, Entity<PlayerView>) {
    let (window, shell) = open_cinema(tree, cx).await;
    press(window, "home enter", cx);
    let film = wait_for(window, cx, |cx| in_tab(&shell, cx));
    wait_for(window, cx, |cx| film.read(cx).is_playing().then_some(()));
    (window, shell, film)
}

#[gpui_kit::test]
async fn a_film_goes_on_in_the_corner_and_comes_back(cx: &mut TestAppContext) {
    let tree = Tree::new(FILES);
    let (window, shell, film) = playing(&tree, cx).await;
    press(window, "i", cx);
    assert_eq!(extent(&film, cx), Extent::Small);
    wait_for_label(window, "Small player", cx);
    wait_for_label(window, "Playing in the small player", cx);

    // In the folder the keys belong to the files.
    press(window, "ctrl-tab", cx);
    assert_eq!(tabs(&shell, cx).1, 0);
    press(window, "k", cx);
    assert!(plays(&film, cx));
    assert_eq!(extent(&film, cx), Extent::Small);

    click(window, "Back to its tab", cx);
    assert_eq!(extent(&film, cx), Extent::Inside);
    assert_eq!(tabs(&shell, cx).1, 1);
    press(window, "k", cx);
    assert!(!plays(&film, cx));
}

#[gpui_kit::test]
async fn a_large_film_goes_back_to_the_corner(cx: &mut TestAppContext) {
    let tree = Tree::new(FILES);
    let (window, _, film) = playing(&tree, cx).await;
    press(window, "i t", cx);
    assert_eq!(extent(&film, cx), Extent::Theatre);
    press(window, "escape", cx);
    assert_eq!(extent(&film, cx), Extent::Small);
    press(window, "f i", cx);
    assert_eq!(extent(&film, cx), Extent::Small);
    press(window, "i", cx);
    assert_eq!(extent(&film, cx), Extent::Inside);
    assert!(plays(&film, cx));
}

#[gpui_kit::test]
async fn a_film_from_the_card_gets_a_tab_behind(cx: &mut TestAppContext) {
    let tree = Tree::new(FILES);
    let (window, shell) = open_cinema(&tree, cx).await;
    press(window, "home space", cx);
    let film = wait_for(window, cx, |cx| on_card(&shell, cx));
    wait_for(window, cx, |cx| film.read(cx).is_playing().then_some(()));
    press(window, "i", cx);
    assert_eq!(extent(&film, cx), Extent::Small);
    assert!(plays(&film, cx));
    assert!(!cx.update(|cx| shell.read(cx).has_dialog()));
    assert_eq!(tabs(&shell, cx).0.len(), 2);
    assert_eq!(tabs(&shell, cx).1, 0);

    // The files have the keys, so this opens the same file, which is that film.
    press(window, "enter", cx);
    wait_for(window, cx, |cx| {
        (film.read(cx).extent() == Extent::Inside).then_some(())
    });
    assert_eq!(cx.update(|cx| in_tab(&shell, cx)), Some(film.clone()));
    assert_eq!(tabs(&shell, cx).0.len(), 2);
    assert!(plays(&film, cx));
}

/// The one in the sidebar of the folder on screen.
fn beside(shell: &Entity<Shell>, cx: &App) -> Option<Entity<PlayerView>> {
    let files = shell.read(cx).files.read(cx);
    let film = files
        .aside(cx)?
        .read(cx)
        .reader()
        .read(cx)
        .film()
        .cloned()?;
    film.read(cx).is_settled().then_some(film)
}

#[gpui_kit::test]
async fn a_film_from_the_sidebar_goes_on_in_the_corner_or_a_tab(cx: &mut TestAppContext) {
    let tree = Tree::new(FILES);
    let (window, shell) = open_cinema(&tree, cx).await;
    press(window, "home", cx);
    let film = wait_for(window, cx, |cx| beside(&shell, cx));
    let ask = |extent, film: &Entity<PlayerView>, cx: &mut TestAppContext| {
        film.update(cx, |film, cx| film.want(extent, cx));
        cx.run_until_parked();
    };
    ask(Extent::Small, &film, cx);
    assert_eq!(extent(&film, cx), Extent::Small);
    assert_eq!(tabs(&shell, cx).0.len(), 2);
    wait_for_label(window, "This file is open in a tab", cx);
    assert!(cx.update(|cx| beside(&shell, cx)).is_none());

    // A song that is opened goes on, and does not begin anew.
    press(window, "end", cx);
    let song = wait_for(window, cx, |cx| beside(&shell, cx));
    press(window, "enter", cx);
    assert_eq!(wait_for(window, cx, |cx| in_tab(&shell, cx)), song);
    wait_for(window, cx, |cx| song.read(cx).is_playing().then_some(()));
}

#[gpui_kit::test]
async fn closing_either_ends_the_film(cx: &mut TestAppContext) {
    let tree = Tree::new(FILES);
    let (window, shell, film) = playing(&tree, cx).await;
    press(window, "i", cx);
    wait_for_label(window, "Small player", cx);
    click(window, "Close the film", cx);
    assert_eq!(tabs(&shell, cx).0.len(), 1);
    assert!(!plays(&film, cx));

    drop(film);
    press(window, "home enter", cx);
    let film = wait_for(window, cx, |cx| in_tab(&shell, cx));
    let film_is_there = film.downgrade();
    drop(film);
    press(window, "i", cx);
    wait_for_label(window, "Small player", cx);
    press(window, "ctrl-w", cx);
    // One frame is enough for the card and the film to go.
    let is_drawn = cx.update_window(window, |_, window, cx| {
        window.draw(cx).clear(cx);
        window.try_find_by_label("Small player").is_some()
    });
    assert!(!is_drawn.unwrap());
    assert_eq!(tabs(&shell, cx).0.len(), 1);
    assert!(film_is_there.upgrade().is_none());
}

#[gpui_kit::test]
async fn closing_the_only_tab_leaves_the_window(cx: &mut TestAppContext) {
    onyx_player::testing::make_up();
    let tree = Tree::new(FILES);
    let path = AbsPath::parse(tree.at("a.mp4")).unwrap();
    let last = Workspace::new(TabContent::Played(path));
    let (window, shell) = open_with(tree.path(), last, cx).await;
    wait_for(window, cx, |cx| in_tab(&shell, cx));
    press(window, "tab", cx);
    cx.update_window(window, |_, window, cx| {
        let film = in_tab(&shell, cx).unwrap();
        film.update(cx, |film, cx| film.focus(window, cx));
    })
    .unwrap();
    press(window, "i", cx);
    wait_for_label(window, "Small player", cx);
    click(window, "Close the film", cx);
    wait_for_status(&shell, "3 items", cx);
    assert_eq!(tabs(&shell, cx).0.len(), 1);
}

#[gpui_kit::test]
async fn another_film_takes_the_corner(cx: &mut TestAppContext) {
    let tree = Tree::new(FILES);
    let (window, shell, film) = playing(&tree, cx).await;
    press(window, "i ctrl-tab end enter", cx);
    let song = wait_for(window, cx, |cx| in_tab(&shell, cx).filter(|it| *it != film));
    wait_for(window, cx, |cx| song.read(cx).is_playing().then_some(()));
    // Only one is heard.
    assert!(!plays(&film, cx));
    press(window, "i", cx);
    assert_eq!(extent(&song, cx), Extent::Small);
    assert_eq!(extent(&film, cx), Extent::Inside);
    assert_eq!(tabs(&shell, cx).0.len(), 3);
}

#[gpui_kit::test]
async fn the_card_is_put_anywhere(cx: &mut TestAppContext) {
    let tree = Tree::new(FILES);
    let (window, _, _) = playing(&tree, cx).await;
    press(window, "i", cx);
    wait_for_label(window, "Small player", cx);
    let mut hand = VisualTestContext::from_window(window, cx);
    let place = |hand: &mut VisualTestContext| -> Bounds<Pixels> {
        hand.update(|window, cx| {
            window.draw(cx).clear(cx);
            window.find_by_label("Small player").bounds()
        })
    };
    let before = place(&mut hand);
    let position = before.origin + point(px(60.0), px(14.0));
    let button = MouseButton::Left;
    hand.simulate_event(MouseDownEvent {
        position,
        button,
        click_count: 1,
        ..MouseDownEvent::default()
    });
    // Anywhere, also over the sidebar, and it stays under the hand.
    hand.simulate_event(MouseMoveEvent {
        position: position + point(px(9.0), px(0.0)),
        pressed_button: Some(button),
        ..MouseMoveEvent::default()
    });
    for end in [point(px(420.0), px(300.0)), point(px(100.0), px(200.0))] {
        hand.simulate_event(MouseMoveEvent {
            position: end,
            pressed_button: Some(button),
            ..MouseMoveEvent::default()
        });
        let away = place(&mut hand).origin - (end - point(px(60.0), px(14.0)));
        assert!(away.x.abs() < px(2.0) && away.y.abs() < px(2.0), "{away:?}");
    }
    let end = point(px(100.0), px(200.0));
    let there = place(&mut hand);
    hand.simulate_event(MouseUpEvent {
        position: end,
        button,
        click_count: 1,
        ..MouseUpEvent::default()
    });
    cx.executor().advance_clock(Duration::from_secs(1));
    assert_eq!(place(&mut hand), there);
}

#[gpui_kit::test]
async fn a_film_can_go_to_the_corner_by_itself(cx: &mut TestAppContext) {
    let tree = Tree::new(FILES);
    let (window, _, film) = playing(&tree, cx).await;
    cx.update(|cx| onyx_ui::change_settings::<onyx_player::Habits>(cx, |it| it.shrinks = true));
    press(window, "ctrl-tab", cx);
    assert_eq!(extent(&film, cx), Extent::Small);
    assert!(plays(&film, cx));
    press(window, "ctrl-tab", cx);
    assert_eq!(extent(&film, cx), Extent::Inside);
}
