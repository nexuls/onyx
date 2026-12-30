//! [`Records`]: commits out of chunks that end anywhere.

use super::Commit;
use super::commit::FIELDS;
use crate::{GitError, RepoPath};

/// What has arrived and is not a whole commit yet. Each field ends with NUL.
#[derive(Debug, Default)]
pub(super) struct Records {
    waiting: Vec<u8>,
    names: Names,
}

/// Whether the name of a file follows a commit.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Names {
    #[default]
    Absent,
    /// After a line break. A merge has none.
    Follow,
}

impl Records {
    pub(super) const fn with(names: Names) -> Self {
        Self {
            waiting: Vec::new(),
            names,
        }
    }

    /// Takes a chunk, and hands over every commit that it completes.
    pub(super) fn push(
        &mut self,
        chunk: &[u8],
        mut take: impl FnMut(Commit),
    ) -> Result<(), GitError> {
        self.waiting.extend_from_slice(chunk);
        let mut rest = &self.waiting[..];
        while let Some((fields, after)) = split(rest) {
            let mut commit = Commit::parse(fields).ok_or(GitError::Misunderstood)?;
            if self.names == Names::Follow {
                let Some((path, after)) = name(after) else {
                    break;
                };
                commit.path = path;
                rest = after;
            } else {
                rest = after;
            }
            take(commit);
        }
        let read = self.waiting.len() - rest.len();
        self.waiting.drain(..read);
        Ok(())
    }

    /// Hands over the last commit, if it waits for a name that does not come. Fails if git
    /// stopped within a commit.
    pub(super) fn finish(&self, take: impl FnOnce(Commit)) -> Result<(), GitError> {
        if self.waiting.is_empty() {
            return Ok(());
        }
        match split(&self.waiting) {
            Some((fields, [])) if self.names == Names::Follow => {
                take(Commit::parse(fields).ok_or(GitError::Misunderstood)?);
                Ok(())
            }
            Some(_) | None => Err(GitError::Misunderstood),
        }
    }
}

/// The name after a commit, and what comes then. `None` while that is not known.
fn name(bytes: &[u8]) -> Option<(Option<RepoPath>, &[u8])> {
    let Some(name) = bytes.strip_prefix(b"\n") else {
        // An id never starts with a line break, so this is the next commit.
        return (!bytes.is_empty()).then_some((None, bytes));
    };
    let end = name.iter().position(|byte| *byte == 0)?;
    Some((RepoPath::parse(&name[..end]).ok(), &name[end + 1..]))
}

fn split(bytes: &[u8]) -> Option<([&[u8]; FIELDS], &[u8])> {
    let mut fields: [&[u8]; FIELDS] = [&[]; FIELDS];
    let mut rest = bytes;
    for field in &mut fields {
        let end = rest.iter().position(|byte| *byte == 0)?;
        (*field, rest) = (&rest[..end], &rest[end + 1..]);
    }
    Some((fields, rest))
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    fn answer(count: usize) -> Vec<u8> {
        let commit = |number: usize| {
            format!(
                "{number:040x}\0{:040x}\0Ada\0a@b\x007\0Subject {number}\0\0",
                number + 1
            )
        };
        (0..count)
            .flat_map(|number| commit(number).into_bytes())
            .collect()
    }

    proptest! {
        #[test]
        fn chunks_may_end_anywhere(size in 1_usize..200) {
            let mut records = Records::default();
            let mut subjects = Vec::new();
            for chunk in answer(5).chunks(size) {
                let read = records.push(chunk, |commit| subjects.push(commit.subject.to_string()));
                prop_assert!(read.is_ok());
            }
            let ended = records.finish(|_| {});
            prop_assert!(ended.is_ok());
            let wanted: Vec<_> = (0..5).map(|number| format!("Subject {number}")).collect();
            prop_assert_eq!(subjects, wanted);
        }
    }

    #[test]
    fn a_name_belongs_to_the_commit_before_it() {
        let commit = |number: usize| answer(number + 1).split_off(answer(number).len());
        let named = |number, name: &str| [commit(number), format!("\n{name}\0").into()].concat();
        let all = [named(0, "b\nc"), commit(1), named(2, "a"), commit(3)].concat();
        for size in 1..all.len() {
            let mut records = Records::with(Names::Follow);
            let mut paths = Vec::new();
            for chunk in all.chunks(size) {
                records
                    .push(chunk, |commit| paths.push(commit.path))
                    .unwrap();
            }
            records.finish(|commit| paths.push(commit.path)).unwrap();
            let path = |path| Some(RepoPath::parse(path).unwrap());
            assert_eq!(paths, [path("b\nc"), None, path("a"), None], "{size}");
        }
    }

    #[test]
    fn half_a_commit_is_noticed() {
        let mut records = Records::default();
        let answer = answer(1);
        records
            .push(&answer[..answer.len() - 1], |_| panic!("too early"))
            .unwrap();
        assert!(records.finish(|_| {}).is_err());
        let broken = b"not an id\0\0\0\0\x007\0\0\0";
        assert!(Records::default().push(broken, |_| {}).is_err());
    }
}
