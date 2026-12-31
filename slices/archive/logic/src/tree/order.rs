//! [`Order`]: how the things in a folder of an archive are sorted. Folders always come first.

use super::{Id, Thing, Tree};

/// What decides.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[allow(missing_docs, reason = "the names are the documentation")]
pub enum By {
    #[default]
    Name,
    Size,
    Modified,
}

/// How to sort.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Order {
    /// What decides. Names decide among equals.
    pub by: By,
    /// Whether the largest comes first.
    pub backwards: bool,
}

impl Order {
    /// After a click on the title of a column: another one, or the same the other way
    /// round. Of sizes and dates the large and new ones are of most interest.
    #[must_use]
    pub fn pressed(self, by: By) -> Self {
        let backwards = if self.by == by {
            !self.backwards
        } else {
            by != By::Name
        };
        Self { by, backwards }
    }

    pub(super) fn sort(self, tree: &Tree, rows: &mut [Id]) {
        let names = |one: &Thing, other: &Thing| {
            let keys = one.key.cmp(&other.key);
            keys.then_with(|| one.name.cmp(&other.name))
        };
        rows.sort_unstable_by(|a, b| {
            let (one, other) = (tree.get(*a), tree.get(*b));
            let folders = other.is_folder().cmp(&one.is_folder());
            let wanted = match self.by {
                By::Name => names(one, other),
                By::Size => one.size().cmp(&other.size()),
                By::Modified => one.modified.cmp(&other.modified),
            };
            let wanted = if self.backwards {
                wanted.reverse()
            } else {
                wanted
            };
            let rest = || names(one, other).then_with(|| a.cmp(b));
            folders.then(wanted).then_with(rest)
        });
    }
}
