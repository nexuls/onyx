//! [`Search`]: finds commits by what a list shows of them.

use super::{Commit, Reference};

/// Words that a commit has to have, each of them somewhere.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Search(Vec<String>);

impl Search {
    /// Reads what the user typed. `None` if there is nothing to look for.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let words: Vec<_> = text.split_whitespace().map(str::to_lowercase).collect();
        (!words.is_empty()).then_some(Self(words))
    }

    /// Whether each word is in the subject, the author or the name of a branch or tag,
    /// or begins the id.
    #[must_use]
    pub fn finds(&self, commit: &Commit) -> bool {
        let mut texts = vec![commit.subject.to_lowercase(), commit.author.to_lowercase()];
        texts.extend(
            commit
                .references
                .iter()
                .filter_map(|reference| match reference {
                    Reference::Detached => None,
                    Reference::Current(name)
                    | Reference::Branch(name)
                    | Reference::Remote(name)
                    | Reference::Tag(name) => Some(name.to_string().to_lowercase()),
                }),
        );
        self.0.iter().all(|word| {
            texts.iter().any(|text| text.contains(word)) || commit.id.as_str().starts_with(word)
        })
    }
}

#[cfg(test)]
mod tests {
    use std::time::SystemTime;

    use super::*;
    use crate::{BranchName, CommitId};

    #[test]
    fn every_word_has_to_be_somewhere() {
        let commit = Commit {
            id: CommitId::parse("ab12".repeat(10)).unwrap(),
            parents: Vec::new(),
            author: "Ada Lovelace".into(),
            email: "ada@example.invalid".into(),
            time: SystemTime::UNIX_EPOCH,
            subject: "Fix the Größe of tabs".into(),
            references: vec![Reference::Tag(BranchName::parse("v1.2").unwrap())],
            path: None,
        };
        let finds = |text: &str| Search::parse(text).unwrap().finds(&commit);
        for text in [
            "fix",
            "TABS ada",
            "größe",
            "ab12a",
            "AB1",
            "tabs of",
            "v1.2 lovelace",
        ] {
            assert!(finds(text), "{text}");
        }
        for text in ["fix bob", "b12a", "v2"] {
            assert!(!finds(text), "{text}");
        }
        assert_eq!(Search::parse(" \t"), None);
    }
}
