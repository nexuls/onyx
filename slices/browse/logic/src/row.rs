//! [`Row`]: an entry with everything that sorting and searching need.

use std::ops::Deref;

use onyx_core::{Entry, NameKey};

/// An entry prepared for the list. Reads like the [`Entry`] itself.
#[derive(Clone, Debug)]
pub struct Row {
    entry: Entry,
    key: NameKey,
    /// The name in lower case, for filtering and finding.
    folded: String,
    items: Option<usize>,
}

impl Row {
    /// Prepares an entry.
    #[must_use]
    pub fn new(entry: Entry) -> Self {
        let folded = fold(&entry.name.display().to_string());
        Self {
            key: NameKey::new(&folded),
            folded,
            entry,
            items: None,
        }
    }

    /// The same row with what is known about the entries in this folder.
    pub(crate) fn with_items(self, items: Option<usize>) -> Self {
        Self { items, ..self }
    }

    /// How many entries this folder has. `None` for all others, and while it is not
    /// known.
    #[must_use]
    pub const fn items(&self) -> Option<usize> {
        self.items
    }

    pub(crate) fn key(&self) -> &NameKey {
        &self.key
    }

    pub(crate) fn folded(&self) -> &str {
        &self.folded
    }

    /// What the name of a file ends in, without the dot and in lower case. `None` for
    /// folders, whose names have no such meaning, and for names that only begin with a dot.
    #[must_use]
    pub fn ending(&self) -> Option<&str> {
        if self.kind.opens_as_folder() {
            return None;
        }
        let (name, ending) = self.folded.rsplit_once('.')?;
        (!name.is_empty() && !ending.is_empty()).then_some(ending)
    }

    /// The entry itself.
    #[must_use]
    pub fn entry(&self) -> &Entry {
        &self.entry
    }
}

impl Deref for Row {
    type Target = Entry;

    fn deref(&self) -> &Entry {
        &self.entry
    }
}

/// The form in which names and search texts are compared.
pub(crate) fn fold(text: &str) -> String {
    text.to_lowercase()
}
