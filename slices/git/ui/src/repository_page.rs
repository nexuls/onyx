//! [`RepositoryPage`]: a repository in a tab of the explorer.
//!
//! At the left are the changes or the commits, and beside them everything about the one
//! that is chosen. So the user can go through many of them without opening a tab for each.

use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Entity, EventEmitter, FocusHandle, Focusable, Subscription, Window};
use onyx_core::AbsPath;
use onyx_git::{CommitId, DiffOf};

use crate::history_view::HistoryView;
use crate::{
    ChangesEvent, ChangesView, Choice, Ground, Layout, Part, Repositories, RepositoryEvent,
    RepositoryView,
};

mod render;
#[cfg(test)]
mod tests;

/// A repository with its changes, its history, and what is chosen among them.
pub struct RepositoryPage {
    panel: Entity<RepositoryView>,
    repositories: Entity<Repositories>,
    /// Made once the repository is found.
    changes: Option<Shown>,
    commit: Option<Shown>,
    /// What was put aside, while that is the list.
    stash: Option<Shown>,
    _subscriptions: [Subscription; 4],
}

/// What stands beside the list.
struct Shown {
    view: Entity<ChangesView>,
    _events: Subscription,
}

/// What the page cannot do itself: open something in a tab.
impl EventEmitter<RepositoryEvent> for RepositoryPage {}
/// Only [`ChangesEvent::FileWanted`] is told.
impl EventEmitter<ChangesEvent> for RepositoryPage {}

impl Focusable for RepositoryPage {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.panel.focus_handle(cx)
    }
}

impl RepositoryPage {
    /// The repository around a folder, if there is one.
    pub fn new(
        folder: AbsPath,
        repositories: Entity<Repositories>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let all = repositories.clone();
        let panel = cx.new(|cx| RepositoryView::new(folder, all, Ground::Sheet, window, cx));
        let history = panel.read(cx).history().clone();
        Self {
            _subscriptions: [
                cx.subscribe_in(&panel, window, Self::on_choice),
                cx.observe_in(&panel, window, |page, _, window, cx| {
                    page.follow(window, cx);
                }),
                cx.observe_in(&history, window, |page, _, window, cx| {
                    page.follow(window, cx);
                }),
                // It says how wide the list is.
                cx.observe(&repositories, |_, _, cx| cx.notify()),
            ],
            panel,
            repositories,
            changes: None,
            commit: None,
            stash: None,
        }
    }

    /// The folder it was opened for.
    #[must_use]
    pub fn folder<'a>(&self, cx: &'a App) -> &'a AbsPath {
        self.panel.read(cx).folder()
    }

    /// The top folder of the repository, once it is found.
    #[must_use]
    pub fn root<'a>(&self, cx: &'a App) -> Option<&'a AbsPath> {
        self.panel.read(cx).root(cx)
    }

    /// Reads everything again. For when the user asks for it.
    pub fn refresh(&self, cx: &mut Context<Self>) {
        self.panel.update(cx, RepositoryView::refresh);
    }

    /// It comes on screen, or the window to the front.
    pub fn look_again(&self, cx: &mut Context<Self>) {
        self.panel.update(cx, |panel, cx| panel.look_again(cx));
    }

    /// Whether everything is on screen that will be.
    #[must_use]
    pub fn is_settled(&self, cx: &App) -> bool {
        let panel = self.panel.read(cx);
        let shown = self.shown(cx);
        // Without a repository or a commit, nothing comes.
        let settled = shown.is_none_or(|shown| shown.view.read(cx).is_settled(cx));
        panel.is_settled(cx) && settled
    }

    /// Brings the changes or the history on screen.
    pub fn show(&mut self, part: Part, window: &mut Window, cx: &mut Context<Self>) {
        self.panel.update(cx, |panel, cx| panel.show(part, cx));
        window.focus(&self.panel.focus_handle(cx), cx);
        self.follow(window, cx);
        cx.notify();
    }

    /// Shows the branches in place of the list, or goes back from there.
    pub fn toggle_branches(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.panel
            .update(cx, |panel, cx| panel.toggle_branches(window, cx));
    }

    fn shown(&self, cx: &App) -> Option<&Shown> {
        let panel = self.panel.read(cx);
        match panel.part() {
            _ if panel.shows_stashes() => self.stash.as_ref(),
            Part::Changes => self.changes.as_ref(),
            Part::History => self.commit.as_ref(),
        }
    }

    /// Shows something from the start: the current changes, and the newest commit.
    fn follow(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let panel = self.panel.read(cx);
        let Some(root) = panel.root(cx).cloned() else {
            return;
        };
        match panel.part() {
            Part::Changes if self.changes.is_none() => {
                self.changes = Some(self.open(root, DiffOf::Current, Layout::Chosen, window, cx));
                cx.notify();
            }
            Part::History if self.commit.is_none() => {
                let history = panel.history().clone();
                let first = history.update(cx, HistoryView::mark_first);
                if let Some(first) = first {
                    self.show_commit(first, window, cx);
                }
            }
            Part::Changes | Part::History => {}
        }
    }

    fn open(
        &self,
        root: AbsPath,
        of: DiffOf,
        layout: Layout,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Shown {
        let repositories = self.repositories.clone();
        let view = cx.new(|cx| ChangesView::new(root, of, layout, repositories, window, cx));
        let events = cx.subscribe(&view, |page, view, event, cx| match event {
            ChangesEvent::FileWanted(_) => cx.emit(event.clone()),
            ChangesEvent::FileShown(file) => {
                let changes = page.changes.as_ref();
                if changes.is_some_and(|changes| changes.view == view) {
                    page.panel
                        .update(cx, |panel, cx| panel.mark(file.clone(), cx));
                }
            }
            ChangesEvent::TitleChanged => {}
        });
        Shown {
            view,
            _events: events,
        }
    }

    fn show_commit(&mut self, id: CommitId, window: &Window, cx: &mut Context<Self>) {
        let is_stash = self.panel.read(cx).shows_stashes();
        let shown = if is_stash { &self.stash } else { &self.commit };
        if let Some(shown) = shown {
            shown.view.update(cx, |view, cx| view.show_commit(id, cx));
            return;
        }
        if let Some(root) = self.root(cx).cloned() {
            let shown = self.open(root, DiffOf::Commit(id), Layout::List, window, cx);
            let place = if is_stash {
                &mut self.stash
            } else {
                &mut self.commit
            };
            *place = Some(shown);
            cx.notify();
        }
    }

    fn on_choice(
        &mut self,
        _: &Entity<RepositoryView>,
        event: &RepositoryEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            RepositoryEvent::Commit(_, Choice::Opened)
            | RepositoryEvent::Change(_, _, Choice::Opened)
            | RepositoryEvent::TerminalWanted => cx.emit(event.clone()),
            RepositoryEvent::Commit(id, Choice::Moved | Choice::Pressed) => {
                self.show_commit(id.clone(), window, cx);
            }
            RepositoryEvent::Change(area, path, Choice::Moved | Choice::Pressed) => {
                if let Some(changes) = &self.changes {
                    changes
                        .view
                        .update(cx, |view, cx| view.show_file(*area, path.clone(), cx));
                }
            }
        }
    }
}
