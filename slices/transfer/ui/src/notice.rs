//! [`Notice`]: what the user should know about a finished job.
//!
//! Most jobs need no words, because their result is on screen. What failed is
//! always said, and stays until the user has read it.

use onyx_core::{AbsPath, NonEmpty};
use onyx_transfer::{Discard, Report};

use crate::titles::{Title, capital, quoted};

/// More problems than this are counted, not listed.
const MOST: usize = 4;

/// What is offered along with a notice.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Offer {
    /// To take the job back.
    Undo,
    /// To delete what cannot go to the trash.
    Delete(NonEmpty<AbsPath>),
    /// To lose changes that cannot go there.
    Discard(Discard),
}

/// A few words about a finished job.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Notice {
    pub(crate) title: String,
    pub(crate) lines: Vec<String>,
    /// Whether something went wrong. Such a notice stays.
    pub(crate) trouble: bool,
    pub(crate) offer: Option<Offer>,
}

/// What kind of job it was, as far as it matters here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    /// The files vanished from the screen, so it is good to know where to.
    Trash,
    /// The files are somewhere else than what is on screen.
    Restore,
    /// Something was undone or done again. It may be out of sight.
    History,
    /// Anything else.
    Other,
}

impl Notice {
    /// Says something that went wrong.
    pub(crate) fn trouble(title: impl Into<String>, line: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            lines: vec![line.into()],
            trouble: true,
            offer: None,
        }
    }

    /// The words for a report, if there is anything to say. `seen` tells whether
    /// the user watched the job, and so wants to know that it ended.
    pub(crate) fn about(report: &Report, title: &Title, kind: Kind, seen: bool) -> Option<Self> {
        let trouble = !report.problems.is_empty();
        let mut lines = problems(report);
        if report.plainer > 0 {
            lines.push(plainer(report.plainer));
        }
        let heading = if report.cancelled {
            format!("Stopped {}", title.name)
        } else if trouble {
            format!("Not everything worked: {}", title.name)
        } else {
            title.done.clone()
        };
        let without_trash = || NonEmpty::from_items(report.without_trash().cloned());
        let offer = match kind {
            Kind::Trash if trouble => without_trash().map(Offer::Delete),
            Kind::Trash | Kind::Restore if !trouble && !report.journal.is_empty() => {
                Some(Offer::Undo)
            }
            Kind::Trash | Kind::Restore | Kind::History | Kind::Other => None,
        };
        let worth_it = !lines.is_empty() || report.cancelled || seen || kind != Kind::Other;
        worth_it.then_some(Self {
            title: heading,
            lines,
            trouble,
            offer,
        })
    }
}

fn problems(report: &Report) -> Vec<String> {
    let listed = report.problems.iter().take(MOST).map(|problem| {
        let reason = problem.reason.to_string();
        format!("{}: {reason}", quoted(&problem.path))
    });
    let mut lines: Vec<_> = listed.collect();
    let more = report.problems.len().saturating_sub(MOST);
    if more > 0 {
        lines.push(format!("and {more} more"));
    }
    lines
}

fn plainer(count: u64) -> String {
    let what = if count == 1 {
        "one copy has".to_owned()
    } else {
        format!("{count} copies have")
    };
    capital(&format!(
        "{what} lost dates, permissions or tags, which the other drive cannot store"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn title() -> Title {
        Title {
            name: "moving “a” to the trash".into(),
            doing: "Moving".into(),
            done: "Moved “a” to the trash".into(),
        }
    }

    #[test]
    fn only_what_matters_is_said() {
        let report = Report::default();
        assert_eq!(Notice::about(&report, &title(), Kind::Other, false), None);
        let seen = Notice::about(&report, &title(), Kind::Other, true).unwrap();
        assert_eq!(seen.title, "Moved “a” to the trash");
        assert!(!seen.trouble);
        let plain = Report {
            plainer: 1,
            ..Report::default()
        };
        let plain = Notice::about(&plain, &title(), Kind::Other, false).unwrap();
        assert!(plain.lines[0].starts_with("One copy has lost"));
        let cancelled = Report {
            cancelled: true,
            ..Report::default()
        };
        let cancelled = Notice::about(&cancelled, &title(), Kind::Other, false).unwrap();
        assert_eq!(cancelled.title, "Stopped moving “a” to the trash");
    }
}
