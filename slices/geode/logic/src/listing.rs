//! [`Listing`]: the entries of one folder in the order of the tree.

use std::ops::ControlFlow;
use std::sync::Arc;

use onyx_core::{AbsPath, Entry, EntryName, NameKey};
use onyx_fs::{FolderError, read_folder};

/// The entries of a folder: folders first, then by name as people count.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Listing(Arc<[Arc<Entry>]>);

impl Listing {
    /// Reads a folder. Blocks.
    pub(crate) fn read(folder: &AbsPath) -> Result<Self, FolderError> {
        let mut entries = Vec::new();
        read_folder(folder, |entry| {
            entries.push(entry);
            ControlFlow::Continue(())
        })?;
        Ok(Self::new(entries))
    }

    /// Puts entries in order.
    #[must_use]
    pub fn new(mut entries: Vec<Entry>) -> Self {
        entries.sort_by_cached_key(|entry| {
            let name = entry.name.display().to_string().to_lowercase();
            let is_file = !entry.kind.opens_as_folder();
            (is_file, NameKey::new(&name), entry.name.clone())
        });
        Self(entries.into_iter().map(Arc::new).collect())
    }

    /// The entries in order.
    pub fn iter(&self) -> impl Iterator<Item = &Arc<Entry>> {
        self.0.iter()
    }

    /// Whether something here has this name.
    #[must_use]
    pub fn has(&self, name: &EntryName) -> bool {
        self.iter().any(|entry| entry.name == *name)
    }
}

#[cfg(test)]
mod tests {
    use onyx_testkit::Tree;

    use super::*;

    #[test]
    fn folders_come_first_and_numbers_count() {
        let tree = Tree::new(&["a10", "a2", "Z/", "b/", ".hidden"]);
        let listing = Listing::read(&tree.path()).unwrap();
        let names: Vec<_> = listing
            .iter()
            .map(|entry| entry.name.display().to_string())
            .collect();
        assert_eq!(names, ["b", "Z", ".hidden", "a2", "a10"]);
    }
}
