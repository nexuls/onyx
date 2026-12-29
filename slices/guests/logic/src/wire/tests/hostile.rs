//! Somebody who has the code and means no good. Whatever they send, the talk goes on for all
//! others.

use onyx_talk::LONGEST_FRAME;
use proptest::prelude::*;
use proptest::strategy::ValueTree;
use proptest::test_runner::{Config, RngAlgorithm, TestRng, TestRunner};

use super::*;
use crate::anything::words;

/// A frame that is good, broken, or something in between.
fn frame() -> impl Strategy<Value = Vec<u8>> {
    let good = words().prop_map(|it| Frame::Words(&it.write()).write());
    let broken = (good.clone(), any::<proptest::sample::Index>(), any::<u8>());
    prop_oneof![
        good,
        broken.prop_map(|(mut data, at, byte)| {
            let at = at.index(data.len());
            data[at] = byte;
            data
        }),
        (0..8_u8, proptest::collection::vec(any::<u8>(), 0..200)).prop_map(|(kind, mut data)| {
            data.insert(0, kind);
            data
        }),
        // A message that has no end, and one that goes deep.
        (0..6_u8).prop_map(|kind| vec![kind; LONGEST_FRAME + 1]),
        Just([&[0], "[".repeat(4000).as_bytes()].concat()),
    ]
}

/// The same frames each time, so that a fault can be found again.
fn runner() -> TestRunner {
    let seed = TestRng::deterministic_rng(RngAlgorithm::ChaCha);
    TestRunner::new_with_rng(Config::default(), seed)
}

#[test]
fn the_talk_goes_on_whatever_a_guest_sends() {
    let stage = stage();
    let mut call = stage.accept();
    let mut honest = call.greet(&stage.keys);
    let mut runner = runner();
    for guest in 100..500 {
        call.guest = guest;
        let mut hostile = call.greet(&stage.keys);
        for _ in 0..5 {
            let frame = frame().new_tree(&mut runner).unwrap().current();
            // They may have been sent away already.
            call.send(guest, &hostile.sealer.seal(&frame));
        }
        // Or what they send is not sealed at all.
        call.send(guest, &[7; 100]);
        while call.read() != (guest, Vec::new()) {}
    }
    call.guest = GUEST;
    call.say(&mut honest, &Frame::Words(&join().write()));
    let mut lost = 0;
    let line = loop {
        match stage.next() {
            Heard::Said(line, words) if words == join() && line == crate::Line(1) => break line,
            Heard::Lost(_) => lost += 1,
            Heard::Said(..)
            | Heard::Met
            | Heard::Away(_)
            | Heard::Direct(_)
            | Heard::Measured(..) => {}
        }
    };
    assert_eq!(lost, 400, "all of them had to go");
    stage.wire.tell(line, FromHost::Wait);
    while call.read().0 != GUEST {}
    // And there is room for somebody new.
    call.guest = GUEST + 1;
    let mut late = call.greet(&stage.keys);
    call.say(&mut late, &Frame::Words(&join().write()));
    assert!(matches!(stage.next(), Heard::Said(_, words) if words == join()));
}

/// More than there can be, all at the door.
#[test]
fn a_crowd_at_the_door_gets_no_room() {
    let stage = stage();
    let mut call = stage.accept();
    for guest in 1..=60 {
        call.guest = guest;
        call.greet(&stage.keys);
    }
    call.send(61, Greeting::new().public());
    assert_eq!(call.read(), (61, Vec::new()));
}

#[test]
fn a_flood_ends_the_connection() {
    let stage = stage();
    let mut call = stage.accept();
    let mut guest = call.greet(&stage.keys);
    for _ in 0..200 {
        call.say(&mut guest, &Frame::Words(&join().write()));
    }
    let mut said = 0;
    while let Heard::Said(..) = stage.next() {
        said += 1;
    }
    assert!((60..200).contains(&said), "{said}");
}
