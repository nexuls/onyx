//! Puts one thing into a folder, and solves conflicts about its name.
//!
//! What it takes to copy the thing, once the name is free, is in `copy`.

use onyx_core::{AbsPath, EntryKind, EntryName};
use onyx_fs::{ChangeError, Stamp, is_inside};

use super::{Cancelled, Engine, Step, kind_of};
use crate::journal::Change;
use crate::names::numbered;
use crate::{Choice, Conflict, Reason, Side};

/// How something gets to its place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Way {
    /// The source stays.
    Copy,
    /// By a new name on the same volume.
    Rename,
    /// To another volume: copied, and removed when all of it has arrived.
    Carry,
    /// By a new name on the same volume, out of a hidden folder of our own. Nobody knew
    /// it there, so for the user it is new.
    HandOver,
}

impl Way {
    const fn is_rename(self) -> bool {
        matches!(self, Self::Rename | Self::HandOver)
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Trip {
    pub(super) way: Way,
    /// Whether the journal gets a line for it. Not for things inside a new
    /// folder, which come and go with that folder.
    pub(super) recorded: bool,
    /// Whether a taken name needs no question, as for copies beside their source.
    pub(super) keep_both: bool,
}

/// What came of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Placed {
    /// It is there, also if it was put together with a folder.
    At(AbsPath),
    /// The user left it out, or it did not work. The report says so.
    Not,
    /// It cannot be renamed to there.
    OnOtherVolume,
}

impl Engine<'_> {
    pub(super) fn place(
        &mut self,
        from: &AbsPath,
        folder: &AbsPath,
        name: &EntryName,
        trip: Trip,
    ) -> Step<Placed> {
        let is_folder = kind_of(from) == Some(EntryKind::Folder);
        let mut to = folder.join(name);
        let (mut keep_both, mut number) = (trip.keep_both, 0);
        loop {
            self.go_on()?;
            match self.attempt(from, &to, trip)? {
                Ok(()) => return Ok(Placed::At(to)),
                Err(ChangeError::OtherVolume) if trip.way.is_rename() => {
                    return Ok(Placed::OnOtherVolume);
                }
                Err(ChangeError::Exists) => {}
                Err(error) => return Ok(self.failed(from, error)),
            }
            if keep_both {
                number += 1;
                let Some(next) = numbered(name, number, is_folder) else {
                    return Ok(self.failed(from, ChangeError::Exists));
                };
                to = folder.join(&next);
                continue;
            }
            let stamps = Stamp::of(from).and_then(|from| Ok((from, Stamp::of(&to)?)));
            let (source, target) = match stamps {
                Ok(stamps) => stamps,
                // One of the two is gone again.
                Err(error) => return Ok(self.failed(from, error)),
            };
            let conflict = Conflict {
                source: Side::new(from.clone(), &source),
                target: Side::new(to.clone(), &target),
            };
            match self.decide(&conflict)? {
                Choice::KeepBoth => keep_both = true,
                Choice::Replace => {
                    let around = conflict.target.folder;
                    return self.replace(from, &to, around, trip);
                }
                Choice::Merge if conflict.can_merge() => {
                    self.merge(from, &to, trip)?;
                    return Ok(Placed::At(to));
                }
                Choice::Skip | Choice::Merge => {
                    // What was made is done, whether it is wanted or not.
                    if trip.way != Way::HandOver
                        && let Some(progress) = &mut self.progress
                    {
                        let bytes = if source.is_folder() { 0 } else { source.size() };
                        progress.total.bytes = progress.total.bytes.saturating_sub(bytes);
                    }
                    self.report.skipped.push(from.clone());
                    return Ok(Placed::Not);
                }
            }
        }
    }

    fn failed(&mut self, path: &AbsPath, reason: impl Into<Reason>) -> Placed {
        self.report.problem(path, reason);
        Placed::Not
    }

    fn decide(&mut self, conflict: &Conflict) -> Step<Choice> {
        if let Some(choice) = self.policy.covers(conflict) {
            return Ok(choice);
        }
        let answer = self.worker.ask(conflict.clone()).ok_or(Cancelled)?;
        self.policy.remember(conflict, answer);
        Ok(answer.choice)
    }

    /// Tries it under a name, which fails if that is taken.
    fn attempt(
        &mut self,
        from: &AbsPath,
        to: &AbsPath,
        trip: Trip,
    ) -> Step<Result<(), ChangeError>> {
        if trip.way.is_rename() {
            let renamed = onyx_fs::rename(from, to);
            if renamed.is_ok() && trip.way == Way::HandOver {
                // Undoing must not put it back into a folder that is gone.
                self.report.journal.created(to);
            } else if renamed.is_ok() {
                self.report.journal.moved(from, to);
            }
            return Ok(renamed);
        }
        if !(trip.recorded && trip.way == Way::Carry) {
            return self.copy_one(from, to, trip);
        }
        // The source goes only when everything in it has arrived.
        self.carried.clear();
        let line = self.report.journal.0.len();
        let missing = |engine: &Self| engine.report.problems.len() + engine.report.skipped.len();
        let before = missing(self);
        if let Err(error) = self.copy_one(from, to, trip)? {
            return Ok(Err(error));
        }
        if missing(self) == before {
            // Taken back by moving it back, not by removing the copy.
            if self.report.journal.0.len() > line {
                self.report.journal.0.remove(line);
            }
            if self.remove_carried()? {
                self.report.journal.moved(from, to);
            }
        }
        Ok(Ok(()))
    }

    /// Puts the content of a folder into another one.
    fn merge(&mut self, from: &AbsPath, to: &AbsPath, trip: Trip) -> Step {
        let inside = Trip {
            keep_both: false,
            ..trip
        };
        self.place_content(from, to, inside)?;
        if trip.way == Way::HandOver {
            return Ok(());
        }
        // Whatever was left out keeps the folder.
        if trip.way != Way::Copy && trip.recorded && onyx_fs::remove_empty_folder(from).is_ok() {
            let removed = Change::FolderRemoved(from.clone());
            self.report.journal.0.push(removed);
        }
        self.progress(from, |progress| progress.done.items += 1);
        Ok(())
    }

    /// The old one goes to the trash. If the new one then cannot take its place,
    /// the old one comes back.
    fn replace(
        &mut self,
        from: &AbsPath,
        to: &AbsPath,
        is_folder: bool,
        trip: Trip,
    ) -> Step<Placed> {
        // The folder of the source, because the source may be a broken link.
        let inside = |around| is_inside(&around, to).unwrap_or(true);
        if is_folder && from.parent().is_none_or(inside) {
            return Ok(self.failed(from, Reason::InTarget));
        }
        let line = self.report.journal.0.len();
        if !self.trash_one(to) {
            return Ok(Placed::Not);
        }
        let result = self.attempt(from, to, trip);
        if let Ok(Ok(())) = result {
            return Ok(Placed::At(to.clone()));
        }
        if let Some(Change::Trashed(old)) = self.report.journal.0.get(line)
            && old.restore().is_ok()
        {
            self.report.journal.0.remove(line);
        }
        match result? {
            Err(ChangeError::OtherVolume) if trip.way.is_rename() => Ok(Placed::OnOtherVolume),
            Err(error) => Ok(self.failed(from, error)),
            Ok(()) => Ok(Placed::At(to.clone())),
        }
    }
}
