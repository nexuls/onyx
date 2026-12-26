//! [`Draft`]: changes of permissions and owners that are not applied yet.

use onyx_core::{AccessEdit, AccessRules, EntryKind, GroupId, PermissionBit, Right, UserId, Who};

use crate::{Facts, Grid};

/// What the user has set up so far.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Draft {
    /// For the chosen files. `None` if there are none among them.
    pub files: Option<Grid>,
    /// For the chosen folders.
    pub folders: Option<Grid>,
    /// For the files and the folders inside. `None` leaves all of those alone.
    pub inside: Option<(Grid, Grid)>,
    /// The new owner.
    pub user: Option<UserId>,
    /// The new group.
    pub group: Option<GroupId>,
}

/// Something that is possible, and is often a mistake.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Warning {
    /// The owner could not open folders any more, or reach what is in them.
    ClosesFolders,
    /// Everybody could change the files.
    OpenToAll,
    /// Every file could be run as a program.
    RunsEverything,
}

impl Draft {
    /// Nothing is changed yet.
    #[must_use]
    pub fn new(facts: &Facts) -> Self {
        // If none can be changed, all of them are there to be looked at.
        let items = facts
            .ours()
            .unwrap_or_else(|| facts.items().map(|item| item));
        let grid = |folders: bool| {
            let items = items.iter();
            let items = items.filter(|item| (item.entry.kind == EntryKind::Folder) == folders);
            let now = items.filter_map(|item| item.access);
            let now: Vec<_> = now.map(|access| access.permissions).collect();
            (!now.is_empty()).then(|| Grid::new(now))
        };
        Self {
            files: grid(false),
            folders: grid(true),
            ..Self::default()
        }
    }

    /// Goes into folders as well, or leaves what is in them alone.
    pub fn go_inside(&mut self, inside: bool) {
        self.inside = inside.then(Default::default);
    }

    /// The change, or `None` if there is nothing to do.
    #[must_use]
    pub fn edit(&self) -> Option<AccessEdit> {
        let rules = |grid: Option<&Grid>| grid.map_or_default(Grid::edit);
        let edit = AccessEdit {
            chosen: AccessRules {
                files: rules(self.files.as_ref()),
                folders: rules(self.folders.as_ref()),
            },
            inside: self.inside.as_ref().map(|(files, folders)| AccessRules {
                files: files.edit(),
                folders: folders.edit(),
            }),
            user: self.user,
            group: self.group,
        };
        (!edit.is_nothing()).then_some(edit)
    }

    /// What the user should know before applying it.
    #[must_use]
    pub fn warnings(&self) -> Vec<Warning> {
        let inside = self.inside.as_ref();
        let files = self.files.iter().chain(inside.map(|(files, _)| files));
        let folders = self
            .folders
            .iter()
            .chain(inside.map(|(_, folders)| folders));
        let own = |right| PermissionBit::Allow(Who::Owner, right);
        let all = |right| PermissionBit::Allow(Who::Others, right);

        let mut found = Vec::new();
        let closes = |grid: &Grid| grid.takes(own(Right::Read)) || grid.takes(own(Right::Execute));
        if folders.clone().any(closes) {
            found.push(Warning::ClosesFolders);
        }
        if files
            .chain(folders)
            .any(|grid| grid.gives(all(Right::Write)))
        {
            found.push(Warning::OpenToAll);
        }
        // One script is what the switch is for.
        if inside.is_some_and(|(files, _)| files.gives(own(Right::Execute))) {
            found.push(Warning::RunsEverything);
        }
        found
    }
}
