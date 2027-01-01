//! Reads what a program says about its dialog.
//!
//! Everything is optional, and comes from any program. What makes no sense is left out,
//! since a dialog without it is better than none.

use std::ffi::OsString;
use std::os::unix::ffi::OsStringExt as _;

use onyx_core::{AbsPath, EntryName, NonEmpty};
use zbus::{OwnedVariant, Variant};

use super::super::{Choice, Count, FileFilter, FilterRule, Question, Wanted};
use super::Results;

/// A filter as the portal writes it: a title, and rules with their kind.
pub(super) type Filter = (String, Vec<(u32, String)>);
/// A choice: its name, its title, the options, and the one chosen at first.
type Given = (String, String, Vec<(String, String)>, String);

pub(super) struct Options(Results);

impl Options {
    pub(super) const fn new(options: Results) -> Self {
        Self(options)
    }

    fn get<T: TryFrom<OwnedVariant>>(&self, name: &str) -> Option<T> {
        let value = self.0.get(name)?.try_clone().ok()?;
        let value = T::try_from(value);
        if value.is_err() {
            log::warn!("a program says something about “{name}” that makes no sense");
        }
        value.ok()
    }

    /// A path or a name, which may be no text. It ends with a zero, as in C.
    fn bytes(&self, name: &str) -> Option<OsString> {
        self.get(name).map(unended)
    }

    fn path(&self, name: &str) -> Option<AbsPath> {
        AbsPath::parse(self.bytes(name)?).ok()
    }

    pub(super) fn to_open(&self) -> Wanted {
        let many = self.get("multiple").unwrap_or(false);
        let count = if many { Count::Many } else { Count::One };
        if self.get("directory").unwrap_or(false) {
            Wanted::Folders(count)
        } else {
            Wanted::Files(count)
        }
    }

    pub(super) fn to_save(&self) -> Wanted {
        let file = self.path("current_file").and_then(|file| file.name());
        let file = file.map(|name| name.display().to_string());
        let name = self.get("current_name").or(file);
        Wanted::NewFile(name.unwrap_or_default())
    }

    /// The names of the files that will be made. All of them, or none.
    pub(super) fn names(&self) -> Option<NonEmpty<EntryName>> {
        let names: Vec<Vec<u8>> = self.get("files")?;
        let names = names
            .into_iter()
            .map(|name| EntryName::parse(unended(name)));
        let names: Result<Vec<_>, _> = names.collect();
        NonEmpty::from_items(names.ok()?)
    }

    pub(super) fn question(&self, wanted: Wanted, title: String) -> Question {
        let given: Vec<Filter> = self.get("filters").unwrap_or_default();
        let current: Option<Filter> = self.get("current_filter");
        let place = given.iter().position(|it| Some(it) == current.as_ref());
        // Without a list, this one is all there is.
        let given = match current {
            Some(current) if given.is_empty() => vec![current],
            Some(_) | None => given,
        };
        let folder = self.path("current_folder");
        let around = || self.path("current_file")?.parent();
        Question {
            wanted,
            title: some(title),
            accept: self
                .get("accept_label")
                .and_then(|it: String| some(plain(&it))),
            folder: folder.or_else(around),
            filters: given.into_iter().map(filter).collect(),
            filter: place.unwrap_or(0),
            choices: self.choices(),
        }
    }

    fn choices(&self) -> Vec<Choice> {
        let given: Vec<Given> = self.get("choices").unwrap_or_default();
        let choices = given.into_iter().map(|(id, title, options, now)| {
            let first = options.first().map(|(id, _)| id.clone());
            let is_known = options.iter().any(|(id, _)| *id == now);
            let now = match first {
                Some(first) if !is_known => first,
                None if now != "true" => "false".into(),
                Some(_) | None => now,
            };
            Choice {
                id,
                title,
                options,
                now,
            }
        });
        choices.collect()
    }
}

fn some(text: String) -> Option<String> {
    (!text.trim().is_empty()).then_some(text)
}

/// Without the mark of GTK for the letter that stands for the button: `_Open`.
fn plain(text: &str) -> String {
    let twice = text.split("__").map(|part| part.replace('_', ""));
    twice.collect::<Vec<_>>().join("_")
}

fn unended(mut bytes: Vec<u8>) -> OsString {
    if bytes.last() == Some(&0) {
        bytes.pop();
    }
    OsString::from_vec(bytes)
}

fn filter((title, rules): Filter) -> FileFilter {
    let rules = rules.into_iter().filter_map(|(kind, text)| match kind {
        0 => Some(FilterRule::Name(text)),
        1 => Some(FilterRule::Type(text)),
        _ => None,
    });
    FileFilter {
        title,
        rules: rules.collect(),
    }
}

/// The other way, for the answer.
pub(super) fn written(filter: &FileFilter) -> Variant<'static> {
    let rules = filter.rules.iter().map(|rule| match rule {
        FilterRule::Name(text) => (0_u32, text.clone()),
        FilterRule::Type(text) => (1, text.clone()),
    });
    Variant::new((filter.title.clone(), rules.collect::<Vec<_>>()))
}
