//! [`Installed`]: every app with what it opens, and which of them fits a file.

use std::collections::{HashMap, HashSet};
use std::ffi::OsStr;
use std::io::Read as _;
use std::path::{Path, PathBuf};

use onyx_core::{AbsPath, NonEmpty};

use super::associations::Associations;
use super::entry::{DesktopEntry, Parsed};
use super::surroundings::Surroundings;
use crate::apps::{App, FileKind, Offer};
use crate::file_types::{Relations, TypeNames};
use crate::themes::freedesktop::{AppIcons, Folders};

/// Every app that opens files, by its identifier.
pub(super) struct Installed {
    pub(super) entries: HashMap<String, DesktopEntry>,
    /// Those of the user come first.
    choices: Vec<Associations>,
    names: TypeNames,
    relations: Relations,
}

impl Installed {
    pub(super) fn read(folders: &Folders, surroundings: &Surroundings) -> Self {
        let mut entries = HashMap::new();
        for data in &folders.data {
            for (id, file) in entry_files(&data.join("applications")) {
                // The first one counts, even if it only says that the app is gone.
                entries.entry(id).or_insert_with(|| {
                    let text = std::fs::read_to_string(file).ok()?;
                    Parsed::parse(&text, &surroundings.languages)
                });
            }
        }
        let entries = entries.into_iter().filter_map(|(id, parsed)| {
            let Some(Parsed::App(entry)) = parsed else {
                return None;
            };
            let there = |program: &str| surroundings.has(program);
            let complete =
                there(entry.command.program()) && entry.needs.as_deref().is_none_or(there);
            (complete && entry.command.takes_files()).then_some((id, entry))
        });
        let data = folders.data.iter().map(|data| data.join("applications"));
        let config = folders.config.iter().chain(&surroundings.config).cloned();
        let lists = config.chain(data).flat_map(|folder| {
            let special = surroundings.desktops.iter();
            let special = special.map(|desktop| format!("{desktop}-mimeapps.list"));
            let names = special.chain(["mimeapps.list".to_owned()]);
            names.map(|name| folder.join(name)).collect::<Vec<_>>()
        });
        let choices = lists.filter_map(|file| std::fs::read_to_string(file).ok());
        Self {
            entries: entries.collect(),
            choices: choices.map(|text| Associations::parse(&text)).collect(),
            names: TypeNames::read(&folders.data),
            relations: Relations::read(&folders.data),
        }
    }

    pub(super) fn offer(&self, files: &NonEmpty<AbsPath>, icons: &AppIcons) -> Offer {
        let mut kinds: Vec<_> = files.iter().map(|file| self.kinds(file)).collect();
        kinds.sort();
        kinds.dedup();
        let kind = match &kinds[..] {
            [kinds] => kinds.first().map(|name| FileKind {
                title: self.names.title(name),
                name: name.clone(),
            }),
            _ => None,
        };
        // How well an app fits is how well it fits the worst of the files.
        let fits = |id: &str, entry: &DesktopEntry| {
            let each = kinds.iter().map(|kinds| self.fit(id, entry, kinds));
            each.collect::<Option<Vec<_>>>()?.into_iter().max()
        };
        let mut usual = kinds.iter().map(|kinds| self.usual(kinds));
        let first = usual.next().flatten();
        let usual = first.filter(|first| usual.all(|other| other == Some(*first)));

        let app = |id: &str, entry: &DesktopEntry| App {
            id: id.to_owned(),
            title: entry.title.clone(),
            icon: entry
                .icon
                .as_ref()
                .and_then(|icon| icons.find(icon))
                .map(Into::into),
        };
        let (mut fitting, mut others) = (Vec::new(), Vec::new());
        for (id, entry) in &self.entries {
            if usual == Some(id.as_str()) {
                continue;
            }
            match fits(id, entry) {
                Some(fit) => fitting.push((fit, app(id, entry))),
                None if entry.unlisted => {}
                None => others.push(app(id, entry)),
            }
        }
        let by_title = |app: &App| (app.title.to_lowercase(), app.id.clone());
        fitting.sort_by_cached_key(|(fit, app)| (*fit, by_title(app)));
        others.sort_by_cached_key(by_title);
        let mut fitting: Vec<_> = fitting.into_iter().map(|(_, app)| app).collect();
        // Some packages bring the same app twice, under an old and a new name.
        let mut seen = HashSet::new();
        let mut is_new = |id: &str| {
            let entry = self.entries.get(id);
            entry.is_some_and(|entry| seen.insert((&entry.title, &entry.command)))
        };
        // Counted first, so that its twin is left out.
        let usual = usual.filter(|id| is_new(id));
        fitting.retain(|app| is_new(&app.id));
        others.retain(|app| is_new(&app.id));
        Offer {
            kind,
            usual: usual.and_then(|id| Some(app(id, self.entries.get(id)?))),
            fitting,
            others,
        }
    }

