//! Tests with a real bus, which has to be installed.

use super::*;
use crate::private_bus::PrivateBus;

fn arrival(path: &str) -> Arrival {
    let path = AbsPath::parse(path).unwrap();
    Arrival {
        places: vec![Destination::Inside(path.clone()), Destination::Beside(path)],
        token: Some("token".into()),
    }
}

#[test]
#[ignore = "needs dbus-daemon"]
fn a_second_start_hands_over_and_the_next_one_after_the_end_is_first() {
    let bus = PrivateBus::start();
    let Meeting::First(reception) = meet(Arrival::default(), bus.door()) else {
        panic!("somebody else was there");
    };
    let door = bus.door();
    let second = thread::spawn(move || meet(arrival("/a b/ä"), door));
    let heard = reception.arrivals().recv_blocking().unwrap();
    assert_eq!(heard.take(), arrival("/a b/ä"));
    assert!(matches!(second.join().unwrap(), Meeting::PassedOn));

    // This one comes while the first is ending: it is heard, but nobody takes it.
    let door = bus.door();
    let third = thread::spawn(move || meet(arrival("/b"), door));
    let heard = reception.arrivals().recv_blocking().unwrap();
    drop(reception);
    drop(heard);
    assert!(matches!(third.join().unwrap(), Meeting::First(_)));
}
