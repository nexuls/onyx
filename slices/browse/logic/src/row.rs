//! [`Row`]: an entry with everything that sorting and searching need.

use std::ops::Deref;

use onyx_core::Entry;

use crate::name_key::NameKey;

/// An entry prepared for the list. Reads like the [`Entry`] itself.
#[derive(Debug)]
pub struct Row {
    entry: Entry,
    key: NameKey,
    /// The name in lower case, for filtering and finding.
    folded: String,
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
        }
    }

    pub(crate) fn key(&self) -> &NameKey {
        &self.key
    }

    pub(crate) fn folded(&self) -> &str {
        &self.folded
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
