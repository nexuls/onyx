//! [`Details`]: a commit with everything that its author wrote.

use std::sync::Arc;

use super::Commit;
use super::commit::FIELDS;
use crate::diff::{LineEnds, shown};
use crate::{CommitId, GitError, Read, Repository};
use onyx_jobs::Control;

/// Nobody reads a longer message, and some tools write whole logs into it.
const MOST_LINES: usize = 1_000;

/// One commit, for a page about it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Details {
    /// What a list shows of it.
    pub commit: Commit,
    /// Who put it into the repository, if that was not the author.
    pub committer: Option<Committer>,
    /// The message after its first paragraph, for people.
    pub body: Arc<str>,
}

/// Who put a commit into the repository, for people.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Committer {
    /// Their name.
    pub name: Arc<str>,
    /// Their address. Often empty or made up.
    pub email: Arc<str>,
}

impl Repository {
    /// Everything about one commit, or `None` if there is no such commit any more.
    /// Blocks.
    ///
    /// # Errors
    ///
    /// As for [`status`](Self::status).
    pub fn details(&self, id: &CommitId, control: &Control) -> Result<Option<Details>, GitError> {
        Details::parse(&self.read(&Read::Details(id.clone()), control)?)
    }
}

impl Details {
    fn parse(answer: &[u8]) -> Result<Option<Self>, GitError> {
        // Git says nothing about what it does not know.
        if answer.is_empty() {
            return Ok(None);
        }
        let mut fields = answer.split(|byte| *byte == 0);
        let mut next = || fields.next().ok_or(GitError::Misunderstood);
        let mut commit: [&[u8]; FIELDS] = [&[]; FIELDS];
        for field in &mut commit {
            *field = next()?;
        }
        let committer = Committer {
            name: shown(next()?, LineEnds::Alike).into(),
            email: shown(next()?, LineEnds::Alike).into(),
        };
        let body = next()?;
        let commit = Commit::parse(commit).ok_or(GitError::Misunderstood)?;
        let is_other = committer.name != commit.author || committer.email != commit.email;
        Ok(Some(Self {
            committer: is_other.then_some(committer),
            commit,
            body: text(body).into(),
        }))
    }
}

fn text(body: &[u8]) -> String {
    let lines = body.trim_ascii_end().split(|byte| *byte == b'\n');
    let lines = lines.take(MOST_LINES);
    let lines: Vec<_> = lines.map(|line| shown(line, LineEnds::Alike)).collect();
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use onyx_testkit::Repo;

    use super::*;
    use crate::Git;

    #[test]
    fn a_commit_is_read_with_its_whole_message() {
        let repo = Repo::new();
        repo.write("a", "one\n");
        repo.commit("First");
        repo.write("a", "two\n");
        repo.commit("Second\n\nWhy it was done.\n\n\tcode\nThe end.\n");
        let git = Git::find().unwrap().with_users_settings(repo.settings());
        let control = Control::default();
        let repository = Repository::around(&repo.path(), &git, &control);
        let repository = repository.unwrap().unwrap();
        let id = |name| CommitId::parse(repo.git(&["rev-parse", name]).trim_ascii()).unwrap();
        let details = |id| repository.details(&id, &control).unwrap();

        let second = details(id("HEAD")).unwrap();
        assert_eq!(&*second.commit.subject, "Second");
        assert_eq!(&*second.body, "Why it was done.\n\n    code\nThe end.");
        assert_eq!(second.commit.parents, [id("HEAD~1")]);
        assert!(second.commit.email.contains('@'), "{}", second.commit.email);
        assert_eq!(&*details(id("HEAD~1")).unwrap().body, "");

        let gone = CommitId::parse([b'1'; 40]).unwrap();
        assert_eq!(details(gone), None);
    }

    #[test]
    fn half_an_answer_is_no_commit() {
        assert!(Details::parse(b"1234\0").is_err());
    }
}
