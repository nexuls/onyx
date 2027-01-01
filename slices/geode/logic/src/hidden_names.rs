//! [`HiddenNames`]: what the user does not want to see in the tree, and [`Settings`],
//! which keep it.
//!
//! Only names count, not places: `node_modules` is meant wherever it is. Nothing is
//! hidden at first, since a tree that leaves something out without being asked to is
//! hard to trust.

use std::fmt;

use onyx_core::EntryName;
use onyx_fs::{Field, Json};

onyx_fs::stored! {
    /// The choices of the user about Geode.
    pub struct Settings in "geode.json", "The settings of Geode" {
        /// Files and folders that the tree leaves out.
        hidden: HiddenNames = HiddenNames::default(), "hidden";
    }
}

/// Names of files and folders. A star stands for any letters.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HiddenNames(Vec<String>);

impl HiddenNames {
    /// Reads names between commas. A slash at the end, as people write it for folders,
    /// says nothing more.
    #[must_use]
    pub fn parse(text: &str) -> Self {
        let mut names = Self::default();
        for name in text.split(',') {
            names.set(name.trim().trim_end_matches('/'), true);
        }
        names
    }

    /// Whether exactly this is one of them.
    #[must_use]
    pub fn contains(&self, name: &str) -> bool {
        self.0.iter().any(|known| known == name)
    }

    /// Adds one, or takes it out.
    pub fn set(&mut self, name: &str, hidden: bool) {
        if !hidden {
            self.0.retain(|known| known != name);
        } else if !name.is_empty() && !self.contains(name) {
            self.0.push(name.to_owned());
        }
    }

    /// Whether a file or folder of this name is hidden.
    #[must_use]
    pub fn hide(&self, name: &EntryName) -> bool {
        // Most people hide nothing, and the name need not be made into a text then.
        if self.0.is_empty() {
            return false;
        }
        let name = name.display().to_string();
        self.0.iter().any(|pattern| fits(pattern, &name))
    }
}

/// As the user types them.
impl fmt::Display for HiddenNames {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0.join(", "))
    }
}

impl Field for HiddenNames {
    fn read(json: &Json) -> Option<Self> {
        json.as_str().map(Self::parse)
    }

    fn write(&self) -> Json {
        self.to_string().into()
    }
}

fn fits(pattern: &str, name: &str) -> bool {
    let mut parts = pattern.split('*');
    // The first part is there even if there is no star.
    let Some(mut rest) = parts.next().and_then(|start| name.strip_prefix(start)) else {
        return false;
    };
    let Some(end) = parts.next_back() else {
        return rest.is_empty();
    };
    for part in parts {
        // The earliest place leaves the most for the others.
        let Some(at) = rest.find(part) else {
            return false;
        };
        rest = &rest[at + part.len()..];
    }
    rest.ends_with(end)
}

#[cfg(test)]
mod tests {
    use onyx_fs::Stored as _;

    use super::*;

    #[test]
    fn names_are_hidden_as_a_whole_or_by_their_parts() {
        let names = HiddenNames::parse(" .git , node_modules/,, *.log, a*b*c,.git");
        assert_eq!(names.to_string(), ".git, node_modules, *.log, a*b*c");
        for (name, wanted) in [
            (".git", true),
            (".gitignore", false),
            ("node_modules", true),
            ("x.log", true),
            (".log", true),
            ("x.log.txt", false),
            ("abc", true),
            ("a-b-b-c", true),
            ("acb", false),
            ("ac", false),
        ] {
            let name = EntryName::parse(name).unwrap();
            assert_eq!(names.hide(&name), wanted, "{}", name.display());
        }
        // What two stars would share does not count twice.
        assert!(!fits("ab*ba", "aba"));
        assert!(fits("*", "anything"));
    }

    #[test]
    fn choices_come_back() {
        let mut settings = Settings::default();
        assert!(!settings.hidden.hide(&EntryName::parse(".git").unwrap()));
        settings.hidden.set(".git", true);
        settings.hidden.set("*.tmp", true);
        assert_eq!(
            Settings::parse(&settings.to_text()),
            (settings.clone(), true)
        );
        settings.hidden.set(".git", false);
        assert_eq!(settings.hidden, HiddenNames::parse("*.tmp"));
    }
}
