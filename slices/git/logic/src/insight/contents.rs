//! [`Spoken`]: how much of each language is in the files now.

use std::collections::{HashMap, HashSet};

use super::record::number;
use super::{Language, noise};
use crate::{GitError, RepoPath};

/// A language in the files of a repository.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spoken {
    /// Which one.
    pub language: Language,
    /// How many files are written in it.
    pub files: usize,
    /// How many lines they have.
    pub lines: u64,
}

/// What git says of the files in a commit.
#[derive(Debug, Default)]
pub(super) struct Contents {
    pub(super) languages: Vec<Spoken>,
    /// Every file with text that people wrote.
    pub(super) texts: HashSet<RepoPath>,
}

impl Contents {
    pub(super) fn parse(answer: &[u8]) -> Result<Self, GitError> {
        let mut languages: HashMap<Language, Spoken> = HashMap::new();
        let mut texts = HashSet::new();
        for part in answer
            .split(|byte| *byte == 0)
            .filter(|part| !part.is_empty())
        {
            let mut parts = part.splitn(3, |byte| *byte == b'\t');
            let mut next = || parts.next().ok_or(GitError::Misunderstood);
            let (lines, _, path) = (next()?, next()?, next()?);
            // A picture, or something else without lines.
            if lines == b"-" {
                continue;
            }
            let lines = number(lines)?;
            // Names that this system cannot have are not worth a failure.
            let Ok(path) = RepoPath::parse(path) else {
                continue;
            };
            let shown = path.display();
            if noise::is_noise(&shown) {
                continue;
            }
            let language = Language::of(&shown);
            let spoken = languages.entry(language).or_insert(Spoken {
                language,
                files: 0,
                lines: 0,
            });
            spoken.files += 1;
            spoken.lines += lines;
            texts.insert(path);
        }
        let mut languages: Vec<_> = languages.into_values().collect();
        // What is unknown comes last, however much it is.
        languages.sort_by_key(|spoken| {
            let is_other = spoken.language == Language::OTHER;
            (
                is_other,
                std::cmp::Reverse(spoken.lines),
                spoken.language.name,
            )
        });
        Ok(Self { languages, texts })
    }
}
