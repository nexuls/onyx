//! A talk over a bad network, to test host and guests together: messages are late, lost,
//! doubled and in the wrong order, connections break, and everybody presses buttons
//! meanwhile. Whatever happens, the promises in the header of the crate hold, and in the end
//! all see the same.

use std::time::Duration;

use onyx_talk::TalkState;
use proptest::prelude::*;

use self::world::World;
use crate::{Guest, Stage, Waiting};

mod dice;
mod play;
mod world;

const STEP: Duration = Duration::from_millis(50);
/// Slides of the talk.
const COUNT: u32 = 9;

fn state(guest: &Guest) -> Option<&TalkState> {
    match guest.stage() {
        Stage::In(seat) | Stage::Returning(seat) => seat.state(),
        Stage::Knocking | Stage::AtDoor | Stage::Out(_) => None,
    }
}

/// How many acts were done.
fn give_a_talk(seed: u64) -> usize {
    let mut world = World::new(seed);
    for _ in 0..1500 {
        world.step();
    }
    // The network is good again, and nobody presses anything.
    world.is_bad = false;
    for _ in 0..600 {
        world.step();
    }
    let last = *world.history.last().unwrap();
    for seat in &world.seats {
        if let Stage::In(place) = seat.guest.stage() {
            assert_eq!(place.state().unwrap().shown().view, last);
            assert_eq!(place.state().unwrap().control(), world.host.control());
            assert_eq!(place.waiting(world.now), Waiting::No);
        } else {
            let is_out = matches!(seat.guest.stage(), Stage::Out(_) | Stage::AtDoor);
            assert!(is_out, "{:?}", seat.guest.stage());
        }
    }
    world.done.len()
}

#[test]
fn guests_do_get_to_act() {
    // Otherwise the test below would prove nothing.
    let done: usize = (1..=20).map(|seed| give_a_talk(seed * 7919)).sum();
    assert!(done > 100, "only {done}");
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(200))]

    #[test]
    fn a_bad_network_breaks_no_promise(seed in any::<u64>()) {
        give_a_talk(seed);
    }
}
