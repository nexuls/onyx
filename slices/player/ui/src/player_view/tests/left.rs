//! Tests of going on where a film was left.

use onyx_player::Seen;
use onyx_player::now_playing::AtEnd;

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

#[gpui_kit::test]
async fn a_film_that_breaks_off_says_so_and_does_not_go_on_with_the_next(cx: &mut TestAppContext) {
    let tree = Tree::new(&[]);
    tree.write("film.mp4", &format!("{FILM}\ncut 51"));
    tree.write("z.mp4", FILM);
    let mut film = open_in(tree, Start::WhenAsked, cx).await;
    film.view.update(cx, PlayerView::walk_through_folder);
    let view = film.view.clone();
    view.update(&mut film.hand, |view, cx| view.turn_end(AtEnd::Next, cx));
    film.press("5 k");
    film.wait(|view| view.player().unwrap().state() == State::Cut);
    film.bounds_of("The file ends here. It is damaged, or not complete yet.");
    assert!(film.is_near(51.0));
    // So it goes on there, once the rest has come.
    assert!(seen(&film) >= Duration::from_secs(50));
    film.tree.write("film.mp4", FILM);
    let again = film.bounds_of("Try again").center();
    film.click(again, 1);
    film.wait(is_playing);
    assert!(film.view.read_with(&film.hand, |view, _| {
        view.path().as_path().ends_with("film.mp4")
    }));
    view.update(&mut film.hand, |view, cx| view.turn_end(AtEnd::Next, cx));
}
