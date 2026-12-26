//! [`AccessEdit`]: a change of permissions and owners, for one file or for thousands.
//!
//! It never says "these are the permissions now", but which bits to set, which to clear,
//! and so also which to leave. Files that differ can therefore be changed together, and
//! keep the difference where nobody touched it.
//!
//! Files and folders have rules of their own. The bit that lets a file run lets a folder
//! be entered, and one rule for both would close every folder or make every text a
//! program.

use crate::{PermissionBit, Permissions};

/// The number of a user.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct UserId(pub u32);

/// The number of a group.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct GroupId(pub u32);

/// Who may do what with a file, and whose it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Access {
    /// What each may do.
    pub permissions: Permissions,
    /// Whose it is.
    pub user: UserId,
    /// Which group it belongs to.
    pub group: GroupId,
}

/// Which bits to set, and which to clear. All others stay. No bit is ever both.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PermissionsEdit {
    set: u32,
    clear: u32,
}

impl PermissionsEdit {
    /// Sets every bit as it is here.
    #[must_use]
    pub const fn exactly(permissions: Permissions) -> Self {
        let set = permissions.mode();
        Self {
            set,
            clear: Permissions::EVERY_BIT & !set,
        }
    }

    /// The same with one more bit decided: on, off, or `None` to leave it.
    #[must_use]
    pub const fn with(self, bit: PermissionBit, wanted: Option<bool>) -> Self {
        let mask = bit.mask();
        let (set, clear) = (self.set & !mask, self.clear & !mask);
        match wanted {
            Some(true) => Self {
                set: set | mask,
                clear,
            },
            Some(false) => Self {
                set,
                clear: clear | mask,
            },
            None => Self { set, clear },
        }
    }

    /// What becomes of a bit: on, off, or `None` if it stays.
    #[must_use]
    pub const fn wanted(self, bit: PermissionBit) -> Option<bool> {
        let mask = bit.mask();
        if self.set & mask != 0 {
            Some(true)
        } else if self.clear & mask != 0 {
            Some(false)
        } else {
            None
        }
    }

    /// The permissions of a file after this.
    #[must_use]
    pub const fn apply(self, before: Permissions) -> Permissions {
        Permissions::from_mode((before.mode() & !self.clear) | self.set)
    }

    /// Whether every bit stays, whatever it is.
    #[must_use]
    pub const fn is_nothing(self) -> bool {
        self.set == 0 && self.clear == 0
    }
}

/// What to change for files, and what for folders.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AccessRules {
    /// For files, and everything else that is no folder.
    pub files: PermissionsEdit,
    /// For folders.
    pub folders: PermissionsEdit,
}

impl AccessRules {
    /// Whether they change nothing.
    #[must_use]
    pub const fn is_nothing(self) -> bool {
        self.files.is_nothing() && self.folders.is_nothing()
    }
}

/// A change of permissions and owners.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AccessEdit {
    /// For what the user has chosen.
    pub chosen: AccessRules,
    /// For everything inside of chosen folders. `None` leaves all of that alone.
    pub inside: Option<AccessRules>,
    /// The new owner, of what is inside as well if that is changed.
    pub user: Option<UserId>,
    /// The new group, in the same way.
    pub group: Option<GroupId>,
}

impl AccessEdit {
    /// Whether nothing would be different afterwards.
    #[must_use]
    pub fn is_nothing(&self) -> bool {
        self.chosen.is_nothing()
            && self.inside.is_none_or(AccessRules::is_nothing)
            && self.user.is_none()
            && self.group.is_none()
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;
    use crate::{Right, Who};

    const RUN: PermissionBit = PermissionBit::Allow(Who::Owner, Right::Execute);

    #[test]
    fn a_bit_can_be_decided_and_left_again() {
        let edit = PermissionsEdit::default();
        assert!(edit.is_nothing() && edit.wanted(RUN).is_none());
        let on = edit.with(RUN, Some(true));
        assert_eq!(on.wanted(RUN), Some(true));
        assert_eq!(on.with(RUN, Some(false)).wanted(RUN), Some(false));
        assert!(on.with(RUN, None).is_nothing());
    }

    #[test]
    fn an_edit_may_be_about_the_inside_or_the_owner_alone() {
        let nothing = AccessEdit {
            inside: Some(AccessRules::default()),
            ..AccessEdit::default()
        };
        assert!(nothing.is_nothing());
        let group = Some(GroupId(100));
        assert!(!AccessEdit { group, ..nothing }.is_nothing());
    }

    proptest! {
        #[test]
        fn only_named_bits_change(mode in 0..=0o7777_u32, on: bool) {
            let before = Permissions::from_mode(mode);
            let after = PermissionsEdit::default().with(RUN, Some(on)).apply(before);
            prop_assert_eq!(after.has(RUN), on);
            prop_assert_eq!(after.mode() & !RUN.mask(), before.mode() & !RUN.mask());
        }

        #[test]
        fn exact_permissions_do_not_depend_on_the_old(old in 0..=0o7777_u32, new in 0..=0o7777_u32) {
            let (old, new) = (Permissions::from_mode(old), Permissions::from_mode(new));
            prop_assert_eq!(PermissionsEdit::exactly(new).apply(old), new);
        }
    }
}