    /// The types a file may have, and what these are besides, nearest first.
    fn kinds(&self, file: &AbsPath) -> Vec<String> {
        if file.as_path().is_dir() {
            return vec!["inode/directory".into()];
        }
        let name = file.as_path().file_name().map(OsStr::to_string_lossy);
        let name = name.unwrap_or_default();
        let mut kinds: Vec<_> = self.names.of_files.of(&name).map(Into::into).collect();
        if kinds.is_empty() && is_text(file.as_path()) {
            kinds.push("text/plain".into());
        }
        self.relations.with_parents(&kinds)
    }

    /// How far down the list of types the app comes in, or `None` if it opens
    /// none of them.
    fn fit(&self, id: &str, entry: &DesktopEntry, kinds: &[String]) -> Option<usize> {
        let opens = |kind: &String| {
            let removed = self.choices.iter().any(|list| list.is_removed(kind, id));
            let added = || {
                self.choices
                    .iter()
                    .any(|list| list.added(kind).any(|app| app == id))
            };
            let mut types = entry.types.iter();
            let mut says = || types.any(|other| self.relations.plain(other) == kind.as_str());
            !removed && (says() || added())
        };
        kinds.iter().position(opens)
    }

    /// What the user or the system prefers. The nearest type decides.
    fn usual(&self, kinds: &[String]) -> Option<&str> {
        let mut chosen = kinds.iter().flat_map(|kind| {
            let lists = self.choices.iter();
            lists.flat_map(move |list| list.usual(kind))
        });
        chosen.find_map(|id| Some(self.entries.get_key_value(id)?.0.as_str()))
    }
}

/// The entries in a folder and those below it, with their identifiers.
fn entry_files(folder: &Path) -> Vec<(String, PathBuf)> {
    /// Links could lead in circles.
    const DEPTH: usize = 4;
    fn walk(folder: &Path, before: &str, depth: usize, found: &mut Vec<(String, PathBuf)>) {
        for entry in folder.read_dir().into_iter().flatten().flatten() {
            let Ok(name) = entry.file_name().into_string() else {
                continue;
            };
            let id = format!("{before}{name}");
            if name.ends_with(".desktop") {
                found.push((id, entry.path()));
            } else if depth > 0 && entry.path().is_dir() {
                walk(&entry.path(), &format!("{id}-"), depth - 1, found);
            }
        }
    }
    let mut found = Vec::new();
    walk(folder, "", DEPTH, &mut found);
    found
}

/// Whether a file without a telling name looks like text.
fn is_text(file: &Path) -> bool {
    // Reading a pipe or a device could wait forever.
    if !file.is_file() {
        return false;
    }
    let mut start = Vec::new();
    let read = std::fs::File::open(file).and_then(|file| file.take(1024).read_to_end(&mut start));
    let whole = match std::str::from_utf8(&start) {
        Ok(_) => true,
        // The last letter may have been cut in two.
        Err(error) => error.error_len().is_none(),
    };
    read.is_ok() && whole && !start.contains(&0)
}
