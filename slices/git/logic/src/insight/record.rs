//! Reads what `git log --numstat` writes, while it still writes.
//!
//! Each commit has a mark, six fields and then its files, each ended by NUL. In front of the
//! first file there is a line break. A file that was renamed has three parts: the numbers
//! with an empty name, the old name and the new one.

use std::collections::HashMap;

use super::people::Signature;
use super::{Day, Entry, File, Language, Lines, Touch, noise};
use crate::diff::{LineEnds, shown};
use crate::{CommitId, GitError, RepoPath};

/// Stands before each commit. No line of numbers begins with it.
pub(crate) const MARK: u8 = 1;
/// Id, parents, name, address, time and subject.
const FIELDS: usize = 6;

/// Everything that was read. In place of people there are signatures.
#[derive(Debug, Default)]
pub(super) struct Records {
    pub(super) entries: Vec<Entry>,
    pub(super) touches: Vec<Touch>,
    pub(super) files: Vec<File>,
    pub(super) signatures: Vec<Signature>,
    /// By name and address, as they were written.
    known: HashMap<(Vec<u8>, Vec<u8>), usize>,
    /// Which file has a name, at the time that is being read. `None` counts for nothing.
    names: HashMap<Vec<u8>, Option<usize>>,
    /// Commits whose author made a pull request, and what merged it.
    awaited: HashMap<CommitId, usize>,
    waiting: Vec<u8>,
    header: Vec<Vec<u8>>,
    renamed: Option<(Lines, Option<Vec<u8>>)>,
}

impl Records {
    /// Takes the next piece, which may end anywhere.
    pub(super) fn push(&mut self, chunk: &[u8]) -> Result<(), GitError> {
        let mut bytes = std::mem::take(&mut self.waiting);
        bytes.extend_from_slice(chunk);
        let mut start = 0;
        while let Some(length) = bytes[start..].iter().position(|byte| *byte == 0) {
            self.take(&bytes[start..start + length])?;
            start += length + 1;
        }
        bytes.drain(..start);
        self.waiting = bytes;
        Ok(())
    }

    fn take(&mut self, part: &[u8]) -> Result<(), GitError> {
        if !self.header.is_empty() {
            self.header.push(part.to_vec());
            if self.header.len() == FIELDS {
                let header = std::mem::take(&mut self.header);
                self.begin(&header).ok_or(GitError::Misunderstood)?;
            }
            return Ok(());
        }
        match self.renamed.take() {
            Some((lines, None)) => {
                self.renamed = Some((lines, Some(part.to_vec())));
                return Ok(());
            }
            Some((lines, Some(old))) => {
                self.touch(part, lines);
                let file = self.names.remove(part).flatten();
                // Before this commit it had its old name, and the new one was another file.
                self.names.insert(old, file);
                return Ok(());
            }
            None => {}
        }
        if part.first() == Some(&MARK) {
            self.header.push(part[1..].to_vec());
            return Ok(());
        }
        let part = part.strip_prefix(b"\n").unwrap_or(part);
        if part.is_empty() {
            return Ok(());
        }
        let mut parts = part.splitn(3, |byte| *byte == b'\t');
        let mut next = || parts.next().ok_or(GitError::Misunderstood);
        let lines = Lines {
            added: number(next()?)?,
            removed: number(next()?)?,
        };
        match next()? {
            b"" => self.renamed = Some((lines, None)),
            name => self.touch(name, lines),
        }
        Ok(())
    }

    fn begin(&mut self, header: &[Vec<u8>]) -> Option<()> {
        let [id, parents, name, email, moment, subject] = header else {
            return None;
        };
        let id = CommitId::parse(id).ok()?;
        let person = self.signature(name, email, &id);
        // Git writes nothing for the time of a damaged commit.
        let (day, hour) = Day::parse(moment).unwrap_or((Day(0), 0));
        let place = self.entries.len();
        if let Some(merge) = self.awaited.remove(&id) {
            self.entries[merge].pull_request = Some(person);
        }
        let parents: Vec<_> = parents.split(|byte| *byte == b' ').collect();
        let is_merge = parents.len() > 1;
        let subject = subject.trim_ascii();
        let mut pull_request = None;
        if is_merge && subject.starts_with(b"Merge pull request #") {
            // Until its author is found, it belongs to whoever merged it.
            pull_request = Some(person);
            self.awaited
                .insert(CommitId::parse(parents[1]).ok()?, place);
        } else if !is_merge && ends_with_number(subject) {
            pull_request = Some(person);
        }
        let start = self.touches.len();
        self.entries.push(Entry {
            person,
            day,
            hour,
            is_merge,
            pull_request,
            touches: start..start,
        });
        Some(())
    }

    fn signature(&mut self, name: &[u8], email: &[u8], id: &CommitId) -> usize {
        let key = (name.to_vec(), email.to_vec());
        let place = *self.known.entry(key).or_insert_with(|| {
            self.signatures.push(Signature {
                name: shown(name, LineEnds::Alike).into(),
                email: shown(email, LineEnds::Alike).into(),
                commits: 0,
                example: id.clone(),
            });
            self.signatures.len() - 1
        });
        self.signatures[place].commits += 1;
        place
    }

    fn touch(&mut self, name: &[u8], lines: Lines) {
        let files = &mut self.files;
        let file = *self.names.entry(name.to_vec()).or_insert_with(|| {
            let path = RepoPath::parse(name).ok()?;
            let shown = path.display();
            if noise::is_noise(&shown) {
                return None;
            }
            files.push(File {
                path,
                language: Language::of(&shown),
                is_there: false,
            });
            Some(files.len() - 1)
        });
        if let (Some(file), Some(entry)) = (file, self.entries.last_mut()) {
            self.touches.push(Touch { file, lines });
            entry.touches.end = self.touches.len();
        }
    }

    /// After the last piece.
    pub(super) fn finish(self) -> Result<Self, GitError> {
        let is_whole = self.waiting.is_empty() && self.header.is_empty() && self.renamed.is_none();
        is_whole.then_some(self).ok_or(GitError::Misunderstood)
    }
}

/// A `-` stands for a file that is no text.
pub(super) fn number(digits: &[u8]) -> Result<u64, GitError> {
    if digits == b"-" {
        return Ok(0);
    }
    let digits = std::str::from_utf8(digits).ok();
    let number = digits.and_then(|digits| digits.parse().ok());
    number.ok_or(GitError::Misunderstood)
}

/// Sites write the number of a pull request behind the subject: `Fix it (#12)`.
fn ends_with_number(subject: &[u8]) -> bool {
    let Some(rest) = subject.strip_suffix(b")") else {
        return false;
    };
    let digits = rest.iter().rev().take_while(|byte| byte.is_ascii_digit());
    let digits = digits.count();
    digits > 0 && rest[..rest.len() - digits].ends_with(b"(#")
}
