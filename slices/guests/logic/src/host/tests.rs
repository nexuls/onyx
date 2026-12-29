//! Tests of the host with three guests, each on a line with the number of the guest.

use onyx_talk::{FromGuest, GuestName, Pass, Sorry, VERSION};

use super::*;

mod hostile;
mod people;

struct Room {
    host: Host,
    now: Instant,
}

fn view(slide: u32) -> View {
    View::new(1, slide, 44, Scene::Slide).unwrap()
}

fn act(number: u32, seen: u32, action: Action) -> FromGuest {
    FromGuest::Act(Act {
        number,
        seen,
        action,
    })
}

fn pass(number: u32) -> Pass {
    Pass::new([u8::try_from(number).unwrap(); 16])
}

impl Room {
    /// The speaker is at slide 11, counted from 0.
    fn new() -> Self {
        let (now, name) = (Instant::now(), crate::HostName::default());
        let host = Host::new(view(11), name.into(), now);
        Self { host, now }
    }

    /// With three guests who were let in.
    fn full() -> Self {
        let mut room = Self::new();
        for (number, name) in [(1, "Asha"), (2, "Ben"), (3, "Asha")] {
            room.join(number.into(), name);
            room.host.admit(GuestId(number), pass(number), room.now);
        }
        room
    }

    fn hear(&mut self, line: u64, message: FromGuest) -> Vec<Order> {
        self.host.hear(Line(line), message, self.now)
    }

    fn join(&mut self, line: u64, name: &str) -> Vec<Order> {
        let (version, name) = (VERSION, GuestName::parse(name).unwrap());
        self.hear(line, FromGuest::Join { version, name })
    }

    fn give(&mut self, to: Option<u32>) {
        self.host.hand_control(to.map(GuestId), self.now);
    }

    fn shown(&mut self, slide: u32) -> Vec<Order> {
        self.host.shown(view(slide), Drawn::Yes, self.now)
    }

    fn later(&mut self, seconds: u64) -> Vec<Order> {
        self.now += Duration::from_secs(seconds);
        self.host.tick(self.now)
    }
}

/// What became of an act, if anybody was told.
fn outcome(orders: &[Order]) -> Option<Outcome> {
    orders.iter().find_map(|order| {
        let Order::Tell(_, FromHost::Answer { outcome, .. }) = order else {
            return None;
        };
        Some(*outcome)
    })
}

fn why(orders: &[Order]) -> Option<Sorry> {
    let Order::Tell(_, FromHost::Sorry { why }) = orders.first()? else {
        return None;
    };
    Some(*why)
}

#[test]
fn nobody_is_in_before_the_speaker_says_so() {
    let mut room = Room::new();
    assert_eq!(room.join(1, "Asha"), [Order::Tell(Line(1), FromHost::Wait)]);
    // At the door they can neither act nor ask, nor do they hear anything of the talk.
    assert_eq!(room.hear(1, act(1, 1, Action::Next)), []);
    assert_eq!(room.hear(1, FromGuest::AskForControl), []);
    room.give(Some(1));
    assert_eq!((room.host.control(), room.shown(12)), (None, vec![]));
    let orders = room.host.admit(GuestId(1), pass(1), room.now);
    let is_state = |it: &Order| matches!(it, Order::Tell(Line(1), FromHost::State(_)));
    assert!(orders.len() == 3 && is_state(&orders[2]), "{orders:?}");
}

#[test]
fn the_audience_sees_it_first() {
    let mut room = Room::full();
    room.give(Some(1));
    // Nobody hears anything yet.
    assert_eq!(
        room.hear(1, act(1, 1, Action::Next)),
        [Order::Show(view(12))]
    );
    let orders = room.shown(12);
    assert_eq!((orders.len(), outcome(&orders)), (4, Some(Outcome::Done)));
    let deed = room.host.last().unwrap();
    assert_eq!((deed.who.as_str(), deed.action), ("Asha", Action::Next));
}

