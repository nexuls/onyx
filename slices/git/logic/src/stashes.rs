//! [`Stash`]: changes that were put aside.
//!
//! Git keeps each as a commit that no branch has. Its first parent is where the changes
//! were made, the second one is what was staged, and a third one has the files that git did
//! not know.

use std::sync::Arc;
use std::time::SystemTime;

use onyx_jobs::Control;

use crate::aside::aside;
use crate::diff::{LineEnds, shown};
use crate::history::parse_time;
use crate::{CommitId, GitError, Read, Repository};

/// Changes that were put aside.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stash {
    /// Its commit. The number that git shows is another one after the next stash.
    pub id: CommitId,
    /// The commit that the changes were made to.
    pub(crate) base: CommitId,
    /// Has the files that git did not know, if there were any.
    pub(crate) new_files: Option<CommitId>,
    /// When it was made.
    pub time: SystemTime,
    /// The branch it was made on, for people.
    pub branch: Option<Arc<str>>,
    /// What the user called it, for people.
    pub message: Option<Arc<str>>,
}

/// So many fields git writes for each.
const FIELDS: usize = 4;

impl Stash {
    /// Reads all of them, the newest first. `done` is called on another thread.
    pub fn read(
        repository: Repository,
        done: impl FnOnce(Result<Vec<Self>, GitError>) + Send + 'static,
    ) {
        aside("git stashes", move || {
            done(repository.stashes(&Control::default()));
        });
    }

    fn parse([id, parents, time, title]: [&[u8]; FIELDS]) -> Option<Self> {
        let mut parents = parents.split(|byte| *byte == b' ');
        let base = CommitId::parse(parents.next()?).ok()?;
        let new_files = parents.nth(1).and_then(|id| CommitId::parse(id).ok());
        let title = shown(title, LineEnds::Alike);
        let (branch, message) = read_title(&title);
        Some(Self {
            id: CommitId::parse(id).ok()?,
            base,
            new_files,
            time: parse_time(time)?,
            branch: branch.map(Into::into),
            message: message.map(Into::into),
        })
    }
}

/// Takes `On main: Try it` and `WIP on main: 1234567 Subject` apart. Git writes that in
/// English everywhere, and other programs what they like.
fn read_title(title: &str) -> (Option<&str>, Option<&str>) {
    let named = title.strip_prefix("On ").and_then(|rest| {
        let (branch, message) = rest.split_once(": ")?;
        Some((branch, Some(message)))
    });
    let unnamed = || {
        let (branch, _) = title.strip_prefix("WIP on ")?.split_once(": ")?;
        Some((branch, None))
    };
    match named.or_else(unnamed) {
        Some(("(no branch)", message)) => (None, message),
        Some((branch, message)) => (Some(branch), message),
        None => (None, Some(title).filter(|title| !title.is_empty())),
    }
}

impl Repository {
    /// Everything that was put aside, the newest first. Blocks.
    ///
    /// # Errors
    ///
    /// As for [`status`](Self::status).
    pub fn stashes(&self, control: &Control) -> Result<Vec<Stash>, GitError> {
        let answer = self.read(&Read::Stashes, control)?;
        let mut fields: Vec<_> = answer.split(|byte| *byte == 0).collect();
        // What comes after the last field.
        fields.pop();
        let (stashes, rest) = fields.as_chunks::<FIELDS>();
        if !rest.is_empty() {
            return Err(GitError::Misunderstood);
        }
        let stashes = stashes.iter().map(|fields| Stash::parse(*fields));
        let stashes: Option<_> = stashes.collect();
        stashes.ok_or(GitError::Misunderstood)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles_are_taken_apart() {
        for (title, wanted) in [
            ("On main: Try: it", (Some("main"), Some("Try: it"))),
            ("WIP on feat/a: 1234567 Why", (Some("feat/a"), None)),
            ("On (no branch): x", (None, Some("x"))),
            ("autostash", (None, Some("autostash"))),
            ("", (None, None)),
        ] {
            assert_eq!(read_title(title), wanted, "{title}");
        }
    }
}
