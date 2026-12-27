//! Files that end before their film, that somebody still writes, and that shall be let go.

use super::*;

const WHOLE: &str = "seconds 20\npicture 16 16\nsound";

fn cut(second: f64) -> String {
    format!("{WHOLE}\ncut {second}")
}

#[test]
fn a_film_that_breaks_off_keeps_its_place_and_can_be_tried_again() {
    let mut trial = trial(&cut(4.0), 3);
    trial.player.play();
    trial.until(|it| it.state() == State::Cut);
    assert_eq!(trial.number(), 119);
    let place = trial.player.place().as_secs_f64();
    assert!((3.9..4.2).contains(&place), "{place}");
    assert!(!trial.player.is_moving());
    // Nothing has changed.
    trial.player.toggle();
    trial.until(|it| it.state() == State::Cut);
    // Meanwhile somebody has fetched the rest.
    trial.tree.write("a.mp4", WHOLE);
    trial.player.toggle();
    trial.until(|it| it.place().as_secs_f64() > place + 0.2);
    assert_eq!(trial.player.state(), State::Playing);
    assert!((-1.0..=2.5).contains(&trial.error()));
}

#[test]
fn a_place_behind_the_break_is_not_the_end() {
    let mut trial = trial(&cut(4.0), 9);
    trial.until(|it| it.state() == State::Cut);
    assert_eq!(trial.player.place(), Duration::from_secs(9));
    assert!(trial.player.picture().is_none());
    trial.player.seek(Duration::from_secs(1));
    trial.until(|it| it.picture().is_some());
    assert_eq!(trial.number(), 30);
}

#[test]
fn a_file_that_grows_is_followed() {
    // One knows its length, the other is a recording whose length nobody can know.
    for (before, after) in [
        (cut(4.0), format!("{WHOLE}\ncut 6.0000")),
        (
            "guessed\nseconds 4\npicture 16 16\nsound".to_owned(),
            "guessed\nseconds 6\npicture 16 16\nsound\n\n".to_owned(),
        ),
    ] {
        let mut trial = trial(&before, 3);
        trial.player.play();
        trial.until(|it| it.state() == State::Playing);
        trial.tree.write("a.mp4", &after);
        trial.until(|it| it.place() > Duration::from_millis(3900));
        trial.until(|it| it.state() == State::Waiting);
        trial.until(|it| it.place() > Duration::from_millis(4500));
        assert_eq!(trial.player.state(), State::Playing);
        assert!(trial.number() > 130);
    }
}

#[test]
fn a_file_that_was_let_go_is_opened_again_when_it_shall_go_on() {
    let mut trial = trial(WHOLE, 5);
    trial.player.play();
    trial.until(|it| it.place() > Duration::from_millis(5200));
    trial.player.let_go();
    let (place, number) = (trial.player.place(), trial.number());
    assert_eq!(trial.player.state(), State::Paused);
    // Another size does not open it.
    trial.player.set_size(Size::new(8, 8).unwrap());
    trial.run_for(30);
    assert!(trial.player.pictures.is_none() && trial.player.resized.is_none());
    assert_eq!((trial.player.place(), trial.number()), (place, number));
    // The drive is gone, and comes back.
    trial.tree.remove("a.mp4");
    trial.player.play();
    trial.until(|it| it.state() == State::Failed);
    trial.tree.write("a.mp4", WHOLE);
    trial.player.play();
    trial.until(|it| it.place().as_secs_f64() > place.as_secs_f64() + 0.1);
    assert!((-1.0..=2.5).contains(&trial.error()));
}
