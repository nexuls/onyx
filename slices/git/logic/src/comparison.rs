//! [`Comparison`]: reads a diff without holding anybody up.

use std::thread;

use onyx_jobs::Control;

use crate::{Diff, DiffOf, GitError, Repository};

/// A diff that is being read. Dropping it ends a git that is running.
///
/// It has a thread of its own, since git takes seconds for a large change.
#[derive(Debug)]
pub struct Comparison(Control);

impl Comparison {
    /// Reads a diff. `answer` is called on another thread.
    pub fn start(
        repository: Repository,
        of: DiffOf,
        answer: impl FnOnce(Result<Diff, GitError>) + Send + 'static,
    ) -> Self {
        let control = Control::default();
        let job = control.clone();
        let thread = thread::Builder::new().name("git diff".into());
        let started = thread.spawn(move || answer(repository.diff(&of, &job)));
        if let Err(error) = started {
            log::error!("could not start a thread to read a diff: {error}");
        }
        Self(control)
    }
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
    use crate::Git;

    #[test]
    fn a_diff_that_nobody_wants_any_more_ends() {
        let repo = Repo::new();
        let git = Git::find().unwrap().with_users_settings(repo.settings());
        let found = Repository::around(&repo.path(), &git, &Control::default());
        repo.script("slow", "echo $$ > \"$0.started\"\nexec sleep 600");
        let slow = found.unwrap().unwrap().with_git(Git::at(repo.at("slow")));
        let (sender, answer) = channel();
        let comparison = Comparison::start(slow, DiffOf::Unstaged, move |diff| {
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
