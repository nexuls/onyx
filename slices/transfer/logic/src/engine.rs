//! Does what a [`Request`] asks for.
//!
//! One file for each kind of work. They share [`Engine`], which knows how far
//! the job is, asks the user, and writes the report.

use std::ops::ControlFlow;
use std::time::{Duration, Instant};

use onyx_core::{AbsPath, EntryKind, EntryName, NonEmpty};
use onyx_fs::{ChangeError, ConfirmedDelete, Stamp, Trash, read_folder};
use onyx_jobs::{Job, Worker};

use crate::conflict::Policy;
use crate::names::numbered;
use crate::{Answer, Conflict, Progress, Report, Request};

mod copy;
mod place;
mod transfer;
mod undo;

/// A running request.
pub type TransferJob = Job<Progress, Conflict, Answer, Report>;

/// How often progress is told. More often than anyone could read it.
const PACE: Duration = Duration::from_millis(50);

/// Begins to work on a request. `trash` is where deleted and replaced files go.
#[must_use]
pub fn start(request: Request, trash: Trash) -> TransferJob {
    Job::start("onyx-transfer", move |worker| {
        Engine::new(worker, trash).run(request)
    })
}

/// The job was cancelled, and everything has to end.
#[derive(Debug)]
struct Cancelled;

type Step<T = ()> = Result<T, Cancelled>;

struct Engine<'a> {
    worker: &'a Worker<Progress, Conflict, Answer, Report>,
    trash: Trash,
    policy: Policy,
    report: Report,
    progress: Option<Progress>,
    told: Option<Instant>,
    /// What was copied to another volume and will be removed here, folders after
    /// their content.
    carried: Vec<(AbsPath, Stamp)>,
}

impl<'a> Engine<'a> {
    fn new(worker: &'a Worker<Progress, Conflict, Answer, Report>, trash: Trash) -> Self {
        Self {
            worker,
            trash,
            policy: Policy::default(),
            report: Report::default(),
            progress: None,
            told: None,
            carried: Vec::new(),
        }
    }

    fn run(mut self, request: Request) -> Report {
        let result = match request {
            Request::Copy { items, into } => self.copy(&items, &into),
            Request::Move { items, into } => self.move_all(&items, &into),
            Request::Trash(items) => self.throw_away(&items),
            Request::Delete(confirmed) => self.delete(&confirmed),
            Request::Rename { item, name } => {
                self.rename(&item, name.as_entry_name());
                Ok(())
            }
            Request::CreateFolder { folder, name } => {
                self.create(&folder, name.as_entry_name(), true);
                Ok(())
            }
            Request::CreateFile { folder, name } => {
                self.create(&folder, name.as_entry_name(), false);
                Ok(())
            }
            Request::Undo(journal) => self.undo(journal),
        };
        self.report.cancelled = result.is_err();
        self.report
    }

    /// To be called before each step: waits while the job is paused.
    fn go_on(&self) -> Step {
        match self.worker.go_on() {
            ControlFlow::Continue(()) => Ok(()),
            ControlFlow::Break(()) => Err(Cancelled),
        }
    }

    /// Changes the progress, and tells it if the last time is long enough ago.
    fn progress(&mut self, at: &AbsPath, change: impl FnOnce(&mut Progress)) {
        let progress = self.progress.get_or_insert_with(|| Progress {
            done: crate::Amount::default(),
            total: crate::Amount::default(),
            counted: false,
            current: at.clone(),
        });
        change(progress);
        if self.told.is_none_or(|told| told.elapsed() >= PACE) {
            progress.current = at.clone();
            self.worker.report(progress.clone());
            self.told = Some(Instant::now());
        }
    }

    /// Finds out how much there is to do. What cannot be read is reported later,
    /// when its turn comes.
    fn count<'b>(&mut self, items: impl IntoIterator<Item = &'b AbsPath>) -> Step {
        let mut pending: Vec<_> = items.into_iter().cloned().collect();
        while let Some(path) = pending.pop() {
            self.go_on()?;
            let Some(kind) = kind_of(&path) else {
                continue;
            };
            let bytes = match kind {
                EntryKind::File { size } => size.bytes(),
                EntryKind::Folder
                | EntryKind::Link(_)
                | EntryKind::Special
                | EntryKind::Unreadable => 0,
            };
            self.progress(&path, |progress| {
                progress.total.items += 1;
                progress.total.bytes += bytes;
            });
            if kind == EntryKind::Folder {
                let _ = read_folder(&path, |entry| {
                    pending.push(path.join(&entry.name));
                    ControlFlow::Continue(())
                });
            }
        }
        if let Some(progress) = &mut self.progress {
            progress.counted = true;
        }
        self.told = None;
        Ok(())
    }

    fn throw_away(&mut self, items: &NonEmpty<AbsPath>) -> Step {
        let total = items.count() as u64;
        self.progress(items.first(), |progress| {
            progress.total.items = total;
            progress.counted = true;
        });
        for item in items.iter() {
            self.go_on()?;
            self.trash_one(item);
            self.progress(item, |progress| progress.done.items += 1);
        }
        Ok(())
    }

    /// Returns whether it is in the trash now.
    fn trash_one(&mut self, item: &AbsPath) -> bool {
        match self.trash.put(item) {
            Ok(trashed) => {
                let trashed = trashed.map(crate::journal::Change::Trashed);
                self.report.journal.0.extend(trashed);
                true
            }
            Err(error) => {
                self.report.problem(item, error);
                false
            }
        }
    }

    fn delete(&mut self, confirmed: &ConfirmedDelete) -> Step {
        self.count(confirmed.items().iter())?;
        let first = confirmed.items().first().clone();
        let deleted = onyx_fs::delete(confirmed, &mut || {
            self.progress(&first, |progress| progress.done.items += 1);
            self.worker.go_on()
        });
        let mut stopped = false;
        for (path, error) in deleted.failed {
            if matches!(error, ChangeError::Stopped) {
                stopped = true;
            } else {
                self.report.problem(&path, error);
            }
        }
        if stopped { Err(Cancelled) } else { Ok(()) }
    }

    fn rename(&mut self, item: &AbsPath, name: &EntryName) {
        let Some(folder) = item.parent() else {
            return self.report.problem(item, ChangeError::Denied);
        };
        let new = folder.join(name);
        if new == *item {
            return;
        }
        match onyx_fs::rename(item, &new) {
            Ok(()) => {
                self.report.journal.moved(item, &new);
                self.report.results.push(new);
            }
            Err(error) => self.report.problem(item, error),
        }
    }

    fn create(&mut self, folder: &AbsPath, name: &EntryName, is_folder: bool) {
        let mut path = folder.join(name);
        let mut step = 0;
        loop {
            let created = if is_folder {
                onyx_fs::create_folder(&path)
            } else {
                onyx_fs::create_file(&path)
            };
            match created {
                Ok(()) => {
                    self.report.journal.created(&path);
                    return self.report.results.push(path);
                }
                Err(ChangeError::Exists) => {}
                Err(error) => return self.report.problem(&path, error),
            }
            step += 1;
            let Some(next) = numbered(name, step, is_folder) else {
                return self.report.problem(&path, ChangeError::Exists);
            };
            path = folder.join(&next);
        }
    }
}

/// What is at a path now, or `None` if there is nothing.
fn kind_of(path: &AbsPath) -> Option<EntryKind> {
    let entry = onyx_fs::read_entry(&path.parent()?, &path.name()?)?;
    Some(entry.kind)
}

#[cfg(test)]
mod tests;
