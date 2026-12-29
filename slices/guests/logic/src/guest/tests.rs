//! Tests of a guest who hears what a host might say.

use onyx_talk::{Listed, Presence, Scene, Shown, Sorry, Time, View};

use super::*;
use crate::visit::AGAIN;

const YOU: GuestId = GuestId(7);

pub(super) fn state(number: u32, slide: u32, control: Option<GuestId>) -> FromHost {
    let shown = Shown {
        number: slide,
        view: View::new(1, slide, 44, Scene::Slide).unwrap(),
    };
    let time = Time {
        passed: 60_000,
        is_running: true,
    };
    let you = Listed {
        id: YOU,
        name: GuestName::parse("Asha").unwrap(),
        presence: Presence::Here,
        asks: false,
    };
    let host = GuestName::parse("Host").unwrap();
    FromHost::State(TalkState::new(number, shown, time, host, vec![you], control, None).unwrap())
}

fn welcome() -> FromHost {
    FromHost::Welcome {
        you: YOU,
        pass: Pass::new([1; 16]),
        acts: 4,
    }
}

/// One who is in, and has control.
pub(super) fn inside(now: Instant) -> Guest {
    let (mut guest, _) = Guest::join(GuestName::parse("Asha").unwrap(), now);
    guest.hear(FromHost::Wait, now);
    guest.hear(welcome(), now);
    guest.hear(state(1, 11, Some(YOU)), now);
    guest
}

pub(super) fn seat(guest: &Guest) -> &Seat {
    match guest.stage() {
        Stage::In(seat) | Stage::Returning(seat) => seat,
        other @ (Stage::Knocking | Stage::AtDoor | Stage::Out(_)) => unreachable!("{other:?}"),
    }
}

fn slide(guest: &Guest) -> u32 {
    seat(guest).state().unwrap().shown().view.slide()
}

#[test]
fn a_button_changes_nothing_but_the_waiting() {
    let now = Instant::now();
    let mut guest = inside(now);
    let act = Act {
        number: 5,
        seen: 11,
        action: Action::Next,
    };
    assert_eq!(guest.press(Action::Next, now), Some(FromGuest::Act(act)));
    assert_eq!(slide(&guest), 11);
    assert_eq!(seat(&guest).waiting(now), Waiting::Yes);
    let later = now + Duration::from_secs(2);
    assert_eq!(seat(&guest).waiting(later), Waiting::Long);
    // Pressed again it does nothing, and the first one is sent again as it was.
    assert_eq!(guest.press(Action::Next, later), None);
    assert_eq!(guest.tick(later), Some(FromGuest::Act(act)));
    guest.hear(state(2, 12, Some(YOU)), later);
    let outcome = Outcome::Done;
    guest.hear(FromHost::Answer { number: 5, outcome }, later);
    assert_eq!((slide(&guest), guest.tick(later + AGAIN)), (12, None));
}

#[test]
fn an_old_state_is_not_shown() {
    let now = Instant::now();
    let mut guest = inside(now);
    guest.hear(state(3, 13, Some(YOU)), now);
    guest.hear(state(2, 12, None), now);
    assert_eq!(slide(&guest), 13);
    assert!(seat(&guest).has_control());
}

#[test]
fn without_control_there_is_nothing_to_send() {
    let now = Instant::now();
    let mut guest = inside(now);
    guest.hear(state(2, 11, None), now);
    assert_eq!(guest.press(Action::Next, now), None);
}

#[test]
fn a_lost_connection_keeps_the_place() {
    let now = Instant::now();
    let mut guest = inside(now);
    guest.press(Action::Next, now);
    guest.lost();
    assert_eq!((slide(&guest), guest.press(Action::Back, now)), (11, None));
    let hello = guest.connected(now);
    assert!(matches!(hello, Some(FromGuest::Return { .. })));
    guest.hear(welcome(), now);
    // What has no answer yet is asked again.
    let later = now + AGAIN;
    assert!(matches!(guest.tick(later), Some(FromGuest::Act(_))));
}

#[test]
fn a_place_that_is_gone_is_asked_for_again() {
    let now = Instant::now();
    let mut guest = inside(now);
    guest.lost();
    let why = Sorry::Unknown;
    let answer = guest.hear(FromHost::Sorry { why }, now);
    assert!(matches!(answer, Some(FromGuest::Join { .. })));
    assert_eq!(guest.stage(), &Stage::Knocking);
    let why = Sorry::Refused;
    assert_eq!(guest.hear(FromHost::Sorry { why }, now), None);
    guest.lost();
    guest.hear(welcome(), now);
    assert_eq!(guest.stage(), &Stage::Out(why));
    assert_eq!(
        (guest.connected(now), guest.tick(now + LONG * 9)),
        (None, None)
    );
}

#[test]
fn the_time_goes_on_without_messages() {
    let now = Instant::now();
    let guest = inside(now);
    let later = now + Duration::from_secs(5);
    assert_eq!(seat(&guest).time(later), Some(Duration::from_secs(65)));
}

#[test]
fn a_wish_becomes_the_nearest_way() {
    let now = Instant::now();
    for (slide, scene, action) in [
        (12, Scene::Slide, Action::Next),
        (10, Scene::Slide, Action::Back),
        (0, Scene::Slide, Action::GoTo(0)),
        (11, Scene::White, Action::White),
    ] {
        let Some(FromGuest::Act(act)) = inside(now).want(slide, scene, now) else {
            panic!("they have control");
        };
        assert_eq!(act.action, action);
    }
    // It is on already.
    assert_eq!(inside(now).want(11, Scene::Slide, now), None);
}

/// Whoever presses again and again is not heard more often.
#[test]
fn a_signal_needs_no_control_but_a_rest() {
    let now = Instant::now();
    let mut guest = inside(now);
    guest.hear(state(2, 11, None), now);
    let words = || SignalWords::parse("Question").unwrap();
    let message = Some(FromGuest::Signal { words: words() });
    assert_eq!(guest.signal(words(), now), message);
    assert_eq!(guest.signal(words(), now + Duration::from_secs(3)), None);
    assert!(seat(&guest).rests(now));
    guest.lost();
    assert_eq!(guest.signal(words(), now + Duration::from_secs(5)), None);
    guest.hear(welcome(), now);
    assert_eq!(guest.signal(words(), now + Duration::from_secs(5)), message);
}
