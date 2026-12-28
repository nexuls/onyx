//! [`Known`]: what Onyx remembers about single repositories, and its JSON form.
//!
//! This is about answers and texts of the user, so it is kept beside the settings and
//! never in the repository. One that comes from somewhere else could otherwise bring the
//! answer along.

use onyx_core::AbsPath;
use onyx_fs::{Stored, path_from_text, path_to_text};
use serde_json::{Value, json};

use crate::{CommitId, Programs};

/// The version this build writes. Raise it when the meaning of a key changes.
const VERSION: u64 = 1;

/// Which programs of a repository may run, and the message of a commit that was not made
/// yet. Repositories are known by their top folder.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Known(Vec<Entry>);

#[derive(Clone, Debug, PartialEq, Eq)]
struct Entry {
    root: AbsPath,
    accepted: Programs,
    message: String,
    draft: Option<Draft>,
}

/// Another message for the last commit, which is about to be replaced.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Draft {
    /// The commit that it is for. By now another one can be the last.
    pub commit: CommitId,
    /// The text, as far as it is written.
    pub message: String,
}

impl Known {
    /// The programs that the user has allowed.
    #[must_use]
    pub fn accepted(&self, root: &AbsPath) -> Programs {
        let entry = self.entry(root);
        entry.map_or_else(Programs::default, |entry| entry.accepted.clone())
    }

    /// The repositories in which some programs may run.
    pub fn trusted(&self) -> impl Iterator<Item = &AbsPath> {
        let trusted = self.0.iter().filter(|entry| !entry.accepted.is_empty());
        trusted.map(|entry| &entry.root)
    }

    /// Allows no program there any more. The user is asked again when one is needed.
    pub fn distrust(&mut self, root: &AbsPath) {
        self.change(root, |entry| entry.accepted = Programs::default());
    }

    /// Allows these programs, and still those from before.
    pub fn accept(&mut self, root: &AbsPath, programs: Programs) {
        self.change(root, |entry| {
            entry.accepted = std::mem::take(&mut entry.accepted).and(programs);
        });
    }

    /// The message for the next commit, as far as it is written.
    #[must_use]
    pub fn message(&self, root: &AbsPath) -> &str {
        self.entry(root).map_or("", |entry| &entry.message)
    }

    /// Notes the message for the next commit.
    pub fn set_message(&mut self, root: &AbsPath, message: String) {
        self.change(root, |entry| entry.message = message);
    }

    /// What the user writes in place of the last commit, if they do.
    #[must_use]
    pub fn draft(&self, root: &AbsPath) -> Option<&Draft> {
        self.entry(root)?.draft.as_ref()
    }

    /// Notes that, or that the last commit stays as it is.
    pub fn set_draft(&mut self, root: &AbsPath, draft: Option<Draft>) {
        self.change(root, |entry| entry.draft = draft);
    }

    fn entry(&self, root: &AbsPath) -> Option<&Entry> {
        self.0.iter().find(|entry| entry.root == *root)
    }

    fn change(&mut self, root: &AbsPath, change: impl FnOnce(&mut Entry)) {
        let place = self.0.iter().position(|entry| entry.root == *root);
        let mut entry = match place {
            Some(place) => self.0.remove(place),
            None => Entry {
                root: root.clone(),
                accepted: Programs::default(),
                message: String::new(),
                draft: None,
            },
        };
        change(&mut entry);
        if !(entry.accepted.is_empty() && entry.message.is_empty() && entry.draft.is_none()) {
            self.0.insert(place.unwrap_or(self.0.len()), entry);
        }
    }
}

impl Draft {
    fn from_json(json: &Value) -> Option<Self> {
        Some(Self {
            commit: CommitId::parse(json["commit"].as_str()?).ok()?,
            message: json["message"].as_str()?.to_owned(),
        })
    }
}

impl Entry {
    fn from_json(json: &Value) -> Option<Self> {
        let accepted = json["accepted"].as_array()?.iter();
        let accepted = accepted.map(|word| word.as_str().map(ToOwned::to_owned));
        Some(Self {
            root: path_from_text(json["folder"].as_str()?)?,
            accepted: Programs::from_words(accepted.collect::<Option<Vec<_>>>()?),
            message: json["message"].as_str()?.to_owned(),
            draft: if json["amending"].is_null() {
                None
            } else {
                Some(Draft::from_json(&json["amending"])?)
            },
        })
    }
}

