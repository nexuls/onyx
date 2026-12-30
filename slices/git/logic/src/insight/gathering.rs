//! [`Gathering`]: reads all commits on a thread of its own, and says how far it is.

use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use onyx_jobs::Control;

use super::contents::Contents;
use super::record::Records;
use super::{Insight, people};
use crate::{CommitId, GitError, Project, Read, Repository};

/// How often it is said how far it is.
const PULSE: Duration = Duration::from_millis(100);

/// News about an insight.
#[derive(Debug)]
pub enum Gathered {
    /// Where the repository is at home on the web. The first news.
    Home(Option<Project>),
    /// So many commits were read.
    Progress {
        /// Until now.
        read: usize,
        /// Of all.
        of: usize,
    },
    /// All of it, or why there is nothing.
    Done(Result<Arc<Insight>, GitError>),
}

/// An insight that is being read. Dropping it ends a git that is running.
#[derive(Debug)]
pub struct Gathering(Control);

impl Gathering {
    /// Reads what led to a commit. `publish` is called on another thread.
    pub fn start(
        repository: Repository,
        tip: CommitId,
        mut publish: impl FnMut(Gathered) + Send + 'static,
    ) -> Self {
        let control = Control::default();
        let job = control.clone();
        let thread = thread::Builder::new().name("git insight".into());
        let started = thread.spawn(move || {
            let home = repository.project(&job).unwrap_or_else(|error| {
                log::debug!("could not find where a repository is at home: {error}");
                None
            });
            publish(Gathered::Home(home));
            let insight = gather(&repository, tip, &job, &mut publish);
            publish(Gathered::Done(insight.map(Arc::new)));
        });
        if let Err(error) = started {
            log::error!("could not start a thread to read all commits: {error}");
        }
        Self(control)
    }
}

impl Drop for Gathering {
    fn drop(&mut self) {
        self.0.cancel();
    }
}

pub(super) fn gather(
    repository: &Repository,
    tip: CommitId,
    control: &Control,
    publish: &mut impl FnMut(Gathered),
) -> Result<Insight, GitError> {
    let count = repository.read(&Read::CommitCount(tip.clone()), control)?;
    let count = String::from_utf8_lossy(&count).trim().parse();
    let of = count.map_err(|_| GitError::Misunderstood)?;
    let mut records = Records::default();
    let mut understood = Ok(());
    let mut said = Instant::now();
    repository.stream(&Read::Numbers(tip.clone()), control, |chunk| {
        if understood.is_ok() {
            understood = records.push(chunk);
        }
        if said.elapsed() > PULSE {
            said = Instant::now();
            let read = records.entries.len();
            publish(Gathered::Progress { read, of });
        }
    })?;
    let mut records = understood.and_then(|()| records.finish())?;
    let contents = repository.read(&Read::LineCounts(tip.clone()), control)?;
    let Contents {
        languages,
        mut texts,
    } = Contents::parse(&contents)?;
    for file in &mut records.files {
        // The newest file with a name comes first, and is the one that is there.
        file.is_there = texts.remove(&file.path);
    }
    let (people, places) = people::unite(&records.signatures);
    for entry in &mut records.entries {
        entry.person = places[entry.person];
        entry.pull_request = entry.pull_request.map(|signature| places[signature]);
    }
    Ok(Insight {
        tip,
        people,
        entries: records.entries,
        touches: records.touches,
        files: records.files,
        languages,
    })
}
