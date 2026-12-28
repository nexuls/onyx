//! Presses every key of the player.

use gpui_kit::{KeyUpEvent, Keystroke};
use onyx_player::{Loudness, Speed, State, Volume};

use super::*;
use crate::habits;

impl Cinema {
    fn release_space(&mut self) {
        self.hand.simulate_event(KeyUpEvent {
            keystroke: Keystroke::parse("space").unwrap(),
        });
    }
}

#[gpui_kit::test]
async fn keys_go_through_a_film(cx: &mut TestAppContext) {
    let mut film = open(FILM, Start::WhenAsked, cx).await;
    for (key, seconds) in [
        ("l", 10.0),
        ("right", 15.0),
        ("j", 5.0),
        ("left", 0.0),
        ("5", 50.0),
        ("ctrl-left", 40.0),
        ("0", 0.0),
        ("ctrl-right", 40.0),
        ("9", 90.0),
        ("home", 0.0),
    ] {
        film.press(key);
        assert!(film.is_near(seconds), "{key} led to {}", film.seconds());
    }
    film.wait(|view| !view.player().unwrap().is_moving());
    film.press(".");
    film.wait(|view| view.player().unwrap().place() > Duration::ZERO);
    film.press(",");
    film.wait(|view| view.player().unwrap().place() < Duration::from_millis(10));
    film.press("end");
    film.wait(|view| view.player().unwrap().place() > Duration::from_secs(99));
}

#[gpui_kit::test]
async fn keys_change_the_speed_and_the_loudness(cx: &mut TestAppContext) {
    let mut film = open(FILM, Start::WhenAsked, cx).await;
    let speed = |film: &Cinema| film.ask(|player| player.look().speed.factor());
    let mut speeds = Vec::new();
    for key in [">", ">", "<", "<", "<"] {
        film.press(key);
        speeds.push(speed(&film));
    }
    assert_eq!(speeds, [1.25, 1.5, 1.25, 1.0, 0.75]);
    film.hand.dispatch_action(actions::ChooseSpeed(0));
    assert_eq!(speed(&film), Speed::all().next().unwrap().factor());
    film.hand.dispatch_action(actions::ChooseTrack(1));
    assert_eq!(film.ask(Player::track), 1);

    let volume = |film: &Cinema| film.ask(|player| player.look().volume);
    film.press("m");
    assert!(volume(&film).is_silent());
    film.press("m");
    assert_eq!(volume(&film), Volume::default());
    film.press("down down up");
    let quieter = volume(&film);
    assert!(quieter.hundredths() < Volume::default().hundredths());
    // The next film is as loud as this one.
    let next = open(FILM, Start::WhenAsked, cx).await;
    assert_eq!(volume(&next), quieter);
    cx.update(|cx| habits::change(cx, |habits| habits.volume = Volume::default()));
}

#[gpui_kit::test]
async fn space_plays_when_let_go_and_hurries_when_held(cx: &mut TestAppContext) {
    let mut film = open(FILM, Start::WhenAsked, cx).await;
    film.press("space");
    assert!(film.is_state(State::Paused));
    film.release_space();
    film.wait(is_playing);

    film.press("space");
    film.wait(PlayerView::is_hurried);
    // A held key comes again and again.
    film.press("space space");
    assert_eq!(film.ask(Player::speed), Speed::TWICE);
    film.release_space();
    assert_eq!(film.ask(Player::speed), Speed::NORMAL);
    assert!(film.is_state(State::Playing));
}

#[gpui_kit::test]
async fn even_volume_does_not_interrupt_and_holds_for_the_next_film(cx: &mut TestAppContext) {
    let mut film = open(FILM, Start::AtOnce, cx).await;
    film.wait(is_playing);
    film.press("4");
    film.wait(|view| is_playing(view) && view.player().unwrap().place().as_secs() >= 40);
    film.hand.dispatch_action(actions::ToggleEven);
    assert_eq!(film.ask(Player::look).loudness, Loudness::Even);
    assert!(film.is_state(State::Playing) && film.is_near(40.0));

    let mut next = open(FILM, Start::WhenAsked, cx).await;
    assert_eq!(next.ask(Player::look).loudness, Loudness::Even);
    next.hand.dispatch_action(actions::ToggleEven);
    assert_eq!(next.ask(Player::look).loudness, Loudness::AsMade);
}

#[gpui_kit::test]
async fn stats_tell_what_the_film_costs(cx: &mut TestAppContext) {
    let mut film = open(FILM, Start::AtOnce, cx).await;
    film.hand.dispatch_action(actions::ToggleStats);
    let told = |view: &PlayerView, name: &str| {
        let lines = view.stats.as_ref()?.lines().iter();
        lines
            .clone()
            .find(|(it, _)| *it == name)
            .map(|(_, words)| words.clone())
    };
    film.wait(|view| {
        is_playing(view)
            && told(view, "Shown")
                .is_some_and(|it| it != "0 pictures a second" && !it.starts_with('…'))
    });
    film.view.read_with(&film.hand, |view, _| {
        assert_eq!(told(view, "Size").unwrap(), "64 × 36");
        assert!(
            told(view, "Picture")
                .unwrap()
                .ends_with("ms behind the sound")
        );
    });
    // A click on them is none on the film.
    let panel = film.bounds_of("Stats for nerds").center();
    film.click(panel, 1);
    assert!(film.view.read_with(&film.hand, |view, _| is_playing(view)));
    let close = film.bounds_of("Close the stats").center();
    film.click(close, 1);
    assert!(
        film.view
            .read_with(&film.hand, |view, _| view.stats.is_none())
    );
}
