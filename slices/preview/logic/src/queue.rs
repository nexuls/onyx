//! [`Previews`]: who waits for a picture, and who comes first.
//!
//! A few threads take work from three lines, each with a helper of its own. One thread
//! serves only files that were opened, so that nobody waits for the thumbnails of a
//! folder. Work is cancelled by dropping the receiver of its answer, which is what a view
//! does anyway when it is gone.

use std::collections::{HashMap, VecDeque};
use std::io;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, SystemTime};

use async_channel::{Receiver, Sender};
use onyx_core::AbsPath;
use onyx_fs::{ChangeError, open_file};
use onyx_platform::confined::{AskError, Confined, Patience, Program};

use crate::picture::{Decoded, Side, Unreadable};
use crate::{helper, wire};

#[cfg(test)]
mod tests;

/// A helper without work goes after this time, and its memory with it.
const REST: Duration = Duration::from_secs(10);

/// How much somebody waits for a picture. The first come first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Urgency {
    /// The user opened this file, and looks at an empty place.
    Opened,
    /// One of many that can be seen.
    Visible,
    /// May be seen soon.
    Ahead,
}

impl Urgency {
    /// How long a file may take. People wait for one that they opened, but one bad file
    /// must not hold up a whole folder.
    fn time(self) -> Duration {
        match self {
            Self::Opened => Duration::from_secs(20),
            Self::Visible | Self::Ahead => Duration::from_secs(5),
        }
    }
}

/// Why there is no picture.
#[derive(Debug, thiserror::Error)]
pub enum PreviewError {
    /// The file is gone, may not be read, or is a pipe or a device.
    #[error(transparent)]
    NotOpened(#[from] ChangeError),
    /// The system does not let us start a helper. The file may be fine.
    #[error("files cannot be read safely now: {0}")]
    NoHelper(#[source] io::Error),
    /// The file is to blame.
    #[error(transparent)]
    Unreadable(#[from] Unreadable),
}

/// What comes in the end.
pub type Answer = Result<Decoded, PreviewError>;

/// Reads files for the whole app. Dropping it ends the helpers.
#[derive(Debug)]
pub struct Previews(Arc<Shared>);

#[derive(Debug, Default)]
struct Shared {
    state: Mutex<State>,
    changed: Condvar,
}

#[derive(Debug, Default)]
struct State {
    opened: VecDeque<Work>,
    visible: VecDeque<Work>,
    ahead: VecDeque<Work>,
    /// Files that failed, as they were then. They are not tried again by themselves.
    failed: HashMap<AbsPath, (Mark, Unreadable)>,
    closed: bool,
}

#[derive(Debug)]
struct Work {
    path: AbsPath,
    side: Side,
    urgency: Urgency,
    answer: Sender<Answer>,
}

/// Tells whether a file has changed.
type Mark = (u64, Option<SystemTime>);

/// What a thread takes from the lines.
#[derive(Clone, Copy, Debug)]
enum Duty {
    OnlyOpened,
    Everything,
}

impl Previews {
    /// Starts the threads. Helpers start with the first work.
    ///
    /// # Errors
    ///
    /// Fails when the system does not say which program is running.
    pub fn start() -> io::Result<Self> {
        Ok(Self::with(&helper::program()?))
    }

    fn with(program: &Program) -> Self {
        let shared = Arc::new(Shared::default());
        for duty in [Duty::OnlyOpened, Duty::Everything, Duty::Everything] {
            let (shared, helper) = (Arc::clone(&shared), helper::start(program.clone()));
            let thread = thread::Builder::new().name("preview".into());
            if let Err(error) = thread.spawn(move || shared.work(duty, helper)) {
                log::error!("no thread for previews: {error}");
            }
        }
        Self(shared)
    }

    /// Asks for a picture that fits into a square. It never waits, and so may be called
    /// from the interface. Dropping the receiver cancels the work.
    #[must_use]
    pub fn read(&self, path: AbsPath, side: Side, urgency: Urgency) -> Receiver<Answer> {
        let (answer, receiver) = async_channel::bounded(1);
        let work = Work {
            path,
            side,
            urgency,
            answer,
        };
        let mut state = self.0.lock();
        match urgency {
            Urgency::Opened => state.opened.push_back(work),
            Urgency::Visible => state.visible.push_back(work),
            Urgency::Ahead => state.ahead.push_back(work),
        }
        drop(state);
        // Not every thread does all work.
        self.0.changed.notify_all();
        receiver
    }
}

impl Drop for Previews {
    fn drop(&mut self) {
        self.0.lock().closed = true;
        self.0.changed.notify_all();
    }
}

impl State {
    fn next(&mut self, duty: Duty) -> Option<Work> {
        loop {
            let opened = self.opened.pop_front();
            let work = match duty {
                Duty::OnlyOpened => opened,
                Duty::Everything => opened
                    .or_else(|| self.visible.pop_front())
                    .or_else(|| self.ahead.pop_front()),
            }?;
            if !work.answer.is_closed() {
                return Some(work);
            }
        }
    }
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        // Nothing is left half done under this lock.
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn work(&self, duty: Duty, mut helper: Confined) {
        while let Some(work) = self.wait(duty, &mut helper) {
            let answer = self.read(&work, &mut helper);
            // Fails when nobody waits any more.
            let _ = work.answer.try_send(answer);
        }
    }

    /// Returns `None` when the app needs no more pictures.
    fn wait(&self, duty: Duty, helper: &mut Confined) -> Option<Work> {
        let mut rested = false;
        let mut state = self.lock();
        loop {
            if state.closed {
                return None;
            }
            if let Some(work) = state.next(duty) {
                return Some(work);
            }
            if rested {
                let waited = self.changed.wait(state);
                state = waited.unwrap_or_else(PoisonError::into_inner);
                continue;
            }
            let waited = self.changed.wait_timeout(state, REST);
            let (guard, time) = waited.unwrap_or_else(PoisonError::into_inner);
            state = guard;
            if time.timed_out() {
                // Takes a moment, and the interface may need the lock.
                drop(state);
                helper.rest();
                rested = true;
                state = self.lock();
            }
        }
    }

    fn read(&self, work: &Work, helper: &mut Confined) -> Answer {
        let file = open_file(&work.path)?;
        let metadata = file.metadata().map_err(ChangeError::from)?;
        let mark = (metadata.len(), metadata.modified().ok());
        // Whoever opens a file again wants it tried again.
        if work.urgency != Urgency::Opened
            && let Some((then, reason)) = self.lock().failed.get(&work.path)
            && *then == mark
        {
            return Err((*reason).into());
        }

        let given_up = || work.answer.is_closed() || self.lock().closed;
        let patience = Patience {
            time: work.urgency.time(),
            given_up: &given_up,
        };
        let result = match helper.ask(&file, &wire::request(work.side), patience) {
            Ok(reply) => wire::parse_reply(reply, work.side),
            Err(AskError::NotStarted(error)) => {
                log::warn!("no helper for previews: {error}");
                return Err(PreviewError::NoHelper(error));
            }
            Err(AskError::Died) => Err(Unreadable::Harmful),
            Err(AskError::Late) => Err(Unreadable::TooSlow),
            // Nobody will see this, and it says nothing about the file.
            Err(AskError::GivenUp) => return Err(Unreadable::TooSlow.into()),
        };
        let mut state = self.lock();
        match &result {
            Ok(_) => state.failed.remove(&work.path),
            Err(reason) => {
                log::debug!("no picture of {}: {reason}", work.path.as_path().display());
                state.failed.insert(work.path.clone(), (mark, *reason))
            }
        };
        drop(state);
        Ok(result?)
    }
}