#[test]
fn only_the_one_with_control_acts() {
    let mut room = Room::full();
    room.give(Some(1));
    room.give(Some(2));
    let orders = room.hear(1, act(1, 1, Action::Next));
    assert_eq!(outcome(&orders), Some(Outcome::NotYours));
    room.give(None);
    let orders = room.hear(2, act(1, 1, Action::Next));
    assert_eq!(outcome(&orders), Some(Outcome::NotYours));
}

#[test]
fn a_late_next_does_nothing() {
    let mut room = Room::full();
    room.give(Some(1));
    // The speaker has gone on. It is late before that is drawn, and after it.
    room.host.moving();
    let orders = room.hear(1, act(1, 1, Action::Next));
    assert_eq!(outcome(&orders), Some(Outcome::Late));
    room.shown(12);
    let orders = room.hear(1, act(2, 1, Action::Next));
    assert_eq!(outcome(&orders), Some(Outcome::Late));
    // Also if the same slide is on again.
    room.host.moving();
    room.shown(11);
    let orders = room.hear(1, act(3, 1, Action::Next));
    assert_eq!(outcome(&orders), Some(Outcome::Late));
    let orders = room.hear(1, act(4, 3, Action::Next));
    assert_eq!(orders, [Order::Show(view(12))]);
}

#[test]
fn an_act_that_comes_again_is_done_once() {
    let mut room = Room::full();
    room.give(Some(1));
    let next = || act(1, 1, Action::Next);
    room.hear(1, next());
    assert_eq!(room.hear(1, next()), []);
    room.shown(12);
    // The answer was lost, so it is given again.
    assert_eq!(outcome(&room.hear(1, next())), Some(Outcome::Done));
    room.hear(1, act(2, 2, Action::Last));
    assert_eq!(room.hear(1, next()), []);
}

#[test]
fn every_action_has_its_place() {
    let black = |slide| View::new(1, slide, 44, Scene::Black).unwrap();
    for (from, action, to) in [
        (view(11), Action::Back, Some(view(10))),
        (view(0), Action::Back, Some(view(0))),
        (view(43), Action::Next, Some(view(43))),
        (view(11), Action::First, Some(view(0))),
        (view(11), Action::Last, Some(view(43))),
        (view(11), Action::GoTo(43), Some(view(43))),
        (view(11), Action::GoTo(44), None),
        (view(11), Action::Black, Some(black(11))),
        (black(11), Action::Slide, Some(view(11))),
        (black(11), Action::Next, Some(view(12))),
    ] {
        assert_eq!(target(from, action), to, "{action:?}");
    }
}

#[test]
fn a_slide_that_cannot_be_drawn_is_told() {
    let mut room = Room::full();
    room.give(Some(1));
    room.hear(1, act(1, 1, Action::Next));
    let orders = room.host.shown(view(12), Drawn::Failed, room.now);
    assert_eq!(outcome(&orders), Some(Outcome::NotDrawn));
}

#[test]
fn who_asks_for_control_is_seen_until_they_have_it() {
    let mut room = Room::full();
    assert_eq!(room.hear(2, FromGuest::AskForControl).len(), 3);
    assert_eq!(room.hear(2, FromGuest::AskForControl), []);
    assert!(room.host.people()[1].asks());
    room.give(Some(2));
    assert!(!room.host.people()[1].asks());
}

#[test]
fn the_time_goes_on_between_states() {
    let mut room = Room::full();
    room.host.time(Duration::from_secs(60), true, room.now);
    let passed = |orders: &[Order]| {
        let Order::Tell(_, FromHost::State(state)) = &orders[0] else {
            unreachable!("{orders:?}");
        };
        state.time().passed
    };
    assert_eq!(passed(&room.later(5)), 65_000);
    room.host.time(Duration::from_secs(70), false, room.now);
    assert_eq!(passed(&room.later(5)), 70_000);
    assert_eq!(room.host.end().len(), 6);
}
