//! [`Look`]: finds the repository around a folder without holding anybody up.

use std::sync::Arc;
use std::thread;

use onyx_core::AbsPath;
use onyx_jobs::Control;

use crate::{Git, Repository, Vantage};

/// Finds the installed git. Called where blocking is allowed.
pub type FindGit = Arc<dyn Fn() -> Option<Git> + Send + Sync>;

/// A search under way. Dropping it ends a git that is running.
///
/// Each has a thread of its own. Git may take long, for example on a network drive,
/// and would hold up others in a shared pool.
#[derive(Debug)]
pub struct Look(Control);

impl Look {
    /// Looks around a folder. `answer` is called on another thread, with `None` if
    /// there is no repository or it cannot be read.
    pub fn start(
        folder: AbsPath,
        find_git: FindGit,
        answer: impl FnOnce(Option<(Repository, Vantage)>) + Send + 'static,
    ) -> Self {
        let control = Control::default();
        let job = control.clone();
        let thread = thread::Builder::new().name("git look".into());
        let started = thread.spawn(move || answer(find(&folder, &find_git, &job)));
        if let Err(error) = started {
            log::error!("could not start a thread to look for a repository: {error}");
        }
        Self(control)
    }
}

impl Drop for Look {
    fn drop(&mut self) {
        self.0.cancel();
    }
}

fn find(folder: &AbsPath, find_git: &FindGit, control: &Control) -> Option<(Repository, Vantage)> {
    // Each time, since git may be installed or updated while we run. It is quick.
    let git = find_git()?;
    let repository = Repository::around(folder, &git, control)
        .inspect_err(|error| log::debug!("no repository for {folder:?}: {error}"))
        .ok()??;
    let vantage = Vantage::find(folder, &repository)?;
    Some((repository, vantage))
}

#[cfg(test)]
#[cfg(unix)]
mod tests {
    use std::sync::mpsc::channel;
    use std::time::Duration;

    use onyx_testkit::Repo;

    use super::*;

    #[test]
    fn a_search_that_nobody_needs_any_more_ends() {
        let repo = Repo::new();
        repo.script("slow", "echo $$ > \"$0.started\"\nexec sleep 600");
        let slow = Git::at(repo.at("slow"));
        let (sender, answer) = channel();
        let find_git: FindGit = Arc::new(move || Some(slow.clone()));
        let look = Look::start(repo.path(), find_git, move |found| {
            sender.send(found).unwrap();
        });
        while !repo.at("slow.started").exists() {
            thread::yield_now();
        }
        drop(look);
        assert_eq!(answer.recv_timeout(Duration::from_secs(20)), Ok(None));
    }
}
