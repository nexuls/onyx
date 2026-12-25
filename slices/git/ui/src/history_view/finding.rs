//! Narrows the list to the commits that a search finds.

use gpui_kit::prelude::*;
use gpui_kit::{Context, Task, Window};
use onyx_git::Search;

use super::HistoryView;

/// A search, and what it has found.
pub(super) struct Finding {
    search: Search,
    /// Places among all commits, in their order.
    rows: Vec<usize>,
    work: Work,
}

enum Work {
    Done,
    Running(Task<()>),
    /// Commits have arrived that the running search does not know.
    Behind(Task<()>),
}

impl Finding {
    pub(super) fn rows(&self) -> &[usize] {
        &self.rows
    }

    pub(super) const fn is_done(&self) -> bool {
        matches!(self.work, Work::Done)
    }
}

impl HistoryView {
    /// Follows what was typed.
    pub(super) fn find(&mut self, cx: &mut Context<Self>) {
        let search = Search::parse(&self.search.read(cx).value());
        if self.finding.as_ref().map(|finding| &finding.search) == search.as_ref() {
            return;
        }
        // What was found before stays until the answer is there, so nothing flickers.
        let rows = match self.finding.take() {
            Some(finding) => finding.rows,
            None => (0..self.commits.count()).collect(),
        };
        self.finding = search.map(|search| Finding {
            search,
            rows,
            work: Work::Done,
        });
        self.look(cx);
        // The first that is found should be in sight, and after the search the commit
        // that was chosen among them.
        self.go_back_to(None, cx);
        if self.finding.is_none() {
            self.show_chosen();
        }
        cx.notify();
    }

    /// Searches again after commits have arrived. There may be many small parts, so one
    /// search at a time has to be enough.
    pub(super) fn find_more(&mut self, cx: &mut Context<Self>) {
        let Some(finding) = &mut self.finding else {
            return;
        };
        match std::mem::replace(&mut finding.work, Work::Done) {
            Work::Done => self.look(cx),
            Work::Running(task) | Work::Behind(task) => finding.work = Work::Behind(task),
        }
    }

    /// The places are those of other commits now.
    pub(super) fn forget_found(&mut self) {
        if let Some(finding) = &mut self.finding {
            finding.rows.clear();
            finding.work = Work::Done;
        }
    }

    fn look(&mut self, cx: &mut Context<Self>) {
        let Some(finding) = &mut self.finding else {
            return;
        };
        let (commits, search) = (self.commits.clone(), finding.search.clone());
        let work = cx.background_spawn(async move { commits.find(&search) });
        finding.work = Work::Running(cx.spawn(async move |view, cx| {
            let rows = work.await;
            // Fails when the view is gone.
            let _ = view.update(cx, |view, cx| view.take_found(rows, cx));
        }));
    }

    fn take_found(&mut self, rows: Vec<usize>, cx: &mut Context<Self>) {
        let Some(finding) = &mut self.finding else {
            return;
        };
        finding.rows = rows;
        match std::mem::replace(&mut finding.work, Work::Done) {
            Work::Behind(_) => self.look(cx),
            Work::Running(_) | Work::Done => {}
        }
        cx.notify();
    }

    /// Goes back to all commits.
    pub(super) fn leave_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.search
            .update(cx, |search, cx| search.set_value("", window, cx));
        window.focus(&self.focus, cx);
        self.find(cx);
    }
}