impl Stored for Known {
    const FILE_NAME: &'static str = "repositories.json";
    const TITLE: &'static str = "What is known about repositories";

    fn parse(text: &str) -> (Self, bool) {
        let json: Value = serde_json::from_str(text).unwrap_or_default();
        let listed = json["repositories"].as_array();
        let mut understood = json["version"] == VERSION && listed.is_some();
        let mut known = Self::default();
        for json in listed.into_iter().flatten() {
            match Entry::from_json(json) {
                Some(entry) if known.entry(&entry.root).is_none() => known.0.push(entry),
                Some(_) | None => understood = false,
            }
        }
        (known, understood)
    }

    fn to_text(&self) -> String {
        let entries = self.0.iter().map(|entry| {
            let draft = entry
                .draft
                .as_ref()
                .map(|draft| json!({ "commit": draft.commit.as_str(), "message": draft.message }));
            json!({
                "folder": path_to_text(&entry.root),
                "accepted": entry.accepted.words().collect::<Vec<_>>(),
                "message": entry.message,
                "amending": draft,
            })
        });
        let entries: Vec<_> = entries.collect();
        let json = json!({ "version": VERSION, "repositories": entries });
        format!("{json:#}\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root(name: &str) -> AbsPath {
        AbsPath::parse(std::env::temp_dir().join(name)).unwrap()
    }

    fn programs(words: &[&str]) -> Programs {
        Programs::from_words(words.iter().map(ToString::to_string))
    }

    #[test]
    fn answers_and_messages_come_back() {
        let mut known = Known::default();
        known.accept(&root("a"), programs(&["hook one"]));
        known.accept(&root("a"), programs(&["hook two"]));
        known.set_message(&root("b"), "Half\n\na message".into());
        let (read, understood) = Known::parse(&known.to_text());
        assert!(understood);
        assert_eq!(read, known);
        let both = programs(&["hook one", "hook two"]);
        assert_eq!(read.accepted(&root("a")), both);
        assert_eq!(read.message(&root("b")), "Half\n\na message");
        assert!(read.accepted(&root("b")).is_empty());
        // Nothing stays of what is not needed any more.
        known.set_message(&root("b"), String::new());
        assert!(!known.to_text().contains("Half"));
        assert_eq!(known.0.len(), 1);
    }

    #[test]
    fn the_last_commit_is_written_beside_the_next_one() {
        let mut known = Known::default();
        known.set_message(&root("a"), "Next".into());
        let draft = Draft {
            commit: CommitId::parse("1".repeat(40)).unwrap(),
            message: "Last".into(),
        };
        known.set_draft(&root("a"), Some(draft.clone()));
        let text = known.to_text();
        let (read, understood) = Known::parse(&text);
        assert!(understood);
        assert_eq!(read.draft(&root("a")), Some(&draft));
        assert_eq!(read.message(&root("a")), "Next");
        // Older versions of Onyx wrote nothing about it.
        let mut json: Value = serde_json::from_str(&text).unwrap();
        let entry = json["repositories"][0].as_object_mut().unwrap();
        entry.remove("amending");
        let (old, understood) = Known::parse(&json.to_string());
        assert!(understood);
        assert_eq!(old.draft(&root("a")), None);
        known.set_draft(&root("a"), None);
        assert_eq!(known, old);
    }

    #[test]
    fn a_damaged_entry_allows_nothing() {
        let mut known = Known::default();
        known.accept(&root("a"), programs(&["hook one"]));
        known.accept(&root("b"), programs(&["hook one"]));
        let mut json: Value = serde_json::from_str(&known.to_text()).unwrap();
        json["repositories"][0]["accepted"] = json!([1]);
        let (read, understood) = Known::parse(&json.to_string());
        assert!(!understood);
        assert!(read.accepted(&root("a")).is_empty());
        assert!(!read.accepted(&root("b")).is_empty());
        assert_eq!(Known::parse("{"), (Known::default(), false));
    }
}
