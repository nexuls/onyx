//! [`Host`]: the side of the speaker. It lets guests in, hands out control, and has their
//! acts done.
//!
//! An act goes through three steps, so that the audience always comes first:
//!
//! 1. [`Host::hear`] finds it allowed, and orders a [`Order::Show`].
//! 2. The talk goes there. Until it is drawn, nothing else is taken from anybody.
//! 3. [`Host::shown`] is told, and only then do the guests hear of it.
//!
//! When the speaker goes elsewhere, [`Host::moving`] has to be told at once. A "Next" that is
//! on its way from a guest was meant for the slide before, and would skip one.

use std::time::{Duration, Instant};

use onyx_talk::{
    Act, Action, Deed, FromHost, GuestId, Outcome, Scene, Shown, Sorry, TalkState, Time, View,
};

pub use self::door::Door;
pub use self::people::Person;
use self::people::{People, Place};

mod acts;
mod door;
mod people;
#[cfg(test)]
mod tests;

/// Whoever had control keeps it that long without a connection.
const CONTROL_WAITS: Duration = Duration::from_secs(20);
/// A place in the talk is kept that long.
const PLACE_WAITS: Duration = Duration::from_mins(10);
/// The state is told again after that, in case that one was lost.
const AGAIN: Duration = Duration::from_secs(5);

/// One connection. Each has its own number, also when the same guest comes again.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Line(pub u64);

/// What is to be done, in this order.
#[derive(Clone, Debug, PartialEq)]
pub enum Order {
    /// Say this.
    Tell(Line, FromHost),
    /// End the connection, after what was said before.
    Close(Line),
    /// Bring this before the audience, and call [`Host::shown`] when it is there. It has to
    /// be begun before the host hears of anything else.
    Show(View),
}

/// Whether a slide could be drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drawn {
    /// The audience sees it.
    Yes,
    /// It cannot be drawn, and the audience has been told so.
    Failed,
}

/// Whether the audience sees what the talk says.
#[derive(Debug)]
enum Phase {
    Still,
    /// Something else is on its way to the screen, perhaps since a guest wants it.
    Moving(Option<Doing>),
}

/// An act that is being done.
#[derive(Debug)]
struct Doing {
    who: GuestId,
    act: Act,
    deed: Deed,
}

/// The side of the speaker.
#[derive(Debug)]
pub struct Host {
    door: Door,
    people: People,
    /// One, or nobody. That there are never two is this type.
    control: Option<GuestId>,
    shown: Shown,
    phase: Phase,
    time: Time,
    /// When the time was told.
    time_at: Instant,
    last: Option<Deed>,
    /// Of the last state.
    number: u32,
    told_at: Instant,
}

impl Host {
    /// Begins without guests. The view has to be before the audience already.
    #[must_use]
    pub fn new(view: View, now: Instant) -> Self {
        Self {
            door: Door::Open,
            people: People::default(),
            control: None,
            shown: Shown { number: 1, view },
            phase: Phase::Still,
            time: Time {
                passed: 0,
                is_running: true,
            },
            time_at: now,
            last: None,
            number: 0,
            told_at: now,
        }
    }

    /// Everybody who is in, or waits at the door.
    #[must_use]
    pub fn people(&self) -> &[Person] {
        self.people.all()
    }

    /// Who has control.
    #[must_use]
    pub const fn control(&self) -> Option<GuestId> {
        self.control
    }

    /// What a guest did last.
    #[must_use]
    pub const fn last(&self) -> Option<&Deed> {
        self.last.as_ref()
    }

    /// Hands control to one guest, who has to be there, or to nobody. Whoever had it loses it.
    pub fn hand_control(&mut self, to: Option<GuestId>, now: Instant) -> Vec<Order> {
        if let Some(id) = to {
            match self.people.get_mut(id) {
                Some(person) if person.line().is_some() && person.is_in() => person.asks = false,
                Some(_) | None => return Vec::new(),
            }
        }
        self.control = to;
        self.tell_all(now)
    }

    /// The talk has left what the audience sees, for whatever reason.
    pub fn moving(&mut self) {
        if matches!(self.phase, Phase::Still) {
            self.phase = Phase::Moving(None);
        }
    }

