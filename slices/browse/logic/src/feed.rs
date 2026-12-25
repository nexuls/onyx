//! [`Feed`]: keeps the rows of one folder current.
//!
//! Each open folder has one thread, which does its work in a fixed order:
//!
//! 1. Start watching, then list. A change during the listing is then noticed
//!    and applied after it, so nothing falls between the two.
//! 2. Wait for signals: hints from the watch, and wishes of the interface.
//! 3. Collect signals for a moment, act on all of them, publish once.
//!
//! What is in the folders is counted by a second thread, the `counter`, since each of
//! them may be on another drive.
//!
//! A thread for each folder means that a dead network drive blocks only itself.
//! The system cannot interrupt a blocked call, so closing the feed does not wait
//! for the thread: it ends when the call returns.

use std::sync::mpsc::{Sender, channel};
use std::thread;

use onyx_core::{AbsPath, Children, EntryName};
use onyx_fs::{FolderError, Hint};

use crate::{Options, Rows};

mod counter;
mod inbox;
mod worker;

use worker::Worker;

/// What a folder looks like now.
#[derive(Clone, Debug)]
pub struct Snapshot {
    /// The entries, or why there are none.
    pub listing: Listing,
    /// Whether changes appear by themselves. When not, ask for a
    /// [`Feed::refresh`] now and then.
    pub live: bool,
}

/// The state of a listing.
#[derive(Clone, Debug)]
pub enum Listing {
    /// More entries are coming.
    Loading(Rows),
    /// This is everything.
    Ready(Rows),
    /// The folder cannot be shown. The feed keeps watching for its return.
    Failed(FolderError),
}

impl Listing {
    /// The rows there are, if the folder could be read.
    #[must_use]
    pub fn rows(&self) -> Option<&Rows> {
        match self {
            Self::Loading(rows) | Self::Ready(rows) => Some(rows),
            Self::Failed(_) => None,
        }
    }
}

enum Signal {
    Hint(Hint),
    Counted(Vec<(EntryName, Option<Children>)>),
    Options(Options),
    Refresh,
    Close,
}

/// An open folder. Dropping it stops the work.
#[derive(Debug)]
pub struct Feed {
    signals: Sender<Signal>,
}

impl Feed {
    /// Starts to list and watch a folder. `publish` is called on another thread
    /// with each new state. Only the latest matters, so it may skip some.
    pub fn open(
        folder: AbsPath,
        options: Options,
        publish: impl FnMut(Snapshot) + Send + 'static,
    ) -> Self {
        let (signals, inbox) = channel();
        let worker = Worker::new(folder, options, publish, signals.clone(), inbox);
        let thread = thread::Builder::new().name("folder feed".into());
        if let Err(error) = thread.spawn(move || worker.run()) {
            // The system is out of threads. The view keeps saying "loading",
            // and there is little else that would still work.
            log::error!("could not start a thread for a folder: {error}");
        }
        Self { signals }
    }

    /// Changes what is shown and how it is sorted.
    pub fn set_options(&self, options: Options) {
        self.send(Signal::Options(options));
    }

    /// Lists the folder again. The old rows stay until that is done.
    pub fn refresh(&self) {
        self.send(Signal::Refresh);
    }

    fn send(&self, signal: Signal) {
        // Fails only if the thread is gone, and then nobody can act on it.
        let _ = self.signals.send(signal);
    }
}

impl Drop for Feed {
    fn drop(&mut self) {
        self.send(Signal::Close);
    }
}

#[cfg(test)]
mod tests;
