//! [`Summary`]: a commit in short, for a card about it.

use std::thread;

use onyx_jobs::Control;

use crate::{Changed, CommitId, Details, DiffOf, GitError, Repository, WebPage};

/// What is told about a commit without opening it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Summary {
    /// The commit itself.
    pub details: Details,
    /// The files that it changed.
    pub changed: Vec<Changed>,
    /// Where it can be seen in a browser.
    pub page: Option<WebPage>,
}

/// A summary that is being read, on a thread of its own. Dropping it ends a git that is
/// running.
#[derive(Debug)]
pub struct Summarizing(Control);

impl Summarizing {
    /// Reads it. `answer` is called on another thread. It gets `None` for a commit that
    /// does not exist any more.
    pub fn start(
        repository: Repository,
        id: CommitId,
        answer: impl FnOnce(Result<Option<Summary>, GitError>) + Send + 'static,
    ) -> Self {
        let control = Control::default();
        let job = control.clone();
        let thread = thread::Builder::new().name("git summary".into());
        let started = thread.spawn(move || answer(summarize(&repository, id, &job)));
        if let Err(error) = started {
            log::error!("could not start a thread to read a commit: {error}");
        }
        Self(control)
    }
}

impl Drop for Summarizing {
    fn drop(&mut self) {
        self.0.cancel();
    }
}

fn summarize(
    repository: &Repository,
    id: CommitId,
    control: &Control,
) -> Result<Option<Summary>, GitError> {
    let Some(details) = repository.details(&id, control)? else {
        return Ok(None);
    };
    // The rest is worth showing without it.
    let page = repository.web_page(&id, control).unwrap_or_else(|error| {
        log::debug!("could not find the page of a commit: {error}");
        None
    });
    let changed = repository.diff(&DiffOf::Commit(id), control)?.changed();
    Ok(Some(Summary {
        details,
        changed,
        page,
    }))
}