    /// The audience sees this now, and nothing else is on its way. It may be told again, and
    /// has to be told after each [`Order::Show`], also if that has changed nothing.
    pub fn shown(&mut self, view: View, drawn: Drawn, now: Instant) -> Vec<Order> {
        let before = std::mem::replace(&mut self.phase, Phase::Still);
        let is_new = self.shown.view != view;
        if is_new {
            let number = self.shown.number + 1;
            self.shown = Shown { number, view };
        }
        let doing = match before {
            Phase::Moving(doing) => doing,
            Phase::Still => None,
        };
        let Some(Doing { who, act, deed }) = doing else {
            return if is_new {
                self.tell_all(now)
            } else {
                Vec::new()
            };
        };
        self.last = Some(deed);
        let mut orders = self.tell_all(now);
        let outcome = match drawn {
            Drawn::Yes => Outcome::Done,
            Drawn::Failed => Outcome::NotDrawn,
        };
        orders.extend(self.answer(who, act.number, outcome));
        orders
    }

    /// The watch of the speaker was started, stopped or set back.
    pub fn time(&mut self, passed: Duration, is_running: bool, now: Instant) -> Vec<Order> {
        let passed = u64::try_from(passed.as_millis()).unwrap_or(u64::MAX);
        self.time = Time { passed, is_running };
        self.time_at = now;
        self.tell_all(now)
    }

    /// Has to be called about once in a second.
    pub fn tick(&mut self, now: Instant) -> Vec<Order> {
        let gone = |person: &Person, most| match person.place {
            Place::Away { since, .. } => now.saturating_duration_since(since) >= most,
            Place::AtDoor(_) | Place::Here { .. } => false,
        };
        let control = self.control.and_then(|id| self.people.get(id));
        let is_lost = control.is_some_and(|person| gone(person, CONTROL_WAITS));
        if is_lost {
            self.control = None;
        }
        let has_left = self.people.retain(|person| !gone(person, PLACE_WAITS));
        let is_time = now.saturating_duration_since(self.told_at) >= AGAIN;
        if is_lost || has_left || is_time {
            return self.tell_all(now);
        }
        Vec::new()
    }

    /// Ends the talk for everybody.
    #[must_use]
    pub fn end(self) -> Vec<Order> {
        let lines = self.people.all().iter().filter_map(Person::line);
        lines.flat_map(|line| sorry(line, Sorry::Over)).collect()
    }

    /// Tells all guests where the talk stands. Those at the door do not hear it.
    fn tell_all(&mut self, now: Instant) -> Vec<Order> {
        self.number += 1;
        self.told_at = now;
        let mut time = self.time;
        if time.is_running {
            let since = now.saturating_duration_since(self.time_at).as_millis();
            let since = u64::try_from(since).unwrap_or(u64::MAX);
            time.passed = time.passed.saturating_add(since);
        }
        let state = TalkState::new(
            self.number,
            self.shown,
            time,
            self.people.listed(),
            self.control,
            self.last.clone(),
        )
        .expect("no more are let in than fit, and control goes with its guest");
        let inside = self.people.all().iter().filter(|person| person.is_in());
        let lines = inside.filter_map(Person::line);
        lines
            .map(|line| Order::Tell(line, FromHost::State(state.clone())))
            .collect()
    }
}

/// Says why, and ends the connection.
fn sorry(line: Line, why: Sorry) -> [Order; 2] {
    [
        Order::Tell(line, FromHost::Sorry { why }),
        Order::Close(line),
    ]
}

/// Where an action leads from what the audience sees. `None` if there is no such slide.
fn target(from: View, action: Action) -> Option<View> {
    let last = from.count() - 1;
    let (slide, scene) = match action {
        Action::Next => ((from.slide() + 1).min(last), Scene::Slide),
        Action::Back => (from.slide().saturating_sub(1), Scene::Slide),
        Action::First => (0, Scene::Slide),
        Action::Last => (last, Scene::Slide),
        Action::GoTo(slide) => (slide, Scene::Slide),
        Action::Black => (from.slide(), Scene::Black),
        Action::White => (from.slide(), Scene::White),
        Action::Slide => (from.slide(), Scene::Slide),
    };
    View::new(from.deck(), slide, from.count(), scene)
}
