//! Has things made out of sight, and puts them where the user wants them.

use std::ops::ControlFlow;

use onyx_core::{AbsPath, NonEmpty};
use onyx_fs::{Staging, Stamp, read_folder};

use super::place::{Placed, Trip, Way};
use super::{Engine, Step};
use crate::{Make, Reason, Site};

impl Engine<'_> {
    /// One after the other, so that one that fails costs none of the others.
    pub(super) fn make_all(&mut self, makes: NonEmpty<Make>) -> Step {
        let sizes = makes.iter().map(|make| {
            let size = make.by_size.then(|| Stamp::of(&make.subject).ok())?;
            size.map(|stamp| stamp.size())
        });
        // Only if all are known, or the bar would jump back.
        if let Some(bytes) = sizes.sum::<Option<u64>>() {
            self.progress(makes.first().subject(), |progress| {
                progress.total.bytes = bytes;
                progress.counted = true;
            });
        }
        let mut left = makes.count();
        for make in makes {
            self.go_on()?;
            left -= 1;
            self.make(make, left == 0)?;
        }
        Ok(())
    }

    /// `last` says that nothing more will be expected after this.
    fn make(&mut self, make: Make, last: bool) -> Step {
        let Make {
            subject,
            into,
            maker,
            by_size: _,
        } = make;
        // Gone at the end with whatever is still in it.
        let workshop = Staging::inside(&into);
        // One in the other, so that there is only one hidden folder beside the files.
        let both = workshop.and_then(|it| Ok((Staging::inside(it.path())?, it)));
        let (finished, workshop) = match both {
            Ok(both) => both,
            Err(error) => {
                self.report.problem(&into, error);
                return Ok(());
            }
        };
        let problems = self.report.problems.len();
        let result = maker(&mut Site {
            engine: self,
            folder: finished.path(),
            workshop: workshop.path(),
            subject: &subject,
            last,
        });
        // What a stopped maker says is not worth telling.
        self.go_on()?;
        if let Err(words) = result {
            self.report.problem(&subject, Reason::NotMade(words));
            return Ok(());
        }
        let silent = self.report.problems.len() == problems;
        let placed = self.hand_over(finished.path(), &into, &subject, silent);
        self.name_as_seen(finished.path(), &into);
        placed
    }

    /// Everything at the top gets its name. `silent` says that no problem was told, so that
    /// an empty folder needs an explanation.
    fn hand_over(
        &mut self,
        from: &AbsPath,
        into: &AbsPath,
        subject: &AbsPath,
        silent: bool,
    ) -> Step {
        let mut names = Vec::new();
        let read = read_folder(from, |entry| {
            names.push(entry.name);
            ControlFlow::Continue(())
        });
        if let Err(error) = read {
            let reason = Reason::Unreadable(error.to_string());
            self.report.problem(subject, reason);
        } else if names.is_empty() && silent {
            self.report.problem(subject, Reason::Nothing);
        }
        // Questions come in an order that makes sense.
        names.sort();
        let trip = Trip {
            way: Way::HandOver,
            recorded: true,
            keep_both: false,
        };
        for name in names {
            if let Placed::At(path) = self.place(&from.join(&name), into, &name, trip)? {
                self.report.results.push(path);
            }
        }
        Ok(())
    }

    /// Nobody knows the hidden folder, so the report says where things should have been.
    fn name_as_seen(&mut self, hidden: &AbsPath, into: &AbsPath) {
        let problems = self.report.problems.iter_mut();
        let paths = problems.map(|problem| &mut problem.path);
        for path in paths.chain(&mut self.report.skipped) {
            if let Some(seen) = path.moved_along(hidden, into) {
                *path = seen;
            }
        }
    }
}
