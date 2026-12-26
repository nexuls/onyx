//! Throws changes away, and has the originals written in their place.

use std::ops::ControlFlow;

use onyx_core::{AbsPath, NonEmpty};
use onyx_fs::{ChangeError, ConfirmedDelete, Stamp, TrashedItem};

use super::{Engine, Step};
use crate::discard::Fate;
use crate::journal::Change;
use crate::{Discard, Reason, Unwanted};

/// What was in the place of an original.
enum Before {
    Nothing,
    /// It can be put back.
    Trashed(TrashedItem),
    /// It is lost, or in a trash that only the user can take it from.
    OutOfReach,
}

impl Engine<'_> {
    pub(super) fn discard(&mut self, discard: &Discard) -> Step {
        self.expect(discard.files.count(), discard.files.first().path());
        let mut open = Vec::new();
        let mut result = Ok(());
        for file in discard.files.iter() {
            result = self.go_on();
            if result.is_err() {
                break;
            }
            let path = file.path();
            match file {
                Unwanted::New(_) => {
                    if let Some(Before::Trashed(item)) = self.make_room(path, discard.fate) {
                        self.report.journal.0.push(Change::Trashed(item));
                    }
                }
                Unwanted::Changed(_) => {
                    let before = self.make_room(path, discard.fate);
                    open.extend(before.map(|before| (path.clone(), before)));
                }
                Unwanted::Missing(_) => match Stamp::of(path) {
                    Err(ChangeError::Missing) => open.push((path.clone(), Before::Nothing)),
                    Ok(_) => self.report.problem(path, ChangeError::Exists),
                    Err(error) => self.report.problem(path, error),
                },
            }
            self.progress(path, |progress| progress.done.items += 1);
        }
        // Also when the job was stopped. Files must not be missing afterwards.
        self.fill(open, discard);
        result
    }

    /// Takes a file away. `None` if it is still there.
    fn make_room(&mut self, path: &AbsPath, fate: Fate) -> Option<Before> {
        match Stamp::of(path) {
            // The user saw a file. A folder can hold much more than that.
            Ok(stamp) if stamp.is_folder() => {
                self.report.problem(path, Reason::Folder);
                return None;
            }
            Ok(_) => {}
            Err(ChangeError::Missing) => return Some(Before::Nothing),
            Err(error) => {
                self.report.problem(path, error);
                return None;
            }
        }
        match fate {
            Fate::Trash => match self.trash.put(path) {
                Ok(item) => Some(item.map_or(Before::OutOfReach, Before::Trashed)),
                Err(error) => {
                    self.report.problem(path, error);
                    None
                }
            },
            Fate::Lost => {
                // The answer was about all of them, and this is one.
                let confirmed = ConfirmedDelete::by_the_user(NonEmpty::one(path.clone()));
                let deleted = onyx_fs::delete(&confirmed, &mut || ControlFlow::Continue(()));
                let is_gone = deleted.failed.is_empty();
                for (path, error) in deleted.failed {
                    self.report.problem(&path, error);
                }
                is_gone.then_some(Before::OutOfReach)
            }
        }
    }

    /// Has the originals written. Where that fails, the change comes back.
    fn fill(&mut self, open: Vec<(AbsPath, Before)>, discard: &Discard) {
        if open.is_empty() {
            return;
        }
        let paths: Vec<_> = open.iter().map(|(path, _)| path.clone()).collect();
        let mut trouble = discard.originals.put_back(&paths).err();
        for (path, before) in open {
            if Stamp::of(&path).is_ok() {
                self.note_original(&path, before);
            } else {
                let words = trouble.take().unwrap_or_else(|| NOT_WRITTEN.to_owned());
                self.report.problem(&path, Reason::NoOriginal(words));
                self.bring_back(&path, before);
            }
        }
        // Everything is there, but something may be wrong with it.
        if let (Some(words), Some(path)) = (trouble, paths.first()) {
            self.report.problem(path, Reason::NoOriginal(words));
        }
    }

    /// Undoing goes from the last step to the first.
    fn note_original(&mut self, path: &AbsPath, before: Before) {
        match before {
            Before::Trashed(item) => {
                self.report.journal.0.push(Change::Trashed(item));
                self.report.journal.created(path);
            }
            Before::Nothing => self.report.journal.created(path),
            // Undoing would take the original away and bring nothing back.
            Before::OutOfReach => {}
        }
    }

    fn bring_back(&mut self, path: &AbsPath, before: Before) {
        if let Before::Trashed(item) = before
            && let Err(error) = item.restore()
        {
            self.report.problem(path, error);
            self.report.journal.0.push(Change::Trashed(item));
        }
    }
}

const NOT_WRITTEN: &str = "its original could not be written";
