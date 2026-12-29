//! Both networks at once, the one of a host and the one of a guest, with a meeting point that
//! is played in `room`.

use std::sync::OnceLock;
use std::time::{Duration, Instant};

use onyx_talk::{Action, Detail, GuestName, Mark, Outcome, Place, Scene, Sorry, Tint, Touch, View};

use self::room::{Wish, room};
use super::*;
use crate::guest::{Guest, Stage};
use crate::host::{Host, Order};
use crate::{Drawn, Heard, HostName, Wire, new_pass};

mod room;

fn code() -> Code {
    static CODE: OnceLock<Code> = OnceLock::new();
    CODE.get_or_init(|| Code::parse("7K4M-Q2XP-9TRD").unwrap())
        .clone()
}

/// A speaker who lets everybody in, gives them control, and shows what they want.
struct Speaker {
    wire: Wire,
    heard: async_channel::Receiver<Heard>,
    host: Host,
}

impl Speaker {
    fn begin(address: Address) -> Self {
        // Without a direct way, so that no test asks a server on the internet.
        let (wire, heard) = Wire::start(address, code(), Direct::Never).unwrap();
        let view = View::new(1, 0, 3, Scene::Slide).unwrap();
        let host = Host::new(view, HostName::default().into(), Instant::now());
        wire.begin(1, 3);
        for slide in 0..3 {
            wire.describe(slide, (16.0, 9.0), None);
            wire.picture(1, slide, Detail::Full, vec![7; 40_000]);
        }
        Self { wire, heard, host }
    }

    fn work(&mut self) {
        let now = Instant::now();
        while let Ok(heard) = self.heard.try_recv() {
            let orders = match heard {
                Heard::Said(line, words) => self.host.hear(line, words, now),
                Heard::Lost(line) => self.host.lost(line, now),
                Heard::Met | Heard::Away(_) | Heard::Direct(_) | Heard::Measured(..) => continue,
            };
            self.obey(orders);
            let waiting = self.host.people().iter().find(|it| !it.is_in());
            if let Some(id) = waiting.map(crate::Person::id) {
                let orders = self.host.admit(id, new_pass(), now);
                self.obey(orders);
                let orders = self.host.hand_control(Some(id), now);
                self.obey(orders);
            }
        }
    }

    fn obey(&mut self, orders: Vec<Order>) {
        for order in orders {
            match order {
                Order::Tell(line, words) => self.wire.tell(line, words),
                Order::Close(line) => self.wire.close(line),
                Order::Show(view) => {
                    let done = self.host.shown(view, Drawn::Yes, Instant::now());
                    self.obey(done);
                }
                Order::Touch(_) => {
                    let done = self.host.draw(0, vec![dot()]);
                    self.obey(done);
                }
                Order::Rest => {}
            }
        }
    }
}

struct Visitor {
    call: Call,
    told: async_channel::Receiver<Told>,
    guest: Guest,
    pictures: Vec<u32>,
    lost: Vec<Gone>,
}

impl Visitor {
    fn begin(address: Address) -> Self {
        let (call, told) = Call::start(address, code(), Direct::Never).unwrap();
        let name = GuestName::parse("Asha").unwrap();
        Self {
            call,
            told,
            guest: Guest::join(name, Instant::now()).0,
            pictures: Vec::new(),
            lost: Vec::new(),
        }
    }

    fn work(&mut self) {
        let now = Instant::now();
        while let Ok(told) = self.told.try_recv() {
            let answer = match told {
                Told::Connected => self.guest.connected(now),
                Told::Said(words) => self.guest.hear(words, now),
                Told::Lost(why) => {
                    self.lost.push(why);
                    self.guest.lost();
                    None
                }
                Told::Picture(it) => {
                    assert_eq!(it.data.len(), 40_000);
                    self.pictures.push(it.slide);
                    None
                }
                Told::Direct | Told::Measured(_) => None,
            };
            if let Some(answer) = answer {
                self.call.say(answer);
            }
        }
    }

    fn slide(&self) -> Option<u32> {
        let Stage::In(seat) = self.guest.stage() else {
            return None;
        };
        seat.state().map(|it| it.shown().view.slide())
    }
}

fn dot() -> Mark {
    Mark::Stroke {
        points: vec![Place(1, 1)],
        tint: Tint::Red,
        width: 300,
    }
}

/// Lets both work until something is true.
fn until(speaker: &mut Option<Speaker>, visitor: &mut Visitor, is_done: impl Fn(&Visitor) -> bool) {
    let end = Instant::now() + Duration::from_secs(20);
    while !is_done(visitor) {
        assert!(
            Instant::now() < end,
            "{:?} {:?}",
            visitor.guest,
            visitor.lost
        );
        if let Some(speaker) = speaker {
            speaker.work();
        }
        visitor.work();
        thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn a_guest_in_onyx_comes_acts_and_comes_back() {
    let room = room();
    let mut visitor = Visitor::begin(room.address.clone());
    // The speaker has not begun yet, or is offline.
    until(&mut None, &mut visitor, |it| it.lost == [Gone::Nobody]);
    let mut speaker = Some(Speaker::begin(room.address.clone()));
    until(&mut speaker, &mut visitor, |it| {
        it.slide() == Some(0) && it.pictures.len() == 3
    });
    let act = visitor.guest.press(Action::Next, Instant::now()).unwrap();
    visitor.call.say(act);
    until(&mut speaker, &mut visitor, |it| {
        let Stage::In(seat) = it.guest.stage() else {
            return false;
        };
        it.slide() == Some(1) && seat.outcome() == Some(Outcome::Done)
    });

    // Their hand draws at the speaker's, and what is drawn comes to them.
    visitor.guest.touch(Touch::Undo);
    for touch in visitor.guest.touches() {
        visitor.call.say(touch);
    }
    let sees_dot = |it: &Visitor| {
        let Stage::In(seat) = it.guest.stage() else {
            return false;
        };
        seat.board().is_some_and(|it| it.on(0).len() == 1)
    };
    until(&mut speaker, &mut visitor, sees_dot);

    // They come back as the same, and get the slides again on the new connection.
    visitor.lost.clear();
    room.wishes.send(Wish::CutGuests).unwrap();
    until(&mut speaker, &mut visitor, |it| it.lost == [Gone::Broken]);
    until(&mut speaker, &mut visitor, |it| {
        it.slide() == Some(1) && it.pictures.len() == 6 && sees_dot(it)
    });
    assert_eq!(speaker.as_ref().unwrap().host.people().len(), 1);

    let Speaker { wire, host, .. } = speaker.unwrap();
    for order in host.end() {
        if let Order::Tell(line, words) = order {
            wire.tell(line, words);
        }
    }
    drop(wire);
    until(&mut None, &mut visitor, |it| {
        *it.guest.stage() == Stage::Out(Sorry::Over)
    });
}

#[test]
fn the_last_word_gets_out() {
    let room = room();
    let mut speaker = Some(Speaker::begin(room.address.clone()));
    let mut visitor = Visitor::begin(room.address.clone());
    until(&mut speaker, &mut visitor, |it| it.slide().is_some());
    visitor.call.say(FromGuest::Leave);
    visitor.call.finish();
    let mut speaker = speaker.unwrap();
    let end = Instant::now() + Duration::from_secs(10);
    while !speaker.host.people().is_empty() {
        assert!(Instant::now() < end, "they have left");
        speaker.work();
        thread::sleep(Duration::from_millis(1));
    }
}
