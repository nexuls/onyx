//! [`Inbox`]: collects signals and merges them into one piece of work.
//!
//! Unpacking an archive causes thousands of hints in a second, often several for
//! one file. Reading each name once per round is much less work, and the screen
//! cannot show more than that anyway.

use std::collections::{HashMap, HashSet};
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use onyx_core::{Children, EntryName};
use onyx_fs::Hint;

use super::Signal;
use crate::Options;

/// Most programs change a file in several steps right after each other. This
/// short silence means they are done, and is too short to be felt.
const QUIET: Duration = Duration::from_millis(10);

/// Continuous changes are shown at least this often.
const LONGEST: Duration = Duration::from_millis(100);

/// What has to be done. Everything here can be true at once.
#[derive(Debug, Default)]
pub(super) struct Work {
    /// Names to look at again.
    pub(super) names: HashSet<EntryName>,
    /// What was counted in folders.
    pub(super) counted: HashMap<EntryName, Option<Children>>,
    /// List the whole folder again. Makes the names unnecessary.
    pub(super) list: bool,
    /// The folder may be another one now, so the watch must be renewed.
    pub(super) watch: bool,
    /// The last wish of the interface.
    pub(super) options: Option<Options>,
    /// The folder was closed.
    pub(super) close: bool,
}

pub(super) struct Inbox {
    signals: Receiver<Signal>,
    work: Work,
}

impl Inbox {
    pub(super) fn new(signals: Receiver<Signal>) -> Self {
        Self {
            signals,
            work: Work::default(),
        }
    }

    /// Waits until there is something to do, then a moment for more.
    pub(super) fn next(&mut self) -> Work {
        if self.is_idle() {
            match self.signals.recv() {
                Ok(signal) => self.accept(signal),
                Err(_) => self.work.close = true,
            }
        }
        let start = Instant::now();
        // A wish of the user is not kept waiting.
        while !self.is_urgent() && start.elapsed() < LONGEST {
            match self.signals.recv_timeout(QUIET) {
                Ok(signal) => self.accept(signal),
                Err(_) => break,
            }
        }
        self.glance();
        std::mem::take(&mut self.work)
    }

    /// Takes in what has arrived, without waiting. Used during a long listing,
    /// where only the urgent parts are acted on and the rest is kept.
    pub(super) fn glance(&mut self) -> &mut Work {
        while let Ok(signal) = self.signals.try_recv() {
            self.accept(signal);
        }
        &mut self.work
    }

    fn accept(&mut self, signal: Signal) {
        match signal {
            Signal::Hint(Hint::Entry(name)) => {
                self.work.names.insert(name);
            }
            Signal::Hint(Hint::Folder) => {
                self.work.watch = true;
                self.work.list = true;
            }
            Signal::Hint(Hint::Unknown) | Signal::Refresh => self.work.list = true,
            Signal::Counted(news) => self.work.counted.extend(news),
            Signal::Options(options) => self.work.options = Some(options),
            Signal::Close => self.work.close = true,
        }
    }

    fn is_urgent(&self) -> bool {
        self.work.close || self.work.options.is_some()
    }

    fn is_idle(&self) -> bool {
        !self.is_urgent()
            && !self.work.list
            && self.work.names.is_empty()
            && self.work.counted.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::channel;

    use super::*;

    #[test]
    fn many_hints_become_one_piece_of_work() {
        let (sender, signals) = channel();
        let mut inbox = Inbox::new(signals);
        for name in ["a", "b", "a", "a"] {
            let name = EntryName::parse(name).unwrap();
            sender.send(Signal::Hint(Hint::Entry(name))).unwrap();
        }
        let work = inbox.next();
        assert_eq!(work.names.len(), 2);
        assert!(!work.list && !work.close);
        assert!(inbox.glance().names.is_empty());
    }

    #[test]
    fn a_lost_interface_closes_the_folder() {
        let (sender, signals) = channel();
        drop(sender);
        assert!(Inbox::new(signals).next().close);
    }
}
