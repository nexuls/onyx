//! [`Control`]: pauses and cancels a job from outside.

use std::ops::ControlFlow;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};

/// Whether a job may go on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum State {
    /// It works.
    #[default]
    Running,
    /// It waits until it is resumed.
    Paused,
    /// It ends as soon as it can. There is no way back.
    Cancelled,
}

/// The brake of a job. Clones belong to the same job.
#[derive(Clone, Debug, Default)]
pub struct Control(Arc<Shared>);

#[derive(Debug, Default)]
struct Shared {
    state: Mutex<State>,
    changed: Condvar,
}

impl Control {
    /// Whether the job may go on.
    #[must_use]
    pub fn state(&self) -> State {
        *self.lock()
    }

    /// Lets the job wait at its next step.
    pub fn pause(&self) {
        self.set(State::Paused);
    }

    /// Lets a paused job go on.
    pub fn resume(&self) {
        self.set(State::Running);
    }

    /// Ends the job at its next step, also while it is paused.
    pub fn cancel(&self) {
        self.set(State::Cancelled);
    }

    /// For the work itself, between two steps: waits while the job is paused,
    /// and says whether it was cancelled.
    pub fn go_on(&self) -> ControlFlow<()> {
        let mut state = self.lock();
        while *state == State::Paused {
            state = self
                .0
                .changed
                .wait(state)
                .unwrap_or_else(PoisonError::into_inner);
        }
        if *state == State::Cancelled {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        }
    }

    fn set(&self, new: State) {
        let mut state = self.lock();
        if *state != State::Cancelled {
            *state = new;
        }
        self.0.changed.notify_all();
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        // A single value is never half written.
        self.0.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cancelled_job_stays_cancelled() {
        let control = Control::default();
        assert!(control.go_on().is_continue());
        control.cancel();
        control.resume();
        control.pause();
        assert!(control.go_on().is_break());
    }

    #[test]
    fn cancelling_wakes_a_paused_job() {
        let control = Control::default();
        control.pause();
        let worker = std::thread::spawn({
            let control = control.clone();
            move || control.go_on()
        });
        control.cancel();
        assert!(worker.join().unwrap().is_break());
    }
}
