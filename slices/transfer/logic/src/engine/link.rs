//! Makes links to what the user has chosen.

use onyx_core::{AbsPath, NonEmpty};
use onyx_fs::{ChangeError, create_link, is_inside};

use super::{Engine, Step, kind_of};
use crate::Reason;
use crate::names::link_to;

impl Engine<'_> {
    /// A link beside its target says so in its name. Elsewhere it has the same
    /// name, with a number if that is taken.
    pub(super) fn link(&mut self, items: &NonEmpty<AbsPath>, into: &AbsPath) -> Step {
        for item in items.iter() {
            self.go_on()?;
            let (Some(name), Some(around)) = (item.name(), item.parent()) else {
                // The root of a volume has no name to give to the link.
                self.report.problem(item, Reason::Nameless);
                continue;
            };
            // The system would make a link that leads nowhere.
            if kind_of(item).is_none() {
                self.report.problem(item, ChangeError::Missing);
                continue;
            }
            // The same folder may be reached by two paths, so both are compared.
            let inside = |path, folder| is_inside(path, folder).unwrap_or(false);
            let at_home = inside(&around, into) && inside(into, &around);
            let name = if at_home { link_to(&name) } else { name };
            // The name of a folder has no ending for the number to go before.
            let is_folder = item.as_path().is_dir();
            self.create(into, &name, is_folder, |path| create_link(item, path));
        }
        Ok(())
    }
}
