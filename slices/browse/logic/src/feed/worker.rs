//! [`Worker`]: the thread behind a feed.

use std::collections::HashMap;
use std::ops::ControlFlow;
use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, Instant};

use onyx_core::{AbsPath, Entry};
use onyx_fs::{FolderError, FolderWatch, read_entry, read_folder};

use super::counter::Counter;
use super::inbox::{Inbox, Work};
use super::{Listing, Signal, Snapshot};
use crate::Options;
use crate::contents::Contents;

/// Most folders are read before this and appear at once, complete.
const FIRST_ROWS: Duration = Duration::from_millis(40);

/// Looking for signals and at the clock for every file would cost more than
/// reading it.
const CHECK_EVERY: usize = 256;

pub(super) struct Worker<P> {
    folder: AbsPath,
    contents: Contents,
    /// Why the folder cannot be shown, if so. Its contents are then empty.
    failure: Option<FolderError>,
    watch: Option<FolderWatch>,
    counter: Counter,
    /// Handed to each new watch.
    signals: Sender<Signal>,
    inbox: Inbox,
    publish: P,
}

/// The view was closed, so nobody wants the result.
struct Closed;

impl<P: FnMut(Snapshot)> Worker<P> {
    pub(super) fn new(
        folder: AbsPath,
        options: Options,
        publish: P,
        signals: Sender<Signal>,
        inbox: Receiver<Signal>,
    ) -> Self {
        let news = signals.clone();
        let counter = Counter::new(folder.clone(), move |counted| {
            let _ = news.send(Signal::Counted(counted));
        });
        Self {
            folder,
            counter,
            contents: Contents::new(options),
            failure: None,
            watch: None,
            signals,
            inbox: Inbox::new(inbox),
            publish,
        }
    }

    pub(super) fn run(mut self) {
        self.renew_watch();
        if self.first_listing().is_err() {
            return;
        }
        self.publish_all();
        self.count_all();
        loop {
            let work = self.inbox.next();
            if work.close {
                return;
            }
            match self.act(work) {
                Ok(true) => self.publish_all(),
                Ok(false) => {}
                Err(Closed) => return,
            }
        }
    }

    /// Does the work, and says whether there is something new to show.
    fn act(&mut self, work: Work) -> Result<bool, Closed> {
        let mut changed = false;
        if let Some(options) = work.options {
            let was_counted = self.contents.is_counted();
            self.contents.set_options(options);
            if !was_counted {
                self.count_all();
            }
            changed = true;
        }
        if work.watch || (work.list && self.watch.is_none()) {
            let was_live = self.watch.is_some();
            self.renew_watch();
            changed |= was_live != self.watch.is_some();
        }
        if !work.counted.is_empty() {
            changed |= self.contents.count(work.counted);
        }
        if work.list {
            changed |= self.list_again()?;
            self.count_all();
            return Ok(changed);
        }
        let news = work.names.into_iter().map(|name| {
            let entry = read_entry(&self.folder, &name);
            (name, entry)
        });
        let news: HashMap<_, _> = news.collect();
        let is_folder = |entry: &Entry| entry.kind.opens_as_folder();
        let folders = news
            .iter()
            .filter(|news| news.1.as_ref().is_some_and(is_folder));
        if self.contents.is_counted() {
            self.counter
                .count(folders.map(|news| news.0.clone()).collect());
        }
        Ok(self.contents.update(news) || changed)
    }

    fn count_all(&self) {
        if self.contents.is_counted() {
            self.counter.count(self.contents.folders());
        }
    }

    fn renew_watch(&mut self) {
        // The old one goes first, or the system may count both.
        self.watch = None;
        let signals = self.signals.clone();
        let watch = FolderWatch::start(&self.folder, move |hint| {
            let _ = signals.send(Signal::Hint(hint));
        });
        match watch {
            Ok(watch) => self.watch = Some(watch),
            Err(error) => log::warn!("{error}"),
        }
    }

    /// Lists the folder and shows what was found so far, at growing intervals.
    /// Each time everything is sorted, so a fixed interval would slow down the
    /// listing of a huge folder.
    fn first_listing(&mut self) -> Result<(), Closed> {
        let mut found: Vec<Entry> = Vec::new();
        let mut count = 0_usize;
        let mut next = Instant::now() + FIRST_ROWS;
        let mut pause = FIRST_ROWS;
        let folder = self.folder.clone();
        let mut closed = false;
        let result = read_folder(&folder, |entry| {
            found.push(entry);
            count += 1;
            if !count.is_multiple_of(CHECK_EVERY) {
                return ControlFlow::Continue(());
            }
            let work = self.inbox.glance();
            if work.close {
                closed = true;
                return ControlFlow::Break(());
            }
            let options = work.options.take();
            if options.is_some() || Instant::now() >= next {
                if let Some(options) = options {
                    self.contents.set_options(options);
                }
                self.contents.add(found.drain(..));
                self.publish(Listing::Loading(self.contents.rows()));
                pause *= 2;
                next = Instant::now() + pause;
            }
            ControlFlow::Continue(())
        });
        if closed {
            return Err(Closed);
        }
        self.contents.add(found);
        self.settle(result);
        Ok(())
    }

    fn list_again(&mut self) -> Result<bool, Closed> {
        let mut found = Vec::new();
        let mut closed = false;
        let result = read_folder(&self.folder, |entry| {
            found.push(entry);
            if found.len().is_multiple_of(CHECK_EVERY) && self.inbox.glance().close {
                closed = true;
                return ControlFlow::Break(());
            }
            ControlFlow::Continue(())
        });
        if closed {
            return Err(Closed);
        }
        let changed = self.contents.replace(found);
        let failed_before = self.failure.is_some();
        self.settle(result);
        Ok(changed || failed_before || self.failure.is_some())
    }

    fn settle(&mut self, result: Result<(), FolderError>) {
        self.failure = result.err();
        if self.failure.is_some() {
            self.contents.replace(Vec::new());
        }
    }

    fn publish_all(&mut self) {
        let listing = match &self.failure {
            Some(error) => Listing::Failed(error.clone()),
            None => Listing::Ready(self.contents.rows()),
        };
        self.publish(listing);
    }

    fn publish(&mut self, listing: Listing) {
        (self.publish)(Snapshot {
            listing,
            live: self.watch.is_some(),
        });
    }
}
