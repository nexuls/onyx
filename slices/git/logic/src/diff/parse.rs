//! Reads the output of `git diff` and `git show`.
//!
//! The format is described in `git help diff`, under "Generating patch text".

use std::sync::Arc;

use super::header::{self, Header};
use super::{Content, Diff, FileDiff, Mode, Patch};
use crate::{Edit, GitError};

/// The lines of the answer, and how far they were read.
pub(super) struct Lines<'a> {
    answer: &'a [u8],
    at: usize,
}

impl<'a> Lines<'a> {
    pub(super) const fn new(answer: &'a [u8]) -> Self {
        Self { answer, at: 0 }
    }

    pub(super) const fn at(&self) -> usize {
        self.at
    }

    pub(super) fn since(&self, from: usize) -> &'a [u8] {
        &self.answer[from..self.at]
    }

    fn peek(&self) -> Option<&'a [u8]> {
        let rest = &self.answer[self.at..];
        let end = rest.iter().position(|byte| *byte == b'\n')?;
        Some(&rest[..end])
    }

    pub(super) fn next(&mut self) -> Option<&'a [u8]> {
        self.next_if(|_| true)
    }

    pub(super) fn next_if(&mut self, wanted: impl FnOnce(&[u8]) -> bool) -> Option<&'a [u8]> {
        let line = self.peek().filter(|line| wanted(line))?;
        self.at += line.len() + 1;
        Some(line)
    }
}

impl Diff {
    /// Reads an answer of git.
    pub(crate) fn parse(answer: &[u8]) -> Result<Self, GitError> {
        Self::understand(answer).ok_or(GitError::Misunderstood)
    }

    fn understand(answer: &[u8]) -> Option<Self> {
        let mut lines = Lines::new(answer);
        let mut files = Vec::new();
        while let Some(line) = lines.next() {
            let file = if let Some(paths) = line.strip_prefix(b"diff --git ") {
                file(paths, &mut lines)?
            } else {
                conflict(line.strip_prefix(b"diff --cc ")?, &mut lines)?
            };
            files.push(Arc::new(file));
        }
        // Every line has its end, or the answer is not complete.
        (lines.at == answer.len()).then_some(Self {
            files,
            staged: None,
        })
    }
}

fn starts_file(line: &[u8]) -> bool {
    line.starts_with(b"diff --")
}

fn file(paths: &[u8], lines: &mut Lines<'_>) -> Option<FileDiff> {
    let mut header = Header::new(paths);
    while let Some(line) = lines.next_if(|line| !starts_file(line) && !line.starts_with(b"@@ ")) {
        header.accept(line)?;
    }
    let patch = Patch::parse(lines)?;
    let content = match header.mode {
        _ if header.binary => Content::Binary,
        _ if patch.hunks().is_empty() => Content::Same,
        Some(Mode::Submodule) => patch.into_submodule()?,
        _ => Content::Text(patch),
    };
    header.finish(content)
}

/// Its lines have a sign for each side and start with one, never with a letter.
fn conflict(path: &[u8], lines: &mut Lines<'_>) -> Option<FileDiff> {
    while lines.next_if(|line| !starts_file(line)).is_some() {}
    Some(FileDiff {
        path: header::plain(path)?,
        edit: Edit::Modified,
        mode: None,
        mode_before: None,
        content: Content::Conflict,
    })
}
