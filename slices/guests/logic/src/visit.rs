//! [`Visit`]: how somebody comes into a room of a host, and comes back after losing the
//! connection. What they do in there is told by a [`Sit`], so that a talk and other things
//! done together can share it.

use std::time::{Duration, Instant};

use onyx_talk::{FromGuest, GuestId, GuestName, Pass, Sorry, VERSION};

/// Without an answer, a message is sent again after that.
pub(crate) const AGAIN: Duration = Duration::from_secs(2);

/// The place of a guest in the room, with all that they know there.
pub(crate) trait Sit {
    /// They were let in. So many acts of theirs have arrived already.
    fn sit(you: GuestId, pass: Pass, acts: u32) -> Self;
    /// They are in again, and know what they knew.
    fn come_back(&mut self, acts: u32);
    /// Who of the list this is.
    fn you(&self) -> GuestId;
    /// Shows that they were let in.
    fn pass(&self) -> &Pass;
    /// What has to be said again until there is an answer.
    fn unanswered(&self) -> Option<FromGuest>;
}

/// How far they have come.
#[derive(Clone, Debug, PartialEq)]
pub enum Stage<S> {
    /// The host has not answered yet.
    Knocking,
    /// The host has been asked.
    AtDoor,
    /// They are in.
    In(S),
    /// The connection is gone, and is made again. What was seen last stays, but nothing can
    /// be done.
    Returning(S),
    /// It is over for them.
    Out(Sorry),
}

/// Somebody who wants to be in a room, or is.
#[derive(Debug)]
pub(crate) struct Visit<S> {
    name: GuestName,
    stage: Stage<S>,
    /// When the last message was sent that needs an answer.
    said_at: Instant,
}

impl<S: Sit> Visit<S> {
    pub(crate) fn join(name: GuestName, now: Instant) -> (Self, FromGuest) {
        let visit = Self {
            name,
            stage: Stage::Knocking,
            said_at: now,
        };
        let message = visit.hello();
        (visit, message)
    }

    pub(crate) const fn stage(&self) -> &Stage<S> {
        &self.stage
    }

    /// Their place, while they can do something there.
    pub(crate) const fn seat(&mut self) -> Option<&mut S> {
        match &mut self.stage {
            Stage::In(seat) => Some(seat),
            Stage::Knocking | Stage::AtDoor | Stage::Returning(_) | Stage::Out(_) => None,
        }
    }

    /// Who they are, for a new connection.
    fn hello(&self) -> FromGuest {
        let version = VERSION;
        match &self.stage {
            Stage::In(seat) | Stage::Returning(seat) => FromGuest::Return {
                version,
                pass: seat.pass().clone(),
            },
            Stage::Knocking | Stage::AtDoor | Stage::Out(_) => FromGuest::Join {
                version,
                name: self.name.clone(),
            },
        }
    }

    /// The host has been asked.
    pub(crate) fn wait(&mut self) {
        if matches!(self.stage, Stage::Knocking) {
            self.stage = Stage::AtDoor;
        }
    }

    /// They are in, perhaps again.
    pub(crate) fn sit(&mut self, you: GuestId, pass: Pass, acts: u32) {
        self.stage = match std::mem::replace(&mut self.stage, Stage::Knocking) {
            Stage::In(mut seat) | Stage::Returning(mut seat) if seat.you() == you => {
                seat.come_back(acts);
                Stage::In(seat)
            }
            // It was on its way when it was over.
            Stage::Out(why) => Stage::Out(why),
            Stage::Knocking | Stage::AtDoor | Stage::In(_) | Stage::Returning(_) => {
                Stage::In(S::sit(you, pass, acts))
            }
        };
    }

    /// The host has said why they are not in. Whoever is not known any more knocks again.
    pub(crate) fn leave(&mut self, why: Sorry, now: Instant) -> Option<FromGuest> {
        let is_known = !matches!(self.stage, Stage::Knocking | Stage::AtDoor);
        if why == Sorry::Unknown {
            // An old answer means nothing to somebody who only knocks.
            return is_known.then(|| {
                self.stage = Stage::Knocking;
                self.says(now);
                self.hello()
            });
        }
        self.stage = Stage::Out(why);
        None
    }

    pub(crate) fn lost(&mut self) {
        self.stage = match std::mem::replace(&mut self.stage, Stage::Knocking) {
            Stage::In(seat) => Stage::Returning(seat),
            Stage::AtDoor => Stage::Knocking,
            other @ (Stage::Knocking | Stage::Returning(_) | Stage::Out(_)) => other,
        };
    }

    pub(crate) fn connected(&mut self, now: Instant) -> Option<FromGuest> {
        if matches!(self.stage, Stage::Out(_)) {
            return None;
        }
        self.says(now);
        Some(self.hello())
    }

    /// Something was sent that needs an answer.
    pub(crate) const fn says(&mut self, now: Instant) {
        self.said_at = now;
    }

    /// What has to be sent again.
    pub(crate) fn tick(&mut self, now: Instant) -> Option<FromGuest> {
        if now.saturating_duration_since(self.said_at) < AGAIN {
            return None;
        }
        let message = match &self.stage {
            // At the door as well: the word that they are in can be lost.
            Stage::Knocking | Stage::AtDoor | Stage::Returning(_) => self.hello(),
            Stage::In(seat) => seat.unanswered()?,
            Stage::Out(_) => return None,
        };
        self.says(now);
        Some(message)
    }
}
