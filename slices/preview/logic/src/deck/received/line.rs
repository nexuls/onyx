//! What the thread that opens pictures does, and what it shares with the deck.

use std::io;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use async_channel::Sender;
use onyx_platform::confined::Patience;

use super::cutting::{covers_all, cut};
use super::{Drawn, Received};
use crate::document::{Desk, PageSize};
use crate::picture::{Side, Unreadable};
use crate::queue::{PreviewError, held};
use crate::wire::{self, PagePart, Request};

/// For one picture.
const TIME: Duration = Duration::from_secs(10);
/// A helper without work goes after this time.
const REST: Duration = Duration::from_secs(20);

/// What the thread that opens pictures shares with the deck.
#[derive(Debug)]
pub(super) struct Line {
    pub(super) state: Mutex<State>,
    pub(super) changed: Condvar,
}

#[derive(Debug)]
pub(super) struct State {
    pub(super) slides: Vec<Packed>,
    pub(super) questions: Vec<Question>,
    pub(super) closed: bool,
}

/// The pictures of a slide, as they came.
#[derive(Clone, Debug, Default)]
pub(super) struct Packed {
    pub(super) small: Option<Arc<[u8]>>,
    pub(super) full: Option<Arc<[u8]>>,
}

#[derive(Debug)]
pub(super) struct Question {
    pub(super) slide: usize,
    pub(super) page: PageSize,
    pub(super) part: PagePart,
    pub(super) answer: Sender<Drawn>,
}

impl State {
    /// A question that can be answered now, and the picture for it.
    fn next(&mut self) -> Option<(Question, Arc<[u8]>)> {
        self.questions.retain(|it| !it.answer.is_closed());
        let found = self.questions.iter().enumerate().find_map(|(at, it)| {
            let packed = self.slides.get(it.slide)?;
            let is_small = it.part.width.max(it.part.height) <= Received::SMALL;
            let small = packed.small.as_ref().filter(|_| is_small);
            Some((at, Arc::clone(small.or(packed.full.as_ref())?)))
        });
        found.map(|(at, picture)| (self.questions.remove(at), picture))
    }
}

impl Line {
    pub(super) fn lock(&self) -> MutexGuard<'_, State> {
        // Nothing is left half done under this lock.
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn close(&self) {
        let mut state = self.lock();
        state.closed = true;
        state.questions.clear();
        drop(state);
        self.changed.notify_all();
    }

    /// Answers until the deck is gone.
    pub(super) fn serve(&self, desk: io::Result<Desk>) {
        let mut desk = match desk {
            Ok(desk) => desk,
            Err(error) => {
                log::warn!("no helper for the slides of a talk: {error}");
                return self.close();
            }
        };
        while let Some((question, picture)) = self.wait(&mut desk) {
            let given_up = || question.answer.is_closed() || self.lock().closed;
            let drawn = open(&mut desk, &picture, &question, &given_up);
            // Fails when nobody waits any more.
            drop(question.answer.try_send(drawn));
        }
    }

    /// Returns `None` when the deck is gone.
    fn wait(&self, desk: &mut Desk) -> Option<(Question, Arc<[u8]>)> {
        let mut state = self.lock();
        loop {
            if state.closed {
                return None;
            }
            if let Some(next) = state.next() {
                return Some(next);
            }
            let woken = self.changed.wait_timeout(state, REST);
            let (guard, time) = woken.unwrap_or_else(PoisonError::into_inner);
            state = guard;
            if time.timed_out() {
                // Takes a moment, and the interface may need the lock.
                drop(state);
                desk.rest();
                state = self.lock();
            }
        }
    }
}

/// Has a picture opened, and gives the part of it. It may have fewer pixels than were asked
/// for, but it is all of the part.
fn open(
    desk: &mut Desk,
    picture: &[u8],
    &Question { page, part, .. }: &Question,
    given_up: &dyn Fn() -> bool,
) -> Drawn {
    let file = held(picture).map_err(PreviewError::NoHelper)?;
    let is_all = covers_all(page, part);
    let side = if is_all {
        Side::new(part.width.max(part.height))
    } else {
        Side::LARGEST
    };
    let patience = Patience {
        time: TIME,
        given_up,
    };
    let reply = desk.ask(&file, &Request::picture(side), patience)?;
    let picture = wire::parse_reply(reply, side)?.picture;
    if is_all {
        return Ok(picture);
    }
    Ok(cut(&picture, page, part).ok_or(Unreadable::Broken)?)
}
