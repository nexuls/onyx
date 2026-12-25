//! What the shared MIME database says about types of files.
//!
//! The specification of freedesktop.org spreads it over the data folders of the
//! user and the system. Each has the same few text files, one fact per line.

use std::borrow::Cow;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use onyx_core::FileTypes;

/// Said before everything else. The database gives `.ts` to films and to
/// translations of Qt, but what people have are programs.
const OURS: &str = "90:application/typescript:*.ts\n";

/// Types of files, and the names of their icons.
pub(crate) struct TypeNames {
    /// Guesses the type from the name of a file.
    pub(crate) of_files: Arc<FileTypes>,
    /// Icons that are not named like their type.
    special: HashMap<String, String>,
    /// Icons shared by many types, such as the one of all spreadsheets.
    generic: HashMap<String, String>,
}

impl TypeNames {
    /// Reads the database. Nothing is there on a system without a desktop, and
    /// then no type is known.
    pub(crate) fn read(data: &[PathBuf]) -> Self {
        let mut of_files = FileTypes::default();
        of_files.read(OURS);
        for text in texts(data, "globs2") {
            of_files.read(&text);
        }
        Self {
            of_files: Arc::new(of_files),
            special: pairs(data, "icons"),
            generic: pairs(data, "generic-icons"),
        }
    }

    /// The names an icon of this type can have, best first.
    pub(crate) fn icons(&self, kind: &str) -> Vec<Cow<'_, str>> {
        let special = self.special.get(kind).map(|name| Cow::from(name.as_str()));
        let own = Cow::from(kind.replace('/', "-"));
        // Saying only "text" is less than what our category knows.
        let generic = self.generic.get(kind);
        let generic = generic.filter(|name| *name != "text-x-generic");
        let generic = generic.map(|name| Cow::from(name.as_str()));
        special.into_iter().chain([own]).chain(generic).collect()
    }
}

/// The files with this name, that of the user first.
fn texts(data: &[PathBuf], name: &str) -> impl Iterator<Item = String> {
    let files = data.iter().map(move |data| data.join("mime").join(name));
    files.filter_map(|file| std::fs::read_to_string(file).ok())
}

/// Lines such as `text/csv:x-office-spreadsheet`.
fn pairs(data: &[PathBuf], name: &str) -> HashMap<String, String> {
    let mut pairs = HashMap::new();
    for text in texts(data, name) {
        for (kind, value) in text.lines().filter_map(|line| line.split_once(':')) {
            // The user has the first word.
            let entry = pairs.entry(kind.to_owned());
            entry.or_insert_with(|| value.to_owned());
        }
    }
    pairs
}
