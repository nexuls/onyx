//! Tests of a host whose guests draw. Asha has the line 1 and Ben the line 2.

use std::time::Duration;

use onyx_talk::{FromGuest, GuestName, Pass, Place, Scene, Tint, VERSION, View};

use super::*;
use crate::Drawn;

struct Room {
    host: Host,
    now: Instant,
}

fn view(slide: u32) -> View {
    View::new(1, slide, 9, Scene::Slide).unwrap()
}

fn dot() -> Mark {
    Mark::Stroke {
        points: vec![Place(1, 1)],
        tint: Tint::Red,
        width: 300,
    }
}

fn pass(number: u8) -> Pass {
    Pass::new([number; 16])
}

/// What a line was told of drawings, with the numbers.
fn told(orders: &[Order], to: u64) -> Vec<(u32, Change)> {
    let told = orders.iter().filter_map(|it| {
        let Order::Tell(line, FromHost::Drawn { number, change }) = it else {
            return None;
        };
        (*line == Line(to)).then(|| (*number, change.clone()))
    });
    told.collect()
}

impl Room {
    /// Asha has control.
    fn new() -> Self {
        let now = Instant::now();
        let name = crate::HostName::default().into();
        let mut host = Host::new(view(0), name, now);
        for (number, name) in [(1, "Asha"), (2, "Ben")] {
            let name = GuestName::parse(name).unwrap();
            let version = VERSION;
            host.hear(Line(number), FromGuest::Join { version, name }, now);
        }
        for number in [1, 2] {
            host.admit(GuestId(number.into()), pass(number), now);
        }
        host.hand_control(Some(GuestId(1)), now);
        Self { host, now }
    }

    fn touch(&mut self, line: u64, number: u32, seen: u32) -> Vec<Order> {
        let touch = Touch::Undo;
        let message = FromGuest::Touch {
            number,
            seen,
            touch,
        };
        self.host.hear(Line(line), message, self.now)
    }
}

#[test]
fn only_the_guest_with_control_draws_and_only_what_they_see() {
    let mut room = Room::new();
    let done = [Order::Touch(Touch::Undo)];
    assert_eq!(room.touch(1, 1, 1), done);
    assert_eq!(room.touch(1, 1, 1), [], "it came twice");
    assert_eq!(room.touch(2, 1, 1), [], "without control");
    assert_eq!(room.touch(3, 1, 1), [], "nobody");
    // The speaker goes on, and what was on its way was meant for the slide before.
    room.host.moving();
    assert_eq!(room.touch(1, 2, 1), []);
    let now = room.now;
    room.host.shown(view(1), Drawn::Yes, now);
    assert_eq!(room.touch(1, 3, 1), []);
    assert_eq!(room.touch(1, 4, 2), done);
}

#[test]
fn a_hand_goes_with_its_guest() {
    let rests = |orders: &[Order]| orders.iter().filter(|it| **it == Order::Rest).count();
    let mut room = Room::new();
    let now = room.now;
    assert_eq!(
        rests(&room.host.hand_control(None, now)),
        0,
        "none was there"
    );
    room.host.hand_control(Some(GuestId(1)), now);
    room.touch(1, 1, 1);
    assert_eq!(rests(&room.host.hand_control(Some(GuestId(2)), now)), 1);
    room.touch(2, 1, 1);
    assert_eq!(rests(&room.host.lost(Line(2), now)), 1);
    assert_eq!(rests(&room.host.tick(now + Duration::from_secs(60))), 0);
}

#[test]
fn everybody_is_told_and_who_comes_later_as_well() {
    let mut room = Room::new();
    let orders = room.host.draw(4, vec![dot()]);
    assert_eq!((told(&orders, 1).len(), told(&orders, 2).len()), (1, 1));
    assert_eq!(
        told(&orders, 1)[0].0,
        2,
        "the first one was for an empty board"
    );
    assert_eq!(room.host.draw(4, vec![dot()]), []);
    let dots = Dots {
        slide: 4,
        speaker: Some(Place(5, 5)),
        guest: None,
    };
    assert_eq!(told(&room.host.point(dots), 2).len(), 1);
    assert_eq!(room.host.point(dots), []);

    // Whoever comes back has lost nothing but time.
    let version = VERSION;
    let back = FromGuest::Return {
        version,
        pass: pass(2),
    };
    let orders = room.host.hear(Line(7), back, room.now);
    let all = told(&orders, 7);
    let numbers: Vec<_> = all.iter().map(|it| it.0).collect();
    assert_eq!((numbers, &all[0].1), (vec![4, 5, 6], &Change::Blank));
    assert_eq!(told(&orders, 1), []);

    // The same for the asking, but not each time.
    let ask = |room: &mut Room| room.host.hear(Line(7), FromGuest::AskForDrawings, room.now);
    assert_eq!(told(&ask(&mut room), 7).len(), 3);
    assert_eq!(ask(&mut room), []);
}
