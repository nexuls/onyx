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

/// How many acts were done, and how often a guest has drawn.
fn give_a_talk(seed: u64) -> (usize, usize) {
    let mut world = World::new(seed);
    for _ in 0..1500 {
        world.step();
    }
    // The network is good again, and nobody presses anything.
    world.is_bad = false;
    for step in 0..600 {
        // Whoever has missed the last one learns of it with the next.
        if step % 100 == 0 {
            world.draw(0);
        }
        world.step();
    }
    let last = *world.history.last().unwrap();
    for seat in &world.seats {
        if let Stage::In(place) = seat.guest.stage() {
            assert_eq!(place.state().unwrap().shown().view, last);
            assert_eq!(place.state().unwrap().control(), world.host.control());
            assert_eq!(place.waiting(world.now), Waiting::No);
            let board = place.board().unwrap();
            for (slide, marks) in &world.drawn {
                let on: Vec<_> = board.on(*slide).iter().map(|it| (**it).clone()).collect();
                assert_eq!(&on, marks, "on slide {slide}");
            }
        } else {
            let is_out = matches!(seat.guest.stage(), Stage::Out(_) | Stage::AtDoor);
            assert!(is_out, "{:?}", seat.guest.stage());
        }
    }
    (world.done.len(), world.touches)
}

#[test]
fn guests_do_get_to_act() {
    // Otherwise the test below would prove nothing.
    let done = (1..=20).map(|seed| give_a_talk(seed * 7919));
    let (acts, touches) = done.fold((0, 0), |all, it| (all.0 + it.0, all.1 + it.1));
    assert!(acts > 100 && touches > 100, "only {acts} and {touches}");
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(200))]

    #[test]
    fn a_bad_network_breaks_no_promise(seed in any::<u64>()) {
        give_a_talk(seed);
    }
}
