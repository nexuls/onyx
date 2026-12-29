//! [`Guest`]: the side of somebody who is in another place.
//!
//! It shows what the host says and nothing else. That is why nothing here goes to a slide:
//! [`Guest::press`] only makes a message, and the slide changes when a [`TalkState`] says so.

use std::time::{Duration, Instant};

use onyx_talk::{
    Act, Action, FromGuest, FromHost, GuestId, GuestName, Outcome, Pass, Scene, SignalWords,
    TalkState, View,
};

use self::drawing::Sight;
use crate::visit::{self, Sit, Visit};

mod drawing;

#[cfg(test)]
mod tests;

/// Waiting is worth words after that.
const LONG: Duration = Duration::from_secs(1);
/// The host takes no signals that follow each other sooner. It is a little more than there,
/// since one can be on its way for longer than the next.
const REST: Duration = Duration::from_secs(4);

/// Somebody who wants to be in the talk, or is.
#[derive(Debug)]
pub struct Guest(Visit<Seat>);

/// How far they have come.
pub type Stage = visit::Stage<Seat>;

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
    /// When the last signal was sent.
    signalled: Option<Instant>,
    sight: Sight,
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

impl Sit for Seat {
    fn sit(you: GuestId, pass: Pass, acts: u32) -> Self {
        Self {
            you,
            pass,
            state: None,
            acts,
            act: None,
            outcome: None,
            signalled: None,
            sight: Sight::default(),
        }
    }

    fn come_back(&mut self, acts: u32) {
        self.acts = self.acts.max(acts);
        self.look_again();
    }

    fn you(&self) -> GuestId {
        self.you
    }

    fn pass(&self) -> &Pass {
        &self.pass
    }

    fn unanswered(&self) -> Option<FromGuest> {
        self.act.map(|(act, _)| FromGuest::Act(act))
    }
}

impl Guest {
    /// Knocks. The message has to be sent.
    #[must_use]
    pub fn join(name: GuestName, now: Instant) -> (Self, FromGuest) {
        let (visit, message) = Visit::join(name, now);
        (Self(visit), message)
    }

    /// How far they have come.
    #[must_use]
    pub const fn stage(&self) -> &Stage {
        self.0.stage()
    }

    /// The host has said something. The answer has to be sent, if there is one.
    pub fn hear(&mut self, message: FromHost, now: Instant) -> Option<FromGuest> {
        match message {
            FromHost::Wait => self.0.wait(),
            FromHost::Welcome { you, pass, acts } => self.0.sit(you, pass, acts),
            FromHost::Sorry { why } => return self.0.leave(why, now),
            FromHost::State(state) => {
                if let Some(seat) = self.0.seat() {
                    seat.follow(state, now);
                }
            }
            FromHost::Drawn { number, change } => {
                return self.0.seat()?.see(number, change, now);
            }
            FromHost::Answer { number, outcome } => {
                if let Some(seat) = self.0.seat()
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

    /// The connection has ended without a word.
    pub fn lost(&mut self) {
        self.0.lost();
    }

    /// There is a new connection. The message has to be sent, unless it is over.
    pub fn connected(&mut self, now: Instant) -> Option<FromGuest> {
        self.0.connected(now)
    }

    /// Has to be called about once in a second. What is given has to be sent.
    pub fn tick(&mut self, now: Instant) -> Option<FromGuest> {
        self.0.tick(now)
    }

    /// A button was pressed. The message has to be sent. `None` without control, and while
    /// the last act has no answer, so that a quick hand skips nothing.
    pub fn press(&mut self, action: Action, now: Instant) -> Option<FromGuest> {
        let seat = self.0.seat()?;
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
        self.0.says(now);
        Some(FromGuest::Act(act))
    }

    /// Tells something with one press, which needs no control. The message has to be sent.
    /// `None` while the last one is not long ago, and without a connection. It is not sent
    /// again if it gets lost: too late, it would only confuse.
    pub fn signal(&mut self, words: SignalWords, now: Instant) -> Option<FromGuest> {
        let seat = self.0.seat().filter(|seat| !seat.rests(now))?;
        seat.signalled = Some(now);
        Some(FromGuest::Signal { words })
    }

    /// The same, told by what everybody should see. `None` as well if they see it already.
    pub fn want(&mut self, slide: u32, scene: Scene, now: Instant) -> Option<FromGuest> {
        let shown = self.0.seat()?.state()?.shown();
        self.press(way(shown.view, slide, scene)?, now)
    }
}

/// What leads from one view to another. The nearest way has a name that others understand.
fn way(from: View, slide: u32, scene: Scene) -> Option<Action> {
    match scene {
        _ if from.scene() == scene && from.slide() == slide => None,
        Scene::Black => Some(Action::Black),
        Scene::White => Some(Action::White),
        Scene::Slide if from.slide() == slide => Some(Action::Slide),
        Scene::Slide if from.slide() + 1 == slide => Some(Action::Next),
        Scene::Slide if from.slide() == slide + 1 => Some(Action::Back),
        Scene::Slide => Some(Action::GoTo(slide)),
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

    /// Whether the last signal is too short ago for another one.
    #[must_use]
    pub fn rests(&self, now: Instant) -> bool {
        let is_new = |at| now.saturating_duration_since(at) < REST;
        self.signalled.is_some_and(is_new)
    }

    /// What became of the last act, once the host has answered.
    #[must_use]
    pub const fn outcome(&self) -> Option<Outcome> {
        self.outcome
    }

    /// So long nothing can be signalled after a signal.
    pub const REST: Duration = REST;

    /// Takes a state, unless a newer one was there before.
    fn follow(&mut self, state: TalkState, now: Instant) {
        if self.state().is_none_or(|it| it.number() < state.number()) {
            self.state = Some((state, now));
        }
    }
}
