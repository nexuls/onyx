//! Reads the output of `git status --porcelain=v2 -z --branch --show-stash`.
//!
//! Each record ends with NUL. Paths are not quoted, and a renamed file has a second
//! record with its old path. The format is described in `git help status`.

use super::{Change, ChangeKind, Conflict, Distance, Edit, Head, Status, Upstream};
use crate::{BranchName, CommitId, GitError, RepoPath};

/// The parts of a header, as they come in.
#[derive(Default)]
struct Headers<'a> {
    oid: Option<&'a [u8]>,
    head: Option<&'a [u8]>,
    upstream: Option<&'a [u8]>,
    distance: Option<Distance>,
    stashes: usize,
}

impl Status {
    /// Reads an answer of git.
    pub(crate) fn parse(answer: &[u8]) -> Result<Self, GitError> {
        Self::understand(answer).ok_or(GitError::Misunderstood)
    }

    fn understand(answer: &[u8]) -> Option<Self> {
        let mut headers = Headers::default();
        let (mut changes, mut ignored) = (Vec::new(), Vec::new());
        // Without the last NUL the answer is not complete.
        let mut records = answer.strip_suffix(b"\0")?.split(|byte| *byte == 0);
        while let Some(record) = records.next() {
            let (kind, rest) = record.split_at_checked(2)?;
            match kind {
                b"# " => headers.accept(rest)?,
                b"1 " | b"2 " | b"u " | b"? " => {
                    changes.push(change(kind[0], rest, &mut records)?);
                }
                b"! " => {
                    let path = rest.strip_suffix(b"/").unwrap_or(rest);
                    ignored.push(RepoPath::parse(path).ok()?);
                }
                _ => return None,
            }
        }
        Some(Self {
            stashes: headers.stashes,
            head: headers.head()?,
            changes,
            ignored,
        })
    }
}

impl<'a> Headers<'a> {
    fn accept(&mut self, header: &'a [u8]) -> Option<()> {
        let (name, value) = split_once(header)?;
        match name {
            b"branch.oid" => self.oid = Some(value),
            b"branch.head" => self.head = Some(value),
            b"branch.upstream" => self.upstream = Some(value),
            b"branch.ab" => {
                let (ahead, behind) = split_once(value)?;
                self.distance = Some(Distance {
                    ahead: number(ahead.strip_prefix(b"+")?)?,
                    behind: number(behind.strip_prefix(b"-")?)?,
                });
            }
            b"stash" => self.stashes = number(value)?,
            // Newer versions may tell more, says the description of the format.
            _ => {}
        }
        Some(())
    }

    fn head(self) -> Option<Head> {
        let tip = match self.oid? {
            b"(initial)" => None,
            id => Some(CommitId::parse(id).ok()?),
        };
        if self.head? == b"(detached)" {
            return tip.map(Head::Detached);
        }
        let upstream = match self.upstream {
            Some(name) => Some(Upstream {
                name: BranchName::parse(name).ok()?,
                distance: self.distance,
            }),
            None => None,
        };
        Some(Head::Branch {
            name: BranchName::parse(self.head?).ok()?,
            tip,
            upstream,
        })
    }
}

fn change<'a>(
    kind: u8,
    record: &'a [u8],
    records: &mut impl Iterator<Item = &'a [u8]>,
) -> Option<Change> {
    // Letters, submodule, modes and ids stand before the path, which may itself have
    // spaces.
    let fields = match kind {
        b'1' => 7,
        b'2' => 8,
        b'u' => 9,
        _ => return new(record),
    };
    let mut parts = record.splitn(fields + 1, |byte| *byte == b' ');
    let letters: [u8; 2] = parts.next()?.try_into().ok()?;
    let path = RepoPath::parse(parts.nth(fields - 1)?).ok()?;
    let kind = if kind == b'u' {
        ChangeKind::Conflict(conflict(letters)?)
    } else {
        let from = match kind {
            b'2' => Some(RepoPath::parse(records.next()?).ok()?),
            _ => None,
        };
        let [staged, unstaged] = letters.map(|letter| edit(letter, from.as_ref()));
        match (staged?, unstaged?) {
            (Some(staged), Some(unstaged)) => ChangeKind::Both { staged, unstaged },
            (Some(staged), None) => ChangeKind::Staged(staged),
            (None, Some(unstaged)) => ChangeKind::Unstaged(unstaged),
            // Git lists only what changed.
            (None, None) => return None,
        }
    };
    Some(Change { path, kind })
}

fn new(path: &[u8]) -> Option<Change> {
    let folder = path.strip_suffix(b"/");
    Some(Change {
        path: RepoPath::parse(folder.unwrap_or(path)).ok()?,
        kind: match folder {
            Some(_) => ChangeKind::NewFolder,
            None => ChangeKind::NewFile,
        },
    })
}

/// The outer `None` stands for a letter that means nothing.
#[expect(clippy::option_option, reason = "a missing edit is no failure")]
fn edit(letter: u8, from: Option<&RepoPath>) -> Option<Option<Edit>> {
    Some(Some(match letter {
        b'.' => return Some(None),
        b'M' => Edit::Modified,
        b'T' => Edit::Retyped,
        b'A' => Edit::Added,
        b'D' => Edit::Deleted,
        b'R' => Edit::Renamed(from?.clone()),
        b'C' => Edit::Copied(from?.clone()),
        _ => return None,
    }))
}

const fn conflict(letters: [u8; 2]) -> Option<Conflict> {
    Some(match &letters {
        b"UU" => Conflict::BothModified,
        b"AA" => Conflict::BothAdded,
        b"DD" => Conflict::BothDeleted,
        b"AU" => Conflict::AddedByUs,
        b"UA" => Conflict::AddedByThem,
        b"DU" => Conflict::DeletedByUs,
        b"UD" => Conflict::DeletedByThem,
        _ => return None,
    })
}

fn split_once(text: &[u8]) -> Option<(&[u8], &[u8])> {
    let space = text.iter().position(|byte| *byte == b' ')?;
    Some((&text[..space], &text[space + 1..]))
}

fn number(digits: &[u8]) -> Option<usize> {
    std::str::from_utf8(digits).ok()?.parse().ok()
}
