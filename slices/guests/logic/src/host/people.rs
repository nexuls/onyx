//! [`People`]: everybody who has asked to join, and how they can be reached.

use std::time::Instant;

use onyx_talk::{GuestId, GuestName, Listed, Outcome, Pass, Presence};

use super::Line;

/// Somebody who wants to be in the talk, or is.
#[derive(Clone, Debug)]
pub struct Person {
    pub(super) id: GuestId,
    pub(super) name: GuestName,
    pub(super) place: Place,
    pub(super) asks: bool,
    /// The number of their last act, and what became of it unless it is being done.
    pub(super) act: (u32, Option<Outcome>),
}

/// Only somebody who was let in has a pass, and only they can be away: whoever leaves the
/// door has to ask again.
#[derive(Clone, Debug)]
pub(super) enum Place {
    AtDoor(Line),
    Here { line: Line, pass: Pass },
    Away { since: Instant, pass: Pass },
}

impl Person {
    /// Who it is.
    #[must_use]
    pub const fn id(&self) -> GuestId {
        self.id
    }

    /// What they are called. No two have the same.
    #[must_use]
    pub const fn name(&self) -> &GuestName {
        &self.name
    }

    /// Whether they were let in.
    #[must_use]
    pub const fn is_in(&self) -> bool {
        !matches!(self.place, Place::AtDoor(_))
    }

    /// Whether they would like to have control.
    #[must_use]
    pub const fn asks(&self) -> bool {
        self.asks
    }

    /// How they are reached. `None` if their connection is gone.
    #[must_use]
    pub const fn line(&self) -> Option<Line> {
        match self.place {
            Place::AtDoor(line) | Place::Here { line, .. } => Some(line),
            Place::Away { .. } => None,
        }
    }

    pub(super) const fn pass(&self) -> Option<&Pass> {
        match &self.place {
            Place::AtDoor(_) => None,
            Place::Here { pass, .. } | Place::Away { pass, .. } => Some(pass),
        }
    }
}

/// In the order in which they came.
#[derive(Debug, Default)]
pub(super) struct People {
    all: Vec<Person>,
    /// How many there have been.
    count: u32,
}

impl People {
    pub(super) fn all(&self) -> &[Person] {
        &self.all
    }

    /// Puts somebody at the door.
    pub(super) fn add(&mut self, line: Line, name: &GuestName) {
        self.count += 1;
        let is_taken = |name: &GuestName| self.all.iter().any(|it| it.name.is_like(name));
        let mut own = name.clone();
        let mut number = 2;
        while is_taken(&own) {
            own = name.numbered(number);
            number += 1;
        }
        self.all.push(Person {
            id: GuestId(self.count),
            name: own,
            place: Place::AtDoor(line),
            asks: false,
            act: (0, None),
        });
    }

    pub(super) fn get(&self, id: GuestId) -> Option<&Person> {
        self.all.iter().find(|person| person.id == id)
    }

    pub(super) fn get_mut(&mut self, id: GuestId) -> Option<&mut Person> {
        self.all.iter_mut().find(|person| person.id == id)
    }

    pub(super) fn on(&mut self, line: Line) -> Option<&mut Person> {
        self.all.iter_mut().find(|it| it.line() == Some(line))
    }

    pub(super) fn with(&mut self, pass: &Pass) -> Option<&mut Person> {
        self.all.iter_mut().find(|it| it.pass() == Some(pass))
    }

    /// How many were let in, or how many wait at the door.
    pub(super) fn count(&self, is_in: bool) -> usize {
        let these = self.all.iter().filter(|person| person.is_in() == is_in);
        these.count()
    }

    /// Whether anybody had to go.
    pub(super) fn retain(&mut self, stays: impl FnMut(&Person) -> bool) -> bool {
        let before = self.all.len();
        self.all.retain(stays);
        self.all.len() != before
    }

    /// Those who are in, as all may see them.
    pub(super) fn listed(&self) -> Vec<Listed> {
        let inside = self.all.iter().filter(|person| person.is_in());
        let listed = inside.map(|person| Listed {
            id: person.id,
            name: person.name.clone(),
            presence: match person.line() {
                Some(_) => Presence::Here,
                None => Presence::Away,
            },
            asks: person.asks,
        });
        listed.collect()
    }
}
