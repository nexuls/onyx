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
    /// The folders with all of it.
    data: Vec<PathBuf>,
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
            data: data.to_vec(),
        }
    }

    /// What people call a type, in the language of Onyx.
    pub(crate) fn title(&self, kind: &str) -> Option<String> {
        let file = format!("{kind}.xml");
        // Translations say their language, and the one without is English.
        texts(&self.data, &file).find_map(|text| {
            let (_, rest) = text.split_once("<comment>")?;
            let (title, _) = rest.split_once("</comment>")?;
            let title = title.replace("&lt;", "<").replace("&gt;", ">");
            Some(capital(title.replace("&amp;", "&").trim()))
        })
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

/// Titles stand alone, but some of them begin like the middle of a sentence.
fn capital(text: &str) -> String {
    let mut letters = text.chars();
    let first = letters.next().into_iter().flat_map(char::to_uppercase);
    first.chain(letters).collect()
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

/// How types relate: other names of the same type, and what a type is besides. A
/// script is also a text, so every text editor can open it.
pub(crate) struct Relations {
    aliases: HashMap<String, String>,
    parents: HashMap<String, Vec<String>>,
}

impl Relations {
    pub(crate) fn read(data: &[PathBuf]) -> Self {
        let mut aliases = HashMap::new();
        let mut parents = HashMap::<_, Vec<_>>::new();
        let split = |line: &str| {
            let (kind, other) = line.split_once(' ')?;
            Some((kind.to_owned(), other.trim_end().to_owned()))
        };
        for text in texts(data, "aliases") {
            aliases.extend(text.lines().filter_map(split));
        }
        for text in texts(data, "subclasses") {
            for (kind, parent) in text.lines().filter_map(split) {
                parents.entry(kind).or_default().push(parent);
            }
        }
        Self { aliases, parents }
    }

    /// The name that the database uses for a type.
    pub(crate) fn plain<'a>(&'a self, kind: &'a str) -> &'a str {
        self.aliases.get(kind).map_or(kind, String::as_str)
    }

    /// The types, followed by everything they are besides, nearest first.
    pub(crate) fn with_parents(&self, kinds: &[String]) -> Vec<String> {
        let mut all: Vec<String> = Vec::new();
        let mut next: Vec<String> = kinds.to_vec();
        while !next.is_empty() {
            let mut parents = Vec::new();
            for kind in next {
                let kind = self.plain(&kind);
                if all.iter().any(|known| known == kind) {
                    continue;
                }
                parents.extend(self.parents.get(kind).into_iter().flatten().cloned());
                // The database does not say this about every text.
                if kind.starts_with("text/") {
                    parents.push("text/plain".into());
                }
                all.push(kind.to_owned());
            }
            next = parents;
        }
        all
    }
}
