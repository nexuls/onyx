//! Copies and moves what the user has chosen, item by item.

use onyx_core::{AbsPath, NonEmpty};
use onyx_fs::is_inside;

use super::place::{Placed, Trip, Way};
use super::{Engine, Step, kind_of};
use crate::Reason;

impl Engine<'_> {
    pub(super) fn copy(&mut self, items: &NonEmpty<AbsPath>, into: &AbsPath) -> Step {
        self.count(items.iter())?;
        for item in items.iter() {
            self.bring(item, into, Way::Copy)?;
        }
        Ok(())
    }

    /// Renames where that is possible, which takes no time. Only what lies on
    /// another volume has to be copied, and counted before.
    pub(super) fn move_all(&mut self, items: &NonEmpty<AbsPath>, into: &AbsPath) -> Step {
        let mut far = Vec::new();
        for item in items.iter() {
            if let Some(Placed::OnOtherVolume) = self.bring(item, into, Way::Rename)? {
                far.push(item);
            }
        }
        if !far.is_empty() {
            self.count(far.iter().copied())?;
        }
        for item in far {
            self.bring(item, into, Way::Carry)?;
        }
        Ok(())
    }

    /// Brings one item into a folder. Returns `None` if there was no way to begin.
    fn bring(&mut self, item: &AbsPath, into: &AbsPath, way: Way) -> Step<Option<Placed>> {
        self.go_on()?;
        let (Some(name), Some(around)) = (item.name(), item.parent()) else {
            self.report.problem(item, Reason::IntoItself);
            return Ok(None);
        };
        // The same folder may be reached by two paths, so both are compared.
        let inside = |path, folder| is_inside(path, folder).unwrap_or(false);
        let at_home = inside(&around, into) && inside(into, &around);
        if at_home && way != Way::Copy {
            return Ok(None);
        }
        let is_folder = kind_of(item).is_some_and(|kind| kind == onyx_core::EntryKind::Folder);
        if is_folder && inside(into, item) {
            self.report.problem(item, Reason::IntoItself);
            return Ok(None);
        }
        let trip = Trip {
            way,
            recorded: true,
            keep_both: at_home,
        };
        let placed = self.place(item, into, &name, trip)?;
        if let Placed::At(path) = &placed {
            self.report.results.push(path.clone());
        }
        Ok(Some(placed))
    }
}
