//! [`Guest`]: the side of somebody who is in another place.
//!
//! It shows what the host says and nothing else. That is why nothing here goes to a slide:
//! [`Guest::press`] only makes a message, and the slide changes when a [`TalkState`] says so.

use std::time::{Duration, Instant};

use onyx_talk::{
    Act, Action, FromGuest, FromHost, GuestId, GuestName, Outcome, Pass, Sorry, TalkState, VERSION,
};

#[cfg(test)]
mod tests;

/// Without an answer, a message is sent again after that.
const AGAIN: Duration = Duration::from_secs(2);
/// Waiting is worth words after that.
const LONG: Duration = Duration::from_secs(1);

/// Somebody who wants to be in the talk, or is.
#[derive(Debug)]
pub struct Guest {
    name: GuestName,
    stage: Stage,
    /// When the last message was sent that needs an answer.
    said_at: Instant,
}

/// How far they have come.
#[derive(Clone, Debug, PartialEq)]
pub enum Stage {
    /// The host has not answered yet.
    Knocking,
    /// The speaker has been asked.
    AtDoor,
    /// They see the talk.
    In(Seat),
    /// The connection is gone, and is made again. What was seen last stays, without controls.
    Returning(Seat),
    /// It is over for them.
    Out(Sorry),
}

/// The place of a guest in the talk.
#[derive(Clone, Debug, PartialEq)]
pub struct Seat {
    you: GuestId,
    pass: Pass,
    /// `None` until the first one comes.
    state: Option<(TalkState, Instant)>,
    /// How many acts there have been.
    acts: u32,
    /// The one that has no answer yet.
    act: Option<(Act, Instant)>,
    /// What became of the last one.
    outcome: Option<Outcome>,
}

/// Whether a button has done something already.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Waiting {
    /// Nothing is on its way.
    No,
    /// The host has not answered yet.
    Yes,
    /// Nor has it for a second.
    Long,
}

impl Guest {
    /// Knocks. The message has to be sent.
    #[must_use]
    pub fn join(name: GuestName, now: Instant) -> (Self, FromGuest) {
        let guest = Self {
            name,
            stage: Stage::Knocking,
            said_at: now,
        };
        let message = guest.hello();
        (guest, message)
    }

    /// How far they have come.
    #[must_use]
    pub const fn stage(&self) -> &Stage {
        &self.stage
    }

    /// Who they are, for a new connection.
    fn hello(&self) -> FromGuest {
        let version = VERSION;
        match &self.stage {
            Stage::In(seat) | Stage::Returning(seat) => FromGuest::Return {
                version,
                pass: seat.pass.clone(),
            },
            Stage::Knocking | Stage::AtDoor | Stage::Out(_) => FromGuest::Join {
                version,
                name: self.name.clone(),
            },
        }
    }

    /// The host has said something. The answer has to be sent, if there is one.
    pub fn hear(&mut self, message: FromHost, now: Instant) -> Option<FromGuest> {
        match message {
            FromHost::Wait => {
                if self.stage == Stage::Knocking {
                    self.stage = Stage::AtDoor;
                }
            }
            FromHost::Welcome { you, pass, acts } => self.sit(you, pass, acts),
            FromHost::Sorry { why } => return self.leave(why, now),
            FromHost::State(state) => {
                if let Stage::In(seat) = &mut self.stage {
                    seat.follow(state, now);
                }
            }
            FromHost::Answer { number, outcome } => {
                if let Stage::In(seat) = &mut self.stage
                    && seat.act.is_some_and(|(act, _)| act.number == number)
                {
                    seat.act = None;
                    seat.outcome = Some(outcome);
                }
            }
            // For whoever holds the slides.
            FromHost::Slide { .. } => {}
        }
        None
    }

    fn sit(&mut self, you: GuestId, pass: Pass, acts: u32) {
        match std::mem::replace(&mut self.stage, Stage::Knocking) {
            Stage::In(mut seat) | Stage::Returning(mut seat) if seat.you == you => {
                seat.acts = seat.acts.max(acts);
                self.stage = Stage::In(seat);
            }
            // It was on its way when it was over.
            Stage::Out(why) => self.stage = Stage::Out(why),
            Stage::Knocking | Stage::AtDoor | Stage::In(_) | Stage::Returning(_) => {
                self.stage = Stage::In(Seat {
                    you,
                    pass,
                    state: None,
                    acts,
                    act: None,
                    outcome: None,
                });
            }
        }
    }

