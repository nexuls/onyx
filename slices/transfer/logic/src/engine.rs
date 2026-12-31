//! Does what a [`Request`] asks for.
//!
//! One file for each kind of work. They share [`Engine`], which knows how far
//! the job is, asks the user, and writes the report.

use std::ops::ControlFlow;
use std::time::{Duration, Instant};

use onyx_core::{AbsPath, EntryKind, EntryName};
use onyx_fs::{ChangeError, Original, Trash, read_folder};
use onyx_jobs::{Job, Worker};

use crate::conflict::Policy;
use crate::names::numbered;
use crate::{Answer, Conflict, Progress, Report, Request};

mod access;
mod copy;
mod discard;
mod link;
mod make;
mod place;
mod transfer;
mod trash;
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

/// What has arrived on another volume.
enum Carried {
    Item(Original),
    Folder(AbsPath),
}

pub(crate) struct Engine<'a> {
    pub(crate) worker: &'a Worker<Progress, Conflict, Answer, Report>,
    trash: Trash,
    policy: Policy,
    pub(crate) report: Report,
    progress: Option<Progress>,
    told: Option<Instant>,
    /// What was copied to another volume and will be removed here, folders after
    /// their content.
    carried: Vec<Carried>,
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
            Request::Link { items, into } => self.link(&items, &into),
            Request::Trash(items) => self.throw_away(&items),
            Request::Delete(confirmed) => self.delete(&confirmed),
            Request::Make { makes, .. } => self.make_all(makes),
            Request::Discard(discard) => self.discard(&discard),
            Request::Restore(items) => self.restore(&items),
            Request::Erase(confirmed) => self.erase(&confirmed),
            Request::ChangeAccess { items, edit } => self.change_access(&items, &edit),
            Request::Rename { item, name } => {
                self.rename(&item, name.as_entry_name());
                Ok(())
            }
            Request::CreateFolder { folder, name } => {
                self.create(&folder, name.as_entry_name(), true, onyx_fs::create_folder);
                Ok(())
            }
            Request::CreateFile { folder, name } => {
                self.create(&folder, name.as_entry_name(), false, onyx_fs::create_file);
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
    pub(crate) fn progress(&mut self, at: &AbsPath, change: impl FnOnce(&mut Progress)) {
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

    /// Makes something new, with a number if its name is taken.
    fn create(
        &mut self,
        folder: &AbsPath,
        name: &EntryName,
        is_folder: bool,
        make: impl Fn(&AbsPath) -> Result<(), ChangeError>,
    ) {
        let mut path = folder.join(name);
        let mut step = 0;
        loop {
            match make(&path) {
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
