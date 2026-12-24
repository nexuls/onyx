//! Takes back what a job has done, latest step first.
//!
//! The files may have changed since. Whatever is not as the job left it stays as
//! it is now, and the report says so. The other steps are taken back all the
//! same, which cannot do harm, because no step ever replaces anything.

use onyx_core::AbsPath;
use onyx_fs::{ChangeError, Stamp};

use super::place::{Placed, Trip, Way};
use super::{Engine, Step};
use crate::Journal;
use crate::journal::Change;

impl Engine<'_> {
    /// The steps that take something back are written down like any others, and
    /// that is how it can be done again.
    pub(super) fn undo(&mut self, mut journal: Journal) -> Step {
        while let Some(change) = journal.0.last().cloned() {
            let undone = self.go_on().and_then(|()| self.take_back(change));
            if undone.is_err() {
                self.report.rest = journal;
                return undone;
            }
            journal.0.pop();
        }
        Ok(())
    }

    fn take_back(&mut self, change: Change) -> Step {
        match change {
            Change::Moved { from, to, stamp } => {
                if self.is_as_left(&to, &stamp) {
                    self.move_back(&to, &from)?;
                }
            }
            Change::Created { path, stamp } => {
                if self.is_as_left(&path, &stamp) {
                    self.trash_one(&path);
                }
            }
            Change::Trashed(item) => match item.restore() {
                Ok(()) => {
                    self.report.journal.created(item.original());
                    self.report.results.push(item.original().clone());
                }
                Err(error) => self.report.problem(item.original(), error),
            },
            Change::FolderRemoved(path) => match onyx_fs::create_folder(&path) {
                Ok(()) => self.report.journal.created(&path),
                // Someone made it again, which is just as good.
                Err(ChangeError::Exists) => {}
                Err(error) => self.report.problem(&path, error),
            },
        }
        Ok(())
    }

    fn is_as_left(&mut self, path: &AbsPath, stamp: &Stamp) -> bool {
        let now = Stamp::of(path).and_then(|now| {
            now.is_unchanged(stamp)
                .then_some(())
                .ok_or(ChangeError::Changed)
        });
        if let Err(error) = now {
            self.report.problem(path, error);
            return false;
        }
        true
    }

    fn move_back(&mut self, from: &AbsPath, to: &AbsPath) -> Step {
        match onyx_fs::rename(from, to) {
            Ok(()) => {
                self.report.journal.moved(from, to);
                self.report.results.push(to.clone());
            }
            Err(ChangeError::OtherVolume) => {
                let (Some(folder), Some(name)) = (to.parent(), to.name()) else {
                    return Ok(());
                };
                self.count([from])?;
                let trip = Trip {
                    way: Way::Carry,
                    recorded: true,
                    keep_both: false,
                };
                if let Placed::At(path) = self.place(from, &folder, &name, trip)? {
                    self.report.results.push(path);
                }
            }
            Err(error) => self.report.problem(from, error),
        }
        Ok(())
    }
}
