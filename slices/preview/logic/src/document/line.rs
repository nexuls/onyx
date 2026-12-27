//! [`Line`]: the questions to a document, those for pictures first, and who answers them.

use std::collections::VecDeque;
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use async_channel::Sender;

use super::Words;
use super::reader::Reader;
use crate::picture::Picture;
use crate::queue::PreviewError;
use crate::wire::PagePart;

/// How long a helper keeps a document open for nobody. Opening it again takes a moment.
const REST: Duration = Duration::from_secs(20);
/// A question that nobody waits for any more still gets this long. Ending the helper means
/// to open the document again.
const GRACE: Duration = Duration::from_millis(400);

pub(super) type Drawn = Result<Picture, PreviewError>;
pub(super) type Read = Result<Words, PreviewError>;

/// Who waits for something.
#[derive(Debug, Default)]
pub(super) struct Line {
    waiting: Mutex<Waiting>,
    changed: Condvar,
}

#[derive(Debug, Default)]
struct Waiting {
    parts: VecDeque<(usize, PagePart, Sender<Drawn>)>,
    words: VecDeque<(usize, Sender<Read>)>,
    closed: bool,
}

pub(super) enum Question {
    Part(usize, PagePart, Sender<Drawn>),
    Words(usize, Sender<Read>),
}

impl Waiting {
    fn next(&mut self) -> Option<Question> {
        while let Some((page, part, answer)) = self.parts.pop_front() {
            if !answer.is_closed() {
                return Some(Question::Part(page, part, answer));
            }
        }
        while let Some((page, answer)) = self.words.pop_front() {
            if !answer.is_closed() {
                return Some(Question::Words(page, answer));
            }
        }
        None
    }
}

impl Line {
    pub(super) fn ask(&self, question: Question) {
        let mut waiting = self.lock();
        match question {
            Question::Part(page, part, answer) => waiting.parts.push_back((page, part, answer)),
            Question::Words(page, answer) => waiting.words.push_back((page, answer)),
        }
        drop(waiting);
        self.changed.notify_all();
    }

    /// Whoever answers stops at the next occasion.
    pub(super) fn close(&self) {
        self.lock().closed = true;
        self.changed.notify_all();
    }

    fn lock(&self) -> MutexGuard<'_, Waiting> {
        // Nothing is left half done under this lock.
        self.waiting.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Answers until the document is closed.
    pub(super) fn serve(&self, reader: &mut Reader) {
        while let Some(question) = self.wait(reader) {
            // Sending fails when nobody waits any more.
            match question {
                Question::Part(page, part, answer) => {
                    let start = Instant::now();
                    let gone = || self.is_vain(start, answer.is_closed());
                    let drawn = reader.part(page, part, &gone);
                    drop(answer.try_send(drawn));
                }
                Question::Words(page, answer) => {
                    let start = Instant::now();
                    let gone = || self.is_vain(start, answer.is_closed());
                    let read = reader.words(page, &gone);
                    drop(answer.try_send(read));
                }
            }
        }
    }

    /// Whether to stop in the middle of an answer.
    fn is_vain(&self, start: Instant, nobody_waits: bool) -> bool {
        (nobody_waits && start.elapsed() > GRACE) || self.lock().closed
    }

    /// Returns `None` when the document was closed.
    fn wait(&self, reader: &mut Reader) -> Option<Question> {
        let mut waiting = self.lock();
        let mut rested = false;
        loop {
            if waiting.closed {
                return None;
            }
            if let Some(question) = waiting.next() {
                return Some(question);
            }
            if rested {
                let woken = self.changed.wait(waiting);
                waiting = woken.unwrap_or_else(PoisonError::into_inner);
                continue;
            }
            let woken = self.changed.wait_timeout(waiting, REST);
            let (guard, time) = woken.unwrap_or_else(PoisonError::into_inner);
            waiting = guard;
            if time.timed_out() {
                // Takes a moment, and the interface may need the lock.
                drop(waiting);
                reader.rest();
                rested = true;
                waiting = self.lock();
            }
        }
    }
}
