//! [`Queue`]: what was decoded and not yet shown or heard. When it is full, whoever fills it
//! waits, and `ffmpeg` behind it as well.

use std::collections::VecDeque;
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};

#[derive(Debug)]
pub(crate) struct Queue<T> {
    state: Mutex<State<T>>,
    taken: Condvar,
    room: usize,
}

#[derive(Debug)]
struct State<T> {
    items: VecDeque<T>,
    phase: Phase,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    /// More may come.
    Filling,
    /// This is all.
    Finished,
    /// Nobody wants it any more.
    Abandoned,
}

impl<T> Queue<T> {
    pub(crate) fn new(room: usize) -> Self {
        Self {
            state: Mutex::new(State {
                items: VecDeque::new(),
                phase: Phase::Filling,
            }),
            taken: Condvar::new(),
            room,
        }
    }

    /// Waits for room. False when nobody wants more.
    pub(crate) fn push(&self, item: T) -> bool {
        let state = self.lock();
        let is_full =
            |state: &mut State<T>| state.items.len() >= self.room && state.phase == Phase::Filling;
        let state = self.taken.wait_while(state, is_full);
        let mut state = state.unwrap_or_else(PoisonError::into_inner);
        if state.phase != Phase::Filling {
            return false;
        }
        state.items.push_back(item);
        true
    }

    pub(crate) fn pop(&self) -> Option<T> {
        let item = self.lock().items.pop_front();
        self.taken.notify_one();
        item
    }

    /// Nothing more comes. What is there can still be taken.
    pub(crate) fn finish(&self) {
        let mut state = self.lock();
        if state.phase == Phase::Filling {
            state.phase = Phase::Finished;
        }
    }

    /// Throws everything away, and lets go whoever waits for room.
    pub(crate) fn abandon(&self) {
        let mut state = self.lock();
        state.phase = Phase::Abandoned;
        state.items.clear();
        drop(state);
        self.taken.notify_all();
    }

    pub(crate) fn is_abandoned(&self) -> bool {
        self.lock().phase == Phase::Abandoned
    }

    /// Everything was taken, and nothing more comes.
    pub(crate) fn is_over(&self) -> bool {
        let state = self.lock();
        state.items.is_empty() && state.phase != Phase::Filling
    }

    /// There are at least so many, or as many as there will ever be.
    pub(crate) fn has(&self, count: usize) -> bool {
        let state = self.lock();
        state.items.len() >= count.min(self.room) || state.phase != Phase::Filling
    }

    /// What waits to be taken.
    pub(crate) fn len(&self) -> usize {
        self.lock().items.len()
    }

    #[cfg(test)]
    fn is_full(&self) -> bool {
        self.len() >= self.room
    }

    /// Nothing is ever half changed here, so a panic elsewhere does no harm.
    fn lock(&self) -> MutexGuard<'_, State<T>> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::time::Duration;

    use super::*;

    #[test]
    fn a_full_queue_waits_until_something_is_taken() {
        let queue = Arc::new(Queue::new(2));
        let filling = std::thread::spawn({
            let queue = Arc::clone(&queue);
            move || {
                let all = (0..5).all(|number| queue.push(number));
                queue.finish();
                all
            }
        });
        while !queue.is_full() {
            std::thread::sleep(Duration::from_millis(1));
        }
        let mut taken = Vec::new();
        while !queue.is_over() {
            taken.extend(queue.pop());
        }
        assert_eq!(taken, [0, 1, 2, 3, 4]);
        assert!(filling.join().unwrap());
    }

    #[test]
    fn whoever_waits_is_let_go() {
        let queue = Arc::new(Queue::new(1));
        assert!(queue.push(1));
        let waiting = std::thread::spawn({
            let queue = Arc::clone(&queue);
            move || queue.push(2)
        });
        std::thread::sleep(Duration::from_millis(20));
        queue.abandon();
        assert!(!waiting.join().unwrap());
        assert!(queue.is_over() && queue.has(1));
    }
}
