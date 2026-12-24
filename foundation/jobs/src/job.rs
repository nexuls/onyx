//! [`Job`] and [`Worker`]: the two ends of a job.

use std::ops::ControlFlow;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::Duration;

use async_channel::{Receiver, Sender};

use crate::Control;

/// Folders can lie in each other a few thousand times, and work on them usually
/// calls itself for each. Only what is used takes memory.
const STACK: usize = 32 << 20;

/// How often a waiting job looks whether it was cancelled.
const GLANCE: Duration = Duration::from_millis(50);

/// A job as seen from outside. Dropping it does not end the work.
///
/// `P` says how far it is, `Q` is what it may ask, `A` an answer to that, and
/// `R` the result.
#[derive(Debug)]
pub struct Job<P, Q, A, R> {
    /// Pauses and cancels it.
    pub control: Control,
    /// How far it is. Only the latest value waits here.
    pub progress: Receiver<P>,
    /// Questions, and at last the result. Closed without a result if the work
    /// broke down.
    pub events: Receiver<Event<Q, A, R>>,
}

/// Something that has to be seen.
#[derive(Debug)]
pub enum Event<Q, A, R> {
    /// The job waits for an answer.
    Asked(Question<Q, A>),
    /// The job is over.
    Finished(R),
}

/// A question of a waiting job. Dropping it cancels the job, since it could
/// never go on.
#[derive(Debug)]
pub struct Question<Q, A> {
    /// What it wants to know.
    pub about: Q,
    answer: mpsc::Sender<A>,
}

impl<Q, A> Question<Q, A> {
    /// Lets the job go on.
    pub fn answer(self, answer: A) {
        // Fails when the job was cancelled in the meantime.
        let _ = self.answer.send(answer);
    }
}

/// A job as seen from inside.
#[derive(Debug)]
pub struct Worker<P, Q, A, R> {
    control: Control,
    progress: Sender<P>,
    events: Sender<Event<Q, A, R>>,
}

impl<P, Q, A, R> Job<P, Q, A, R>
where
    P: Send + 'static,
    Q: Send + 'static,
    A: Send + 'static,
    R: Send + 'static,
{
    /// Runs `work` on a thread with a name.
    pub fn start(name: &str, work: impl FnOnce(&Worker<P, Q, A, R>) -> R + Send + 'static) -> Self {
        let (progress, progress_out) = async_channel::bounded(1);
        let (events, events_out) = async_channel::bounded(1);
        let control = Control::default();
        let worker = Worker {
            control: control.clone(),
            progress,
            events,
        };
        let thread = std::thread::Builder::new().name(name.to_owned());
        let started = thread.stack_size(STACK).spawn(move || {
            let result = work(&worker);
            // Fails when nobody is interested any more.
            let _ = worker.events.send_blocking(Event::Finished(result));
        });
        if let Err(error) = started {
            // The channels are closed now, which says enough to the caller.
            log::error!("no thread for {name}: {error}");
        }
        Self {
            control,
            progress: progress_out,
            events: events_out,
        }
    }
}

impl<P, Q, A, R> Worker<P, Q, A, R> {
    /// To be called between two steps: waits while the job is paused, and says
    /// whether it was cancelled.
    pub fn go_on(&self) -> ControlFlow<()> {
        self.control.go_on()
    }

    /// Tells how far the job is, in place of an older value that nobody saw.
    pub fn report(&self, progress: P) {
        let _ = self.progress.force_send(progress);
    }

    /// Asks the user, and waits. Returns `None` when the job was cancelled
    /// instead.
    pub fn ask(&self, about: Q) -> Option<A> {
        let (answer, answered) = mpsc::channel();
        let question = Question { about, answer };
        self.events.send_blocking(Event::Asked(question)).ok()?;
        loop {
            match answered.recv_timeout(GLANCE) {
                Ok(answer) => return Some(answer),
                Err(RecvTimeoutError::Timeout) => {
                    if self.control.state() == crate::State::Cancelled {
                        return None;
                    }
                }
                Err(RecvTimeoutError::Disconnected) => {
                    self.control.cancel();
                    return None;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    type Sum = Job<u32, &'static str, u32, u32>;

    fn sum() -> Sum {
        Job::start("test", |worker| {
            let mut sum = 0;
            while let Some(more) = worker.ask("how many more?") {
                sum += more;
                worker.report(sum);
                if more == 0 {
                    break;
                }
            }
            sum
        })
    }

    #[test]
    fn a_job_asks_and_finishes() {
        let job = sum();
        for answer in [1, 2, 0] {
            let Ok(Event::Asked(question)) = job.events.recv_blocking() else {
                panic!("no question");
            };
            question.answer(answer);
        }
        let end = job.events.recv_blocking().unwrap();
        assert!(matches!(end, Event::Finished(3)));
        // Only the latest is kept.
        assert_eq!(job.progress.recv_blocking(), Ok(3));
        assert!(job.progress.recv_blocking().is_err());
    }

    #[test]
    fn an_unanswered_question_ends_the_job() {
        let job = sum();
        drop(job.events.recv_blocking());
        let end = job.events.recv_blocking().unwrap();
        assert!(matches!(end, Event::Finished(0)));

        let job = sum();
        let question = job.events.recv_blocking();
        job.control.cancel();
        let end = job.events.recv_blocking().unwrap();
        assert!(matches!(end, Event::Finished(0)));
        drop(question);
    }
}
