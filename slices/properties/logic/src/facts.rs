//! [`Facts`]: what is known of the chosen files, read once and together.

use onyx_core::{AbsPath, Access, ByteSize, EntryKind, NonEmpty};
use onyx_fs::{ChangeError, Details, read_details};
use onyx_platform::accounts::Accounts;
use onyx_platform::apps::{App, AppService, FileKind};

use crate::Shared;

/// All that a dialog about these files shows, except for what takes long.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Facts {
    items: NonEmpty<Details>,
    /// How many of the chosen files could not be read.
    pub missing: usize,
    /// What sort they are, if they are all of one.
    pub kind: Option<FileKind>,
    /// What opens them. Always `None` for folders and links to them.
    pub usual: Option<App>,
    /// Whether another app could be made the usual one.
    pub has_choices: bool,
    /// Who there is on this computer.
    pub accounts: Accounts,
}

/// How many there are of each.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Kinds {
    /// Ordinary files, and rarer things.
    pub files: usize,
    /// Folders.
    pub folders: usize,
    /// Links, wherever they lead.
    pub links: usize,
}

/// Whether the permissions of the chosen files can be changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Editable {
    /// All of them.
    Yes,
    /// Not those that belong to others or have none. The rest can.
    Partly,
    /// Links have none of their own.
    OnlyLinks,
    /// They belong to somebody else.
    NotOwner,
    /// The system has other rules, which are not supported yet.
    NotHere,
}

impl Facts {
    /// Reads everything about these files. Blocks.
    ///
    /// # Errors
    ///
    /// Fails when not one of them can be read. The reason is that of the first.
    pub fn read(items: &NonEmpty<AbsPath>, apps: &dyn AppService) -> Result<Self, ChangeError> {
        let mut first_error = None;
        let read = |path| match read_details(path) {
            Ok(details) => Some(details),
            Err(error) => {
                first_error.get_or_insert(error);
                None
            }
        };
        let found: Vec<_> = items.iter().filter_map(read).collect();
        let missing = items.count() - found.len();
        let found = NonEmpty::from_items(found);
        let found = found.ok_or_else(|| first_error.unwrap_or(ChangeError::Missing))?;

        let offer = if found.iter().any(|item| item.entry.kind.opens_as_folder()) {
            None
        } else {
            apps.offer(&found.map(|item| item.path.clone())).ok()
        };
        let owners = found.iter().filter_map(|item| item.access);
        let (users, groups): (Vec<_>, Vec<_>) =
            owners.map(|access| (access.user, access.group)).unzip();
        let (kind, usual) = offer.map_or((None, None), |offer| (offer.kind, offer.usual));
        Ok(Self {
            has_choices: kind.is_some() && apps.choices().is_ok(),
            kind,
            usual,
            missing,
            accounts: Accounts::read(&users, &groups),
            items: found,
        })
    }

    /// The files that could be read.
    #[must_use]
    pub const fn items(&self) -> &NonEmpty<Details> {
        &self.items
    }

    /// Where they are, to work on them.
    #[must_use]
    pub fn paths(&self) -> NonEmpty<AbsPath> {
        self.items.map(|item| item.path.clone())
    }

    /// The only file, if it is one.
    #[must_use]
    pub fn single(&self) -> Option<&Details> {
        (self.items.count() == 1).then(|| self.items.first())
    }

    /// How many there are of each kind.
    #[must_use]
    pub fn kinds(&self) -> Kinds {
        let mut kinds = Kinds::default();
        for item in self.items.iter() {
            match item.entry.kind {
                EntryKind::Folder => kinds.folders += 1,
                EntryKind::Link(_) => kinds.links += 1,
                EntryKind::File { .. } | EntryKind::Special | EntryKind::Unreadable => {
                    kinds.files += 1;
                }
            }
        }
        kinds
    }

    /// The folder they are in.
    #[must_use]
    pub fn folder(&self) -> Shared<AbsPath> {
        Shared::of(self.items.iter().map(|item| item.path.parent()))
    }

    /// The size of all of them, or `None` if folders have to be added up first.
    #[must_use]
    pub fn size(&self) -> Option<ByteSize> {
        if self.kinds().folders > 0 {
            return None;
        }
        // A link has a size too, which is of no use to anybody.
        let sizes = self.items.iter().map(|item| match item.entry.kind {
            EntryKind::File { size } => size.bytes(),
            EntryKind::Folder | EntryKind::Link(_) | EntryKind::Special | EntryKind::Unreadable => {
                0
            }
        });
        Some(ByteSize::new(sizes.fold(0, u64::saturating_add)))
    }

    fn accesses(&self) -> impl Iterator<Item = Access> {
        self.items.iter().filter_map(|item| item.access)
    }

    /// Whose they are, by name.
    #[must_use]
    pub fn owner(&self) -> Shared<String> {
        Shared::of(
            self.accesses()
                .map(|access| Some(self.accounts.user(access.user))),
        )
    }

    /// Which group they belong to, by name.
    #[must_use]
    pub fn group(&self) -> Shared<String> {
        Shared::of(
            self.accesses()
                .map(|access| Some(self.accounts.group(access.group))),
        )
    }

    /// Those whose permissions can be changed.
    pub(crate) fn ours(&self) -> Option<NonEmpty<&Details>> {
        let items = self.items.iter();
        NonEmpty::from_items(items.filter(|item| {
            let access = item.access;
            access.is_some_and(|access| self.accounts.may_change(access.user))
        }))
    }

    /// Where those are whose permissions can be changed.
    #[must_use]
    pub fn changeable(&self) -> Option<NonEmpty<AbsPath>> {
        Some(self.ours()?.map(|item| item.path.clone()))
    }

    /// Whether their permissions can be changed.
    #[must_use]
    pub fn editable(&self) -> Editable {
        let known = self.accesses().count();
        match self.ours().map_or(0, |ours| ours.count()) {
            _ if known == 0 && self.kinds().links == self.items.count() => Editable::OnlyLinks,
            _ if known == 0 => Editable::NotHere,
            0 => Editable::NotOwner,
            ours if ours == self.items.count() => Editable::Yes,
            _ => Editable::Partly,
        }
    }
}

#[cfg(test)]
#[cfg(unix)]
mod tests;
