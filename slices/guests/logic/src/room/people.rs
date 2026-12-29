//! [`People`]: everybody who has asked to join, and how they can be reached.

use std::time::{Duration, Instant};

use onyx_talk::{GuestId, GuestName, Pass, Presence};

use super::Line;

/// Somebody who wants to be in the room, or is.
#[derive(Clone, Debug)]
pub struct Person<T> {
    pub(super) id: GuestId,
    pub(super) name: GuestName,
    pub(super) place: Place,
    /// What the owner of the room knows of them.
    pub(crate) own: T,
}

/// Only somebody who was let in has a pass, and only they can be away: whoever leaves the
/// door has to ask again.
#[derive(Clone, Debug)]
pub(super) enum Place {
    AtDoor(Line),
    Here { line: Line, pass: Pass },
    Away { since: Instant, pass: Pass },
}

impl<T> Person<T> {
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

    /// How they are reached. `None` if their connection is gone.
    #[must_use]
    pub const fn line(&self) -> Option<Line> {
        match self.place {
            Place::AtDoor(line) | Place::Here { line, .. } => Some(line),
            Place::Away { .. } => None,
        }
    }

    /// Whether they can be reached.
    pub(crate) const fn presence(&self) -> Presence {
        match self.place {
            Place::AtDoor(_) | Place::Here { .. } => Presence::Here,
            Place::Away { .. } => Presence::Away,
        }
    }

    /// Whether they have been without a connection for this long.
    pub(super) fn is_away(&self, most: Duration, now: Instant) -> bool {
        match self.place {
            Place::Away { since, .. } => now.saturating_duration_since(since) >= most,
            Place::AtDoor(_) | Place::Here { .. } => false,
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
#[derive(Debug)]
pub(super) struct People<T> {
    all: Vec<Person<T>>,
    /// How many there have been.
    count: u32,
}

impl<T> Default for People<T> {
    fn default() -> Self {
        Self {
            all: Vec::new(),
            count: 0,
        }
    }
}

impl<T: Default> People<T> {
    pub(super) fn all(&self) -> &[Person<T>] {
        &self.all
    }

    /// Puts somebody at the door.
    pub(super) fn add(&mut self, line: Line, name: &GuestName, host: &GuestName) {
        self.count += 1;
        let is_taken = |name: &GuestName| {
            host.is_like(name) || self.all.iter().any(|it| it.name.is_like(name))
        };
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
            own: T::default(),
        });
    }

    pub(super) fn get(&self, id: GuestId) -> Option<&Person<T>> {
        self.all.iter().find(|person| person.id == id)
    }

    pub(super) fn get_mut(&mut self, id: GuestId) -> Option<&mut Person<T>> {
        self.all.iter_mut().find(|person| person.id == id)
    }

    pub(super) fn on(&mut self, line: Line) -> Option<&mut Person<T>> {
        self.all.iter_mut().find(|it| it.line() == Some(line))
    }

    pub(super) fn with(&mut self, pass: &Pass) -> Option<&mut Person<T>> {
        self.all.iter_mut().find(|it| it.pass() == Some(pass))
    }

    /// How many were let in, or how many wait at the door.
    pub(super) fn count(&self, is_in: bool) -> usize {
        let these = self.all.iter().filter(|person| person.is_in() == is_in);
        these.count()
    }

    /// Whether anybody had to go.
    pub(super) fn retain(&mut self, stays: impl FnMut(&Person<T>) -> bool) -> bool {
        let before = self.all.len();
        self.all.retain(stays);
        self.all.len() != before
    }
}
