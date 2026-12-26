//! [`Amendment`]: another version of the last commit.
//!
//! The old version is only dropped from the branch, and git can still find it. That is
//! different once others have it: they would then have both. So a commit that a server
//! knows is only replaced after the user was told.

use std::thread;

use onyx_jobs::Control;

use super::{ActionError, Message};
use crate::{CommitId, Draft, GitError, Read, Repository};

/// What takes the place of the last commit: this message, and whatever is staged on top of
/// what is in it already.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Amendment {
    commit: CommitId,
    message: Message,
    published: Published,
}

/// What to do about a commit that is on a server.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Published {
    /// Nothing, but say so.
    Stop,
    /// Replace it here. The user knows.
    GoOn,
}

impl Amendment {
    /// Replaces this commit, which has to be the last one.
    #[must_use]
    pub const fn new(commit: CommitId, message: Message) -> Self {
        Self {
            commit,
            message,
            published: Published::Stop,
        }
    }

    /// Call this only where the user has just said yes to replacing a commit that others
    /// may have.
    #[must_use]
    pub fn although_published(self) -> Self {
        Self {
            published: Published::GoOn,
            ..self
        }
    }

    /// The commit that is replaced.
    #[must_use]
    pub const fn commit(&self) -> &CommitId {
        &self.commit
    }

    pub(super) const fn message(&self) -> &Message {
        &self.message
    }

    /// Makes sure that this is still what the user wanted. Git itself would replace
    /// whatever is the last commit by now.
    pub(super) fn check(
        &self,
        repository: &Repository,
        control: &Control,
    ) -> Result<(), ActionError> {
        let last = match repository.read(&Read::Tip, control) {
            Ok(answer) => CommitId::parse(answer.trim_ascii()).ok(),
            // There is no commit at all.
            Err(GitError::Failed { .. }) => None,
            Err(error) => return Err(error.into()),
        };
        if last.as_ref() != Some(&self.commit) {
            return Err(ActionError::NotLast);
        }
        match self.published {
            Published::GoOn => Ok(()),
            Published::Stop => {
                let on = repository.read(&Read::ServersWith(self.commit.clone()), control)?;
                let known = !on.trim_ascii().is_empty();
                if known {
                    Err(ActionError::Published)
                } else {
                    Ok(())
                }
            }
        }
    }
}

impl Draft {
    /// Reads the message of a commit, so that it can be edited. `done` is called on
    /// another thread.
    pub fn read(
        repository: Repository,
        commit: CommitId,
        done: impl FnOnce(Result<Self, GitError>) + Send + 'static,
    ) {
        let thread = thread::Builder::new().name("git message".into());
        let started = thread.spawn(move || {
            let message = repository.message(&commit, &Control::default());
            done(message.map(|message| Self { commit, message }));
        });
        if let Err(error) = started {
            log::error!("could not start a thread for git: {error}");
        }
    }
}

impl Repository {
    /// The whole message of a commit. Blocks, and fails if there is no such commit.
    pub(super) fn message(&self, commit: &CommitId, control: &Control) -> Result<String, GitError> {
        let answer = self.read(&Read::Message(commit.clone()), control)?;
        Ok(String::from_utf8_lossy(&answer).trim().to_owned())
    }
}
