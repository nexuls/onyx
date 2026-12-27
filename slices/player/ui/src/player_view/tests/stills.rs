//! Small pictures and covers.

use super::*;

#[gpui_kit::test]
async fn the_bar_shows_small_pictures(cx: &mut TestAppContext) {
    let mut film = open(FILM, Start::WhenAsked, cx).await;
    let bar = film.bounds_of("Place in the film");
    let count = |film: &Cinema| {
        film.view
            .read_with(&film.hand, |view, _| view.small.count())
    };
    assert_eq!(count(&film), 0);
    for x in [0.2, 0.2001, 0.8] {
        let at = point(bar.left() + bar.size.width * x, bar.center().y);
        film.hand
            .simulate_mouse_move(at, None, Modifiers::default());
        let wanted = if x < 0.5 { 1 } else { 2 };
        film.wait(|view| view.small.count() == wanted);
    }
}

#[gpui_kit::test]
async fn a_song_shows_its_cover(cx: &mut TestAppContext) {
    let mut song = open("seconds 9\nsound\ncover", Start::WhenAsked, cx).await;
    song.wait(|view| view.cover().is_some());
    let mut plain = open("seconds 9\nsound", Start::WhenAsked, cx).await;
    plain.draw();
    assert!(
        plain
            .view
            .read_with(&plain.hand, |view, _| view.cover().is_none())
    );
}
