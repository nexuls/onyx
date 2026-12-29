//! Coming and going: who may join, and who is still known after losing the connection.

use std::time::Instant;

use onyx_talk::{FromHost, GuestId, GuestName, MOST_GUESTS, Pass, Sorry, VERSION};

use super::people::Place;
use super::{Host, Line, Order, sorry};

/// So many can ask at the same time. More would hide the ones who are expected.
const MOST_AT_DOOR: usize = 20;

/// Whether anybody else can ask to join.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Door {
    /// With the code.
    Open,
    /// Only those who are in already can come back.
    Closed,
}

impl Host {
    /// Whether anybody else can ask to join.
    #[must_use]
    pub const fn door(&self) -> Door {
        self.door
    }

    /// Lets others ask, or not any more. Those who have asked already still wait.
    pub const fn set_door(&mut self, door: Door) {
        self.door = door;
    }

    pub(super) fn join(&mut self, line: Line, version: u16, name: &GuestName) -> Vec<Order> {
        // They ask again when an answer was lost.
        if let Some(person) = self.people.on(line) {
            let id = person.id;
            return self.greet(id);
        }
        let why = if version != VERSION {
            Sorry::OtherVersion(VERSION)
        } else if self.door == Door::Closed {
            Sorry::Closed
        } else if self.people.count(true) >= MOST_GUESTS || self.people.count(false) >= MOST_AT_DOOR
        {
            Sorry::Full
        } else {
            self.people.add(line, name);
            return vec![Order::Tell(line, FromHost::Wait)];
        };
        sorry(line, why).into()
    }

    pub(super) fn come_back(
        &mut self,
        line: Line,
        version: u16,
        pass: Pass,
        now: Instant,
    ) -> Vec<Order> {
        if version != VERSION {
            return sorry(line, Sorry::OtherVersion(VERSION)).into();
        }
        // Whoever uses this connection already is not somebody else as well.
        let is_other = |it: &super::Person| it.pass() != Some(&pass);
        let is_taken = self.people.on(line).is_some_and(|it| is_other(it));
        let person = self.people.with(&pass).filter(|_| !is_taken);
        let Some(person) = person else {
            // The connection stays, since they can ask to join.
            let why = Sorry::Unknown;
            return vec![Order::Tell(line, FromHost::Sorry { why })];
        };
        let id = person.id;
        let before = person.line();
        person.place = Place::Here { line, pass };
        // The old connection may not have noticed yet that it is dead.
        let old = before.filter(|before| *before != line);
        let mut orders: Vec<_> = old.map(Order::Close).into_iter().collect();
        orders.extend(self.greet(id));
        orders.extend(self.tell_all(now));
        orders
    }

    /// Lets somebody in who waits at the door. The pass has to be new and random.
    pub fn admit(&mut self, id: GuestId, pass: Pass, now: Instant) -> Vec<Order> {
        let has_room = self.people.count(true) < MOST_GUESTS;
        let Some(person) = self.people.get_mut(id) else {
            return Vec::new();
        };
        let Place::AtDoor(line) = person.place else {
            return Vec::new();
        };
        if !has_room {
            self.people.retain(|person| person.id != id);
            return sorry(line, Sorry::Full).into();
        }
        person.place = Place::Here { line, pass };
        let mut orders = self.greet(id);
        orders.extend(self.tell_all(now));
        orders
    }

    /// Sends somebody away, from the door or out of the talk. They can ask again.
    pub fn remove(&mut self, id: GuestId, now: Instant) -> Vec<Order> {
        let person = self.people.get(id);
        let Some((line, is_in)) = person.map(|it| (it.line(), it.is_in())) else {
            return Vec::new();
        };
        let why = if is_in {
            Sorry::Removed
        } else {
            Sorry::Refused
        };
        let mut orders: Vec<_> = line.into_iter().flat_map(|it| sorry(it, why)).collect();
        orders.extend(self.forget(id, now));
        orders
    }

    /// A connection has ended without a word.
    pub fn lost(&mut self, line: Line, now: Instant) -> Vec<Order> {
        let Some(person) = self.people.on(line) else {
            return Vec::new();
        };
        let id = person.id;
        match person.pass().cloned() {
            Some(pass) => {
                person.place = Place::Away { since: now, pass };
                self.tell_all(now)
            }
            None => self.forget(id, now),
        }
    }

    /// They are in no list any more, and have no control.
    pub(super) fn forget(&mut self, id: GuestId, now: Instant) -> Vec<Order> {
        let was_in = self.people.get(id).is_some_and(super::Person::is_in);
        self.control = self.control.filter(|it| *it != id);
        self.people.retain(|person| person.id != id);
        if was_in {
            self.tell_all(now)
        } else {
            Vec::new()
        }
    }

    /// Tells a guest what they are.
    fn greet(&self, id: GuestId) -> Vec<Order> {
        let Some(person) = self.people.get(id) else {
            return Vec::new();
        };
        let words = match &person.place {
            Place::AtDoor(_) => FromHost::Wait,
            Place::Here { pass, .. } | Place::Away { pass, .. } => FromHost::Welcome {
                you: id,
                pass: pass.clone(),
                acts: person.act.0,
            },
        };
        let line = person.line().into_iter();
        line.map(|line| Order::Tell(line, words.clone())).collect()
    }
}
