//! [`Worker`]: the thread behind the feed.

use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, Instant};

use onyx_core::AbsPath;
use onyx_fs::{FolderError, FolderWatch, Hint};

use super::{News, Signal};
use crate::Listing;

/// This silence means that a program is done with its changes.
const QUIET: Duration = Duration::from_millis(15);
/// Changes without an end are shown at least this often.
const LONGEST: Duration = Duration::from_millis(100);
/// A build writes thousands of files. Listing its folder again and again may take
/// this share of the time at most: one part in five.
const REST: u32 = 4;

pub(super) struct Worker<P> {
    folders: HashMap<AbsPath, Folder>,
    publish: P,
    /// Handed to each watch.
    signals: Sender<Signal>,
    inbox: Receiver<Signal>,
    /// How long the last listing of changed folders took.
    effort: Duration,
}

struct Folder {
    #[allow(dead_code, reason = "kept because dropping it ends the hints")]
    watch: Option<FolderWatch>,
    listing: Result<Listing, FolderError>,
}

/// What came in since the last time.
#[derive(Default)]
struct Work {
    /// Wishes in their order, since a folder may be closed and opened again.
    wishes: Vec<Wish>,
    changed: HashSet<AbsPath>,
    replaced: HashSet<AbsPath>,
    refresh: bool,
    end: bool,
}

enum Wish {
    Open(AbsPath),
    Close(AbsPath),
}

impl Work {
    fn accept(&mut self, signal: Signal) {
        match signal {
            Signal::Open(folder) => self.wishes.push(Wish::Open(folder)),
            Signal::Close(folder) => self.wishes.push(Wish::Close(folder)),
            Signal::Changed(folder) => {
                self.changed.insert(folder);
            }
            Signal::Replaced(folder) => {
                self.replaced.insert(folder);
            }
            Signal::Refresh => self.refresh = true,
            Signal::End => self.end = true,
        }
    }

    /// The user is waiting.
    fn is_urgent(&self) -> bool {
        self.end || !self.wishes.is_empty()
    }
}

impl<P: FnMut(News)> Worker<P> {
    pub(super) fn new(publish: P, signals: Sender<Signal>, inbox: Receiver<Signal>) -> Self {
        Self {
            folders: HashMap::new(),
            publish,
            signals,
            inbox,
            effort: Duration::ZERO,
        }
    }

    pub(super) fn run(mut self) {
        loop {
            let work = self.next();
            if work.end {
                return;
            }
            self.act(work);
        }
    }

    /// Waits until there is something to do, then a moment for more of it.
    fn next(&self) -> Work {
        let mut work = Work::default();
        match self.inbox.recv() {
            Ok(signal) => work.accept(signal),
            Err(_) => work.end = true,
        }
        let start = Instant::now();
        let least = self.effort * REST;
        while !work.is_urgent() && start.elapsed() < LONGEST.max(least) {
            match self.inbox.recv_timeout(QUIET) {
                Ok(signal) => work.accept(signal),
                Err(_) if start.elapsed() < least => {}
                Err(_) => break,
            }
        }
        while let Ok(signal) = self.inbox.try_recv() {
            work.accept(signal);
        }
        work
    }

    fn act(&mut self, work: Work) {
        for wish in work.wishes {
            match wish {
                Wish::Open(folder) => self.open(folder),
                Wish::Close(folder) => {
                    self.folders.remove(&folder);
                }
            }
        }
        let start = Instant::now();
        let mut again = work.changed;
        if work.refresh {
            again.extend(self.folders.keys().cloned());
        }
        for folder in work.replaced {
            let watch = self.watch(&folder);
            if let Some(known) = self.folders.get_mut(&folder) {
                known.watch = watch;
                again.insert(folder);
            }
        }
        for folder in again {
            self.list_again(folder);
        }
        self.effort = start.elapsed();
    }

    fn open(&mut self, folder: AbsPath) {
        // The watch first, so that no change falls between it and the listing.
        let watch = self.watch(&folder);
        let listing = Listing::read(&folder);
        let known = Folder {
            watch,
            listing: listing.clone(),
        };
        self.folders.insert(folder.clone(), known);
        (self.publish)(News { folder, listing });
    }

    fn list_again(&mut self, folder: AbsPath) {
        // It may have been closed since.
        let Some(known) = self.folders.get_mut(&folder) else {
            return;
        };
        let listing = Listing::read(&folder);
        let same = match (&known.listing, &listing) {
            (Ok(old), Ok(new)) => old == new,
            (Err(old), Err(new)) => old.to_string() == new.to_string(),
            _ => false,
        };
        if !same {
            known.listing.clone_from(&listing);
            (self.publish)(News { folder, listing });
        }
    }

    fn watch(&self, folder: &AbsPath) -> Option<FolderWatch> {
        let (signals, watched) = (self.signals.clone(), folder.clone());
        let watch = FolderWatch::start(folder, move |hint| {
            let folder = watched.clone();
            // Fails only while the thread ends.
            let _ = signals.send(match hint {
                Hint::Entry(_) | Hint::Unknown => Signal::Changed(folder),
                Hint::Folder => Signal::Replaced(folder),
            });
        });
        watch.inspect_err(|error| log::warn!("{error}")).ok()
    }
}
