//! [`Summary`]: how many things of each kind are in a folder (PRV-10).

use std::ops::ControlFlow;

use onyx_core::{AbsPath, Category, Entry};
use onyx_fs::{FolderError, read_folder};

/// What is directly in a folder. What the system hides is only counted.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Summary {
    kinds: [usize; Category::ALL.len()],
    /// Entries that the system hides by default.
    pub hidden: usize,
}

impl Summary {
    /// Returns `None` once `goes_on` says no. Blocks.
    pub(crate) fn read(
        folder: &AbsPath,
        goes_on: impl Fn() -> bool,
    ) -> Result<Option<Self>, FolderError> {
        let mut summary = Self::default();
        let mut stopped = false;
        read_folder(folder, |entry| {
            summary.count(&entry);
            stopped = !goes_on();
            if stopped {
                ControlFlow::Break(())
            } else {
                ControlFlow::Continue(())
            }
        })?;
        Ok((!stopped).then_some(summary))
    }

    fn count(&mut self, entry: &Entry) {
        if entry.hidden {
            self.hidden += 1;
            return;
        }
        let mut kinds = Category::ALL.iter().zip(&mut self.kinds);
        if let Some((_, count)) = kinds.find(|(kind, _)| **kind == entry.category) {
            *count += 1;
        }
    }

    /// The kinds that are there, in the order of [`Category::ALL`].
    pub fn kinds(&self) -> impl Iterator<Item = (Category, usize)> {
        let kinds = Category::ALL.into_iter().zip(self.kinds);
        kinds.filter(|(_, count)| *count > 0)
    }
}

#[cfg(test)]
mod tests {
    use onyx_testkit::Tree;

    use super::*;

    #[test]
    fn only_what_is_directly_inside_counts() {
        let tree = Tree::new(&["a.png", "b.jpg", "c.mp3", "docs/one.png"]);
        let summary = Summary::read(&tree.path(), || true).unwrap().unwrap();
        let kinds: Vec<_> = summary.kinds().collect();
        let expected = [
            (Category::Folder, 1),
            (Category::Image, 2),
            (Category::Audio, 1),
        ];
        assert_eq!(kinds, expected);
        assert_eq!(Summary::read(&tree.path(), || false).unwrap(), None);
        let missing = AbsPath::parse(tree.at("missing")).unwrap();
        assert!(Summary::read(&missing, || true).is_err());
    }

    #[test]
    #[cfg(unix)]
    fn hidden_entries_are_only_counted() {
        let tree = Tree::new(&["a.png", ".b.png", ".c/"]);
        let summary = Summary::read(&tree.path(), || true).unwrap().unwrap();
        assert_eq!((summary.kinds().count(), summary.hidden), (1, 2));
    }
}
