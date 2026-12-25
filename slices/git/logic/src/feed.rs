//! [`Feed`]: keeps the state of a repository current.
//!
//! One thread belongs to each repository that is open. It watches the files and the
//! data of git first and then reads, so that nothing is missed in between, and never
//! reads twice at once. Changes made in a terminal arrive in the same way as ours.
//!
//! What git says is always read as a whole. An event only tells that it is time to.

use std::sync::Arc;
use std::sync::mpsc::{Sender, channel};
use std::thread;

use onyx_core::MarkedPaths;
use onyx_jobs::Control;

use crate::{GitError, Repository, Status, Unfinished};

mod places;
mod watches;
mod worker;

use places::Signal;
use watches::Way;
use worker::Worker;

/// Everything that is shown of a repository without asking for more.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct State {
    /// The branch and the changed files.
    pub status: Status,
    /// What was stopped half way.
    pub unfinished: Option<Unfinished>,
    /// Where all branches and tags are.
    pub references: References,
    /// What lists and trees show of the changed files.
    pub marks: Arc<MarkedPaths>,
}

/// Where all branches and tags were at one moment. Only good for telling that one of
/// them has moved, since then the history is another one.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct References(Arc<[u8]>);

/// A repository at one moment. Cheap to clone.
#[derive(Clone, Debug)]
pub struct Snapshot {
    /// Its state, or why it cannot be read.
    pub state: Result<Arc<State>, Arc<GitError>>,
    /// Whether changes are noticed. Otherwise call [`Feed::refresh`] now and then,
    /// for example when the window gets the focus.
    pub live: bool,
    /// Counts how often it was read. A file that was changed already can change again,
    /// and then the state is the same but its diff is not.
    pub reading: u64,
}

/// Follows a repository. Dropping it stops the work, also a git that is running.
#[derive(Debug)]
pub struct Feed {
    signals: Sender<Signal>,
    control: Control,
}

impl Feed {
    /// Starts to follow a repository. `publish` is called on another thread, at first
    /// as soon as the state is known, and then after every change. An unchanged state is
    /// the same [`Arc`].
    pub fn open(repository: Repository, publish: impl FnMut(Snapshot) + Send + 'static) -> Self {
        Self::open_in(Way::of_system(), repository, publish)
    }

    fn open_in(
        way: Way,
        repository: Repository,
        publish: impl FnMut(Snapshot) + Send + 'static,
    ) -> Self {
        let (signals, inbox) = channel();
        let control = Control::default();
        let worker = Worker::new(
            repository,
            way,
            publish,
            control.clone(),
            signals.clone(),
            inbox,
        );
        let thread = thread::Builder::new().name("git feed".into());
        if let Err(error) = thread.spawn(move || worker.run()) {
            log::error!("could not start a thread for a repository: {error}");
        }
        Self { signals, control }
    }

    /// Reads again at once.
    pub fn refresh(&self) {
        // Fails only if the thread is gone, and then nobody can act on it.
        let _ = self.signals.send(Signal::Refresh);
    }
}

impl Drop for Feed {
    fn drop(&mut self) {
        self.control.cancel();
        // Wakes the thread, so that it notices.
        let _ = self.signals.send(Signal::Refresh);
    }
}

#[cfg(test)]
mod tests;
