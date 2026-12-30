//! [`Commit`]: what a list of commits shows of one.

use std::sync::Arc;
use std::time::{Duration, SystemTime};

use crate::diff::{LineEnds, shown};
use crate::{BranchName, CommitId, RepoPath};

/// What a list shows of a commit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Commit {
    /// Its id.
    pub id: CommitId,
    /// The commits it was made from. The first has none, and a merge has several.
    pub parents: Vec<CommitId>,
    /// Who wrote it, for people.
    pub author: Arc<str>,
    /// The address of the author, for people. Often empty or made up.
    pub email: Arc<str>,
    /// When it was written.
    pub time: SystemTime,
    /// The first paragraph of its message, for people.
    pub subject: Arc<str>,
    /// What points at it.
    pub references: Vec<Reference>,
    /// What the file was called then, in the history of a file.
    pub path: Option<RepoPath>,
}

/// A name that points at a commit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reference {
    /// The commit itself is checked out, and no branch.
    Detached,
    /// The branch that is checked out.
    Current(BranchName),
    /// Another branch.
    Branch(BranchName),
    /// A branch as it was on a server when that was last asked, such as
    /// `origin/main`.
    Remote(BranchName),
    /// A tag. Its name follows the same rules as that of a branch.
    Tag(BranchName),
}

/// So many fields git writes for a commit.
pub(super) const FIELDS: usize = 7;

impl Commit {
    /// Reads the fields: id, parents, author, address, time, subject and names.
    pub(super) fn parse(fields: [&[u8]; FIELDS]) -> Option<Self> {
        let [id, parents, author, email, time, subject, names] = fields;
        let ids = parents.split(|byte| *byte == b' ');
        let ids = ids.filter(|id| !id.is_empty());
        Some(Self {
            id: CommitId::parse(id).ok()?,
            parents: ids
                .map(|id| CommitId::parse(id).ok())
                .collect::<Option<_>>()?,
            author: shown(author, LineEnds::Alike).into(),
            email: shown(email, LineEnds::Alike).into(),
            time: parse_time(time)?,
            subject: shown(subject, LineEnds::Alike).into(),
            references: references(names),
            path: None,
        })
    }
}

/// Seconds since 1970, which a broken clock can set to anything.
pub(crate) fn parse_time(seconds: &[u8]) -> Option<SystemTime> {
    // Git writes nothing if it cannot read the time of a damaged commit.
    if seconds.is_empty() {
        return Some(SystemTime::UNIX_EPOCH);
    }
    let seconds: i64 = std::str::from_utf8(seconds).ok()?.parse().ok()?;
    let distance = Duration::from_secs(seconds.unsigned_abs());
    let time = if seconds < 0 {
        SystemTime::UNIX_EPOCH.checked_sub(distance)
    } else {
        SystemTime::UNIX_EPOCH.checked_add(distance)
    };
    Some(time.unwrap_or(SystemTime::UNIX_EPOCH))
}

/// Reads `HEAD -> refs/heads/main, tag: refs/tags/v1`. No name can have a space in it,
/// but a comma is allowed. What is not known is left out: names are only a help.
fn references(names: &[u8]) -> Vec<Reference> {
    let mut references = Vec::new();
    let mut rest = names;
    while !rest.is_empty() {
        let end = rest.windows(2).position(|bytes| bytes == b", ");
        let (name, next) = match end {
            Some(end) => (&rest[..end], &rest[end + 2..]),
            None => (rest, &[][..]),
        };
        references.extend(reference(name));
        rest = next;
    }
    references
}

fn reference(name: &[u8]) -> Option<Reference> {
    let after = |name: &[u8], start: &[u8]| {
        let name = name.strip_prefix(start)?;
        BranchName::parse(name).ok()
    };
    if name == b"HEAD" {
        return Some(Reference::Detached);
    }
    if let Some(name) = name.strip_prefix(b"HEAD -> ") {
        return after(name, b"refs/heads/").map(Reference::Current);
    }
    if let Some(name) = after(name, b"tag: refs/tags/") {
        return Some(Reference::Tag(name));
    }
    if let Some(name) = after(name, b"refs/heads/") {
        return Some(Reference::Branch(name));
    }
    // `origin/HEAD` is another name for the main branch there, which is shown anyway.
    after(name, b"refs/remotes/")
        .filter(|name| !name.as_bytes().ends_with(b"/HEAD"))
        .map(Reference::Remote)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_told_apart() {
        let name = |name: &str| BranchName::parse(name).unwrap();
        let read = references(
            b"HEAD -> refs/heads/main, tag: refs/tags/v1, refs/heads/a,b, \
              refs/remotes/origin/main, refs/remotes/origin/HEAD, refs/other/x",
        );
        assert_eq!(
            read,
            [
                Reference::Current(name("main")),
                Reference::Tag(name("v1")),
                Reference::Branch(name("a,b")),
                Reference::Remote(name("origin/main")),
            ]
        );
        assert_eq!(references(b"HEAD"), [Reference::Detached]);
        assert_eq!(references(b""), []);
    }

    #[test]
    fn times_can_be_anything() {
        let time = |text: &str| parse_time(text.as_bytes());
        let day = Duration::from_hours(24);
        assert_eq!(time("86400"), Some(SystemTime::UNIX_EPOCH + day));
        assert_eq!(time("-86400"), Some(SystemTime::UNIX_EPOCH - day));
        assert_eq!(time(""), Some(SystemTime::UNIX_EPOCH));
        assert!(time("9223372036854775807").is_some());
        assert_eq!(time("today"), None);
    }
}
