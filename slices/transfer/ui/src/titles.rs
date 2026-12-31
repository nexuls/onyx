//! [`Title`]: what a job is, in words, while it runs and after.

use onyx_core::{AbsPath, NonEmpty};
use onyx_transfer::{Discard, Request, TrashedItem};

/// The words for one job.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Title {
    /// Fits into a sentence: "copying 3 items to “docs”".
    pub(crate) name: String,
    /// Stands alone while the job runs.
    pub(crate) doing: String,
    /// Stands alone when it is finished.
    pub(crate) done: String,
}

impl Title {
    pub(crate) fn of(request: &Request) -> Self {
        match request {
            Request::Copy { items, into } if items.first().parent().as_ref() == Some(into) => {
                Self::new("duplicating", "Duplicated", &things(items))
            }
            Request::Copy { items, into } => Self::new("copying", "Copied", &bring(items, into)),
            Request::Move { items, into } => Self::new("moving", "Moved", &bring(items, into)),
            Request::Link { items, .. } if items.count() == 1 => {
                let what = format!("a link to {}", things(items));
                Self::new("creating", "Created", &what)
            }
            Request::Link { items, .. } => {
                let what = format!("links to {}", things(items));
                Self::new("creating", "Created", &what)
            }
            Request::Trash(items) => {
                let what = format!("{} to the trash", things(items));
                Self::new("moving", "Moved", &what)
            }
            Request::Delete(confirmed) => {
                Self::new("deleting", "Deleted", &things(confirmed.items()))
            }
            Request::Make { makes, verb } => {
                let what = one_or_count(makes.first().subject(), makes.count());
                Self::new(verb.doing, verb.done, &what)
            }
            Request::Discard(discard) => Self::new(
                "discarding",
                "Discarded",
                &format!("the changes of {}", discarded(discard)),
            ),
            Request::Restore(items) => Self::new("restoring", "Restored", &trashed(items)),
            Request::Erase(confirmed) => {
                let what = format!("{} from the trash", trashed(confirmed.items()));
                Self::new("deleting", "Deleted", &what)
            }
            Request::ChangeAccess { items, .. } => {
                let what = format!("the permissions of {}", things(items));
                Self::new("changing", "Changed", &what)
            }
            Request::Rename { item, name } => {
                let new = name.as_entry_name().display().to_string();
                let what = format!("{} to “{new}”", quoted(item));
                Self::new("renaming", "Renamed", &what)
            }
            Request::CreateFolder { name, .. } | Request::CreateFile { name, .. } => {
                let what = format!("“{}”", name.as_entry_name().display());
                Self::new("creating", "Created", &what)
            }
            // Its name is that of the job it takes back.
            Request::Undo(_) => Self::undoing("the last change".into()),
        }
    }

    fn new(doing: &str, done: &str, what: &str) -> Self {
        let name = format!("{doing} {what}");
        Self {
            doing: capital(&name),
            done: format!("{done} {what}"),
            name,
        }
    }

    /// For taking back a job with this name.
    pub(crate) fn undoing(name: String) -> Self {
        Self {
            doing: format!("Undoing: {name}"),
            done: format!("Undone: {name}"),
            name,
        }
    }

    /// For doing it again.
    pub(crate) fn redoing(name: String) -> Self {
        Self {
            doing: format!("Doing again: {name}"),
            done: format!("Done again: {name}"),
            name,
        }
    }
}

fn bring(items: &NonEmpty<AbsPath>, into: &AbsPath) -> String {
    format!("{} to {}", things(items), quoted(into))
}

/// The name of a single thing, or how many there are.
pub(crate) fn things(items: &NonEmpty<AbsPath>) -> String {
    one_or_count(items.first(), items.count())
}

/// The same for things in the trash, by the names they had.
pub(crate) fn trashed(items: &NonEmpty<TrashedItem>) -> String {
    one_or_count(items.first().original(), items.count())
}

/// The same for files that lose their changes.
pub(crate) fn discarded(discard: &Discard) -> String {
    let mut paths = discard.paths();
    let first = paths.next();
    first.map_or_else(String::new, |first| one_or_count(first, 1 + paths.count()))
}

fn one_or_count(first: &AbsPath, count: usize) -> String {
    if count == 1 {
        quoted(first)
    } else {
        format!("{count} items")
    }
}

/// The last part of a path in quotes.
pub(crate) fn quoted(path: &AbsPath) -> String {
    match path.name() {
        Some(name) => format!("“{}”", name.display()),
        None => format!("“{}”", path.as_path().display()),
    }
}

/// Starts a sentence.
pub(crate) fn capital(text: &str) -> String {
    let mut letters = text.chars();
    let first = letters.next().into_iter().flat_map(char::to_uppercase);
    first.chain(letters).collect()
}

#[cfg(test)]
mod tests {
    use onyx_core::{NameRules, NewName};
    use onyx_transfer::{Make, Verb};

    use super::*;

    fn path(name: &str) -> AbsPath {
        AbsPath::parse(std::env::temp_dir().join(name)).unwrap()
    }

    #[test]
    fn a_job_is_named_after_what_it_does() {
        let items = NonEmpty::from_items([path("a"), path("b")]).unwrap();
        let copy = Title::of(&Request::Copy {
            items: items.clone(),
            into: path("docs"),
        });
        assert_eq!(copy.name, "copying 2 items to “docs”");
        assert_eq!(copy.doing, "Copying 2 items to “docs”");
        assert_eq!(copy.done, "Copied 2 items to “docs”");
        let beside = Request::Copy {
            into: items.first().parent().unwrap(),
            items: NonEmpty::one(path("a")),
        };
        assert_eq!(Title::of(&beside).done, "Duplicated “a”");
        let rename = Request::Rename {
            item: path("a"),
            name: NewName::parse("b", NameRules::Unix).unwrap(),
        };
        assert_eq!(Title::of(&rename).done, "Renamed “a” to “b”");
        let verb = Verb {
            doing: "extracting",
            done: "Extracted",
        };
        let make = Make::new(path("a.zip"), path("docs"), |_| Ok(()));
        let makes = NonEmpty::one(make);
        let make = Title::of(&Request::Make { makes, verb });
        assert_eq!(make.doing, "Extracting “a.zip”");
        assert_eq!(make.done, "Extracted “a.zip”");
        let undo = Title::undoing(copy.name);
        assert_eq!(undo.done, "Undone: copying 2 items to “docs”");
    }
}
