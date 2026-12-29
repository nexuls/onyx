//! Who comes, goes and comes back, and what becomes of control then.

use super::*;
use crate::room::Door;

#[test]
fn control_waits_for_a_lost_connection() {
    let mut room = Room::full();
    room.give(Some(1));
    room.host.lost(Line(1), room.now);
    room.later(19);
    let version = VERSION;
    let back = |number| FromGuest::Return {
        version,
        pass: pass(number),
    };
    // They come back without being let in again, and with control.
    assert!(matches!(
        room.hear(9, back(1))[0],
        Order::Tell(
            Line(9),
            FromHost::Welcome {
                you: GuestId(1),
                ..
            }
        )
    ));
    assert_eq!(room.host.control(), Some(GuestId(1)));
    // The old connection dies without harm when the new one is there already.
    assert_eq!(room.hear(10, back(1))[0], Order::Close(Line(9)));
    assert_eq!(room.host.lost(Line(9), room.now), []);
    room.host.lost(Line(10), room.now);
    room.later(20);
    assert_eq!((room.host.control(), room.host.people().len()), (None, 3));
    room.later(600);
    assert_eq!(room.host.people().len(), 2);
    assert_eq!(why(&room.hear(11, back(1))), Some(Sorry::Unknown));
    // With the pass of somebody else, nobody gets two places.
    assert_eq!(why(&room.hear(2, back(3))), Some(Sorry::Unknown));
}

#[test]
fn whoever_goes_takes_no_control_along() {
    let mut room = Room::full();
    room.give(Some(1));
    let orders = room.host.remove(GuestId(1), room.now);
    assert_eq!(why(&orders), Some(Sorry::Removed));
    assert_eq!(room.host.control(), None);
    room.give(Some(2));
    room.hear(2, FromGuest::Leave);
    assert_eq!((room.host.control(), room.host.people().len()), (None, 1));
    // One who leaves while their act is being done is no trouble.
    room.give(Some(3));
    room.hear(3, act(1, 1, Action::Next));
    room.hear(3, FromGuest::Leave);
    assert_eq!(room.shown(12), []);
}

#[test]
fn the_door_can_be_closed_and_the_room_be_full() {
    let mut room = Room::new();
    room.host.set_door(Door::Closed);
    assert_eq!(why(&room.join(1, "Asha")), Some(Sorry::Closed));
    room.host.set_door(Door::Open);
    let name = GuestName::parse("Asha").unwrap();
    let other = FromGuest::Join { version: 9, name };
    let orders = room.hear(1, other);
    assert_eq!(why(&orders), Some(Sorry::OtherVersion(VERSION)));
    for number in 1..=20 {
        room.join(number.into(), "Asha");
        room.host.admit(GuestId(number), pass(number), room.now);
    }
    assert_eq!(why(&room.join(21, "Asha")), Some(Sorry::Full));
    let mut names: Vec<_> = room
        .host
        .people()
        .iter()
        .map(|it| it.name().as_str())
        .collect();
    assert_eq!(names[..3], ["Asha", "Asha 2", "Asha 3"]);
    names.dedup();
    assert_eq!(names.len(), 20);
}

#[test]
fn nobody_gets_the_name_of_the_speaker() {
    let mut room = Room::full();
    let rao = GuestName::parse("Rao").unwrap();
    assert_eq!(room.host.set_name(rao.clone(), room.now).len(), 3);
    assert_eq!(room.host.set_name(rao, room.now), []);
    room.join(4, "rao");
    assert_eq!(room.host.people()[3].name().as_str(), "rao 2");
}
