//! Tests of going on where a film was left.

use onyx_player::Seen;

use super::*;

fn seen(cinema: &Cinema) -> Duration {
    let path = AbsPath::parse(cinema.tree.at("film.mp4")).unwrap();
    let whole = Some(Duration::from_secs(100));
    cinema.hand.read(|cx| {
        let seen = cx.try_global::<SeenFilms>();
        seen.map_or(Duration::ZERO, |seen| seen.0.at(&path, whole))
    })
}

#[gpui_kit::test]
async fn a_film_goes_on_where_it_was_left(cx: &mut TestAppContext) {
    let mut film = open(FILM, Start::WhenAsked, cx).await;
    film.press("5");
    assert_eq!(seen(&film), Duration::from_secs(50));
    // The next one that opens the file begins there, and shows that picture.
    let mut again = open_in(film.tree, Start::WhenAsked, cx).await;
    assert!(again.is_near(50.0), "at {}", again.seconds());

    again.press("home");
    assert_eq!(seen(&again), Duration::ZERO);
    let mut last = open_in(again.tree, Start::AtOnce, cx).await;
    assert!(last.seconds() < 5.0);
    // Onyx is closed while it plays, before the place was noted.
    last.wait(|view| view.player().unwrap().place() > Duration::from_millis(3100));
    last.hand.update(|_, cx| SeenFilms::now(cx));
    assert!(seen(&last) > Duration::from_secs(3));
    last.press("end");
    assert_eq!(seen(&last), Duration::ZERO);
}

#[gpui_kit::test]
async fn a_film_that_only_waits_says_nothing(cx: &mut TestAppContext) {
    let film = open(FILM, Start::WhenAsked, cx).await;
    let path = AbsPath::parse(film.tree.at("film.mp4")).unwrap();
    // The same film goes on elsewhere, while this one stands at its beginning.
    let mut elsewhere = Seen::default();
    let whole = Some(Duration::from_secs(100));
    elsewhere.note(&path, Duration::from_secs(30), whole);
    cx.update(|cx| cx.set_global(SeenFilms(elsewhere)));
    film.view
        .update(cx, |view, cx| view.note_after(Duration::ZERO, cx));
    assert_eq!(seen(&film), Duration::from_secs(30));
}
