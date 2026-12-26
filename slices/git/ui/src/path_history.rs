//! [`PathHistory`]: the commits that changed one file or folder, in a tab.
//!
//! The commit that is chosen stands beside them, with the file on screen. That one can have
//! had another name then.

use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Entity, EventEmitter, FocusHandle, Focusable, Subscription, Window};
use onyx_core::AbsPath;
use onyx_git::{Area, CommitId, DiffOf, HistoryOf, RepoPath};

use crate::folder::Whereabouts;
use crate::history_view::{HistoryEvent, HistoryView};
use crate::origin::Origin;
use crate::{
    ChangesEvent, ChangesView, Choice, FolderModel, Ground, Layout, Repositories, RepositoryEvent,
};

mod render;
#[cfg(test)]
mod tests;

/// What the history is about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Subject {
    /// A file, which may be gone by now.
    File(AbsPath),
    /// Everything in a folder. For the top folder of a repository that is all of it.
    Folder(AbsPath),
}

impl Subject {
    /// Where it is.
    #[must_use]
    pub const fn path(&self) -> &AbsPath {
        match self {
            Self::File(path) | Self::Folder(path) => path,
        }
    }

    /// Where to look for the repository. Around a folder that can be itself.
    fn around(&self) -> AbsPath {
        match self {
            Self::File(path) => path.parent().unwrap_or_else(|| path.clone()),
            Self::Folder(path) => path.clone(),
        }
    }

    fn history(&self, place: Option<RepoPath>) -> HistoryOf {
        match (self, place) {
            (Self::File(_), Some(path)) => HistoryOf::File(path),
            (Self::Folder(_), Some(path)) => HistoryOf::Folder(path),
            (Self::File(_) | Self::Folder(_), None) => HistoryOf::CurrentBranch,
        }
    }
}

/// The commits that changed a file or folder, and one of them.
pub struct PathHistory {
    subject: Subject,
    repositories: Entity<Repositories>,
    folder: Entity<FolderModel>,
    history: Entity<HistoryView>,
    /// Made for the first commit.
    commit: Option<Shown>,
    /// What the history on screen was made from.
    read: Option<Origin>,
    _subscriptions: [Subscription; 4],
}

struct Shown {
    view: Entity<ChangesView>,
    _events: Subscription,
}

/// Only [`RepositoryEvent::Commit`] is told, if it should have a tab of its own.
impl EventEmitter<RepositoryEvent> for PathHistory {}
/// Only [`ChangesEvent::FileWanted`] is told.
impl EventEmitter<ChangesEvent> for PathHistory {}

impl Focusable for PathHistory {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.history.focus_handle(cx)
    }
}

impl PathHistory {
    /// The history of a file or folder. It looks for the repository itself.
    pub fn new(
        subject: Subject,
        repositories: Entity<Repositories>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let folder = cx.new(|cx| FolderModel::new(subject.around(), repositories.clone(), cx));
        let history = cx.new(|cx| HistoryView::new(window, cx).on(Ground::Sheet));
        Self {
            _subscriptions: [
                cx.observe(&folder, |_, _, cx| cx.notify()),
                cx.observe_in(&history, window, |page, _, window, cx| {
                    if page.commit.is_none() {
                        page.show_first(window, cx);
                    }
                }),
                cx.subscribe_in(&history, window, Self::on_choice),
                // It says how wide the list is.
                cx.observe(&repositories, |_, _, cx| cx.notify()),
            ],
            subject,
            repositories,
            folder,
            history,
            commit: None,
            read: None,
        }
    }

    /// What it is about.
    #[must_use]
    pub const fn subject(&self) -> &Subject {
        &self.subject
    }

    /// The top folder of the repository, once it is found.
    #[must_use]
    pub fn root<'a>(&self, cx: &'a App) -> Option<&'a AbsPath> {
        self.folder.read(cx).root(cx)
    }

    /// Reads everything again. For when the user asks for it.
    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        self.folder.update(cx, FolderModel::refresh);
        self.read = None;
        cx.notify();
    }

    /// It comes on screen, or the window to the front.
    pub fn look_again(&self, cx: &mut Context<Self>) {
        self.folder.update(cx, FolderModel::look_again);
    }

    /// Whether everything is on screen that will be.
    #[must_use]
    pub fn is_settled(&self, cx: &App) -> bool {
        let shown = self.commit.as_ref();
        match self.folder.read(cx).whereabouts() {
            Whereabouts::Unknown => false,
            Whereabouts::Nowhere => true,
            Whereabouts::In(_) => {
                self.read.is_some()
                    && self.history.read(cx).is_settled()
                    && shown.is_none_or(|shown| shown.view.read(cx).is_settled(cx))
            }
        }
    }

    /// Reads the history if it is another one by now. A tab that is not on screen waits.
    fn catch_up(&mut self, cx: &mut Context<Self>) {
        let folder = self.folder.read(cx);
        let Whereabouts::In(model) = folder.whereabouts() else {
            return;
        };
        let model = model.read(cx);
        let origin = Origin::of(model);
        if origin.is_none() || self.read == origin {
            return;
        }
        let of = self.subject.history(folder.path_of(self.subject.path()));
        let repository = model.repository().clone();
        self.read = origin;
        self.history
            .update(cx, |history, cx| history.open(repository, of, cx));
    }

    fn show_first(&mut self, window: &Window, cx: &mut Context<Self>) {
        let first = self.history.clone().update(cx, HistoryView::mark_first);
        if let Some(first) = first {
            self.show_commit(first, window, cx);
        }
    }

    fn show_commit(&mut self, id: CommitId, window: &Window, cx: &mut Context<Self>) {
        let history = self.history.read(cx);
        // The name that it had then, if that is known.
        let path = history.path_in(&id).or_else(|| match history.of() {
            Some(HistoryOf::File(path) | HistoryOf::Folder(path)) => Some(path.clone()),
            Some(HistoryOf::AllBranches | HistoryOf::CurrentBranch) | None => None,
        });
        let file = path.map(|path| (Area::Commit, path));
        if let Some(shown) = &self.commit {
            shown.view.update(cx, |view, cx| {
                view.show_commit(id, cx);
                if let Some(file) = file {
                    view.begin_at(file, cx);
                }
            });
            return;
        }
        let Some(root) = self.root(cx).cloned() else {
            return;
        };
        let (of, all) = (DiffOf::Commit(id), self.repositories.clone());
        let view = cx.new(|cx| ChangesView::new(root, of, Layout::List, all, window, cx));
        if let Some(file) = file {
            view.update(cx, |view, cx| view.begin_at(file, cx));
        }
        let events = cx.subscribe(&view, |_, _, event, cx| match event {
            ChangesEvent::FileWanted(_) => cx.emit(event.clone()),
            ChangesEvent::FileShown(_) | ChangesEvent::TitleChanged => {}
        });
        self.commit = Some(Shown {
            view,
            _events: events,
        });
        cx.notify();
    }

    fn on_choice(
        &mut self,
        _: &Entity<HistoryView>,
        HistoryEvent(id, choice): &HistoryEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match choice {
            Choice::Opened => cx.emit(RepositoryEvent::Commit(id.clone(), *choice)),
            Choice::Moved | Choice::Pressed => self.show_commit(id.clone(), window, cx),
        }
    }
}
