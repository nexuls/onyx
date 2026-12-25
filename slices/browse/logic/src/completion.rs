//! Completes a path while it is typed (BRW-05).

use std::ops::ControlFlow;
use std::path::is_separator;

use onyx_core::AbsPath;
use onyx_fs::read_folder;

use crate::name_key::NameKey;
use crate::parse_path_input;

/// A path whose last name is not finished.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unfinished {
    /// Where the name is looked for.
    pub folder: AbsPath,
    /// The text before the name, as it was typed.
    before: String,
    /// The name so far, in lower case.
    start: String,
}

impl Unfinished {
    /// Reads what was typed so far, like [`parse_path_input`]. Returns `None` for
    /// text that leads nowhere.
    #[must_use]
    pub fn parse(text: &str, current: &AbsPath, home: Option<&AbsPath>) -> Option<Self> {
        let text = text.trim_start();
        let name = text.rfind(is_separator).map_or(0, |at| at + 1);
        let (before, start) = text.split_at(name);
        Some(Self {
            folder: parse_path_input(before, current, home).ok()?,
            before: before.to_owned(),
            start: start.to_lowercase(),
        })
    }

    /// Those of the folders whose names begin like this. Hidden ones only when
    /// the first dot is typed.
    pub fn matches<'a>(&self, folders: &'a [String]) -> impl Iterator<Item = &'a String> {
        folders.iter().filter(|name| {
            let hidden = name.starts_with('.') && !self.start.starts_with('.');
            !hidden && name.to_lowercase().starts_with(&self.start)
        })
    }

    /// The typed text with this name in full, ready for the next one.
    #[must_use]
    pub fn finish(&self, name: &str) -> String {
        format!("{}{name}{}", self.before, std::path::MAIN_SEPARATOR)
    }
}

/// The names of the folders in a folder, in natural order. Names that are not
/// text are left out, since nobody could type them. Blocks, and gives up early
/// when `go_on` says so.
#[must_use]
pub fn folders_in(folder: &AbsPath, mut go_on: impl FnMut() -> bool) -> Vec<String> {
    let mut names = Vec::new();
    let read = read_folder(folder, |entry| {
        if entry.kind.opens_as_folder()
            && let Some(name) = entry.name.as_os_str().to_str()
        {
            names.push(name.to_owned());
        }
        if go_on() {
            ControlFlow::Continue(())
        } else {
            ControlFlow::Break(())
        }
    });
    if let Err(error) = read {
        // Common while someone types, and said when they press Enter.
        log::debug!("nothing to complete: {error}");
    }
    names.sort_by_cached_key(|name| (NameKey::new(&name.to_lowercase()), name.clone()));
    names
}

#[cfg(test)]
#[cfg(unix)]
mod tests {
    use onyx_testkit::Tree;

    use super::*;

    fn unfinished(text: &str) -> Unfinished {
        let path = |text| AbsPath::parse(text).unwrap();
        Unfinished::parse(text, &path("/srv/www"), Some(&path("/home/me"))).unwrap()
    }

    #[test]
    fn the_text_before_the_last_name_says_where_to_look() {
        for (typed, folder, finished) in [
            ("/et", "/", "/x/"),
            ("/etc/", "/etc", "/etc/x/"),
            ("lo", "/srv/www", "x/"),
            ("~/do", "/home/me", "~/x/"),
            ("../a", "/srv", "../x/"),
            ("", "/srv/www", "x/"),
        ] {
            let unfinished = unfinished(typed);
            assert_eq!(unfinished.folder, AbsPath::parse(folder).unwrap());
            assert_eq!(unfinished.finish("x"), finished, "{typed:?}");
        }
    }

    #[test]
    fn only_folders_that_begin_like_it_are_offered() {
        let tree = Tree::new(&["Docs 10/", "docs 2/", ".dot/", "data = a file", "music/"]);
        tree.link("disc", "music");
        let folders = folders_in(&tree.path(), || true);
        let found = |typed: &str| {
            let unfinished = unfinished(typed);
            unfinished.matches(&folders).cloned().collect::<Vec<_>>()
        };
        assert_eq!(found("D"), ["disc", "docs 2", "Docs 10"]);
        assert_eq!(found(""), ["disc", "docs 2", "Docs 10", "music"]);
        assert_eq!(found("."), [".dot"]);
        assert_eq!(found("dx"), [""; 0]);
        let gone = AbsPath::parse(tree.at("none")).unwrap();
        assert_eq!(folders_in(&gone, || true).len(), 0);
    }
}
