//! [`Worker`]: the thread behind the feed.

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use onyx_jobs::{Control, State as Brake};

use super::places::{Data, Places, Signal};
use super::watches::{Watches, Way};
use super::{References, Snapshot, State};
use crate::{GitError, Read, Repository, Unfinished};

/// This silence means that a program is done with its changes. Git touches several
/// files for one command.
const QUIET: Duration = Duration::from_millis(30);
/// Changes without an end are shown at least this often.
const LONGEST: Duration = Duration::from_millis(200);
/// A build or a rebase changes files for minutes. Reading may take this share of the
/// time at most: one part in five.
const REST: u32 = 4;
/// But after a pause of this length it is time to look again, however slow it is.
const LONGEST_REST: Duration = Duration::from_secs(30);

pub(super) struct Worker<P> {
    repository: Repository,
    way: Way,
    publish: P,
    control: Control,
    /// Handed to the watches.
    signals: Sender<Signal>,
    inbox: Receiver<Signal>,
    /// What was published last.
    last: Option<Snapshot>,
    /// How long the last reading took.
    effort: Duration,
}

/// What came in since the last time.
#[derive(Default)]
struct Work {
    entries: HashSet<PathBuf>,
    folders: bool,
    replaced: bool,
    refresh: bool,
}

impl Work {
    fn accept(&mut self, signal: Signal) {
        match signal {
            // The state is read in any case.
            Signal::Changed => {}
            Signal::Entry(path) => _ = self.entries.insert(path),
            Signal::Folders => self.folders = true,
            Signal::Replaced => self.replaced = true,
            Signal::Refresh => self.refresh = true,
        }
    }
}

/// The feed was closed.
struct Closed;

impl<P: FnMut(Snapshot)> Worker<P> {
    pub(super) fn new(
        repository: Repository,
        way: Way,
        publish: P,
        control: Control,
        signals: Sender<Signal>,
        inbox: Receiver<Signal>,
    ) -> Self {
        Self {
            repository,
            way,
            publish,
            control,
            signals,
            inbox,
            last: None,
            effort: Duration::ZERO,
        }
    }

    pub(super) fn run(mut self) {
        // Ends when the feed is closed.
        while let Ok(()) = self.follow() {}
    }

    /// Follows the repository until it is replaced by another one.
    fn follow(&mut self) -> Result<(), Closed> {
        let start = Instant::now();
        let data = self.data();
        let places = Places {
            root: self.repository.root().clone(),
            data: data.as_ref().ok().cloned(),
        };
        let mut watches = Watches::start(self.way, places, self.signals.clone());
        let data = match data {
            Ok(data) => data,
            Err(error) => {
                self.tell(Err(error), &watches)?;
                self.effort = start.elapsed();
                // Every change is a reason to start again.
                self.next()?;
                return Ok(());
            }
        };
        let mut work = Work::default();
        loop {
            let start = Instant::now();
            let state = self.read(&work, &data, &mut watches);
            self.tell(state, &watches)?;
            self.effort = start.elapsed();
            work = self.next()?;
            if work.replaced {
                return Ok(());
            }
        }
    }

    /// Asks git where its data is. That fails if there is no repository any more.
    fn data(&self) -> Result<Data, GitError> {
        Ok(Data {
            own: self.repository.folder("--git-dir", &self.control)?,
            shared: self.repository.folder("--git-common-dir", &self.control)?,
        })
    }

    fn read(&self, work: &Work, data: &Data, watches: &mut Watches) -> Result<State, GitError> {
        for entry in &work.entries {
            if watches.depend_on(entry) {
                watches.forget(entry);
            }
        }
        // The watches first, so that no change falls between them and the reading.
        if work.folders || work.refresh || watches.are_outdated() {
            watches.update(&self.repository, &self.control)?;
        }
        let status = self.repository.status(&self.control)?;
        let references = self.repository.read(&Read::References, &self.control)?;
        Ok(State {
            // Worked out here, since there can be very many.
            marks: Arc::new(status.marks()),
            status,
            unfinished: Unfinished::find(&data.own),
            references: References(references.into()),
        })
    }

    /// Publishes a state, and says when it is the same as before.
    fn tell(&mut self, state: Result<State, GitError>, watches: &Watches) -> Result<(), Closed> {
        if self.is_closed() {
            return Err(Closed);
        }
        let live = watches.are_complete();
        let last = self.last.as_ref();
        let state = match (last.map(|last| &last.state), state) {
            (Some(Ok(old)), Ok(new)) if **old == new => Ok(Arc::clone(old)),
            (Some(Err(old)), Err(new)) if old.to_string() == new.to_string() => {
                Err(Arc::clone(old))
            }
            (_, state) => state.map(Arc::new).map_err(Arc::new),
        };
        let snapshot = Snapshot {
            state,
            live,
            reading: last.map_or(0, |last| last.reading + 1),
        };
        self.last = Some(snapshot.clone());
        (self.publish)(snapshot);
        Ok(())
    }

    fn is_closed(&self) -> bool {
        self.control.state() == Brake::Cancelled
    }

    /// Waits until there is something to do, then a moment for more of it.
    fn next(&self) -> Result<Work, Closed> {
        let mut work = Work::default();
        work.accept(self.inbox.recv().map_err(|_| Closed)?);
        let start = Instant::now();
        let least = (self.effort * REST).min(LONGEST_REST);
        let most = LONGEST.max(least);
        while !work.refresh && start.elapsed() < most {
            // Never longer than until the end of the pause.
            let wait = QUIET.max(least.saturating_sub(start.elapsed()));
            match self.inbox.recv_timeout(wait) {
                Ok(signal) => work.accept(signal),
                Err(RecvTimeoutError::Timeout) => break,
                Err(RecvTimeoutError::Disconnected) => return Err(Closed),
            }
        }
        while let Ok(signal) = self.inbox.try_recv() {
            work.accept(signal);
        }
        if self.is_closed() {
            Err(Closed)
        } else {
            Ok(work)
        }
    }
}
