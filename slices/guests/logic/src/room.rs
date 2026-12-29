//! [`Room`]: who is in, who waits at the door, and how they are reached. What they may do in
//! it is not its business, so that a talk and other things done together can share it.
//!
//! Whoever owns a room keeps something of their own about each person, which is an [`Own`].

use std::time::{Duration, Instant};

use onyx_talk::{FromHost, GuestId, Sorry};

pub use self::door::Door;
use self::people::People;
pub(crate) use self::people::Person;
use self::people::Place;

mod door;
mod people;

/// A place in the room is kept that long without a connection.
const PLACE_WAITS: Duration = Duration::from_mins(10);

/// One connection. Each has its own number, also when the same guest comes again.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Line(pub u64);

/// Something for a connection.
#[derive(Clone, Debug, PartialEq)]
pub enum Post {
    /// Say this.
    Tell(Line, FromHost),
    /// End the connection, after what was said before.
    Close(Line),
}

/// What is known of a guest beyond the room.
pub(crate) trait Own: Default {
    /// The highest number of their acts that has arrived. Whoever comes back goes on from
    /// there.
    fn acts(&self) -> u32;
}

/// What has come of something.
#[derive(Debug, Default)]
#[must_use = "somebody waits for the posts"]
pub(crate) struct News {
    pub(crate) posts: Vec<Post>,
    /// Whether those who are in are others now, or are reached in another way. All of them
    /// have to hear of that.
    pub(crate) is_changed: bool,
}

/// The people around something that is done together.
#[derive(Debug)]
pub(crate) struct Room<T> {
    door: Door,
    people: People<T>,
}

impl<T: Own> Room<T> {
    /// Empty, with an open door.
    pub(crate) fn new() -> Self {
        Self {
            door: Door::Open,
            people: People::default(),
        }
    }

    /// Everybody who is in, or waits at the door.
    pub(crate) fn all(&self) -> &[Person<T>] {
        self.people.all()
    }

    /// Those who were let in, also if their connection is gone.
    pub(crate) fn inside(&self) -> impl Iterator<Item = &Person<T>> {
        self.all().iter().filter(|person| person.is_in())
    }

    /// One of those who were let in.
    pub(crate) fn guest(&mut self, id: GuestId) -> Option<&mut Person<T>> {
        self.people.get_mut(id).filter(|person| person.is_in())
    }

    /// The same, by their connection.
    pub(crate) fn guest_on(&mut self, line: Line) -> Option<&mut Person<T>> {
        self.people.on(line).filter(|person| person.is_in())
    }

    /// Whether somebody has been without a connection for this long.
    pub(crate) fn is_away(&self, id: GuestId, most: Duration, now: Instant) -> bool {
        let person = self.people.get(id);
        person.is_some_and(|person| person.is_away(most, now))
    }

    /// Says the same to all who are in and can be reached.
    pub(crate) fn tell_all(&self, words: &FromHost) -> Vec<Post> {
        let lines = self.inside().filter_map(Person::line);
        lines.map(|it| Post::Tell(it, words.clone())).collect()
    }

    /// Gives up places that nobody comes back to.
    pub(crate) fn tick(&mut self, now: Instant) -> News {
        News {
            posts: Vec::new(),
            is_changed: self.people.retain(|it| !it.is_away(PLACE_WAITS, now)),
        }
    }

    /// Closes the room.
    pub(crate) fn end(self) -> Vec<Post> {
        let lines = self.people.all().iter().filter_map(Person::line);
        lines.flat_map(|line| sorry(line, Sorry::Over)).collect()
    }
}

/// Says why, and ends the connection.
fn sorry(line: Line, why: Sorry) -> [Post; 2] {
    [Post::Tell(line, FromHost::Sorry { why }), Post::Close(line)]
}
