//! Coming and going: who may join, and who is still known after losing the connection.

use std::time::Instant;

use onyx_talk::{FromHost, GuestId, GuestName, MOST_GUESTS, Pass, Sorry, VERSION};

use super::{Line, News, Own, Place, Post, Room, sorry};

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

impl<T: Own> Room<T> {
    pub(crate) const fn door(&self) -> Door {
        self.door
    }

    /// Lets others ask, or not any more. Those who have asked already still wait.
    pub(crate) const fn set_door(&mut self, door: Door) {
        self.door = door;
    }

    /// Somebody asks to be let in. Nobody gets the name of the host.
    pub(crate) fn join(
        &mut self,
        line: Line,
        version: u16,
        name: &GuestName,
        host: &GuestName,
    ) -> Vec<Post> {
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
            self.people.add(line, name, host);
            return vec![Post::Tell(line, FromHost::Wait)];
        };
        sorry(line, why).into()
    }

    /// Somebody was let in before, and shows their pass.
    pub(crate) fn come_back(&mut self, line: Line, version: u16, pass: Pass) -> News {
        if version != VERSION {
            return News {
                posts: sorry(line, Sorry::OtherVersion(VERSION)).into(),
                is_changed: false,
            };
        }
        // Whoever uses this connection already is not somebody else as well.
        let user = self.people.on(line);
        let is_taken = user.is_some_and(|it| it.pass() != Some(&pass));
        let person = self.people.with(&pass).filter(|_| !is_taken);
        let Some(person) = person else {
            // The connection stays, since they can ask to join.
            let why = Sorry::Unknown;
            return News {
                posts: vec![Post::Tell(line, FromHost::Sorry { why })],
                is_changed: false,
            };
        };
        let id = person.id;
        let before = person.line();
        person.place = Place::Here { line, pass };
        // The old connection may not have noticed yet that it is dead.
        let old = before.filter(|before| *before != line);
        let mut posts: Vec<_> = old.map(Post::Close).into_iter().collect();
        posts.extend(self.greet(id));
        News {
            posts,
            is_changed: true,
        }
    }

    /// Lets somebody in who waits at the door. The pass has to be new and random.
    pub(crate) fn admit(&mut self, id: GuestId, pass: Pass) -> News {
        let has_room = self.people.count(true) < MOST_GUESTS;
        let Some(person) = self.people.get_mut(id) else {
            return News::default();
        };
        let Place::AtDoor(line) = person.place else {
            return News::default();
        };
        if !has_room {
            self.people.retain(|person| person.id != id);
            return News {
                posts: sorry(line, Sorry::Full).into(),
                is_changed: false,
            };
        }
        person.place = Place::Here { line, pass };
        News {
            posts: self.greet(id),
            is_changed: true,
        }
    }

    /// Sends somebody away, from the door or out of the room. They can ask again.
    pub(crate) fn remove(&mut self, id: GuestId) -> News {
        let Some(person) = self.people.get(id) else {
            return News::default();
        };
        let is_in = person.is_in();
        let why = if is_in {
            Sorry::Removed
        } else {
            Sorry::Refused
        };
        let line = person.line().into_iter();
        let posts = line.flat_map(|line| sorry(line, why)).collect();
        self.people.retain(|person| person.id != id);
        News {
            posts,
            is_changed: is_in,
        }
    }

    /// Somebody goes for good.
    pub(crate) fn leave(&mut self, line: Line) -> News {
        let is_changed = self.people.on(line).is_some_and(|it| it.is_in());
        self.people.retain(|person| person.line() != Some(line));
        News {
            posts: vec![Post::Close(line)],
            is_changed,
        }
    }

    /// A connection has ended without a word. Those at the door have to ask again.
    pub(crate) fn lost(&mut self, line: Line, now: Instant) -> News {
        let Some(person) = self.people.on(line) else {
            return News::default();
        };
        let pass = person.pass().cloned();
        let is_changed = pass.is_some();
        match pass {
            Some(pass) => person.place = Place::Away { since: now, pass },
            None => drop(self.people.retain(|person| person.line() != Some(line))),
        }
        News {
            posts: Vec::new(),
            is_changed,
        }
    }

    /// Tells a guest what they are.
    fn greet(&self, id: GuestId) -> Vec<Post> {
        let Some(person) = self.people.get(id) else {
            return Vec::new();
        };
        let words = match person.pass() {
            None => FromHost::Wait,
            Some(pass) => FromHost::Welcome {
                you: id,
                pass: pass.clone(),
                acts: person.own.acts(),
            },
        };
        let line = person.line().into_iter();
        line.map(|line| Post::Tell(line, words.clone())).collect()
    }
}
