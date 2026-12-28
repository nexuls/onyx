//! [`Elsewhere`]: the types of files that Onyx could show, but another app shall open.
//!
//! The list of the desktop cannot say this. It names one app for everybody, and often one
//! that nobody has chosen. So Onyx keeps the choices that were made against itself.

use std::collections::BTreeSet;

use onyx_fs::Stored;
use onyx_platform::apps::FileKind;
use serde_json::{Value, json};

/// The version this build writes. Raise it when the meaning of a key changes.
const VERSION: u64 = 1;

/// Types by their names, such as `image/png`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Elsewhere(BTreeSet<String>);

impl Elsewhere {
    /// Whether there is any such type at all.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The names of all of them, such as `image/png`.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.0.iter().map(String::as_str)
    }

    /// From now on Onyx opens files of this type again.
    pub fn remove_name(&mut self, name: &str) {
        self.0.remove(name);
    }

    /// Whether another app opens these files.
    #[must_use]
    pub fn has(&self, kind: &FileKind) -> bool {
        self.0.contains(&kind.name)
    }

    /// From now on another app opens these files.
    pub fn insert(&mut self, kind: &FileKind) {
        self.0.insert(kind.name.clone());
    }

    /// From now on Onyx opens them again.
    pub fn remove(&mut self, kind: &FileKind) {
        self.0.remove(&kind.name);
    }
}

impl Stored for Elsewhere {
    const FILE_NAME: &'static str = "apps.json";
    const TITLE: &'static str = "The choice of apps";

    fn parse(text: &str) -> (Self, bool) {
        let json: Value = serde_json::from_str(text).unwrap_or_default();
        let listed = json["elsewhere"].as_array();
        let kinds = listed.into_iter().flatten().map(Value::as_str);
        let understood = json["version"] == VERSION
            && listed.is_some()
            && kinds.clone().all(|kind| kind.is_some());
        (
            Self(kinds.flatten().map(str::to_owned).collect()),
            understood,
        )
    }

    fn to_text(&self) -> String {
        format!("{:#}\n", json!({ "version": VERSION, "elsewhere": self.0 }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kind(name: &str) -> FileKind {
        FileKind {
            name: name.into(),
            title: None,
        }
    }

    #[test]
    fn choices_come_back() {
        let mut elsewhere = Elsewhere::default();
        elsewhere.insert(&kind("image/png"));
        elsewhere.insert(&kind("text/plain"));
        elsewhere.remove(&kind("text/plain"));
        assert!(elsewhere.has(&kind("image/png")) && !elsewhere.has(&kind("text/plain")));
        assert_eq!(Elsewhere::parse(&elsewhere.to_text()), (elsewhere, true));
    }

    #[test]
    fn what_makes_no_sense_is_left_out() {
        let text = r#"{"version": 1, "elsewhere": [3, "image/png"]}"#;
        let (elsewhere, understood) = Elsewhere::parse(text);
        assert!(elsewhere.has(&kind("image/png")) && !understood);
        assert_eq!(Elsewhere::parse("{"), (Elsewhere::default(), false));
    }
}
