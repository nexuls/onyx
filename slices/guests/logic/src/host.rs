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
    Act, Action, Deed, FromHost, GuestId, GuestName, Outcome, Scene, Shown, TalkState, Time, Touch,
    View,
};

use crate::room::{Line, News, Post, Room};

use self::drawing::Drawing;
pub use self::role::{Person, Role};
use self::signals::Signalling;

mod acts;
mod drawing;
mod role;
mod signals;
#[cfg(test)]
mod tests;

/// Whoever had control keeps it that long without a connection.
const CONTROL_WAITS: Duration = Duration::from_secs(20);
/// The state is told again after that, in case that one was lost.
const AGAIN: Duration = Duration::from_secs(5);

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
    /// Do on the slide what the hand of the guest with control does.
    Touch(Touch),
    /// That hand is gone. What it has begun to draw is finished.
    Rest,
}

impl From<Post> for Order {
    fn from(post: Post) -> Self {
        match post {
            Post::Tell(line, words) => Self::Tell(line, words),
            Post::Close(line) => Self::Close(line),
        }
    }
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
    room: Room<Role>,
    /// What the speaker is called.
    name: GuestName,
    /// One, or nobody. That there are never two is this type.
    control: Option<GuestId>,
    shown: Shown,
    phase: Phase,
    time: Time,
    /// When the time was told.
    time_at: Instant,
    last: Option<Deed>,
    signalling: Signalling,
    drawing: Drawing,
    /// Of the last state.
    number: u32,
    told_at: Instant,
}

impl Host {
    /// Begins without guests. The view has to be before the audience already.
    #[must_use]
    pub fn new(view: View, name: GuestName, now: Instant) -> Self {
        Self {
            room: Room::new(),
            name,
            control: None,
            shown: Shown { number: 1, view },
            phase: Phase::Still,
            time: Time {
                passed: 0,
                is_running: true,
            },
            time_at: now,
            last: None,
            signalling: Signalling::default(),
            drawing: Drawing::default(),
            number: 0,
            told_at: now,
        }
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
        let mut news = self.room.tick(now);
        let is_gone = |id: &GuestId| self.room.is_away(*id, CONTROL_WAITS, now);
        if self.control.as_ref().is_some_and(is_gone) {
            self.control = None;
            news.is_changed = true;
        }
        news.is_changed |= self.signalling.tick(now);
        news.is_changed |= now.saturating_duration_since(self.told_at) >= AGAIN;
        self.follow(news, now)
    }

    /// Ends the talk for everybody.
    #[must_use]
    pub fn end(self) -> Vec<Order> {
        self.room.end().into_iter().map(Order::from).collect()
    }

    /// Says what the room has to say, and then to all what is new. Control never stays with
    /// somebody who is not in.
    fn follow(&mut self, news: News, now: Instant) -> Vec<Order> {
        self.control = self.control.filter(|id| self.room.guest(*id).is_some());
        let mut orders = Vec::new();
        for post in news.posts {
            let welcome = match &post {
                Post::Tell(line, FromHost::Welcome { .. }) => Some(*line),
                Post::Tell(..) | Post::Close(_) => None,
            };
            orders.push(Order::from(post));
            orders.extend(
                welcome
                    .into_iter()
                    .flat_map(|line| self.begin_drawing(line)),
            );
        }
        if news.is_changed {
            orders.extend(self.tell_all(now));
        }
        orders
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
            self.name.clone(),
            self.listed(),
            self.control,
            self.last.clone(),
        )
        .expect("no more are let in than fit, and control goes with its guest");
        let sent = self.signalling.sent().cloned().collect();
        let state = state.with_signals(self.signalling.buttons.clone(), sent);
        let posts = self.room.tell_all(&FromHost::State(state));
        // Whatever ends their control, or takes them away, comes by here.
        let rest = self.rest_hand();
        rest.into_iter()
            .chain(posts.into_iter().map(Order::from))
            .collect()
    }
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
