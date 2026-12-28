//! [`KeyChoices`]: the keys that the user gave to commands, and their JSON form.
//!
//! Only what was changed is kept, so the usual keys can still change with a new version.
//! What a key is called and whether it exists is known to the interface.

use std::collections::BTreeMap;

use onyx_fs::Stored;
use serde_json::{Value, json};

/// The version this build writes. Raise it when the meaning of a key changes.
const VERSION: u64 = 1;

/// The keys of the commands that do not have their usual ones, by the name of the command.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KeyChoices(BTreeMap<String, Vec<String>>);

impl KeyChoices {
    /// Whether every command has its usual keys.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The keys that were chosen for a command, which may be none at all. `None` leaves it
    /// the usual ones.
    #[must_use]
    pub fn get(&self, command: &str) -> Option<&[String]> {
        self.0.get(command).map(Vec::as_slice)
    }

    /// Gives a command other keys.
    pub fn set(&mut self, command: &str, keys: Vec<String>) {
        self.0.insert(command.to_owned(), keys);
    }

    /// Gives a command its usual keys again.
    pub fn reset(&mut self, command: &str) {
        self.0.remove(command);
    }
}

impl Stored for KeyChoices {
    const FILE_NAME: &'static str = "keys.json";
    const TITLE: &'static str = "The keyboard shortcuts";

    fn parse(text: &str) -> (Self, bool) {
        let json: Value = serde_json::from_str(text).unwrap_or_default();
        let listed = json["keys"].as_object();
        let mut understood = json["version"] == VERSION && listed.is_some();
        let mut choices = Self::default();
        for (command, keys) in listed.into_iter().flatten() {
            let keys = keys.as_array().map(|keys| {
                let words = keys.iter().map(|key| key.as_str().map(str::to_owned));
                words.collect::<Option<Vec<_>>>()
            });
            match keys.flatten() {
                Some(keys) => choices.set(command, keys),
                None => understood = false,
            }
        }
        (choices, understood)
    }

    fn to_text(&self) -> String {
        format!("{:#}\n", json!({ "version": VERSION, "keys": self.0 }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_command_can_have_other_keys_or_none() {
        let mut choices = KeyChoices::default();
        choices.set("a::Copy", vec!["ctrl-c".into(), "f7".into()]);
        choices.set("a::Paste", Vec::new());
        assert_eq!(choices.get("a::Paste"), Some(&[][..]));
        assert_eq!(choices.get("a::Cut"), None);
        assert_eq!(
            KeyChoices::parse(&choices.to_text()),
            (choices.clone(), true)
        );
        choices.reset("a::Copy");
        choices.reset("a::Paste");
        assert!(choices.is_empty());
    }

    #[test]
    fn one_bad_line_does_not_lose_the_others() {
        let text = r#"{"version": 1, "keys": {"a": ["f1"], "b": [2], "c": "f3"}}"#;
        let (choices, understood) = KeyChoices::parse(text);
        assert!(!understood);
        assert_eq!(choices.get("a"), Some(&["f1".to_owned()][..]));
        assert_eq!(choices.get("b"), None);
    }
}
