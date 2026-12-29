//! [`Pulse`]: measures the connection between the host and one guest, on either side.
//!
//! It asks again and again whether they are there, and looks when the answer comes. On a
//! direct way this has a channel where nothing is sent twice, or a lost packet would only look
//! like a slow one. The page measures its own side in the same way, in pulse.js.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use onyx_talk::{FromGuest, FromHost, Outcome};

use crate::quality::{Loss, Quality, Way};
use crate::secret::Side;

/// Between two questions on the direct way. Through the meeting point it is less often, since
/// that costs somebody.
const DIRECT: Duration = Duration::from_secs(2);
const MEETING: Duration = Duration::from_secs(4);
/// The first question after somebody was let in, when the slides are on their way.
const FIRST: Duration = Duration::from_millis(500);
/// An answer that takes longer is lost.
const LATE: Duration = Duration::from_secs(3);
/// Questions that are remembered: a minute on the direct way.
const MOST: usize = 30;
/// The latency is the middle one of so many, so that one slow answer does not move it.
const RECENT: usize = 5;

#[derive(Debug)]
struct Question {
    number: u32,
    asked: Instant,
    took: Option<Duration>,
}

#[derive(Debug)]
pub(super) struct Pulse {
    /// Ours.
    side: Side,
    way: Way,
    number: u32,
    questions: VecDeque<Question>,
    /// Stays while no answer comes.
    latency: Option<Duration>,
    due: Instant,
    /// Bytes to the other side and from there, since then.
    bytes: (u64, u64),
    since: Instant,
    /// The same in a second, the last time that was looked at.
    speed: (u64, u64),
    /// The highest number of an act, so that one that is sent again does not count.
    acts: u32,
    act: Option<(u32, Instant)>,
    /// How long the last one took, as far as this side can see: for the host until it was done,
    /// and for the guest until they heard of that.
    ours: Option<Duration>,
}

impl Pulse {
    pub(super) fn new(side: Side, now: Instant) -> Self {
        Self {
            side,
            way: Way::Meeting,
            number: 0,
            questions: VecDeque::new(),
            latency: None,
            due: now,
            bytes: (0, 0),
            since: now,
            speed: (0, 0),
            acts: 0,
            act: None,
            ours: None,
        }
    }

    /// They were let in.
    pub(super) fn begin(&mut self, now: Instant) {
        self.due = now + FIRST;
    }

    /// They are connected directly now, and nothing that was measured before holds.
    pub(super) fn go_direct(&mut self, now: Instant) {
        self.way = Way::Direct;
        self.questions.clear();
        self.latency = None;
        self.due = now;
    }

    pub(super) const fn due(&self) -> Instant {
        self.due
    }

    /// Gives the number of the next question, once it is due.
    pub(super) fn ask(&mut self, now: Instant) -> Option<u32> {
        if now < self.due {
            return None;
        }
        self.due = now
            + match self.way {
                Way::Direct => DIRECT,
                Way::Meeting => MEETING,
            };
        let seconds = now.saturating_duration_since(self.since).as_millis().max(1);
        let speed =
            |bytes: u64| u64::try_from(u128::from(bytes) * 1000 / seconds).unwrap_or(u64::MAX);
        self.speed = (speed(self.bytes.0), speed(self.bytes.1));
        (self.bytes, self.since) = ((0, 0), now);
        self.number = self.number.wrapping_add(1);
        if self.questions.len() == MOST {
            self.questions.pop_front();
        }
        self.questions.push_back(Question {
            number: self.number,
            asked: now,
            took: None,
        });
        Some(self.number)
    }

    /// An answer has come. Whether it tells anything.
    pub(super) fn answered(&mut self, number: u32, now: Instant) -> bool {
        let mut open = self.questions.iter_mut();
        let Some(question) = open.find(|it| it.number == number && it.took.is_none()) else {
            return false;
        };
        question.took = Some(now.saturating_duration_since(question.asked));
        let mut recent: Vec<_> = self.times().rev().take(RECENT).collect();
        recent.sort_unstable();
        self.latency = recent.get(recent.len() / 2).copied();
        true
    }

    /// Whether the question before the last one has no answer, so that nothing else would
    /// tell of it.
    pub(super) fn is_missing(&self) -> bool {
        let before = self.questions.iter().rev().nth(1);
        before.is_some_and(|it| it.took.is_none())
    }

    pub(super) const fn sent(&mut self, bytes: usize) {
        self.bytes.0 += bytes as u64;
    }

    pub(super) const fn got(&mut self, bytes: usize) {
        self.bytes.1 += bytes as u64;
    }

    /// The guest says this.
    pub(super) const fn heard(&mut self, words: &FromGuest, now: Instant) {
        if let FromGuest::Act(act) = words
            && act.number > self.acts
        {
            self.acts = act.number;
            self.act = Some((act.number, now));
        }
    }

    /// The host says this to them.
    pub(super) fn tells(&mut self, words: &FromHost, now: Instant) {
        let FromHost::Answer { number, outcome } = words else {
            return;
        };
        if let Some((_, begun)) = self.act.take_if(|(act, _)| act == number)
            && matches!(outcome, Outcome::Done | Outcome::NotDrawn)
        {
            self.ours = Some(now.saturating_duration_since(begun));
        }
    }

    fn times(&self) -> impl DoubleEndedIterator<Item = Duration> {
        self.questions.iter().filter_map(|it| it.took)
    }

    /// `None` until the first answer.
    pub(super) fn quality(&self, now: Instant) -> Option<Quality> {
        let latency = self.latency?;
        let times: Vec<_> = self.times().collect();
        let steps = times.windows(2).map(|it| it[0].abs_diff(it[1]));
        let between = u32::try_from(times.len().saturating_sub(1)).unwrap_or(u32::MAX);
        let jitter = steps.sum::<Duration>() / between.max(1);
        let (to_guest, from_guest) = match self.side {
            Side::Host => self.speed,
            Side::Guest => (self.speed.1, self.speed.0),
        };
        let way = match self.side {
            Side::Host => latency,
            Side::Guest => Duration::ZERO,
        };
        Some(Quality {
            way: self.way,
            latency,
            jitter,
            loss: self.loss(now),
            delay: self.ours.map(|ours| ours + way),
            to_guest,
            from_guest,
        })
    }

    fn loss(&self, now: Instant) -> Option<Loss> {
        if self.way == Way::Meeting {
            return None;
        }
        let is_late = |it: &Question| now.saturating_duration_since(it.asked) >= LATE;
        let (mut lost, mut of) = (0, 0);
        for question in &self.questions {
            let is_lost = question.took.is_none() && is_late(question);
            lost += u32::from(is_lost);
            of += u32::from(is_lost || question.took.is_some());
        }
        (of > 0).then_some(Loss { lost, of })
    }
}

#[cfg(test)]
mod tests;
