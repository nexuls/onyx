//! Tests of going on to the other files, and of the end.

use onyx_player::now_playing::AtEnd;
use onyx_player::{Speed, Way};

use super::*;
use crate::habits;

/// A film between two others.
async fn open_middle(start: Start, cx: &mut TestAppContext) -> Cinema {
    let tree = Tree::new(&[]);
    for name in ["a.mp4", "film.mp4", "z.mp4"] {
        tree.write(name, FILM);
    }
    let mut film = open_in(tree, start, cx).await;
    film.view.update(cx, PlayerView::walk_through_folder);
    film.wait(|view| view.beside(Way::On).is_some());
    film
}

fn is_file(name: &'static str) -> impl Fn(&PlayerView) -> bool {
    move |view| view.path().as_path().ends_with(name) && is_playing(view)
}

#[gpui_kit::test]
async fn keys_and_buttons_go_through_the_folder(cx: &mut TestAppContext) {
    let mut film = open_middle(Start::WhenAsked, cx).await;
    let mut events = cx.events::<PlayerEvent, _>(&film.view);
    film.press("> shift-n");
    film.wait(is_file("z.mp4"));
    assert_eq!(events.try_recv().ok(), Some(PlayerEvent::FileChanged));
    // Whoever listens faster wants the next one as well.
    assert!(film.ask(Player::speed) > Speed::NORMAL);
    film.wait(|view| view.beside(Way::Back).is_some());
    assert!(
        film.view
            .read_with(&film.hand, |view, _| view.beside(Way::On).is_none())
    );
    // There is nothing behind it.
    film.press("shift-n");
    film.hand.run_until_parked();
    let back = film.bounds_of("Previous file").center();
    film.click(back, 1);
    film.wait(is_file("film.mp4"));
    film.press("shift-p");
    film.wait(is_file("a.mp4"));
}

#[gpui_kit::test]
async fn at_the_end_it_does_what_was_chosen(cx: &mut TestAppContext) {
    let mut film = open_middle(Start::AtOnce, cx).await;
    film.wait(is_playing);
    film.press("end");
    film.wait(|view| view.player().is_some_and(|it| it.state() == State::Ended));

    let view = film.view.clone();
    view.update(&mut film.hand, |view, cx| view.turn_end(AtEnd::Repeat, cx));
    film.press("k end");
    film.wait(|view| {
        let player = view.player().unwrap();
        player.state() == State::Playing && player.place() < Duration::from_secs(9)
    });
    assert!(
        film.view
            .read_with(&film.hand, |view, _| is_file("film.mp4")(view))
    );

    view.update(&mut film.hand, |view, cx| view.turn_end(AtEnd::Next, cx));
    film.press("end");
    film.wait(is_file("z.mp4"));
    view.update(&mut film.hand, |view, cx| view.turn_end(AtEnd::Next, cx));
    assert_eq!(film.hand.read(habits::at_end), AtEnd::Stop);
}
