//! [`Choice`]: some of the things in an archive, to take out only those.
//!
//! Each one lands under its own name, not below the folders that it had in the archive.

use std::collections::HashSet;

use onyx_core::{AbsPath, EntryName, NonEmpty};
use serde::{Deserialize, Serialize};

use crate::ArchivePath;

/// What the user has chosen. A folder stands for everything in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    chosen: NonEmpty<ArchivePath>,
    /// Files that have a second name among the chosen ones. In a tar only the first name
    /// comes with the content.
    needed: Vec<ArchivePath>,
}

impl Choice {
    pub(crate) const fn new(chosen: NonEmpty<ArchivePath>, needed: Vec<ArchivePath>) -> Self {
        Self { chosen, needed }
    }

    /// The things themselves.
    #[must_use]
    pub const fn chosen(&self) -> &NonEmpty<ArchivePath> {
        &self.chosen
    }

    /// The folder that is around the chosen thing in which this lies. Nothing around that
    /// comes out of the archive.
    pub(crate) fn around(&self, path: &ArchivePath) -> &[EntryName] {
        let chosen = self.chosen.iter().map(ArchivePath::names);
        let mut chosen = chosen.filter(|names| path.names().starts_with(names));
        chosen.next().map_or(&[], |names| &names[..names.len() - 1])
    }

    /// Whether what lies here comes out, if the archive is unpacked in `root`.
    pub(crate) fn brings(&self, at: &AbsPath, root: &AbsPath) -> bool {
        let mut chosen = self.chosen.iter().map(|path| path.below(root));
        chosen.any(|chosen| *at == chosen || at.is_below(&chosen))
    }

    /// What the helper has to send.
    pub(crate) fn only(&self) -> Only {
        let paths = self.chosen.iter().chain(&self.needed);
        Only(paths.map(|path| path.names().into()).collect())
    }
}

/// Answers for each entry of an archive whether it is wanted.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "Vec<Vec<u8>>", into = "Vec<Vec<u8>>")]
pub(crate) struct Only(HashSet<Box<[EntryName]>>);

impl Only {
    /// Whether it is chosen itself, or lies in a folder that is.
    pub(crate) fn takes(&self, path: &ArchivePath) -> bool {
        let names = path.names();
        (1..=names.len()).any(|end| self.0.contains(&names[..end]))
    }
}

impl From<Only> for Vec<Vec<u8>> {
    fn from(only: Only) -> Self {
        let paths = only.0.iter().map(|names| spelled(names));
        paths.collect()
    }
}

impl From<Vec<Vec<u8>>> for Only {
    fn from(paths: Vec<Vec<u8>>) -> Self {
        let paths = paths.iter().filter_map(|it| ArchivePath::parse(it).ok());
        Self(paths.map(|path| path.names().into()).collect())
    }
}

/// As an archive would write it.
fn spelled(names: &[EntryName]) -> Vec<u8> {
    let names = names.iter().map(|name| name.as_os_str().as_encoded_bytes());
    names.collect::<Vec<_>>().join(&b'/')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_stands_for_what_is_in_it() {
        let path = |name: &[u8]| ArchivePath::parse(name).unwrap();
        let chosen = NonEmpty::from_items([path(b"docs/in"), path(b"a")]).unwrap();
        let only = Choice::new(chosen, vec![path(b"b")]).only();
        let sent: Vec<Vec<u8>> = only.clone().into();
        assert_eq!(Only::from(sent), only);
        for (name, wanted) in [
            ("a", true),
            ("b", true),
            ("a/deep/er", true),
            ("docs/in/x", true),
            ("docs/in", true),
            ("docs", false),
            ("docs/inside", false),
            ("c", false),
        ] {
            assert_eq!(only.takes(&path(name.as_bytes())), wanted, "{name}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn names_that_are_no_text_survive() {
        let odd = ArchivePath::parse(b"a/\xff").unwrap();
        let only = Choice::new(NonEmpty::one(odd.clone()), Vec::new()).only();
        let sent: Vec<Vec<u8>> = only.into();
        assert_eq!(sent, [b"a/\xff"]);
        assert!(Only::from(sent).takes(&odd));
    }
}
