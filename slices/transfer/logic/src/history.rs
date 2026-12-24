//! [`History`]: the jobs that can be undone, and done again.

use crate::Journal;

/// Older jobs are forgotten. Nobody remembers what they would take back.
const LONGEST: usize = 100;

/// A finished job.
#[derive(Clone, Debug)]
pub struct Past {
    /// What it was, in words for the user.
    pub title: String,
    /// What it changed.
    pub journal: Journal,
}

/// What was done, latest last.
#[derive(Debug, Default)]
pub struct History {
    done: Vec<Past>,
    undone: Vec<Past>,
}

impl History {
    /// Notes a new job. What was undone before can then not be done again,
    /// because the files may have moved on.
    pub fn done(&mut self, past: Past) {
        if past.journal.is_empty() {
            return;
        }
        self.undone.clear();
        Self::push(&mut self.done, past);
    }

    /// Notes that a job was undone, with the way back.
    pub fn undone(&mut self, past: Past) {
        Self::push(&mut self.undone, past);
    }

    /// Notes that a job was done again.
    pub fn redone(&mut self, past: Past) {
        Self::push(&mut self.done, past);
    }

    /// The job to undo next.
    pub fn take_done(&mut self) -> Option<Past> {
        self.done.pop()
    }

    /// The job to do again next.
    pub fn take_undone(&mut self) -> Option<Past> {
        self.undone.pop()
    }

    fn push(list: &mut Vec<Past>, past: Past) {
        if past.journal.is_empty() {
            return;
        }
        if list.len() == LONGEST {
            list.remove(0);
        }
        list.push(past);
    }
}

#[cfg(test)]
mod tests {
    use onyx_core::AbsPath;

    use super::*;
    use crate::journal::Change;

    fn past(title: &str) -> Past {
        let folder = AbsPath::parse(std::env::temp_dir()).unwrap();
        Past {
            title: title.into(),
            journal: Journal(vec![Change::FolderRemoved(folder)]),
        }
    }

    fn title(past: Option<Past>) -> Option<String> {
        past.map(|past| past.title)
    }

    #[test]
    fn the_latest_is_undone_first_and_can_be_done_again() {
        let mut history = History::default();
        history.done(past("one"));
        history.done(past("two"));
        assert_eq!(title(history.take_done()).as_deref(), Some("two"));
        history.undone(past("two"));
        assert_eq!(title(history.take_undone()).as_deref(), Some("two"));
        history.redone(past("two"));
        assert_eq!(title(history.take_done()).as_deref(), Some("two"));
        assert_eq!(title(history.take_done()).as_deref(), Some("one"));
        assert_eq!(title(history.take_done()), None);
    }

    #[test]
    fn something_new_ends_what_could_be_done_again() {
        let mut history = History::default();
        history.undone(past("old"));
        history.done(Past {
            title: "nothing changed".into(),
            journal: Journal::default(),
        });
        assert!(history.take_done().is_none());
        history.done(past("new"));
        assert_eq!(title(history.take_undone()), None);
    }

    #[test]
    fn old_jobs_are_forgotten() {
        let mut history = History::default();
        for number in 0..=LONGEST {
            history.done(past(&number.to_string()));
        }
        let titles = std::iter::from_fn(|| title(history.take_done()));
        assert_eq!(titles.last().as_deref(), Some("1"));
    }
}
