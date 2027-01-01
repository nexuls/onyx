//! [`Scan`]: walks through a folder and adds up what is in it (USG-02).
//!
//! Most of the time goes by waiting for the drive, so several threads read folders side by
//! side. They share one list of folders that still wait. Half of the processor is left to
//! others. What is on other drives is not entered, or the sums would say nothing about the
//! drive that is running full.

use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

use onyx_core::{AbsPath, ByteSize};
use onyx_fs::{FolderError, volume_id};
use onyx_jobs::{Control, State};
use onyx_platform::volumes::joined;

use crate::tree::{Growing, UsageTree};

mod worker;
use worker::{Found, Wanted};

/// How often the progress is told.
const PULSE: Duration = Duration::from_millis(100);

/// How far a scan is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Progress {
    /// How many files and folders were seen.
    pub items: u64,
    /// The room that they take.
    pub size: ByteSize,
    /// A folder that is being read.
    pub folder: AbsPath,
}

/// What a scan tells.
#[derive(Clone, Debug)]
pub enum News {
    /// It goes on.
    Progress(Progress),
    /// It is over. Nothing comes after this.
    Done(Result<Arc<UsageTree>, FolderError>),
}

/// A scan that runs. It ends when this is dropped.
#[derive(Debug)]
#[must_use = "the scan ends when this is dropped"]
pub struct Scan(Control);

impl Scan {
    /// Starts to analyse a folder. `publish` runs on another thread, and hears of nothing
    /// once the scan was dropped.
    pub fn start(folder: AbsPath, mut publish: impl FnMut(News) + Send + 'static) -> Self {
        let control = Control::default();
        let scan = Self(control.clone());
        let run = move || {
            let result = walk(&folder, &control, &mut publish);
            if control.state() == State::Cancelled {
                return;
            }
            if let Err(error) = &result {
                log::warn!("a folder cannot be analysed: {error}");
            }
            publish(News::Done(result.map(Arc::new)));
        };
        let spawned = thread::Builder::new().name("disk usage".into()).spawn(run);
        // Without threads the system is beyond help. The page shows that nothing happens.
        if let Err(error) = spawned {
            log::error!("no thread for the disk usage: {error}");
        }
        scan
    }
}

impl Drop for Scan {
    fn drop(&mut self) {
        self.0.cancel();
    }
}

/// What the threads share.
struct Shared<'a> {
    control: &'a Control,
    wanted: Wanted,
    found: Mutex<Found>,
    changed: Condvar,
    ended: Condvar,
}

impl Shared<'_> {
    fn lock(&self) -> MutexGuard<'_, Found> {
        self.found.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn walk(
    folder: &AbsPath,
    control: &Control,
    publish: &mut impl FnMut(News),
) -> Result<UsageTree, FolderError> {
    let volume = volume_id(folder)?;
    // A folder that cannot be opened at all is an error, not an empty result.
    std::fs::read_dir(folder.as_path())?;
    let shared = Shared {
        control,
        wanted: Wanted::new(joined(folder)),
        found: Mutex::new(Found::new(folder.clone(), volume)),
        changed: Condvar::new(),
        ended: Condvar::new(),
    };
    let cores = thread::available_parallelism().map_or(1, usize::from);
    thread::scope(|scope| {
        let workers = (0..(cores / 2).clamp(1, 4)).map(|_| scope.spawn(|| shared.work()));
        let workers: Vec<_> = workers.collect();
        while !workers.iter().all(thread::ScopedJoinHandle::is_finished) {
            let waited = shared.ended.wait_timeout(shared.lock(), PULSE);
            let (found, _) = waited.unwrap_or_else(PoisonError::into_inner);
            let progress = found.progress();
            drop(found);
            if control.state() != State::Cancelled {
                publish(News::Progress(progress));
            }
        }
    });
    let found = shared.found.into_inner();
    Ok(found.unwrap_or_else(PoisonError::into_inner).finish())
}

impl Found {
    fn finish(self) -> UsageTree {
        let tree: Growing = self.tree;
        tree.finish()
    }
}

#[cfg(test)]
mod tests;