    fn leave(&mut self, why: Sorry, now: Instant) -> Option<FromGuest> {
        let is_known = !matches!(self.stage, Stage::Knocking | Stage::AtDoor);
        if why == Sorry::Unknown {
            // An old answer means nothing to somebody who only knocks.
            return is_known.then(|| {
                self.stage = Stage::Knocking;
                self.said_at = now;
                self.hello()
            });
        }
        self.stage = Stage::Out(why);
        None
    }

    /// The connection has ended without a word.
    pub fn lost(&mut self) {
        self.stage = match std::mem::replace(&mut self.stage, Stage::Knocking) {
            Stage::In(seat) => Stage::Returning(seat),
            Stage::AtDoor => Stage::Knocking,
            other @ (Stage::Knocking | Stage::Returning(_) | Stage::Out(_)) => other,
        };
    }

    /// There is a new connection. The message has to be sent, unless it is over.
    pub fn connected(&mut self, now: Instant) -> Option<FromGuest> {
        if matches!(self.stage, Stage::Out(_)) {
            return None;
        }
        self.said_at = now;
        Some(self.hello())
    }

    /// A button was pressed. The message has to be sent. `None` without control, and while
    /// the last act has no answer, so that a quick hand skips nothing.
    pub fn press(&mut self, action: Action, now: Instant) -> Option<FromGuest> {
        let Stage::In(seat) = &mut self.stage else {
            return None;
        };
        if !seat.has_control() || seat.act.is_some() {
            return None;
        }
        seat.acts += 1;
        let act = Act {
            number: seat.acts,
            seen: seat.state()?.shown().number,
            action,
        };
        seat.act = Some((act, now));
        seat.outcome = None;
        self.said_at = now;
        Some(FromGuest::Act(act))
    }

    /// Has to be called about once in a second. What is given has to be sent.
    pub fn tick(&mut self, now: Instant) -> Option<FromGuest> {
        if now.saturating_duration_since(self.said_at) < AGAIN {
            return None;
        }
        let message = match &self.stage {
            // At the door as well: the word that they are in can be lost.
            Stage::Knocking | Stage::AtDoor | Stage::Returning(_) => self.hello(),
            Stage::In(seat) => FromGuest::Act(seat.act?.0),
            Stage::Out(_) => return None,
        };
        self.said_at = now;
        Some(message)
    }
}

impl Seat {
    /// Who of the list this is.
    #[must_use]
    pub const fn you(&self) -> GuestId {
        self.you
    }

    /// Where the talk stands, as the host has said last.
    #[must_use]
    pub fn state(&self) -> Option<&TalkState> {
        self.state.as_ref().map(|(state, _)| state)
    }

    /// Whether the host has handed them control.
    #[must_use]
    pub fn has_control(&self) -> bool {
        self.state().and_then(TalkState::control) == Some(self.you)
    }

    /// How long the talk goes on already.
    #[must_use]
    pub fn time(&self, now: Instant) -> Option<Duration> {
        let (state, at) = self.state.as_ref()?;
        let time = state.time();
        let since = now.saturating_duration_since(*at);
        let since = if time.is_running {
            since
        } else {
            Duration::ZERO
        };
        Some(Duration::from_millis(time.passed).saturating_add(since))
    }

    /// Whether a button has done something already.
    #[must_use]
    pub fn waiting(&self, now: Instant) -> Waiting {
        match self.act {
            None => Waiting::No,
            Some((_, since)) if now.saturating_duration_since(since) < LONG => Waiting::Yes,
            Some(_) => Waiting::Long,
        }
    }

    /// What became of the last act, once the host has answered.
    #[must_use]
    pub const fn outcome(&self) -> Option<Outcome> {
        self.outcome
    }

    /// Takes a state, unless a newer one was there before.
    fn follow(&mut self, state: TalkState, now: Instant) {
        if self.state().is_none_or(|it| it.number() < state.number()) {
            self.state = Some((state, now));
        }
    }
}
