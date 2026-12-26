//! [`Hue`]: which colour a line of the graph has, and what that tells about it.
//!
//! A colour says where the commits of a line are known: in a branch here, or only on a
//! server. Without that, a history that was fetched looks like one that was written here.

use super::{Commit, Reference};

/// Whose commits a line leads through. Those further down win where lines meet, since what
/// is here matters more than where else it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Owner {
    /// No name leads to it but that of a commit that merged it.
    Nobody,
    /// A branch on another server than `origin`, such as the one a fork was made from.
    OtherServer,
    /// A branch on `origin`, which is what git calls the server of a clone.
    Origin,
    /// A branch here.
    Branch,
    /// What is checked out.
    Current,
}

impl Owner {
    /// So many lines of the same owner can be told apart.
    #[must_use]
    pub const fn shades(self) -> u8 {
        match self {
            // There is only one.
            Self::Current => 1,
            Self::Branch | Self::Origin | Self::OtherServer => 2,
            Self::Nobody => 4,
        }
    }

    /// The most important one of all names at a commit.
    pub(super) fn of(commit: &Commit) -> Self {
        let names = commit.references.iter().filter_map(Reference::owner);
        names.max().unwrap_or(Self::Nobody)
    }
}

impl Reference {
    /// Who the commits below the name belong to. A tag only marks a commit.
    #[must_use]
    pub fn owner(&self) -> Option<Owner> {
        match self {
            Self::Detached | Self::Current(_) => Some(Owner::Current),
            Self::Branch(_) => Some(Owner::Branch),
            Self::Remote(name) if name.as_bytes().starts_with(b"origin/") => Some(Owner::Origin),
            Self::Remote(_) => Some(Owner::OtherServer),
            Self::Tag(_) => None,
        }
    }
}

/// The colour of a line. How it looks is up to the interface.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Hue {
    /// What the colour tells.
    pub owner: Owner,
    /// Tells neighbours apart, and means nothing. Less than [`Owner::shades`].
    pub shade: u8,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::BranchName;

    #[test]
    fn names_tell_where_commits_are_known() {
        let name = |name: &str| BranchName::parse(name).unwrap();
        for (reference, owner) in [
            (Reference::Detached, Some(Owner::Current)),
            (Reference::Current(name("main")), Some(Owner::Current)),
            (Reference::Branch(name("origin/x")), Some(Owner::Branch)),
            (Reference::Remote(name("origin/main")), Some(Owner::Origin)),
            (
                Reference::Remote(name("original/main")),
                Some(Owner::OtherServer),
            ),
            (Reference::Tag(name("v1")), None),
        ] {
            assert_eq!(reference.owner(), owner, "{reference:?}");
        }
    }
}
