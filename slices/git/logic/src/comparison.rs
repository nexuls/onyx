//! [`Comparison`]: reads a diff without holding anybody up.

use std::thread;

use onyx_jobs::Control;

use crate::{Details, Diff, DiffOf, GitError, Repository};

/// Everything for a page about a change.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Compared {
    /// The commit, if it is one.
    pub details: Option<Details>,
    /// What changed.
    pub diff: Diff,
}

/// A diff that is being read. Dropping it ends a git that is running.
///
/// It has a thread of its own, since git takes seconds for a large change.
#[derive(Debug)]
pub struct Comparison(Control);

impl Comparison {
    /// Reads a diff. `answer` is called on another thread. It gets `None` for a commit
    /// that does not exist any more.
    pub fn start(
        repository: Repository,
        of: DiffOf,
        answer: impl FnOnce(Result<Option<Compared>, GitError>) + Send + 'static,
    ) -> Self {
        let control = Control::default();
        let job = control.clone();
        let thread = thread::Builder::new().name("git diff".into());
        let started = thread.spawn(move || answer(compare(&repository, &of, &job)));
        if let Err(error) = started {
            log::error!("could not start a thread to read a diff: {error}");
        }
        Self(control)
    }
}

fn compare(
    repository: &Repository,
    of: &DiffOf,
    control: &Control,
) -> Result<Option<Compared>, GitError> {
    let details = match of {
        DiffOf::Current => None,
        DiffOf::Commit(id) => match repository.details(id, control)? {
            Some(details) => Some(details),
            None => return Ok(None),
        },
    };
    let diff = repository.diff(of, control)?;
    Ok(Some(Compared { details, diff }))
}

impl Drop for Comparison {
    fn drop(&mut self) {
        self.0.cancel();
    }
}

#[cfg(test)]
#[cfg(unix)]
mod tests {
    use std::sync::mpsc::channel;
    use std::time::Duration;

    use onyx_testkit::Repo;

    use super::*;
    use crate::{CommitId, Git};

    #[test]
    fn a_commit_comes_with_its_message_unless_it_is_gone() {
        let repo = Repo::new();
        repo.write("a", "one\n");
        repo.commit("First");
        let git = Git::find().unwrap().with_users_settings(repo.settings());
        let control = Control::default();
        let repository = Repository::around(&repo.path(), &git, &control);
        let repository = repository.unwrap().unwrap();
        let compared = |id: &[u8]| {
            let of = DiffOf::Commit(CommitId::parse(id).unwrap());
            compare(&repository, &of, &control).unwrap()
        };
        let id = repo.git(&["rev-parse", "HEAD"]);
        let first = compared(id.trim_ascii()).unwrap();
        assert_eq!(&*first.details.unwrap().commit.subject, "First");
        assert_eq!(first.diff.files.len(), 1);
        assert_eq!(compared(&[b'1'; 40]), None);
    }

    #[test]
    fn a_diff_that_nobody_wants_any_more_ends() {
        let repo = Repo::new();
        let git = Git::find().unwrap().with_users_settings(repo.settings());
        let found = Repository::around(&repo.path(), &git, &Control::default());
        repo.script("slow", "echo $$ > \"$0.started\"\nexec sleep 600");
        let slow = found.unwrap().unwrap().with_git(Git::at(repo.at("slow")));
        let (sender, answer) = channel();
        let comparison = Comparison::start(slow, DiffOf::Current, move |diff| {
            sender.send(diff.err()).unwrap();
        });
        while !repo.at("slow.started").exists() {
            thread::yield_now();
        }
        drop(comparison);
        let error = answer.recv_timeout(Duration::from_secs(20)).unwrap();
        assert!(matches!(error, Some(GitError::Cancelled)), "{error:?}");
    }
}
