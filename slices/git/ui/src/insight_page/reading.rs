//! Reads the commits, and counts them again when the user wants other numbers.

use std::sync::Arc;
use std::time::Duration;

use gpui_kit::{AppContext as _, Context};
use onyx_git::{Gathered, Gathering, Head, Insight, Report, Scope};

use super::{Data, InsightPage, Period, Progress, words};
use crate::folder::Whereabouts;
use crate::words as said;

/// Quicker answers never show that they are awaited.
const PATIENCE: Duration = Duration::from_millis(150);

impl InsightPage {
    /// Reads if other commits are there by now. A tab that is not on screen waits.
    pub(super) fn catch_up(&mut self, cx: &mut Context<Self>) {
        let Whereabouts::In(model) = self.folder.read(cx).whereabouts() else {
            return;
        };
        let model = model.read(cx);
        let Some(state) = model.state() else {
            return;
        };
        let tip = match &state.status.head {
            Head::Branch { tip, .. } => tip.clone(),
            Head::Detached(tip) => Some(tip.clone()),
        };
        let repository = model.repository().clone();
        let Some(tip) = tip else {
            (self.gathering, self.data, self.tip) = (None, None, None);
            self.progress = Progress::Empty;
            return;
        };
        if self.tip.as_ref() == Some(&tip) {
            return;
        }
        self.tip = Some(tip.clone());
        self.progress = Progress::Quietly;
        let (sender, news) = async_channel::unbounded();
        let gathering = Gathering::start(repository, tip, move |gathered| {
            // Fails when nobody waits any more.
            let _ = sender.send_blocking(gathered);
        });
        let start = std::time::Instant::now();
        let take = cx.spawn(async move |page, cx| {
            while let Ok(gathered) = news.recv().await {
                let taken = page.update(cx, |page, cx| match gathered {
                    Gathered::Home(project) => {
                        page.project = project;
                        cx.notify();
                    }
                    Gathered::Progress { read, of } => {
                        if start.elapsed() > PATIENCE {
                            page.progress = Progress::Reading(read, of);
                            cx.notify();
                        }
                    }
                    Gathered::Done(Ok(insight)) => {
                        page.progress = Progress::Done;
                        page.count(insight, cx);
                    }
                    Gathered::Done(Err(error)) => {
                        page.progress = Progress::Failed(said::failure(&error).into());
                        cx.notify();
                    }
                });
                if taken.is_err() {
                    return;
                }
            }
        });
        self.gathering = Some((gathering, take));
    }

    /// Counts everything for the time and the person that are chosen.
    pub(super) fn count(&mut self, insight: Arc<Insight>, cx: &mut Context<Self>) {
        let today = words::today();
        let since = self.period.days().map(|days| today.plus(-days));
        let chosen = self.chosen.clone();
        let count = cx.background_spawn(async move {
            let scope = Scope {
                since,
                person: None,
            };
            let report = insight.report(scope, today);
            let person = person_of(&insight, &report, chosen.as_deref());
            let person = person.map(|person| {
                let scope = Scope {
                    since,
                    person: Some(person),
                };
                Arc::new(insight.report(scope, today))
            });
            Data {
                insight,
                report: Arc::new(report),
                person,
            }
        });
        self.counting = Some(cx.spawn(async move |page, cx| {
            let data = count.await;
            // Fails when the page is gone.
            let _ = page.update(cx, |page, cx| {
                page.counting = None;
                page.charts.show(&data, cx);
                page.data = Some(data);
                cx.notify();
            });
        }));
    }

    pub(super) fn set_period(&mut self, period: Period, cx: &mut Context<Self>) {
        if self.period != period {
            self.period = period;
            self.count_again(cx);
        }
    }

    pub(super) fn count_again(&mut self, cx: &mut Context<Self>) {
        // What is still being read is counted at its end.
        if let Some(insight) = self.data.as_ref().map(|data| Arc::clone(&data.insight)) {
            self.count(insight, cx);
        }
        cx.notify();
    }
}

/// Who is chosen, or else who has most commits. Somebody without a commit in this time stays
/// chosen, and has zeros.
fn person_of(insight: &Insight, report: &Report, chosen: Option<&str>) -> Option<usize> {
    let chosen = chosen.and_then(|email| {
        let mut people = insight.people().iter();
        people.position(|person| person.emails.iter().any(|one| **one == *email))
    });
    chosen.or_else(|| Some(report.contributions.first()?.person))
}
