//! [`World`]: the host, three guests, the screen of the audience, and the wires between them.
//! It checks the promises wherever one could be broken.

use std::collections::BTreeMap;
use std::time::Instant;

use onyx_talk::{Action, FromGuest, FromHost, GuestId, GuestName, Mark, Place, Scene, Tint, View};

use super::dice::Dice;
use super::{COUNT, STEP, state};
use crate::{Drawn, Guest, Host, HostName, Line, Order, Person};

pub(super) enum Packet {
    ToHost(Line, String),
    ToGuest(Line, String),
    /// The host has closed it.
    Closed(Line),
}

pub(super) struct Seat {
    pub(super) guest: Guest,
    /// `None` while there is no connection.
    pub(super) line: Option<Line>,
}

pub(super) struct World {
    pub(super) now: Instant,
    pub(super) dice: Dice,
    pub(super) is_bad: bool,
    pub(super) host: Host,
    pub(super) seats: Vec<Seat>,
    packets: Vec<(Instant, Packet)>,
    lines: u64,
    /// Where the talk stands, and when that is drawn.
    pub(super) on: View,
    pub(super) drawn_at: Option<Instant>,
    /// All that the audience has got to see, in this order.
    pub(super) history: Vec<View>,
    /// What a guest had before their eyes when they pressed a button.
    pub(super) pressed: BTreeMap<(GuestId, u32), (View, Action)>,
    pub(super) done: Vec<(GuestId, u32)>,
    /// How often a guest has drawn something.
    pub(super) touches: usize,
    /// What is on the slides now.
    pub(super) drawn: BTreeMap<u32, Vec<Mark>>,
}

impl World {
    pub(super) fn new(seed: u64) -> Self {
        let now = Instant::now();
        let on = View::new(1, 3, COUNT, Scene::Slide).unwrap();
        let mut world = Self {
            now,
            dice: Dice(seed | 1),
            is_bad: true,
            host: Host::new(on, HostName::default().into(), now),
            seats: Vec::new(),
            packets: Vec::new(),
            lines: 0,
            on,
            drawn_at: None,
            history: vec![on],
            pressed: BTreeMap::new(),
            done: Vec::new(),
            touches: 0,
            drawn: BTreeMap::new(),
        };
        for name in ["Asha", "Ben", "Chen"] {
            let (guest, hello) = Guest::join(GuestName::parse(name).unwrap(), now);
            let line = world.line();
            world.seats.push(Seat {
                guest,
                line: Some(line),
            });
            world.send(Packet::ToHost(line, hello.write()));
        }
        world
    }

    pub(super) fn line(&mut self) -> Line {
        self.lines += 1;
        Line(self.lines)
    }

    pub(super) fn send(&mut self, packet: Packet) {
        let is_word = !matches!(packet, Packet::Closed(_));
        if self.is_bad && is_word && self.dice.once_in(5) {
            return;
        }
        let most = if self.is_bad { 16 } else { 1 };
        let at = |dice: &mut Dice, now| now + STEP * u32::try_from(dice.below(most)).unwrap();
        if self.is_bad && self.dice.once_in(6) {
            let again = match &packet {
                Packet::ToHost(line, text) => Some(Packet::ToHost(*line, text.clone())),
                Packet::ToGuest(line, text) => Some(Packet::ToGuest(*line, text.clone())),
                Packet::Closed(_) => None,
            };
            let at = at(&mut self.dice, self.now);
            self.packets.extend(again.map(|it| (at, it)));
        }
        self.packets.push((at(&mut self.dice, self.now), packet));
    }

    pub(super) fn obey(&mut self, orders: Vec<Order>) {
        for order in orders {
            match order {
                Order::Tell(line, words) => self.send(Packet::ToGuest(line, words.write())),
                Order::Close(line) => self.send(Packet::Closed(line)),
                Order::Show(view) => self.go(view),
                Order::Touch(_) => self.draw(self.on.slide()),
                Order::Rest => {}
            }
        }
    }

    /// The talk leaves for another view, which takes a while to be drawn.
    pub(super) fn go(&mut self, view: View) {
        self.on = view;
        self.host.moving();
        let while_ = u32::try_from(self.dice.below(6)).unwrap();
        self.drawn_at = Some(self.now + STEP * while_);
    }

