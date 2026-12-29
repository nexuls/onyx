//! [`Role`]: what a guest is in a talk, and what the speaker decides about guests.

use std::time::Instant;

use onyx_talk::{GuestId, GuestName, Listed, Outcome, Pass};

use super::drawing::Sight;
use super::{Host, Order};
use crate::room::{self, Door, Line, Own};

/// Somebody who wants to be in the talk, or is.
pub type Person = room::Person<Role>;

/// What the talk knows of a guest.
#[derive(Clone, Copy, Debug, Default)]
pub struct Role {
    pub(super) asks: bool,
    /// The number of their last act, and what became of it unless it is being done.
    pub(super) act: (u32, Option<Outcome>),
    /// When they have sent the last signal.
    pub(super) signalled: Option<Instant>,
    pub(super) sight: Sight,
}

impl Own for Role {
    fn acts(&self) -> u32 {
        self.act.0
    }
}

impl Person {
    /// Whether they would like to have control.
    #[must_use]
    pub const fn asks(&self) -> bool {
        self.own.asks
    }
}

impl Host {
    /// What the speaker is called.
    #[must_use]
    pub const fn name(&self) -> &GuestName {
        &self.name
    }

    /// The speaker wants to be called something else.
    pub fn set_name(&mut self, name: GuestName, now: Instant) -> Vec<Order> {
        if self.name == name {
            return Vec::new();
        }
        self.name = name;
        self.tell_all(now)
    }

    /// Everybody who is in, or waits at the door.
    #[must_use]
    pub fn people(&self) -> &[Person] {
        self.room.all()
    }

    /// Whether anybody else can ask to join.
    #[must_use]
    pub const fn door(&self) -> Door {
        self.room.door()
    }

    /// Lets others ask, or not any more. Those who have asked already still wait.
    pub const fn set_door(&mut self, door: Door) {
        self.room.set_door(door);
    }

    /// Lets somebody in who waits at the door. The pass has to be new and random.
    pub fn admit(&mut self, id: GuestId, pass: Pass, now: Instant) -> Vec<Order> {
        let news = self.room.admit(id, pass);
        self.follow(news, now)
    }

    /// Sends somebody away, from the door or out of the talk. They can ask again.
    pub fn remove(&mut self, id: GuestId, now: Instant) -> Vec<Order> {
        let news = self.room.remove(id);
        self.follow(news, now)
    }

    /// A connection has ended without a word.
    pub fn lost(&mut self, line: Line, now: Instant) -> Vec<Order> {
        let news = self.room.lost(line, now);
        self.follow(news, now)
    }

    /// Hands control to one guest, who has to be there, or to nobody. Whoever had it loses it.
    pub fn hand_control(&mut self, to: Option<GuestId>, now: Instant) -> Vec<Order> {
        if let Some(id) = to {
            match self.room.guest(id) {
                Some(person) if person.line().is_some() => person.own.asks = false,
                Some(_) | None => return Vec::new(),
            }
        }
        self.control = to;
        self.tell_all(now)
    }

    /// Those who are in, as all may see them.
    pub(super) fn listed(&self) -> Vec<Listed> {
        let listed = self.room.inside().map(|person| Listed {
            id: person.id(),
            name: person.name().clone(),
            presence: person.presence(),
            asks: person.asks(),
        });
        listed.collect()
    }
}