    pub(super) fn deliver(&mut self, packet: Packet) {
        match packet {
            Packet::ToHost(line, text) => {
                let message = FromGuest::read(&text).unwrap();
                let act = match &message {
                    FromGuest::Act(act) => Some(act.number),
                    FromGuest::Join { .. }
                    | FromGuest::Return { .. }
                    | FromGuest::AskForControl
                    | FromGuest::Signal { .. }
                    | FromGuest::Touch { .. }
                    | FromGuest::AskForDrawings
                    | FromGuest::Leave => None,
                };
                let orders = self.host.hear(line, message, self.now);
                if let Some(Order::Show(view)) = orders.first() {
                    self.check_act(line, act.unwrap(), *view);
                }
                if orders.iter().any(|it| matches!(it, Order::Touch(_))) {
                    self.check_touch(line);
                }
                self.obey(orders);
            }
            Packet::ToGuest(line, text) => {
                let now = self.now;
                let message = FromHost::read(&text).unwrap();
                let seat = self.seats.iter_mut().find(|it| it.line == Some(line));
                let answer = seat.and_then(|seat| seat.guest.hear(message, now));
                if let Some(answer) = answer {
                    self.send(Packet::ToHost(line, answer.write()));
                }
            }
            Packet::Closed(line) => self.cut(line),
        }
    }

    pub(super) fn cut(&mut self, line: Line) {
        if let Some(seat) = self.seats.iter_mut().find(|it| it.line == Some(line)) {
            seat.line = None;
            seat.guest.lost();
        }
    }

    /// The host is about to do what a guest wants.
    pub(super) fn check_act(&mut self, line: Line, number: u32, to: View) {
        let people = self.host.people();
        let who = people
            .iter()
            .find(|it| it.line() == Some(line))
            .unwrap()
            .id();
        assert_eq!(self.host.control(), Some(who), "without control");
        let (seen, action) = self.pressed[&(who, number)];
        assert_eq!(
            (self.on, self.drawn_at),
            (seen, None),
            "something else is on"
        );
        assert_eq!(self.history.last(), Some(&seen));
        if action == Action::Next {
            assert_eq!(to.slide(), (seen.slide() + 1).min(COUNT - 1));
        }
        assert!(!self.done.contains(&(who, number)), "done twice");
        self.done.push((who, number));
    }

    /// Somebody draws on the slide that the audience sees, and it has to be the right one.
    fn check_touch(&mut self, line: Line) {
        let people = self.host.people().iter();
        let mut who = people.filter(|it| it.line() == Some(line)).map(Person::id);
        assert_eq!(self.host.control(), who.next_back(), "without control");
        assert_eq!(self.drawn_at, None, "on another slide");
        self.touches += 1;
    }

    /// Something else is on a slide now, whoever has drawn it.
    pub(super) fn draw(&mut self, slide: u32) {
        let count = self.dice.below(6);
        let marks = (0..count).map(|_| Mark::Stroke {
            points: vec![Place(0, 0); usize::try_from(1 + self.dice.below(3)).unwrap()],
            tint: Tint::Red,
            width: 1,
        });
        let marks: Vec<_> = marks.collect();
        self.drawn.insert(slide, marks.clone());
        let orders = self.host.draw(slide, marks);
        self.obey(orders);
    }

    pub(super) fn step(&mut self) {
        self.now += STEP;
        let now = self.now;
        if self.drawn_at.is_some_and(|at| at <= now) {
            self.drawn_at = None;
            if self.history.last() != Some(&self.on) {
                self.history.push(self.on);
            }
            let orders = self.host.shown(self.on, Drawn::Yes, now);
            self.obey(orders);
        }
        let due: Vec<_> = self.packets.extract_if(.., |(at, _)| *at <= now).collect();
        for (_, packet) in due {
            self.deliver(packet);
        }
        if self.is_bad {
            self.host_acts();
        }
        for number in 0..self.seats.len() {
            self.guest_acts(number);
        }
        let orders = self.host.tick(now);
        self.obey(orders);
        for shown in self.seats.iter().filter_map(|it| state(&it.guest)) {
            let shown = shown.shown();
            let at = usize::try_from(shown.number).unwrap() - 1;
            assert_eq!(self.history.get(at), Some(&shown.view), "not seen yet");
        }
    }
}
